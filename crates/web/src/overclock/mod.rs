//! The PCBS2 overclock page: part pickers and the two views.
mod detailed;
mod result;

use crate::api::{use_parts, Parts};
use crate::app::{on_reset, Level};
use crate::browser;
use crate::icons::{self, Glyph, Icon};
use crate::text::tr;
use crate::ui::{ClashNotice, SearchableSelect};
use leptos::prelude::*;
use pcbs_core::compat::{clash_names, offered, Part, Picks};
use pcbs_core::js::{num_str, Js};
use pcbs_core::overclock::preset::{preset, scores, Rig};
use pcbs_core::overclock::rules::Mode;
use pcbs_core::rules::{available, LevelSettings};
use pcbs_core::types::*;
use serde_json::{json, Value};

const SAVED: &str = "pcbs2_oc_selection";
/// Pickers, in the order of `Selection::ids`.
const PICKERS: [(&str, &str, Glyph); 8] = [
    ("motherboard", "oc_motherboard", icons::LAYERS),
    ("cpu", "cpu", icons::CPU),
    ("cooler", "oc_cooler", icons::FAN),
    ("ram", "ram", icons::MEMORY_STICK),
    ("gpu", "gpu", icons::GPU),
    ("psu", "oc_psu", icons::ZAP),
    ("storage", "oc_storage", icons::HARD_DRIVE),
    ("case", "oc_case", icons::BOX),
];

#[component]
pub fn OverclockRoute() -> impl IntoView {
    let parts = use_parts(&["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"]);
    move || parts.get().map(|p| view! { <Overclock parts=p/> })
}

#[derive(Clone, Copy)]
pub struct Selection {
    pub ids: [RwSignal<Option<String>>; 8],
    pub sticks: RwSignal<f64>,
    pub mode: RwSignal<Mode>,
    pub detailed: RwSignal<bool>,
}

impl Selection {
    fn load() -> Self {
        let saved: Value = browser::load(SAVED).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Selection {
            ids: PICKERS.map(|(name, ..)| RwSignal::new(saved[name].as_str().map(String::from))),
            sticks: RwSignal::new(saved["sticks"].as_f64().filter(|n| (1.0..=8.0).contains(n)).unwrap_or(2.0)),
            mode: RwSignal::new(if saved["career"] == true { Mode::Career } else { Mode::FreeBuild }),
            detailed: RwSignal::new(saved["detailed"] == true),
        }
    }

    fn save(self) {
        let mut saved = json!({ "sticks": self.sticks.get(), "career": self.mode.get() == Mode::Career, "detailed": self.detailed.get() });
        for ((name, ..), id) in PICKERS.iter().zip(self.ids) {
            saved[*name] = json!(id.get());
        }
        browser::save(SAVED, &saved.to_string());
    }
}

/// The picked parts, owned so they can be handed to the views.
#[derive(Clone, PartialEq)]
pub struct Chosen {
    pub cpu: Cpu,
    pub gpu: Gpu,
    pub ram: Ram,
    pub motherboard: Motherboard,
    pub cooler: Cooler,
    pub psu: Psu,
    pub storage: StorageDrive,
    pub case: Case,
}

impl Chosen {
    pub fn rig(&self, mode: Mode, sticks: f64) -> Rig<'_> {
        Rig {
            mode,
            cpu: &self.cpu,
            gpu: &self.gpu,
            ram: &self.ram,
            sticks,
            motherboard: &self.motherboard,
            cooler: &self.cooler,
            psu: &self.psu,
            storage: &self.storage,
            case: &self.case,
        }
    }
}

type Options = Vec<(String, String)>;

/// The chosen parts as far as the player may have them.
fn picks_of<'a>(catalog: &'a Catalog, ids: &[Option<String>; 8], limit: Option<LevelSettings>, sticks: f64) -> Picks<'a> {
    macro_rules! find {
        ($parts:expr, $index:expr) => {
            $parts
                .iter()
                .find(|p| Some(&p.id) == ids[$index].as_ref() && available(&p.level, &p.percent_through, limit))
        };
    }
    Picks {
        motherboard: find!(catalog.motherboards, 0),
        cpu: find!(catalog.cpus, 1),
        cooler: find!(catalog.coolers, 2),
        ram: find!(catalog.rams, 3),
        gpu: find!(catalog.gpus, 4),
        psu: find!(catalog.psus, 5),
        storage: find!(catalog.storage, 6),
        case: find!(catalog.cases, 7),
        sticks,
        ..Picks::default()
    }
}

/// The id and label of every part the player may pick: level allowed and fitting the
/// other picks, plus the one already picked.
fn options<'a, T>(
    parts: &'a [T],
    current: &Option<String>,
    picks: Picks<'a>,
    part: impl Fn(&'a T) -> Part<'a>,
    read: impl Fn(&'a T) -> (&'a str, String, &'a Js, &'a Js),
    limit: Option<LevelSettings>,
) -> Options {
    parts
        .iter()
        .filter_map(|p| {
            let (id, label, level, percent) = read(p);
            let shown = available(level, percent, limit) && (current.as_deref() == Some(id) || offered(picks, part(p)));
            shown.then(|| (id.to_string(), label))
        })
        .collect()
}

fn all_options(catalog: &Catalog, ids: &[Option<String>; 8], limit: Option<LevelSettings>, sticks: f64) -> [Options; 8] {
    let picks = picks_of(catalog, ids, limit, sticks);
    macro_rules! list {
        ($parts:expr, $index:expr, $kind:ident, $extra:expr) => {
            options(
                &$parts,
                &ids[$index],
                picks,
                Part::$kind,
                |p| {
                    (
                        &p.id,
                        format!("{} {}{}", p.manufacturer, p.part_name, $extra(p)),
                        &p.level,
                        &p.percent_through,
                    )
                },
                limit,
            )
        };
    }
    [
        list!(catalog.motherboards, 0, Motherboard, |_: &Motherboard| String::new()),
        list!(catalog.cpus, 1, Cpu, |_: &Cpu| String::new()),
        list!(catalog.coolers, 2, Cooler, |_: &Cooler| String::new()),
        list!(catalog.rams, 3, Ram, |r: &Ram| format!(
            " {}GB {}MHz",
            r.total_size_gb.text(),
            r.frequency.text()
        )),
        {
            let mut gpus = list!(catalog.gpus, 4, Gpu, |_: &Gpu| String::new());
            gpus.retain(|(id, _)| catalog.gpus.iter().any(|g| &g.id == id && !g.needs_loop()));
            gpus
        },
        list!(catalog.psus, 5, Psu, |_: &Psu| String::new()),
        list!(catalog.storage, 6, Storage, |_: &StorageDrive| String::new()),
        list!(catalog.cases, 7, Case, |_: &Case| String::new()),
    ]
}

/// `None` until every part is picked.
fn chosen(catalog: &Catalog, ids: &[Option<String>; 8]) -> Option<Chosen> {
    macro_rules! find {
        ($parts:expr, $index:expr) => {
            $parts.iter().find(|p| Some(&p.id) == ids[$index].as_ref())?.clone()
        };
    }
    Some(Chosen {
        motherboard: find!(catalog.motherboards, 0),
        cpu: find!(catalog.cpus, 1),
        cooler: find!(catalog.coolers, 2),
        ram: find!(catalog.rams, 3),
        gpu: find!(catalog.gpus, 4),
        psu: find!(catalog.psus, 5),
        storage: find!(catalog.storage, 6),
        case: find!(catalog.cases, 7),
    })
}

fn switch(choices: [(&'static str, bool); 2], on: impl Fn() -> bool + Copy + Send + Sync + 'static, set: impl Fn(bool) + Copy + 'static) -> impl IntoView {
    view! {
        <div class="seg">
            {choices.map(|(label, value)| view! {
                <button type="button" on:click=move |_| set(value)
                    class="seg-item" aria-pressed=move || (on() == value).to_string()
                >{move || tr(label)}</button>
            }).collect_view()}
        </div>
    }
}

fn notice(key: &'static str, class: &'static str) -> AnyView {
    view! { <p class=class>{move || tr(key)}</p> }.into_any()
}

#[component]
fn Overclock(parts: Parts) -> impl IntoView {
    let level = expect_context::<Level>().0;
    let catalog = StoredValue::new(parts.catalog);
    let selection = Selection::load();
    Effect::new(move |_| selection.save());

    let channels = Memo::new(move |_| {
        let id = selection.ids[1].get();
        catalog
            .with_value(|c| c.cpus.iter().find(|p| Some(&p.id) == id.as_ref()).and_then(|p| p.max_memory_channels.opt()))
            .unwrap_or(2.0)
            .max(1.0)
    });
    let sticks = Memo::new(move |_| selection.sticks.get().min(channels.get()));
    // Only the career is limited by level.
    let limit = Memo::new(move |_| if selection.mode.get() == Mode::Career { level.get() } else { None });
    let ids = move || -> [Option<String>; 8] { std::array::from_fn(|i| selection.ids[i].get()) };
    let lists = Memo::new(move |_| {
        let (ids, limit, sticks) = (ids(), limit.get(), sticks.get());
        catalog.with_value(|c| all_options(c, &ids, limit, sticks))
    });
    let clash = Memo::new(move |_| {
        let (ids, limit, sticks) = (ids(), limit.get(), sticks.get());
        catalog.with_value(|c| clash_names(&picks_of(c, &ids, limit, sticks)))
    });
    // A saved or locked part that is not on offer counts as not picked.
    let picked = Memo::new(move |_| {
        let ids: [Option<String>; 8] = std::array::from_fn(|i| selection.ids[i].get().filter(|id| lists.with(|l| l[i].iter().any(|p| &p.0 == id))));
        catalog.with_value(|c| chosen(c, &ids))
    });
    // A temperature typed for one set of parts does not carry over to another.
    let seen = [RwSignal::new(String::new()), RwSignal::new(String::new())];
    Effect::new(move |_| {
        picked.track();
        selection.mode.track();
        for typed in seen {
            typed.set(String::new());
        }
    });

    // The mode and view switches stay.
    on_reset(move || {
        if let Some(parts) = picked.get_untracked() {
            detailed::forget(&parts);
        }
        for id in selection.ids {
            id.set(None);
        }
        selection.sticks.set(2.0);
    });

    let step = "btn btn-sm";
    let pickers = PICKERS.iter().enumerate().map(|(i, &(name, label, glyph))| view! {
        <div class="slot">
            <div class="label">
                <Icon glyph=glyph class="icon"/>
                {move || tr(label)}
            </div>
            <SearchableSelect options=Signal::derive(move || lists.with(|l| l[i].clone())) value=selection.ids[i]
                on_change=Callback::new(move |id| selection.ids[i].set(Some(id))) placeholder="oc_select"
                on_clear=Callback::new(move |()| selection.ids[i].set(None))/>
            {(name == "ram").then(|| view! {
                <div class="flex items-center gap-3">
                    <span class="text-sm text-dim">{move || tr("oc_sticks")}</span>
                    <button type="button" class=step aria-label=move || tr("decrease") on:click=move |_| selection.sticks.set((sticks.get() - 1.0).max(1.0))>"−"</button>
                    <span class="w-6 text-center font-medium">{move || num_str(sticks.get())}</span>
                    <button type="button" class=step aria-label=move || tr("increase") on:click=move |_| selection.sticks.set((sticks.get() + 1.0).min(channels.get()))>"+"</button>
                </div>
            })}
        </div>
    }).collect_view();

    let results = move || {
        let Some(parts) = picked.get() else {
            return notice("oc_pick_all", "empty-panel mb-4");
        };
        if !clash.with(Vec::is_empty) {
            return ().into_any();
        }
        let (mode, sticks) = (selection.mode.get(), sticks.get());
        let preset = preset(&parts.rig(mode, sticks));
        if selection.detailed.get() {
            return detailed::view(parts, mode, sticks, preset, seen);
        }
        let rig = parts.rig(mode, sticks);
        let (core, mem) = preset.gpu.map_or((0.0, 0.0), |g| (g.core, g.mem));
        let tuned = scores(&rig, preset.cpu.map_or(0.0, |c| c.mhz), core, mem);
        let stock = scores(&rig, 0.0, 0.0, 0.0);
        view! {
            <div class="grid grid-cols-1 md:grid-cols-2 gap-4 mb-4">
                {result::cpu_card(preset.cpu, preset.checked, ())}
                {result::gpu_card(preset.gpu, preset.checked, ())}
                {result::ram_card(preset.ram)}
                {result::power_card(preset.watts, preset.psu_watts, preset.low_headroom)}
                {result::score_card(stock, tuned)}
            </div>
        }
        .into_any()
    };

    view! {
        <div>
            <div class="page-head">
                <h2 class="page-title">{move || tr("tab_overclock")}</h2>
                {switch([("oc_free_build", false), ("oc_career", true)], move || selection.mode.get() == Mode::Career,
                    move |career| selection.mode.set(if career { Mode::Career } else { Mode::FreeBuild }))}
                {switch([("oc_simple", false), ("oc_detailed", true)], move || selection.detailed.get(), move |v| selection.detailed.set(v))}
            </div>
            <div class="bench-form">
                <div class="slots numbered">{pickers}</div>
                <div>
                    <ClashNotice names=clash/>
                    {results}
                    {notice("oc_scope", "note")}
                </div>
            </div>
        </div>
    }
}
