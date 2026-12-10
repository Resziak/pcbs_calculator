//! One card per component.
use crate::icons::{self, Glyph, Icon};
use crate::text::{tr, tr_args};
use leptos::prelude::*;
use pcbs_core::cinebench::Cinebench;
use pcbs_core::format::format_number;
use pcbs_core::js::num_str;
use pcbs_core::overclock::preset::{CpuSetting, GpuSetting, Limit, RamSetting};
use pcbs_core::types::Score;

fn card(glyph: Glyph, title: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    view! {
        <div class="card space-y-2 text-sm">
            <div class="card-title mb-3">
                <Icon glyph=glyph class="icon"/>
                <h2>{move || tr(title)}</h2>
            </div>
            {body}
        </div>
    }
}

fn row(label: &'static str, value: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! {
        <div class="flex justify-between gap-2">
            <span class="text-dim">{move || tr(label)}</span>
            <span class="font-medium spec-val" dir="auto">{value}</span>
        </div>
    }
}

fn thermal_bar(temp: f64) -> impl IntoView {
    let pct = temp.clamp(0.0, 100.0);
    let tone = if temp > 88.0 {
        "bg-bad"
    } else if temp >= 75.0 {
        "bg-warn"
    } else {
        "bg-good"
    };
    view! {
        <div class="lab-only h-1.5 rounded-[2px] bg-raised overflow-hidden border border-line" aria-hidden="true">
            <div class=format!("h-full {tone}") style=format!("width: {pct:.1}%")></div>
        </div>
    }
}

fn note(key: &'static str, warn: bool) -> impl IntoView {
    let colour = if warn { "text-warn" } else { "text-muted" };
    view! { <div class=format!("text-xs {colour}")>{move || tr(key)}</div> }
}

fn mhz(value: f64) -> String {
    format!("{} {}", num_str(value), tr("mhz"))
}

fn degrees(value: f64) -> String {
    format!("{value:.1} °C")
}

pub fn limit_note(limit: Limit) -> impl IntoView {
    let (key, warn) = match limit {
        Limit::Voltage => ("oc_limit_voltage", false),
        Limit::Temperature => ("oc_limit_temp", false),
        Limit::Board => ("oc_limit_board", true),
        Limit::NotOverclockable => ("oc_limit_cpu", true),
        Limit::TooHotAtStock => ("oc_too_hot_stock", true),
        Limit::Tested => ("oc_limit_tested", false),
    };
    note(key, warn)
}

fn checked_note(checked: bool) -> impl IntoView {
    note(if checked { "oc_checked" } else { "oc_unverified" }, !checked)
}

/// `extra` goes under the numbers.
pub fn cpu_card(setting: Option<CpuSetting>, checked: bool, extra: impl IntoView + 'static) -> impl IntoView {
    let body = match setting {
        None => note("oc_no_data", true).into_any(),
        Some(s) => view! {
            {row("oc_clock", move || mhz(s.mhz))}
            {row("oc_voltage", move || format!("{:.2} V", s.voltage))}
            {row("oc_temp", move || degrees(s.temp))}
            {thermal_bar(s.temp)}
            {limit_note(s.limit)}
            {checked_note(checked)}
            {extra}
        }
        .into_any(),
    };
    card(icons::CPU, "cpu", body)
}

pub fn gpu_card(setting: Option<GpuSetting>, checked: bool, extra: impl IntoView + 'static) -> impl IntoView {
    let body = match setting {
        None => note("oc_no_data", true).into_any(),
        Some(s) => view! {
            {row("core_clock", move || mhz(s.core))}
            {row("mem_clock", move || mhz(s.mem))}
            {row("oc_voltage", move || format!("{}%", num_str(s.voltage)))}
            {row("oc_temp", move || degrees(s.temp))}
            {thermal_bar(s.temp)}
            {limit_note(s.limit)}
            {checked_note(checked)}
            {extra}
        }
        .into_any(),
    };
    card(icons::GPU, "gpu", body)
}

pub fn ram_card(ram: RamSetting) -> impl IntoView {
    card(
        icons::MEMORY_STICK,
        "ram",
        view! {
            {row("oc_clock", move || mhz(ram.mhz))}
            {row("oc_voltage", move || format!("{:.2} V", ram.voltage))}
            {row("oc_timings", move || ram.timings.to_string())}
            {note("oc_ram_unverified", true)}
            {(ram.mhz < ram.rated).then(|| view! {
                <div class="text-xs text-warn">{move || tr_args("oc_ram_capped", &[&num_str(ram.rated)])}</div>
            })}
        },
    )
}

pub fn power_card(watts: f64, psu_watts: f64, low: bool) -> impl IntoView {
    let pct = if psu_watts > 0.0 {
        (watts / psu_watts * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let fill = if low { "bg-warn" } else { "bg-accent" };
    card(
        icons::ZAP,
        "oc_psu",
        view! {
            <div class="font-medium spec-val">{move || tr_args("oc_power", &[&num_str(watts.round()), &num_str(psu_watts)])}</div>
            <div class="lab-only relative h-2 rounded-[2px] bg-raised border border-line overflow-hidden" aria-hidden="true">
                <div class=format!("h-full {fill}") style=format!("width: {pct:.1}%")></div>
                <div class="psu-limit-mark"></div>
            </div>
            {low.then(|| note("oc_power_low", true))}
        },
    )
}

/// Stock beside the suggested settings.
pub fn score_card(stock: (Score, Option<Cinebench>), tuned: (Score, Option<Cinebench>)) -> impl IntoView {
    let line = |label: &'static str, key: &'static str, before: f64, after: f64| {
        view! {
            <div class="flex justify-between gap-2">
                <span class="text-dim">{move || if key.is_empty() { label.to_string() } else { format!("{label} · {}", tr(key)) }}</span>
                <span class="font-medium spec-val" dir="auto">{format!("{} → {}", format_number(before), format_number(after))}</span>
            </div>
        }
    };
    let cinebench = stock.1.zip(tuned.1).map(|(a, b)| {
        view! {
            {line("Cinebench", "cb_multi", a.multi, b.multi)}
            {line("Cinebench", "cb_single", a.single, b.single)}
        }
    });
    card(
        icons::TRENDING_UP,
        "oc_scores",
        view! {
            <div class="text-xs text-muted">{move || tr("oc_scores_note")}</div>
            {line("Time Spy", "", stock.0.total, tuned.0.total)}
            {line("Time Spy CPU", "", stock.0.cpu, tuned.0.cpu)}
            {line("Time Spy GPU", "", stock.0.gpu, tuned.0.gpu)}
            {cinebench}
        },
    )
}
