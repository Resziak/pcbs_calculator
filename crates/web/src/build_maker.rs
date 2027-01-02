//! The build maker page.
use crate::api::{use_parts, Parts};
use crate::app::{on_reset, Level};
use crate::build_card::{BuildCard, Shown};
use crate::custom;
use crate::icons::{self, Icon};
use crate::text::{say, tr, tr_args, Message};
use crate::ui::{InputCard, SelectCard, TargetSwitch, ToggleSwitch};
use gloo_net::http::Request;
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use pcbs_core::cinebench::Target;
use pcbs_core::compat::sockets;
use pcbs_core::format::{format_number, format_size_gb};
use pcbs_core::full_build::{self, FullRequest, FullResponse};
use pcbs_core::js::{num_str, parse_number, truthy};
use pcbs_core::rules::LevelSettings;
use pcbs_core::simple_build::{self, SimpleRequest};
use pcbs_core::types::is_rgb;
use serde_json::{json, Value};
use std::time::Duration;

pub const CASE_SIZES: [&str; 5] = ["Mini-ITX", "Micro-ATX", "S-ATX", "E-ATX", "XL-ATX"];

fn is_amd(socket: &str) -> bool {
    socket.starts_with("AM") || matches!(socket, "TR4" | "sTRX4")
}
fn is_intel(socket: &str) -> bool {
    socket.starts_with("LGA")
}

pub fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// A message under the search button that disappears after a moment.
pub fn flash(message: RwSignal<Message>, key: &'static str) {
    flash_args(message, key, Vec::new());
}

pub fn flash_args(message: RwSignal<Message>, key: &'static str, args: Vec<String>) {
    message.set(Some((key, args)));
    set_timeout(
        move || {
            let _ = message.try_set(None);
        },
        Duration::from_millis(2500),
    );
}

/// The socket and CPU brand pickers; two choices that exclude each other cannot both stay.
pub fn socket_and_brand(socket: RwSignal<String>, brand: RwSignal<String>) -> (Memo<Vec<String>>, Callback<String>, Callback<String>) {
    let brands = Memo::new(move |_| {
        socket.with(|s| {
            strings(if is_amd(s) {
                &["AMD"]
            } else if is_intel(s) {
                &["Intel"]
            } else {
                &["AMD", "Intel"]
            })
        })
    });
    let pick_socket = Callback::new(move |v: String| {
        let clash = brand.with_untracked(|b| (is_amd(&v) && b == "Intel") || (is_intel(&v) && b == "AMD"));
        socket.set(v);
        if clash {
            brand.set(String::new());
        }
    });
    let pick_brand = Callback::new(move |v: String| {
        let clash = socket.with_untracked(|s| (v == "AMD" && is_intel(s)) || (v == "Intel" && is_amd(s)));
        brand.set(v);
        if clash {
            socket.set(String::new());
        }
    });
    (brands, pick_socket, pick_brand)
}

#[component]
pub fn BuildMakerRoute() -> impl IntoView {
    let parts = use_parts(&["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"]);
    let ready = Memo::new(move |_| parts.with(Option::is_some));
    // Kept when the game changes, so the form stays filled in.
    move || ready.get().then(|| view! { <BuildMaker parts=parts/> })
}

#[derive(Clone, Copy)]
struct Form {
    full: RwSignal<bool>,
    budget: RwSignal<f64>,
    remaining: RwSignal<f64>,
    target: RwSignal<f64>,
    offset: RwSignal<f64>,
    socket: RwSignal<String>,
    cpu_brand: RwSignal<String>,
    gpu_brand: RwSignal<String>,
    sli: RwSignal<bool>,
    cpu_oc: RwSignal<bool>,
    gpu_oc: RwSignal<bool>,
    min_ram: RwSignal<f64>,
    min_storage: RwSignal<f64>,
    mobo_size: RwSignal<String>,
    storage_type: RwSignal<String>,
    kind: RwSignal<Target>,
    water_cpu: RwSignal<bool>,
    water_gpu: RwSignal<bool>,
    water_ram: RwSignal<bool>,
    water_mobo: RwSignal<bool>,
    cheapest: RwSignal<bool>,
    rgb: RwSignal<bool>,
}

impl Form {
    fn new() -> Self {
        let number = |v: f64| RwSignal::new(v);
        let text = || RwSignal::new(String::new());
        let flag = || RwSignal::new(false);
        Form {
            full: flag(),
            budget: number(0.0),
            remaining: number(0.0),
            target: number(0.0),
            offset: number(1000.0),
            socket: text(),
            cpu_brand: text(),
            gpu_brand: text(),
            sli: flag(),
            cpu_oc: flag(),
            gpu_oc: flag(),
            min_ram: number(0.0),
            min_storage: number(0.0),
            mobo_size: text(),
            storage_type: text(),
            kind: RwSignal::new(Target::default()),
            water_cpu: flag(),
            water_gpu: flag(),
            water_ram: flag(),
            water_mobo: flag(),
            cheapest: flag(),
            rgb: flag(),
        }
    }

    /// Back to a new form, keeping the mode and target switches.
    fn clear(self) {
        for number in [self.budget, self.remaining, self.target, self.min_ram, self.min_storage] {
            number.set(0.0);
        }
        self.offset.set(1000.0);
        for text in [self.socket, self.cpu_brand, self.gpu_brand, self.mobo_size, self.storage_type] {
            text.set(String::new());
        }
        for flag in [
            self.sli,
            self.cpu_oc,
            self.gpu_oc,
            self.water_cpu,
            self.water_gpu,
            self.water_ram,
            self.water_mobo,
            self.cheapest,
            self.rgb,
        ] {
            flag.set(false);
        }
    }

    fn simple_request(self, level: Option<LevelSettings>) -> SimpleRequest {
        SimpleRequest {
            level_settings: level,
            budget: self.budget.get_untracked(),
            remaining: self.remaining.get_untracked(),
            target_score: self.target.get_untracked(),
            score_offset: self.offset.get_untracked(),
            use_sli: self.sli.get_untracked(),
            cpu_oc: self.cpu_oc.get_untracked(),
            gpu_oc: self.gpu_oc.get_untracked(),
            min_ram_gb: self.min_ram.get_untracked(),
            target: self.kind.get_untracked().as_str().into(),
            cheapest: self.cheapest.get_untracked(),
        }
    }

    fn full_request(self, level: Option<LevelSettings>) -> Value {
        json!({
            "budget": self.budget.get_untracked(),
            "targetScore": self.target.get_untracked(),
            "scoreOffset": self.offset.get_untracked(),
            "socket": self.socket.get_untracked(),
            "cpuBrand": self.cpu_brand.get_untracked(),
            "gpuBrand": self.gpu_brand.get_untracked(),
            "useSli": self.sli.get_untracked(),
            "cpuOc": self.cpu_oc.get_untracked(),
            "gpuOc": self.gpu_oc.get_untracked(),
            "minRamGb": self.min_ram.get_untracked(),
            "minStorageGb": self.min_storage.get_untracked(),
            "moboSize": self.mobo_size.get_untracked(),
            "storageType": self.storage_type.get_untracked(),
            "level": level.map_or(0.0, |l| l.level),
            "levelPercent": level.map_or(0.0, |l| l.percent),
            "levelSandbox": level.is_some_and(|l| l.is_sandbox),
            "target": self.kind.get_untracked().as_str(),
            "waterCpu": self.water_cpu.get_untracked(),
            "waterGpu": self.water_gpu.get_untracked(),
            "waterRam": self.water_ram.get_untracked(),
            "waterMobo": self.water_mobo.get_untracked(),
            "cheapest": self.cheapest.get_untracked(),
            "rgb": self.rgb.get_untracked(),
        })
    }
}

async fn full_search(body: Value, parts: &Parts) -> Option<Vec<Shown>> {
    // The server only knows the built-in parts.
    // shortcut: runs on the interface thread; move to a web worker if a search ever freezes the page.
    if custom::active().is_some() {
        let request: FullRequest = serde_json::from_value(body).ok()?;
        return Some(full_build::search(&parts.catalog, &request).builds.into_iter().map(Into::into).collect());
    }
    let response = Request::post("/api/build-maker")
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .ok()?
        .send()
        .await
        .ok()?;
    if !response.ok() {
        return None;
    }
    let found: FullResponse = serde_json::from_str(&response.text().await.ok()?).ok()?;
    Some(found.builds.into_iter().map(Into::into).collect())
}

#[component]
fn BuildMaker(parts: RwSignal<Option<Parts>>) -> impl IntoView {
    let level = expect_context::<Level>().0;
    let f = Form::new();
    let results = RwSignal::new_local(Vec::<Shown>::new());
    let searched = RwSignal::new(false);
    let searching = RwSignal::new(false);
    let error = RwSignal::new(None);
    on_reset(move || f.clear());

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
    let storage_sizes = Memo::new(move |_| {
        let mut sizes: Vec<f64> = parts.with(|p| {
            p.as_ref().map_or_else(Vec::new, |p| {
                p.catalog.storage.iter().filter(|s| s.size_gb.truthy()).map(|s| s.size_gb.num()).collect()
            })
        });
        sizes.sort_by(f64::total_cmp);
        let mut labels: Vec<String> = Vec::new();
        for size in sizes {
            let label = format_size_gb(size);
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        labels
    });
    let ram_sizes = Memo::new(move |_| {
        let mut sizes: Vec<f64> = parts.with(|p| {
            p.as_ref()
                .map_or_else(Vec::new, |p| p.catalog.rams.iter().map(|r| r.total_size_gb.num()).collect())
        });
        sizes.push(64.0);
        sizes.sort_by(f64::total_cmp);
        sizes.dedup();
        sizes.into_iter().map(|s| format!("{}GB", num_str(s))).collect::<Vec<_>>()
    });
    let socket_options = Memo::new(move |_| parts.with(|p| p.as_ref().map_or_else(Vec::new, |p| sockets(&p.catalog))));
    // A socket the new game does not have cannot stay chosen.
    Effect::new(move |_| {
        let offered = socket_options.get();
        if f.socket.with_untracked(|s| !s.is_empty() && !offered.contains(s)) {
            f.socket.set(String::new());
        }
    });
    let (cpu_brands, pick_socket, pick_brand) = socket_and_brand(f.socket, f.cpu_brand);

    let search = move |_| {
        if f.budget.get_untracked() <= 0.0 {
            flash(error, "bm_enter_budget");
            return;
        }
        searching.set(true);
        results.set(Vec::new());
        searched.set(false);
        spawn_local(async move {
            // Let "Searching..." appear before the work starts.
            TimeoutFuture::new(50).await;
            let Some(full) = f.full.try_get_untracked() else { return };
            let Some(Some(page)) = parts.try_get_untracked() else { return };
            if full {
                let found = full_search(f.full_request(level.get_untracked()), &page).await;
                if searched.is_disposed() {
                    return;
                }
                if let Some(found) = found {
                    results.set(found);
                }
                searched.set(true);
            } else {
                let request = f.simple_request(level.get_untracked());
                if request.budget - request.remaining > 0.0 {
                    results.set(simple_build::search(&page.catalog, &request).into_iter().map(Into::into).collect());
                    searched.set(true);
                }
            }
            searching.set(false);
        });
    };

    let mode_button = move |full: bool, label: &'static str| {
        view! {
            <button type="button" on:click=move |_| { f.full.set(full); results.set(Vec::new()); searched.set(false); }
                class="seg-item" aria-pressed=move || (f.full.get() == full).to_string()
            >{move || tr(label)}</button>
        }
    };
    let full = Memo::new(move |_| f.full.get());
    // Results belong to the inputs they were found for.
    Effect::new(move |previous: Option<()>| {
        for number in [f.budget, f.remaining, f.target, f.offset, f.min_ram, f.min_storage] {
            number.track();
        }
        for text in [f.socket, f.cpu_brand, f.gpu_brand, f.mobo_size, f.storage_type] {
            text.track();
        }
        for flag in [
            f.full,
            f.sli,
            f.cpu_oc,
            f.gpu_oc,
            f.water_cpu,
            f.water_gpu,
            f.water_ram,
            f.water_mobo,
            f.cheapest,
            f.rgb,
        ] {
            flag.track();
        }
        f.kind.track();
        level.track();
        parts.track();
        if previous.is_some() {
            results.set(Vec::new());
            searched.set(false);
        }
    });
    let for_cinebench = Memo::new(move |_| f.kind.get() != Target::ThreeDMark);
    // Part files loaded before lighting was read have none.
    let has_rgb = Memo::new(move |_| parts.with(|p| p.as_ref().is_some_and(|p| p.catalog.cases.iter().any(|c| is_rgb(&c.lighting)))));
    let has_storage_sizes = Memo::new(move |_| !storage_sizes.with(Vec::is_empty));

    view! {
        <div>
            <div class="page-head">
                <h2 class="page-title">{move || tr("tab_build_maker")}</h2>
                <div class="seg">
                    {mode_button(false, "bm_simple")}
                    {mode_button(true, "bm_full_build")}
                </div>
                <TargetSwitch value=f.kind/>
            </div>

            <div class="bench-form">
            <div>
            <div class="slots mb-4">
                <InputCard glyph=icons::DOLLAR_SIGN label="bm_budget" value=f.budget/>

                {move || (!full.get()).then(|| view! {
                    <InputCard glyph=icons::INFO label="bm_remaining" value=f.remaining>
                        <div class="note mt-2">
                            {move || tr("bm_available")}": "<span class="font-medium text-text spec-val" dir="auto">{move || format!("${}", format_number(f.budget.get() - f.remaining.get()))}</span>
                        </div>
                    </InputCard>
                })}

                {move || {
                    let (target, offset) = if for_cinebench.get() { ("cb_target", "cb_offset") } else { ("bm_target_score", "bm_score_offset") };
                    view! {
                        <InputCard glyph=icons::TARGET label=target value=f.target/>
                        <InputCard glyph=icons::TRENDING_UP label=offset value=f.offset/>
                    }
                }}

                {move || full.get().then(|| view! {
                    <SelectCard glyph=icons::CPU label="bm_socket" value=f.socket on_change=pick_socket options=socket_options/>
                    <SelectCard glyph=icons::LAYERS label="bm_cpu_brand" value=f.cpu_brand on_change=pick_brand options=cpu_brands/>
                    <SelectCard glyph=icons::GPU label="bm_gpu_brand" value=f.gpu_brand on_change=Callback::new(move |v| f.gpu_brand.set(v)) options=Signal::derive(|| strings(&["AMD", "NVIDIA"]))/>
                    <SelectCard glyph=icons::MEMORY_STICK label="bm_min_ram"
                        value=Signal::derive(move || { let v = f.min_ram.get(); if truthy(v) { format!("{}GB", num_str(v)) } else { String::new() } })
                        on_change=Callback::new(move |v: String| f.min_ram.set(parse_number(&v.replace("GB", ""))))
                        options=ram_sizes/>
                    <SelectCard glyph=icons::BOX label="bm_mobo_size" value=f.mobo_size on_change=Callback::new(move |v| f.mobo_size.set(v)) options=Signal::derive(|| strings(&CASE_SIZES))/>
                    <SelectCard glyph=icons::HARD_DRIVE label="bm_storage_type" value=f.storage_type on_change=Callback::new(move |v| f.storage_type.set(v)) options=storage_types/>
                    {move || has_storage_sizes.get().then(|| view! {
                        <SelectCard glyph=icons::HARD_DRIVE label="bm_min_storage"
                            value=Signal::derive(move || { let v = f.min_storage.get(); if truthy(v) { format_size_gb(v) } else { String::new() } })
                            on_change=Callback::new(move |v: String| {
                                let scale = if v.contains("TB") { 1000.0 } else { 1.0 };
                                f.min_storage.set(parse_number(&v.replace("TB", "").replace("GB", "")) * scale);
                            })
                            options=storage_sizes/>
                    })}
                })}

                <div class="slot">
                    <label class="label">
                        <Icon glyph=icons::SLIDERS class="icon"/>
                        {move || tr("bm_options")}
                    </label>
                    <div class="space-y-3">
                        // Cinebench builds are always the cheapest first.
                        {move || (!for_cinebench.get()).then(|| view! { <ToggleSwitch label="bm_cheapest" checked=f.cheapest/> })}
                        {move || (!for_cinebench.get()).then(|| view! { <ToggleSwitch label="sli_crossfire" checked=f.sli/> })}
                        <ToggleSwitch label="bm_cpu_oc" checked=f.cpu_oc/>
                        {move || (!for_cinebench.get()).then(|| view! { <ToggleSwitch label="bm_gpu_oc" checked=f.gpu_oc/> })}
                        {move || (full.get() && has_rgb.get()).then(|| view! {
                            <ToggleSwitch label="bm_rgb" checked=f.rgb/>
                            <p class="note">{move || tr("bm_rgb_note")}</p>
                        })}
                        {move || full.get().then(|| view! {
                            <ToggleSwitch label="bm_water_cpu" checked=f.water_cpu/>
                            <ToggleSwitch label="bm_water_gpu" checked=f.water_gpu/>
                            <ToggleSwitch label="bm_water_ram" checked=f.water_ram/>
                            <ToggleSwitch label="bm_water_mobo" checked=f.water_mobo/>
                            <p class="note">{move || tr("bm_water_note")}</p>
                        })}
                    </div>
                </div>
            </div>

            <div class="flex flex-wrap items-center gap-3">
                <button type="button" on:click=search disabled=move || searching.get()
                    class="btn btn-primary w-full"
                >
                    <Icon glyph=icons::SEARCH class="h-5 w-5"/>
                    {move || tr(if searching.get() { "bm_searching" } else { "bm_find" })}
                </button>
                {move || error.get().map(|message| view! {
                    <div role="alert" class="text-sm text-bad font-medium">{move || say(&message)}</div>
                })}
            </div>
            </div>

            <div>
            {move || (!searched.get()).then(|| view! { <p class="empty-panel">{move || tr(if searching.get() { "bm_searching" } else { "bm_waiting" })}</p> })}
            {move || searched.get().then(|| view! {
                <div>
                    {move || {
                        let found = results.get();
                        if found.is_empty() {
                            return view! {
                                <div class="card text-center py-10">
                                    <Icon glyph=icons::WRENCH class="h-6 w-6 mx-auto mb-3 text-muted"/>
                                    <h3 class="font-medium mb-1">{move || tr("bm_no_results")}</h3>
                                    <p class="text-sm text-muted max-w-md mx-auto">{move || tr("bm_no_results_desc")}</p>
                                </div>
                            }.into_any();
                        }
                        let count = found.len().to_string();
                        view! {
                            <div class="space-y-4">
                                <div class="text-sm text-muted mb-2">{move || tr_args("bm_found", &[&count])}</div>
                                {found.into_iter().enumerate().map(|(index, build)| view! { <BuildCard shown=build index=index/> }).collect_view()}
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
