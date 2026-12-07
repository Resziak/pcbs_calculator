//! The Will It Run page: complete computers for the software a customer wants.
use crate::api::{use_parts, Parts};
use crate::app::{on_reset, Level};
use crate::build_card::{BuildCard, Shown};
use crate::build_maker::{flash, socket_and_brand, strings, CASE_SIZES};
use crate::icons::{self, Icon};
use crate::text::{say, tr, tr_args};
use crate::ui::{InputCard, SelectCard, ToggleSwitch};
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use pcbs_core::compat::sockets;
use pcbs_core::format::format_number;
use pcbs_core::js::num_str;
use pcbs_core::will_it_run::{programs, search, Needs, Outcome, Program, Request, Tier};

#[component]
pub fn WillItRunRoute() -> impl IntoView {
    let parts = use_parts(&["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"]);
    let ready = Memo::new(move |_| parts.with(Option::is_some));
    move || ready.get().then(|| view! { <WillItRun parts=parts/> })
}

#[derive(Clone, Copy)]
struct Form {
    budget: RwSignal<f64>,
    /// Positions in `programs()`.
    chosen: RwSignal<Vec<usize>>,
    cpu_score: RwSignal<f64>,
    gpu_score: RwSignal<f64>,
    vram: RwSignal<f64>,
    ram: RwSignal<f64>,
    storage: RwSignal<f64>,
    socket: RwSignal<String>,
    cpu_brand: RwSignal<String>,
    gpu_brand: RwSignal<String>,
    mobo_size: RwSignal<String>,
    storage_type: RwSignal<String>,
    cpu_oc: RwSignal<bool>,
    gpu_oc: RwSignal<bool>,
    sli: RwSignal<bool>,
    water_loop: RwSignal<bool>,
}

impl Form {
    fn new() -> Self {
        let number = || RwSignal::new(0.0);
        let text = || RwSignal::new(String::new());
        let flag = || RwSignal::new(false);
        Form {
            budget: number(),
            chosen: RwSignal::new(Vec::new()),
            cpu_score: number(),
            gpu_score: number(),
            vram: number(),
            ram: number(),
            storage: number(),
            socket: text(),
            cpu_brand: text(),
            gpu_brand: text(),
            mobo_size: text(),
            storage_type: text(),
            cpu_oc: flag(),
            gpu_oc: flag(),
            sli: flag(),
            water_loop: flag(),
        }
    }

    fn clear(self) {
        for number in [self.budget, self.cpu_score, self.gpu_score, self.vram, self.ram, self.storage] {
            number.set(0.0);
        }
        self.chosen.set(Vec::new());
        for text in [self.socket, self.cpu_brand, self.gpu_brand, self.mobo_size, self.storage_type] {
            text.set(String::new());
        }
        for flag in [self.cpu_oc, self.gpu_oc, self.sli, self.water_loop] {
            flag.set(false);
        }
    }

    /// The typed needs and every picked program together.
    fn needs(self) -> Needs {
        let typed = Needs {
            cpu_score: self.cpu_score.get(),
            gpu_score: self.gpu_score.get(),
            vram_gb: self.vram.get(),
            ram_gb: self.ram.get(),
            storage_gb: self.storage.get(),
        };
        self.chosen.with(|c| c.iter().fold(typed, |all, &i| all.and(programs()[i].needs)))
    }
}

fn level_name(p: &Program) -> String {
    tr(match p.tier.as_str() {
        "min" => "wr_min",
        "rec" => "wr_rec",
        _ => "wr_4k",
    })
}

/// Positions in `programs()` of every level of one program.
fn levels(name: &'static str) -> impl Iterator<Item = (usize, &'static Program)> {
    programs().iter().enumerate().filter(move |(_, p)| p.name == name)
}

fn title(tier: Tier) -> &'static str {
    match tier {
        Tier::Cheapest => "wr_cheapest",
        Tier::Middle => "wr_middle",
        Tier::Strongest => "wr_strongest",
    }
}

#[derive(Clone)]
enum Answer {
    Builds(Vec<(Tier, Shown)>),
    TooExpensive(f64),
    Impossible,
}

/// The panel for a search that found no build.
fn nothing(head: (&'static str, Vec<String>), advice: &'static str) -> AnyView {
    view! {
        <div class="card text-center py-10" role="status">
            <Icon glyph=icons::WRENCH class="h-6 w-6 mx-auto mb-3 text-muted"/>
            <h3 class="font-medium mb-1">{move || say(&head)}</h3>
            <p class="text-sm text-muted max-w-md mx-auto">{move || tr(advice)}</p>
        </div>
    }
    .into_any()
}

#[component]
fn WillItRun(parts: RwSignal<Option<Parts>>) -> impl IntoView {
    let level = expect_context::<Level>().0;
    let f = Form::new();
    let answer = RwSignal::new_local(None::<Answer>);
    let searching = RwSignal::new(false);
    let error = RwSignal::new(None);
    on_reset(move || f.clear());

    let socket_options = Memo::new(move |_| parts.with(|p| p.as_ref().map_or_else(Vec::new, |p| sockets(&p.catalog))));
    let storage_types = Memo::new(move |_| {
        let mut types: Vec<String> = parts.with(|p| {
            p.as_ref().map_or_else(Vec::new, |p| {
                p.catalog.storage.iter().filter(|s| s.kind.truthy()).map(|s| s.kind.text()).collect()
            })
        });
        types.sort();
        types.dedup();
        types
    });
    let (cpu_brands, pick_socket, pick_brand) = socket_and_brand(f.socket, f.cpu_brand);

    // Results belong to the inputs they were found for.
    Effect::new(move |previous: Option<()>| {
        for number in [f.budget, f.cpu_score, f.gpu_score, f.vram, f.ram, f.storage] {
            number.track();
        }
        for text in [f.socket, f.cpu_brand, f.gpu_brand, f.mobo_size, f.storage_type] {
            text.track();
        }
        for flag in [f.cpu_oc, f.gpu_oc, f.sli, f.water_loop] {
            flag.track();
        }
        f.chosen.track();
        level.track();
        parts.track();
        if previous.is_some() {
            answer.set(None);
        }
    });

    let find = move |_| {
        if !(f.budget.get_untracked() > 0.0) {
            flash(error, "bm_enter_budget");
            return;
        }
        searching.set(true);
        answer.set(None);
        spawn_local(async move {
            // Let "Searching..." appear before the work starts.
            TimeoutFuture::new(50).await;
            let Some(Some(page)) = parts.try_get_untracked() else { return };
            let request = untrack(|| Request {
                budget: f.budget.get(),
                needs: f.needs(),
                socket: f.socket.get(),
                cpu_brand: f.cpu_brand.get(),
                gpu_brand: f.gpu_brand.get(),
                mobo_size: f.mobo_size.get(),
                storage_type: f.storage_type.get(),
                cpu_oc: f.cpu_oc.get(),
                gpu_oc: f.gpu_oc.get(),
                sli: f.sli.get(),
                water_loop: f.water_loop.get(),
                level: level.get(),
            });
            // shortcut: runs on the interface thread; move to a web worker if a search ever freezes the page.
            let found = match search(&page.catalog, &request) {
                Outcome::Builds(found) => Answer::Builds(found.into_iter().map(|b| (b.tier, b.into())).collect()),
                Outcome::TooExpensive(price) => Answer::TooExpensive(price),
                Outcome::Impossible => Answer::Impossible,
            };
            answer.set(Some(found));
            searching.set(false);
        });
    };

    let pick_program = move |event: web_sys::Event| {
        let value = event_target_value(&event);
        if let Ok(index) = value.parse::<usize>() {
            let name = programs()[index].name.as_str();
            f.chosen.update(|c| {
                if !c.iter().any(|&i| programs()[i].name == name) {
                    // A newly added program starts on its recommended level.
                    c.push(levels(name).find(|(_, p)| p.tier == "rec").map_or(index, |(i, _)| i));
                }
            });
        }
        // Back to the prompt, ready for the next one.
        if let Some(select) = event
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlSelectElement>(t).ok())
        {
            select.set_value("");
        }
    };

    view! {
        <div>
            <div class="page-head">
                <h2 class="page-title">{move || tr("tab_will_it_run")}</h2>
            </div>

            <div class="bench-form">
            <div>
            <div class="slots mb-4">
                <InputCard glyph=icons::DOLLAR_SIGN label="bm_budget" value=f.budget/>

                <div class="slot">
                    <label for="wr-program" class="label">
                        <Icon glyph=icons::SEARCH class="icon"/>
                        {move || tr("wr_programs")}
                    </label>
                    <select id="wr-program" class="field cursor-pointer" on:change=pick_program>
                        <option value="">{move || tr("wr_add_program")}</option>
                        {programs().iter().enumerate()
                            .filter(|&(i, p)| levels(&p.name).next().is_some_and(|(first, _)| first == i))
                            .map(|(i, p)| view! { <option value=i.to_string()>{p.name.as_str()}</option> })
                            .collect_view()}
                    </select>
                    <ul class="mt-2 space-y-3">
                        // Keyed by name, so changing the level keeps the row and its focus.
                        <For
                            each=move || f.chosen.get().into_iter().map(|i| programs()[i].name.as_str())
                            key=|name| *name
                            children=move |name: &'static str| {
                                let mine = move |i: &usize| programs()[*i].name == name;
                                let pick_level = move |event: web_sys::Event| {
                                    if let Ok(index) = event_target_value(&event).parse::<usize>() {
                                        f.chosen.update(|c| c.iter_mut().filter(|i| mine(i)).for_each(|i| *i = index));
                                    }
                                };
                                view! {
                                    <li class="space-y-1 text-sm">
                                        <div class="flex items-center justify-between gap-2">
                                            <span>{name}</span>
                                            <button type="button" class="btn btn-sm" aria-label=move || tr_args("wr_remove", &[name])
                                                on:click=move |_| f.chosen.update(|c| c.retain(|i| !mine(i)))>
                                                <Icon glyph=icons::X class="h-4 w-4"/>
                                            </button>
                                        </div>
                                        <select class="field cursor-pointer" aria-label=move || tr_args("wr_level", &[name]) on:change=pick_level>
                                            {levels(name).map(|(i, p)| view! {
                                                <option value=i.to_string() prop:selected=move || f.chosen.with(|c| c.contains(&i))>{move || level_name(p)}</option>
                                            }).collect_view()}
                                        </select>
                                    </li>
                                }
                            }
                        />
                    </ul>
                </div>

                <details class="slot">
                    <summary class="cursor-pointer text-sm text-dim">{move || tr("wr_own")}</summary>
                    <div class="mt-2">
                        <InputCard glyph=icons::CPU label="wr_cpu_score" value=f.cpu_score/>
                        <InputCard glyph=icons::GPU label="wr_gpu_score" value=f.gpu_score/>
                        <InputCard glyph=icons::GPU label="wr_vram" value=f.vram/>
                        <InputCard glyph=icons::MEMORY_STICK label="wr_ram" value=f.ram/>
                        <InputCard glyph=icons::HARD_DRIVE label="wr_storage" value=f.storage/>
                    </div>
                </details>

                <div class="slot">
                    <p class="note" aria-live="polite">{move || {
                        let n = f.needs();
                        let [cpu, gpu] = [n.cpu_score, n.gpu_score].map(format_number);
                        let [vram, ram, disk] = [n.vram_gb, n.ram_gb, n.storage_gb].map(num_str);
                        tr_args("wr_needs", &[&cpu, &gpu, &vram, &ram, &disk])
                    }}</p>
                </div>

                <SelectCard glyph=icons::CPU label="bm_socket" value=f.socket on_change=pick_socket options=socket_options/>
                <SelectCard glyph=icons::LAYERS label="bm_cpu_brand" value=f.cpu_brand on_change=pick_brand options=cpu_brands/>
                <SelectCard glyph=icons::GPU label="bm_gpu_brand" value=f.gpu_brand on_change=Callback::new(move |v| f.gpu_brand.set(v)) options=Signal::derive(|| strings(&["AMD", "NVIDIA"]))/>
                <SelectCard glyph=icons::BOX label="bm_mobo_size" value=f.mobo_size on_change=Callback::new(move |v| f.mobo_size.set(v)) options=Signal::derive(|| strings(&CASE_SIZES))/>
                <SelectCard glyph=icons::HARD_DRIVE label="bm_storage_type" value=f.storage_type on_change=Callback::new(move |v| f.storage_type.set(v)) options=storage_types/>

                <div class="slot">
                    <p class="label">
                        <Icon glyph=icons::SLIDERS class="icon"/>
                        {move || tr("bm_options")}
                    </p>
                    <div class="space-y-3">
                        <ToggleSwitch label="bm_cpu_oc" checked=f.cpu_oc/>
                        <ToggleSwitch label="bm_gpu_oc" checked=f.gpu_oc/>
                        <ToggleSwitch label="sli_crossfire" checked=f.sli/>
                        <ToggleSwitch label="wr_water_loop" checked=f.water_loop/>
                        {move || f.water_loop.get().then(|| view! { <p class="note">{move || tr("wr_loop_note")}</p> })}
                    </div>
                </div>
            </div>

            <div class="flex flex-wrap items-center gap-3">
                <button type="button" on:click=find disabled=move || searching.get() class="btn btn-primary w-full">
                    <Icon glyph=icons::SEARCH class="h-5 w-5"/>
                    {move || tr(if searching.get() { "bm_searching" } else { "wr_find" })}
                </button>
                {move || error.get().map(|message| view! {
                    <div role="alert" class="text-sm text-bad font-medium">{move || say(&message)}</div>
                })}
            </div>
            </div>

            <div>
            {move || match answer.get() {
                None => view! { <p class="empty-panel">{move || tr(if searching.get() { "bm_searching" } else { "wr_waiting" })}</p> }.into_any(),
                Some(Answer::TooExpensive(price)) => nothing(("wr_too_expensive", vec![format_number(price)]), "wr_too_expensive_desc"),
                Some(Answer::Impossible) => nothing(("wr_impossible", Vec::new()), "wr_impossible_desc"),
                Some(Answer::Builds(found)) => view! {
                    <div class="space-y-4">
                        {found.into_iter().map(|(tier, build)| view! { <BuildCard shown=build title=title(tier)/> }).collect_view()}
                    </div>
                }.into_any(),
            }}
            </div>
            </div>
        </div>
    }
}
