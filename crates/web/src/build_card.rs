use crate::icons::{self, Glyph, Icon};
use crate::text::{rank_name, tr};
use leptos::prelude::*;
use pcbs_core::cinebench::Cinebench;
use pcbs_core::format::{format_number, format_size_gb};
use pcbs_core::full_build::{Build, PartSummary};
use pcbs_core::js::num_str;
use pcbs_core::simple_build::SimpleBuild;
use pcbs_core::will_it_run::Found;

/// One result of either search; the extra parts exist only for full builds.
#[derive(Clone)]
pub struct Shown {
    cpu: PartSummary,
    gpu: PartSummary,
    ram: PartSummary,
    ram_qty: f64,
    gpu_qty: f64,
    rest: Option<Box<Rest>>,
    total_price: f64,
    cpu_score: f64,
    gpu_score: f64,
    total_score: f64,
    rank: String,
    total_tdp: f64,
    cinebench: Option<Cinebench>,
}

#[derive(Clone)]
struct Rest {
    motherboard: PartSummary,
    cooler: PartSummary,
    psu: PartSummary,
    storage: PartSummary,
    case: PartSummary,
    /// Radiator, pump and coolant of a custom water loop.
    loop_parts: Vec<PartSummary>,
}

impl From<Build> for Shown {
    fn from(b: Build) -> Self {
        let rest = Rest {
            motherboard: b.motherboard,
            cooler: b.cooler,
            psu: b.psu,
            storage: b.storage,
            case: b.case,
            loop_parts: Vec::new(),
        };
        Shown {
            cpu: b.cpu,
            gpu: b.gpu,
            ram: b.ram,
            ram_qty: b.ram_qty,
            gpu_qty: b.gpu_qty,
            rest: Some(Box::new(rest)),
            total_price: b.total_price,
            cpu_score: b.cpu_score,
            gpu_score: b.gpu_score,
            total_score: b.total_score,
            rank: b.rank,
            total_tdp: b.total_tdp,
            cinebench: b.cinebench,
        }
    }
}

impl From<Found> for Shown {
    fn from(f: Found) -> Self {
        let mut shown = Shown::from(f.build);
        if let Some(rest) = &mut shown.rest {
            rest.loop_parts = f.loop_parts;
        }
        shown
    }
}

impl From<SimpleBuild> for Shown {
    fn from(b: SimpleBuild) -> Self {
        let part = |id: String, part_name: String, manufacturer: String| PartSummary {
            id,
            part_name,
            manufacturer,
            ..Default::default()
        };
        let mut cpu = part(b.cpu.id, b.cpu.part_name, b.cpu.manufacturer);
        cpu.price = b.cpu.price;
        let mut gpu = part(b.gpu.id, b.gpu.part_name, b.gpu.manufacturer);
        gpu.price = b.gpu.price;
        let mut ram = part(b.ram.id, b.ram.part_name, b.ram.manufacturer);
        ram.price = b.ram.price;
        ram.frequency = b.ram.frequency;
        ram.total_size_gb = b.ram.total_size_gb;
        Shown {
            cpu,
            gpu,
            ram,
            ram_qty: b.ram_qty,
            gpu_qty: b.gpu_qty,
            rest: None,
            total_price: b.total_price,
            cpu_score: b.cpu_score,
            gpu_score: b.gpu_score,
            total_score: b.total_score,
            rank: b.rank.name().into(),
            total_tdp: b.total_tdp,
            cinebench: b.cinebench,
        }
    }
}

fn line(glyph: Glyph, title: String, detail: Option<AnyView>) -> impl IntoView {
    view! {
        <div class="flex items-center gap-2 text-sm">
            <Icon glyph=glyph class="icon"/>
            <div>
                <div class="font-medium text-text">{title}</div>
                {detail.map(|d| view! { <div class="text-xs text-muted">{d}</div> })}
            </div>
        </div>
    }
}

fn name(p: &PartSummary) -> String {
    format!("{} {}", p.manufacturer, p.part_name)
}

fn price(p: &PartSummary, quantity: f64) -> String {
    format!("${}", format_number(p.price.num() * quantity))
}

#[component]
pub fn BuildCard(
    shown: Shown,
    #[prop(optional)] index: usize,
    /// Wording key to use instead of the position in the list.
    #[prop(optional)]
    title: Option<&'static str>,
) -> impl IntoView {
    let build = shown;
    let heading = move || match title {
        Some(key) => tr(key),
        None if index == 0 => tr("bm_best_match"),
        None => format!("{} #{}", tr("bm_option"), index + 1),
    };
    let points = |score: f64, price: String| {
        let score = format_number(score);
        (move || format!("{score} {} · {price}", tr("bm_pts"))).into_any()
    };
    let gpu_count = if build.gpu_qty > 1.0 {
        format!(" x{}", num_str(build.gpu_qty))
    } else {
        String::new()
    };
    let ram_title = format!("{} {}MHz x{}", name(&build.ram), build.ram.frequency.text(), num_str(build.ram_qty));
    let ram_detail = format!(
        "{}GB · {}",
        num_str(build.ram.total_size_gb.num() * build.ram_qty),
        price(&build.ram, build.ram_qty)
    );
    let rank = build.rank.clone();
    let cinebench = build.cinebench;
    // A Cinebench result has no 3DMark points to put beside the parts.
    let cpu_detail = if cinebench.is_some() {
        price(&build.cpu, 1.0).into_any()
    } else {
        points(build.cpu_score, price(&build.cpu, 1.0))
    };
    let gpu_detail = if cinebench.is_some() {
        price(&build.gpu, build.gpu_qty).into_any()
    } else {
        points(build.gpu_score, price(&build.gpu, build.gpu_qty))
    };
    view! {
        <div class="card">
            <div class="flex flex-wrap items-center justify-between gap-2 mb-3">
                <span class="text-xs font-medium text-dim">{heading}</span>
                <span class="text-xl font-medium text-text" dir="auto">{format!("${}", format_number(build.total_price))}</span>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3 mb-3">
                {line(icons::CPU, name(&build.cpu), Some(cpu_detail))}
                {line(icons::GPU, name(&build.gpu) + &gpu_count, Some(gpu_detail))}
                {line(icons::MEMORY_STICK, ram_title, Some(ram_detail.into_any()))}
                {build.rest.map(|r| view! {
                    {line(icons::LAYERS, name(&r.motherboard), Some(format!("{} · {}", r.motherboard.motherboard_size.text(), price(&r.motherboard, 1.0)).into_any()))}
                    {line(icons::FAN, name(&r.cooler), Some(price(&r.cooler, 1.0).into_any()))}
                    {line(icons::ZAP, name(&r.psu), Some(format!("{}W · {}", r.psu.wattage.text(), price(&r.psu, 1.0)).into_any()))}
                    {line(icons::HARD_DRIVE, name(&r.storage), Some(format!("{} · {}", format_size_gb(r.storage.size_gb.num()), price(&r.storage, 1.0)).into_any()))}
                    {line(icons::BOX, name(&r.case), Some(price(&r.case, 1.0).into_any()))}
                    {r.loop_parts.iter().map(|p| line(icons::FAN, name(p).trim().to_string(), Some(price(p, 1.0).into_any()))).collect_view()}
                })}
            </div>

            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pt-3 border-t border-line">
                <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
                    {match cinebench {
                        Some(c) => view! {
                            <div class="flex items-center gap-2">
                                <Icon glyph=icons::TRENDING_UP class="icon"/>
                                <span class="text-sm text-muted">"Cinebench · "{move || tr("cb_multi")}":"</span>
                                <span class="text-lg font-medium text-text">{format_number(c.multi)}</span>
                                <span class="text-sm text-muted">{move || tr("cb_single")}":"</span>
                                <span class="text-lg font-medium text-text">{format_number(c.single)}</span>
                            </div>
                        }.into_any(),
                        None => view! {
                            <div class="flex items-center gap-2">
                                <Icon glyph=icons::TRENDING_UP class="icon"/>
                                <span class="text-sm text-muted">{move || tr("bm_3dmark_score")}":"</span>
                                <span class="text-lg font-medium text-text">{format_number(build.total_score)}</span>
                            </div>
                        }.into_any(),
                    }}
                    <div class="flex items-center gap-1.5 text-sm text-muted">
                        <Icon glyph=icons::ZAP class="icon"/>
                        <span>{format!("{}W", num_str(build.total_tdp))}</span>
                    </div>
                </div>
                {cinebench.is_none().then(|| view! {
                    <span class="badge">
                        {move || rank_name(&rank)}
                    </span>
                })}
            </div>
        </div>
    }
}
