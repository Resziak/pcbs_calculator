//! The build upgrader page.
use crate::api::{use_parts, Parts};
use crate::app::{on_reset, Level};
use crate::build_maker::{flash, flash_args};
use crate::icons::{self, Glyph, Icon};
use crate::text::{gpu_label, rank_name, say, tr, tr_args};
use crate::ui::{event_input, ClashNotice, InputCard, SearchableSelect, TargetSwitch, ToggleSwitch};
use crate::upgrade_card::{CinebenchUpgradeCard, UpgradeCard};
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use pcbs_core::cinebench::Target;
use pcbs_core::compat::{clash_names, offered, Part, Picks};
use pcbs_core::format::format_number;
use pcbs_core::js::{js_max, js_min, num_str, parse_number, Js};
use pcbs_core::rules::{available, supports_sli};
use pcbs_core::scoring::{default_ram_speed, get_rank};
use pcbs_core::types::*;
use pcbs_core::upgrade::{self, CinebenchUpgrade, Strategy, UpgradeRequest, UpgradeResult};

#[component]
pub fn UpgraderRoute() -> impl IntoView {
    let parts = use_parts(&["cpu", "gpu", "ram", "motherboard", "cases"]);
    let ready = Memo::new(move |_| parts.with(Option::is_some));
    // Kept when the game changes, so the form stays filled in.
    move || ready.get().then(|| view! { <Upgrader parts=parts/> })
}

fn strategy_key(strategy: Strategy) -> &'static str {
    match strategy {
        Strategy::Cpu => "bu_cpu_upgrade",
        Strategy::Gpu => "bu_gpu_upgrade",
        Strategy::Ram => "bu_ram_upgrade",
        Strategy::CpuGpu => "bu_cpu_gpu_upgrade",
        Strategy::CpuRam => "bu_cpu_ram_upgrade",
        Strategy::GpuRam => "bu_gpu_ram_upgrade",
        Strategy::All => "bu_all_upgrade",
    }
}

fn max_ram_quantity(cpu: Option<&Cpu>) -> f64 {
    cpu.map_or(2.0, |c| c.max_memory_channels.opt().unwrap_or(2.0)) * 2.0
}

/// The chosen part of the current game's list.
fn chosen<T: Clone + PartialEq + Send + Sync + 'static>(
    parts: RwSignal<Option<Parts>>,
    id: RwSignal<Option<String>>,
    list: fn(&Catalog) -> &Vec<T>,
    id_of: fn(&T) -> &str,
) -> Memo<Option<T>> {
    Memo::new(move |_| {
        let id = id.get()?;
        parts.with(|p| list(&p.as_ref()?.catalog).iter().find(|x| id_of(x) == id).cloned())
    })
}

fn box_label(glyph: Glyph, label: &'static str) -> impl IntoView {
    view! {
        <label class="label">
            <Icon glyph=glyph class="icon"/>
            {move || tr(label)}
        </label>
    }
}

/// The ids chosen on the page, with what the quantity and SLI switch say.
#[derive(Clone, PartialEq)]
struct Chosen {
    case: Option<String>,
    cpu: Option<String>,
    gpu: Option<String>,
    ram: Option<String>,
    mobo: Option<String>,
    sticks: f64,
    sli: bool,
}

impl Chosen {
    fn picks<'a>(&self, catalog: &'a Catalog) -> Picks<'a> {
        let gpu = catalog.gpus.iter().find(|p| Some(&p.id) == self.gpu.as_ref());
        Picks {
            case: catalog.cases.iter().find(|p| Some(&p.id) == self.case.as_ref()),
            cpu: catalog.cpus.iter().find(|p| Some(&p.id) == self.cpu.as_ref()),
            gpu,
            ram: catalog.rams.iter().find(|p| Some(&p.id) == self.ram.as_ref()),
            motherboard: catalog.motherboards.iter().find(|p| Some(&p.id) == self.mobo.as_ref()),
            gpu_qty: if self.sli && gpu.is_some_and(supports_sli) { 2.0 } else { 1.0 },
            sticks: self.sticks,
            ..Picks::default()
        }
    }
}

/// Lists a catalog's parts as (id, label) for a picker: those that fit the other picks, and the current one.
type Build = fn(&Catalog, Option<pcbs_core::rules::LevelSettings>, &Chosen) -> Vec<(String, String)>;

fn list<T>(parts: &[T], current: &Option<String>, id: impl Fn(&T) -> &str, fits: impl Fn(&T) -> bool, label: impl Fn(&T) -> String) -> Vec<(String, String)> {
    parts
        .iter()
        .filter(|p| current.as_deref() == Some(id(p)) || fits(p))
        .map(|p| (id(p).to_string(), label(p)))
        .collect()
}

#[component]
fn Upgrader(parts: RwSignal<Option<Parts>>) -> impl IntoView {
    let level = expect_context::<Level>().0;

    let budget = RwSignal::new(0.0);
    let reserve = RwSignal::new(0.0);
    let target = RwSignal::new(0.0);
    let offset = RwSignal::new(500.0);
    let case = RwSignal::new(None::<String>);
    let cpu = RwSignal::new(None::<String>);
    let gpu = RwSignal::new(None::<String>);
    let ram = RwSignal::new(None::<String>);
    let mobo = RwSignal::new(None::<String>);
    let quantity = RwSignal::new(1.0);
    let ram_freq = RwSignal::new(None::<f64>);
    let sli = RwSignal::new(false);
    let results = RwSignal::new_local(Vec::<(UpgradeResult, &'static str)>::new());
    let searched = RwSignal::new(false);
    let searching = RwSignal::new(false);
    let error = RwSignal::new(None);
    let met = RwSignal::new(false);
    let counts = RwSignal::new((0usize, 0usize, 0usize));
    let kind = RwSignal::new(Target::default());
    let cb_results = RwSignal::new_local(Vec::<(CinebenchUpgrade, &'static str)>::new());
    let for_cinebench = Memo::new(move |_| kind.get() != Target::ThreeDMark);

    // The target switch is a view choice, so it stays.
    on_reset(move || {
        for number in [budget, reserve, target] {
            number.set(0.0);
        }
        offset.set(500.0);
        for pick in [case, cpu, gpu, ram, mobo] {
            pick.set(None);
        }
        quantity.set(1.0);
        ram_freq.set(None);
        sli.set(false);
    });

    let free = move || js_max(0.0, budget.get() - reserve.get());

    let selected = Memo::new(move |_| Chosen {
        case: case.get(),
        cpu: cpu.get(),
        gpu: gpu.get(),
        ram: ram.get(),
        mobo: mobo.get(),
        sticks: quantity.get(),
        sli: sli.get() && kind.get() == Target::ThreeDMark,
    });
    let clash = Memo::new(move |_| {
        let chosen = selected.get();
        parts.with(|p| p.as_ref().map_or_else(Vec::new, |p| clash_names(&chosen.picks(&p.catalog))))
    });

    // Results belong to the inputs they were found for.
    Effect::new(move |previous: Option<()>| {
        for number in [budget, reserve, target, offset] {
            number.track();
        }
        ram_freq.track();
        selected.track();
        kind.track();
        level.track();
        parts.track();
        if previous.is_some() {
            results.set(Vec::new());
            cb_results.set(Vec::new());
            searched.set(false);
            met.set(false);
        }
    });

    // (id, label) lists for the pickers; CPUs, GPUs and RAM respect the level.
    let options = move |build: Build| {
        Memo::new(move |_| {
            let l = level.get();
            let chosen = selected.get();
            parts.with(|p| p.as_ref().map_or_else(Vec::new, |p| build(&p.catalog, l, &chosen)))
        })
    };
    let case_options = options(|c, _, s| {
        let picks = s.picks(c);
        list(
            &c.cases,
            &s.case,
            |p| &p.id,
            |p| offered(picks, Part::Case(p)),
            |p| format!("{} {}", p.manufacturer, p.part_name),
        )
    });
    let cpu_options = options(|c, l, s| {
        let picks = s.picks(c);
        let mut found = list(
            &c.cpus,
            &s.cpu,
            |p| &p.id,
            |p| available(&p.level, &p.percent_through, l) && offered(picks, Part::Cpu(p)),
            |p| format!("{} {}", p.manufacturer, p.part_name),
        );
        found.retain(|(id, _)| c.cpus.iter().any(|p| &p.id == id && available(&p.level, &p.percent_through, l)));
        found
    });
    let gpu_options = options(|c, l, s| {
        let picks = s.picks(c);
        let mut found = list(
            &c.gpus,
            &s.gpu,
            |p| &p.id,
            |p| available(&p.level, &p.percent_through, l) && offered(picks, Part::Gpu(p)),
            gpu_label,
        );
        found.retain(|(id, _)| c.gpus.iter().any(|p| &p.id == id && available(&p.level, &p.percent_through, l)));
        found
    });
    let ram_options = options(|c, l, s| {
        let picks = s.picks(c);
        let mut found = list(
            &c.rams,
            &s.ram,
            |p| &p.id,
            |p| available(&p.level, &p.percent_through, l) && offered(picks, Part::Ram(p)),
            |p| format!("{} {} {}GB {}MHz", p.manufacturer, p.part_name, p.total_size_gb.text(), p.frequency.text()),
        );
        found.retain(|(id, _)| c.rams.iter().any(|p| &p.id == id && available(&p.level, &p.percent_through, l)));
        found
    });
    let mobo_options = options(|c, _, s| {
        let picks = s.picks(c);
        list(
            &c.motherboards,
            &s.mobo,
            |p| &p.id,
            |p| offered(picks, Part::Motherboard(p)),
            |p| format!("{} {}", p.manufacturer, p.part_name),
        )
    });

    let current_case = chosen(parts, case, |c| &c.cases, |p| &p.id);
    let current_cpu = chosen(parts, cpu, |c| &c.cpus, |p| &p.id);
    let current_gpu = chosen(parts, gpu, |c| &c.gpus, |p| &p.id);
    let current_ram = chosen(parts, ram, |c| &c.rams, |p| &p.id);
    let current_mobo = chosen(parts, mobo, |c| &c.motherboards, |p| &p.id);

    let request = move || UpgradeRequest {
        cpu: cpu.get().unwrap_or_default(),
        gpu: gpu.get().unwrap_or_default(),
        ram: ram.get().unwrap_or_default(),
        motherboard: mobo.get(),
        available: free(),
        target_score: target.get(),
        offset: offset.get(),
        use_sli: sli.get(),
        ram_quantity: quantity.get(),
        effective_ram_freq: ram_freq.get(),
        level_settings: level.get(),
        case: case.get(),
    };
    let current_score = Memo::new(move |_| {
        let request = UpgradeRequest {
            cpu: cpu.get().unwrap_or_default(),
            gpu: gpu.get().unwrap_or_default(),
            ram: ram.get().unwrap_or_default(),
            use_sli: sli.get(),
            ram_quantity: quantity.get(),
            effective_ram_freq: ram_freq.get(),
            ..Default::default()
        };
        parts.with(|p| p.as_ref().map_or(0.0, |p| upgrade::current_total_score(&p.catalog, &request)))
    });

    let current_cb = Memo::new(move |_| {
        let request = UpgradeRequest {
            cpu: cpu.get().unwrap_or_default(),
            ram: ram.get().unwrap_or_default(),
            effective_ram_freq: ram_freq.get(),
            ..Default::default()
        };
        parts.with(|p| {
            let p = p.as_ref()?;
            upgrade::current_cinebench(&p.catalog, &request)
        })
    });

    let pick_cpu = Callback::new(move |id: String| {
        let limit = parts.with_untracked(|p| max_ram_quantity(p.as_ref().and_then(|p| p.catalog.cpus.iter().find(|c| c.id == id))));
        cpu.set(Some(id));
        quantity.update(|q| *q = js_min(*q, limit));
    });
    let pick_gpu = Callback::new(move |id: String| {
        let single = parts.with_untracked(|p| {
            p.as_ref()
                .and_then(|p| p.catalog.gpus.iter().find(|g| g.id == id))
                .is_some_and(|g| !supports_sli(g))
        });
        gpu.set(Some(id));
        if single {
            sli.set(false);
        }
    });

    let search = move |_| {
        if budget.get_untracked() <= 0.0 {
            return flash(error, "bm_enter_budget");
        }
        if target.get_untracked() <= 0.0 {
            return flash(error, "bu_enter_target_score");
        }
        let target_kind = kind.get_untracked();
        let needs_gpu = target_kind == Target::ThreeDMark && gpu.with_untracked(Option::is_none);
        if cpu.with_untracked(Option::is_none) || needs_gpu || ram.with_untracked(Option::is_none) {
            return flash(error, "bu_select_components");
        }
        met.set(false);
        if let Some(first) = clash.with_untracked(|c| c.first().cloned()) {
            searched.set(false);
            results.set(Vec::new());
            return flash_args(error, "compat_clash", vec![first.clone()]);
        }
        let reached = if target_kind == Target::ThreeDMark {
            current_score.get_untracked()
        } else {
            current_cb.get_untracked().map_or(0.0, |s| s.of(target_kind))
        };
        if reached >= target.get_untracked() {
            met.set(true);
            searched.set(true);
            results.set(Vec::new());
            cb_results.set(Vec::new());
            return;
        }
        searching.set(true);
        results.set(Vec::new());
        cb_results.set(Vec::new());
        searched.set(false);
        let request = untrack(request);
        spawn_local(async move {
            // Let "Searching..." appear before the work starts.
            TimeoutFuture::new(50).await;
            let Some(Some(page)) = parts.try_get_untracked() else { return };
            let known = page.catalog.cpus.iter().any(|c| c.id == request.cpu)
                && (target_kind != Target::ThreeDMark || page.catalog.gpus.iter().any(|g| g.id == request.gpu))
                && page.catalog.rams.iter().any(|r| r.id == request.ram);
            if request.available > 0.0 && known && target_kind != Target::ThreeDMark {
                cb_results.set(
                    upgrade::search_cinebench(&page.catalog, &request, target_kind)
                        .into_iter()
                        .map(|r| {
                            let label = strategy_key(r.strategy);
                            (r, label)
                        })
                        .collect(),
                );
                searched.set(true);
            } else if request.available > 0.0 && known {
                let outcome = upgrade::search(&page.catalog, &request);
                counts.set(outcome.candidate_counts);
                results.set(
                    outcome
                        .results
                        .into_iter()
                        .map(|r| {
                            let label = strategy_key(r.strategy);
                            (r, label)
                        })
                        .collect(),
                );
                searched.set(true);
            }
            searching.set(false);
        });
    };

    let field = "slot space-y-2";
    let note = "note";
    let has_budget = Memo::new(move |_| budget.get() > 0.0);
    let has_score = Memo::new(move |_| current_score.get() > 0.0 && clash.with(Vec::is_empty));

    view! {
        <div>
            <div class="page-head">
                <h2 class="page-title">{move || tr("tab_build_upgrader")}</h2>
                <TargetSwitch value=kind/>
            </div>

            <div class="bench-form">
            <div>
            <div class="slots mb-4">
                <InputCard glyph=icons::DOLLAR_SIGN label="bm_budget" value=budget/>
                <InputCard glyph=icons::INFO label="bu_reserve_budget" value=reserve/>
                {move || {
                    let (score, margin) = if for_cinebench.get() { ("cb_target", "cb_offset") } else { ("bm_target_score", "bm_score_offset") };
                    view! {
                        <InputCard glyph=icons::TARGET label=score value=target/>
                        <InputCard glyph=icons::TRENDING_UP label=margin value=offset/>
                    }
                }}
            </div>

            {move || has_budget.get().then(|| view! {
                <div class="mb-4">
                    <div class="inline-flex items-center gap-2 text-sm text-dim">
                        <Icon glyph=icons::DOLLAR_SIGN class="icon"/>
                        {move || format!("{}: ${}", tr("bm_available"), format_number(free()))}
                    </div>
                </div>
            })}

            <div class="mb-4">
                <h3 class="card-title mb-3">
                    <Icon glyph=icons::INFO class="icon"/>
                    {move || tr("bu_current_system")}
                </h3>

                <div class="slots numbered">
                    <div class=field>
                        {box_label(icons::BOX, "bu_case")}
                        <SearchableSelect options=case_options value=case on_change=Callback::new(move |id| case.set(Some(id))) placeholder="bm_any" on_clear=Callback::new(move |()| case.set(None))/>
                        {move || current_case.get().map(|c| view! {
                            <div class=note>{if c.case_size.nullish() { &c.motherboard_size } else { &c.case_size }.opt_text()}</div>
                        })}
                    </div>

                    <div class=field>
                        {box_label(icons::CPU, "bu_cpu")}
                        <SearchableSelect options=cpu_options value=cpu on_change=pick_cpu placeholder="select_cpu" on_clear=Callback::new(move |()| cpu.set(None))/>
                        {move || current_cpu.get().map(|c| view! {
                            <div class=note>{move || format!("{} {} · {} {} · {} {}{}", tr("cores"), c.cores.text(), c.frequency.text(), tr("mhz"), tr("tdp"), c.wattage.text(), tr("w"))}</div>
                        })}
                    </div>

                    <div class=field>
                        {box_label(icons::GPU, "bu_gpu")}
                        <SearchableSelect options=gpu_options value=gpu on_change=pick_gpu placeholder="select_gpu" on_clear=Callback::new(move |()| { gpu.set(None); sli.set(false); })/>
                        {move || current_gpu.get().map(|g| view! {
                            {let links = supports_sli(&g); move || (links && !for_cinebench.get()).then(|| view! { <div class="mt-2"><ToggleSwitch label="sli_crossfire" checked=sli/></div> })}
                            <div class=note>{format!("{}GB VRAM · {}W", g.vram_gb.text(), g.wattage.text())}</div>
                        })}
                    </div>

                    <div class=field>
                        {box_label(icons::MEMORY_STICK, "bu_ram")}
                        <SearchableSelect options=ram_options value=ram on_change=Callback::new(move |id| ram.set(Some(id))) placeholder="select_ram" on_clear=Callback::new(move |()| { ram.set(None); ram_freq.set(None); })/>
                        {move || current_ram.get().map(|r| ram_settings(r, current_cpu, current_mobo, quantity, ram_freq))}
                    </div>

                    <div class=field>
                        {box_label(icons::LAYERS, "bu_motherboard")}
                        <SearchableSelect options=mobo_options value=mobo on_change=Callback::new(move |id| mobo.set(Some(id))) placeholder="bm_any" on_clear=Callback::new(move |()| mobo.set(None))/>
                        {move || current_mobo.get().map(|m| view! {
                            <div class=note>{move || {
                                let socket = if m.cpu_socket.truthy() { format!("{}: {}", tr("bm_socket"), m.cpu_socket.text()) } else { String::new() };
                                let between = if m.cpu_socket.truthy() && m.motherboard_size.truthy() { " · " } else { "" };
                                format!("{socket}{between}{}", m.motherboard_size.opt_text())
                            }}</div>
                        })}
                    </div>
                </div>

                <div class="mt-4 empty:hidden"><ClashNotice names=clash/></div>

                {move || (for_cinebench.get() && clash.with(Vec::is_empty)).then(|| current_cb.get()).flatten().map(|s| view! {
                    <div class="mt-4 flex flex-wrap items-center justify-center gap-4 text-sm">
                        <span class="text-muted">"Cinebench · "{move || tr("cb_multi")}":"</span>
                        <span class="text-lg font-medium">{format_number(s.multi)}</span>
                        <span class="text-muted">{move || tr("cb_single")}":"</span>
                        <span class="text-lg font-medium">{format_number(s.single)}</span>
                    </div>
                })}

                {move || (has_score.get() && !for_cinebench.get()).then(|| view! {
                    <div class="mt-4 flex items-center justify-center gap-4 text-sm">
                        <span class="text-muted">{move || tr("bu_old_score")}":"</span>
                        <span class="text-lg font-medium">{move || format_number(current_score.get())}</span>
                        <span class="badge">
                            {move || rank_name(get_rank(current_score.get()).name())}
                        </span>
                    </div>
                })}
            </div>

            <div class="flex flex-wrap items-center gap-3">
                <button type="button" on:click=search disabled=move || searching.get()
                    class="btn btn-primary w-full"
                >
                    <Icon glyph=icons::SEARCH class="h-5 w-5"/>
                    {move || tr(if searching.get() { "bu_searching" } else { "bu_find" })}
                </button>
                {move || error.get().map(|message| view! {
                    <div role="alert" class="text-sm text-bad font-medium">{move || say(&message)}</div>
                })}
            </div>
            </div>

            <div>
            {move || (!searched.get()).then(|| view! { <p class="empty-panel">{move || tr(if searching.get() { "bu_searching" } else { "bu_waiting" })}</p> })}
            {move || searched.get().then(|| view! {
                <div>
                    {move || {
                        if met.get() {
                            return view! {
                                <div class="card text-center py-10">
                                    <Icon glyph=icons::TRENDING_UP class="h-6 w-6 mx-auto mb-3 text-muted"/>
                                    <h3 class="font-medium text-good mb-1">{move || tr("bu_already_met")}</h3>
                                    <p class="text-sm text-muted">{move || match (kind.get(), current_cb.get()) {
                                        (Target::ThreeDMark, _) => format!("{}: {}", tr("bm_3dmark_score"), format_number(current_score.get())),
                                        (kind, scores) => {
                                            let name = tr(if kind == Target::Single { "cb_single" } else { "cb_multi" });
                                            format!("Cinebench · {name}: {}", format_number(scores.map_or(0.0, |s| s.of(kind))))
                                        }
                                    }}</p>
                                </div>
                            }.into_any();
                        }
                        let found = results.get();
                        let target_kind = kind.get_untracked();
                        let cinebench = cb_results.get();
                        if !cinebench.is_empty() {
                            let count = cinebench.len().to_string();
                            return view! {
                                <div class="space-y-4">
                                    <div class="text-sm text-muted mb-2">{move || tr_args("bm_found", &[&count])}</div>
                                    {cinebench.into_iter().map(|(result, label)| view! { <CinebenchUpgradeCard result=result label=label target=target_kind/> }).collect_view()}
                                </div>
                            }.into_any();
                        }
                        if found.is_empty() {
                            return view! {
                                <div class="card text-center py-10">
                                    <Icon glyph=icons::ARROW_UP class="h-6 w-6 mx-auto mb-3 text-muted"/>
                                    <h3 class="font-medium mb-1">{move || tr("bu_no_results")}</h3>
                                    <p class="text-sm text-muted max-w-md mx-auto">{move || tr("bu_no_results_desc")}</p>
                                    {(target_kind == Target::ThreeDMark).then(|| view! {
                                        <p class="note mt-2">{move || { let c = counts.get(); format!("CPU: {} · GPU: {} · RAM: {}", c.0, c.1, c.2) }}</p>
                                    })}
                                </div>
                            }.into_any();
                        }
                        let count = found.len().to_string();
                        view! {
                            <div class="space-y-4">
                                <div class="text-sm text-muted mb-2">{move || tr_args("bm_found", &[&count])}</div>
                                {found.into_iter().map(|(result, label)| view! { <UpgradeCard result=result label=label/> }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                </div>
            })}
            </div>
            </div>
        </div>
    }
}

/// Quantity and BIOS speed of the current RAM; rebuilt when the CPU changes its limits.
fn ram_settings(
    ram: Ram,
    current_cpu: Memo<Option<Cpu>>,
    current_mobo: Memo<Option<Motherboard>>,
    quantity: RwSignal<f64>,
    ram_freq: RwSignal<Option<f64>>,
) -> impl IntoView {
    let step = "btn btn-sm";
    let bios = move || {
        let xmp = ram.frequency.num();
        let default = current_cpu.get().map_or(xmp, |c| default_ram_speed(&c, &ram, current_mobo.get().as_ref()));
        let max = ram.max_speed.opt().unwrap_or(xmp);
        let current = move || ram_freq.get().unwrap_or(default);
        let custom = move || ram_freq.get().is_some();
        view! {
            <div class="flex flex-wrap justify-between items-center gap-2">
                <span class="text-xs text-muted">{move || tr("frequency_bios")}</span>
                <div class="relative">
                    <input type="number" min=num_str(default) max=num_str(max) step="100" prop:value=move || num_str(current())
                        on:input=move |e| {
                            let text = event_target_value(&e);
                            ram_freq.set(Some(if text.is_empty() { default } else { js_min(js_max(parse_number(&text), default), max) }));
                            if let Some(input) = event_input(&e) {
                                input.set_value(&num_str(current()));
                            }
                        }
                        class="field-sm w-24"
                        aria-label=move || tr("frequency_bios")
                    />
                    <span class="absolute right-2 top-1/2 -translate-y-1/2 note pointer-events-none select-none">{move || tr("mhz")}</span>
                </div>
            </div>
            <div class="seg">
                <button type="button" on:click=move |_| ram_freq.set(None) class="seg-item" aria-pressed=move || (!custom() && current() == default).to_string()>{move || tr("default")}</button>
                <button type="button" on:click=move |_| ram_freq.set(Some(xmp)) class="seg-item" aria-pressed=move || (custom() && current() == xmp).to_string()>{move || tr("xmp")}</button>
            </div>
        }
    };
    view! {
        <div class="mt-2 space-y-2">
            <div class="flex items-center gap-3">
                <span class="text-xs text-muted">{move || tr("qty")}</span>
                <button type="button" on:click=move |_| quantity.update(|q| *q = js_max(1.0, *q - 1.0)) class=step aria-label=move || tr("decrease")>"−"</button>
                <span class="w-5 text-center font-medium text-sm">{move || num_str(quantity.get())}</span>
                <button type="button" on:click=move |_| {
                    let limit = current_cpu.with_untracked(|c| max_ram_quantity(c.as_ref()));
                    quantity.update(|q| *q = js_min(limit, *q + 1.0));
                } class=step aria-label=move || tr("increase")>"+"</button>
            </div>
            {bios}
        </div>
    }
}

/// The value as text, or nothing when it is absent.
trait OptText {
    fn opt_text(&self) -> String;
}
impl OptText for Js {
    fn opt_text(&self) -> String {
        if self.nullish() {
            String::new()
        } else {
            self.text()
        }
    }
}
