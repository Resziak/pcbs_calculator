//! Guided tuning: suggest, take a report, suggest again.
use super::{result, Chosen};
use crate::browser;
use crate::text::{tr, tr_args};
use crate::ui::event_input;
use leptos::prelude::*;
use pcbs_core::js::num_str;
use pcbs_core::overclock::preset::{power, rig_cpu, scores, CpuSetting, GpuSetting, Limit, Preset};
use pcbs_core::overclock::rules::{gpu_factor, GpuSpec, Mode};
use pcbs_core::overclock::tune::{next_cpu, next_gpu, report_cpu, report_gpu, Report, Trial, Tune};

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::FreeBuild => "free",
        Mode::Career => "career",
    }
}

fn cpu_tune_key(parts: &Chosen, mode: Mode) -> String {
    format!(
        "pcbs2_oc_tune_cpu_{}_{}_{}_{}_{}",
        mode_name(mode),
        parts.motherboard.id,
        parts.cpu.id,
        parts.cooler.id,
        parts.case.id
    )
}

fn gpu_tune_key(parts: &Chosen, mode: Mode) -> String {
    format!("pcbs2_oc_tune_gpu_{}_{}_{}", mode_name(mode), parts.gpu.id, parts.case.id)
}

/// Drops the saved tuning of these parts, in both modes.
pub fn forget(parts: &Chosen) {
    for mode in [Mode::FreeBuild, Mode::Career] {
        browser::remove(&cpu_tune_key(parts, mode));
        browser::remove(&gpu_tune_key(parts, mode));
    }
}

/// A tuning state kept under `key`.
fn saved(key: String, mode: Mode) -> (RwSignal<Tune>, StoredValue<String>) {
    let tune = RwSignal::new(Tune::load(browser::load(&key).as_deref(), mode));
    (tune, StoredValue::new(key))
}

fn store(tune: RwSignal<Tune>, key: StoredValue<String>) {
    tune.with_untracked(|t| {
        if let Ok(text) = serde_json::to_string(t) {
            key.with_value(|k| browser::save(k, &text));
        }
    });
}

/// A report is only worth making about an overclock that was suggested.
fn tunable(limit: Limit) -> bool {
    matches!(limit, Limit::Voltage | Limit::Temperature | Limit::Tested)
}

/// The report buttons, the best result so far and the reset.
fn controls(
    mode: Mode,
    tune: RwSignal<Tune>,
    key: StoredValue<String>,
    seen: RwSignal<String>,
    report: Option<Callback<Report>>,
    best_text: impl Fn(Trial) -> String + Send + Sync + 'static,
) -> impl IntoView {
    let button = "btn btn-sm flex-1 text-xs";
    let buttons = report.map(|report| view! {
        <div class="flex gap-1.5 pt-2">
            <button type="button" class=format!("{button} !text-good") on:click=move |_| { seen.set(String::new()); report.run(Report::Passed); }>{move || tr("oc_passed")}</button>
            <button type="button" class=format!("{button} !text-bad") on:click=move |_| { seen.set(String::new()); report.run(Report::Crashed); }>{move || tr("oc_crashed")}</button>
            <button type="button" class=format!("{button} !text-warn")
                on:click=move |_| {
                    let typed = seen.get_untracked().trim().replace(',', ".").parse().ok();
                    seen.set(String::new());
                    report.run(Report::TooHot(typed));
                }
            >{move || tr("oc_too_hot")}</button>
        </div>
        <input type="text" inputmode="decimal" placeholder=move || tr("oc_temp_seen") aria-label=move || tr("oc_temp_seen") prop:value=move || seen.get()
            on:input=move |e| { if let Some(input) = event_input(&e) { seen.set(input.value()); } }
            class="field"
        />
    });
    let best = tune.with_untracked(|t| t.best).map(|best| {
        view! {
            <div class="text-xs font-medium text-good spec-val">{move || tr_args("oc_best", &[&best_text(best)])}</div>
        }
    });
    view! {
        {buttons}
        {best}
        <button type="button" on:click=move |_| { tune.set(Tune::new(mode)); store(tune, key); }
            class="note underline underline-offset-2 hover:text-text"
        >{move || tr("oc_reset")}</button>
    }
}

pub fn view(parts: Chosen, mode: Mode, sticks: f64, preset: Preset, seen: [RwSignal<String>; 2]) -> AnyView {
    let (cpu_tune, cpu_key) = saved(cpu_tune_key(&parts, mode), mode);
    let (gpu_tune, gpu_key) = saved(gpu_tune_key(&parts, mode), mode);

    let cpu_spec = rig_cpu(&parts.rig(mode, sticks));
    let gpu_spec = GpuSpec::from_part(&parts.gpu);
    // A part or board that cannot overclock keeps what Simple says.
    let fixed_cpu = preset.cpu.filter(|c| !tunable(c.limit));
    let cpu_now = Memo::new(move |_| -> Option<CpuSetting> {
        let (spec, cooling) = cpu_spec?;
        Some(fixed_cpu.unwrap_or_else(|| cpu_tune.with(|t| next_cpu(t, &spec, cooling))))
    });
    let gpu_now = Memo::new(move |_| -> Option<GpuSetting> { gpu_spec.map(|spec| gpu_tune.with(|t| next_gpu(t, &spec))) });

    let cpu = move || {
        let setting = cpu_now.get();
        // Rebuild after every report, even one that leaves the suggestion unchanged.
        cpu_tune.track();
        let report = cpu_spec.zip(setting).filter(|(_, s)| tunable(s.limit)).map(|((spec, cooling), s)| {
            Callback::new(move |r| {
                cpu_tune.update(|t| report_cpu(t, &spec, cooling, &s, r));
                store(cpu_tune, cpu_key);
            })
        });
        let extra = controls(mode, cpu_tune, cpu_key, seen[0], report, |b| {
            format!("{} {}, {:.2} V", num_str(b.clock), tr("mhz"), b.voltage)
        });
        result::cpu_card(setting, preset.checked, extra)
    };
    let gpu = move || {
        let setting = gpu_now.get();
        gpu_tune.track();
        let report = gpu_spec.zip(setting).filter(|(_, s)| tunable(s.limit)).map(|(spec, s)| {
            Callback::new(move |r| {
                gpu_tune.update(|t| report_gpu(t, &spec, &s, r));
                store(gpu_tune, gpu_key);
            })
        });
        let extra = controls(mode, gpu_tune, gpu_key, seen[1], report, |b| {
            format!("{} / {} {}, {}%", num_str(b.clock), num_str(b.mem), tr("mhz"), num_str(b.voltage))
        });
        result::gpu_card(setting, preset.checked, extra)
    };
    let score_parts = parts.clone();
    let draw = move || {
        let mhz = cpu_now.get().map_or(0.0, |c| c.mhz);
        let lottery = cpu_tune.with(Tune::lottery);
        let factor = gpu_spec
            .zip(gpu_now.get())
            .map_or(0.0, |(spec, g)| gpu_factor(&spec, g.core, g.mem, gpu_tune.with(Tune::lottery)));
        let watts = power(&parts.rig(mode, sticks), mhz, factor, lottery);
        result::power_card(watts, preset.psu_watts, watts > preset.psu_watts * 0.9)
    };

    let estimate = move || {
        let rig = score_parts.rig(mode, sticks);
        let (core, mem) = gpu_now.get().map_or((0.0, 0.0), |g| (g.core, g.mem));
        result::score_card(scores(&rig, 0.0, 0.0, 0.0), scores(&rig, cpu_now.get().map_or(0.0, |c| c.mhz), core, mem))
    };

    view! {
        <div class="grid grid-cols-1 md:grid-cols-2 gap-4 mb-4">
            {cpu}
            {gpu}
            {result::ram_card(preset.ram)}
            {draw}
            {estimate}
        </div>
    }
    .into_any()
}
