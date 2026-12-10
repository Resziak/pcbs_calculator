use crate::icons::{self, Glyph, Icon};
use crate::text::{rank_name, tr};
use leptos::prelude::*;
use pcbs_core::cinebench::Target;
use pcbs_core::format::format_number;
use pcbs_core::js::num_str;
use pcbs_core::upgrade::{CinebenchUpgrade, UpgradeResult};

fn line(glyph: Glyph, new: bool, text: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    let tone = if new { "text-good" } else { "text-text" };
    let cell = if new { "bom-cell bom-cell-new" } else { "bom-cell" };
    view! {
        <div class=cell>
            <Icon glyph=glyph class="icon"/>
            <div class="min-w-0 flex items-center gap-2">
                {new.then(|| view! { <span aria-hidden="true" class="lab-only h-1.5 w-1.5 shrink-0 rounded-full bg-good"></span> })}
                <div class=format!("font-medium break-words {tone}")>{text}</div>
            </div>
        </div>
    }
}

/// `label` is the wording key of the strategy's name.
#[component]
pub fn UpgradeCard(result: UpgradeResult, label: &'static str) -> impl IntoView {
    let r = result;
    // "Upgrade to: X" for a swapped part, "Current: X" otherwise.
    let part = move |new: bool, name: String| move || format!("{}: {name}", tr(if new { "bu_upgrade_to" } else { "bu_current_label" }));
    let cpu = r.new_cpu.as_ref().unwrap_or(&r.cpu);
    let cpu_name = format!("{} {}", cpu.manufacturer, cpu.part_name);
    let gpu = r.new_gpu.as_ref().unwrap_or(&r.gpu);
    let count = if r.gpu_qty > 1.0 {
        format!(" x{}", num_str(r.gpu_qty))
    } else {
        String::new()
    };
    let gpu_name = format!("{} {}{count}", gpu.manufacturer, gpu.part_name);
    let ram = r.new_ram.as_ref().unwrap_or(&r.ram);
    let quantity = r.new_ram_qty.unwrap_or(r.ram_qty);
    let ram_name = format!("{} {} {}MHz x{}", ram.manufacturer, ram.part_name, ram.frequency.text(), num_str(quantity));
    let (new_cpu, new_gpu, new_ram) = (r.new_cpu.is_some(), r.new_gpu.is_some(), r.new_ram.is_some());
    let rank = r.rank.name();
    view! {
        <div class="card">
            <div class="flex flex-wrap items-center justify-between gap-2 mb-3">
                <span class="flex items-center gap-2 text-sm font-medium text-accent-ink">
                    <Icon glyph=icons::ARROW_UP class="icon"/>
                    {move || tr(label)}
                </span>
                <div class="flex items-center gap-2">
                    <span class="text-xs text-muted">{move || tr("bu_upgrade_cost")}":"</span>
                    <span class="text-lg font-medium text-text spec-val" dir="auto">{format!("${}", format_number(r.cost))}</span>
                </div>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3 mb-3">
                {line(icons::CPU, new_cpu, part(new_cpu, cpu_name))}
                {line(icons::GPU, new_gpu, part(new_gpu, gpu_name))}
                {line(icons::MEMORY_STICK, new_ram, part(new_ram, ram_name))}
            </div>

            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pt-3 border-t border-line">
                <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
                    <div class="flex items-center gap-2">
                        <Icon glyph=icons::TRENDING_UP class="icon"/>
                        <span class="text-sm text-muted">{move || tr("bm_3dmark_score")}":"</span>
                        <span class="text-base font-medium text-text spec-val">{format_number(r.new_total_score)}</span>
                        <span class="note line-through spec-val">{format_number(r.old_total_score)}</span>
                        <span class="text-sm font-medium text-good spec-val">{format!("+{}", format_number(r.score_delta))}</span>
                    </div>
                </div>
                <span class="badge">
                    {move || rank_name(rank)}
                </span>
            </div>
        </div>
    }
}

/// An upgrade found for a Cinebench target; the targeted score is shown first and bold.
#[component]
pub fn CinebenchUpgradeCard(result: CinebenchUpgrade, label: &'static str, target: Target) -> impl IntoView {
    let r = result;
    let part = move |new: bool, name: String| move || format!("{}: {name}", tr(if new { "bu_upgrade_to" } else { "bu_current_label" }));
    let cpu_name = format!("{} {}", r.cpu.manufacturer, r.cpu.part_name);
    let ram_name = format!(
        "{} {} {}MHz x{}",
        r.ram.manufacturer,
        r.ram.part_name,
        r.ram.frequency.text(),
        num_str(r.ram_qty)
    );
    let score = |name: &'static str, old: f64, new: f64, targeted: bool| {
        view! {
            <div class="flex items-center gap-2">
                <span class="text-sm text-muted">{move || tr(name)}":"</span>
                <span class=format!("text-base text-text spec-val {}", if targeted { "font-medium" } else { "" })>{format_number(new)}</span>
                <span class="note line-through spec-val">{format_number(old)}</span>
            </div>
        }
    };
    let multi = score("cb_multi", r.old.multi, r.new.multi, target == Target::Multi);
    let single = score("cb_single", r.old.single, r.new.single, target == Target::Single);
    let delta = format!("+{}", format_number(r.new.of(target) - r.old.of(target)));
    view! {
        <div class="card">
            <div class="flex flex-wrap items-center justify-between gap-2 mb-3">
                <span class="flex items-center gap-2 text-sm font-medium text-accent-ink">
                    <Icon glyph=icons::ARROW_UP class="icon"/>
                    {move || tr(label)}
                </span>
                <div class="flex items-center gap-2">
                    <span class="text-xs text-muted">{move || tr("bu_upgrade_cost")}":"</span>
                    <span class="text-lg font-medium text-text spec-val" dir="auto">{format!("${}", format_number(r.cost))}</span>
                </div>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 mb-3">
                {line(icons::CPU, r.new_cpu, part(r.new_cpu, cpu_name))}
                {line(icons::MEMORY_STICK, r.new_ram, part(r.new_ram, ram_name))}
            </div>

            <div class="flex flex-wrap items-center gap-x-4 gap-y-1 pt-3 border-t border-line">
                <Icon glyph=icons::TRENDING_UP class="icon"/>
                <span class="text-sm text-muted">"Cinebench"</span>
                {multi}
                {single}
                <span class="text-sm font-medium text-good spec-val">{delta}</span>
            </div>
        </div>
    }
}
