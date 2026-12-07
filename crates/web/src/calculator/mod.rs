//! The 3DMark calculator page.
mod cinebench_card;
mod score_card;

use crate::api::{use_parts, Parts};
use crate::app::on_reset;
use crate::app::Level;
use crate::icons::{self, Glyph, Icon};
use crate::location::{encode, pairs, use_location};
use crate::text::{gpu_label, tr, tr_args};
use crate::ui::{event_input, ClashNotice, SearchableSelect, Slider};
use cinebench_card::CinebenchCard;
use leptos::prelude::*;
use pcbs_core::calculator_state::{from_query, to_query, CalculatorState};
use pcbs_core::cinebench;
use pcbs_core::compat::{clash_names, offered, Part, Picks};
use pcbs_core::js::{js_max, js_min, num_str, or, parse_number, truthy, Js};
use pcbs_core::rules::{available, supports_sli};
use pcbs_core::scoring::*;
use pcbs_core::types::*;
use score_card::ScoreCard;
use std::sync::Arc;
use std::time::Duration;

#[component]
pub fn CalculatorRoute() -> impl IntoView {
    let parts = use_parts(&["cpu", "gpu", "ram"]);
    move || parts.get().map(|p| view! { <Calculator parts=p/> })
}

/// `x ?? fallback` as a number.
fn number_or(x: &Js, fallback: f64) -> f64 {
    x.opt().unwrap_or(fallback)
}

fn max_ram_quantity(cpu: Option<&Cpu>) -> f64 {
    cpu.map_or(2.0, |c| number_or(&c.max_memory_channels, 2.0)) * 2.0
}

fn card_header(glyph: Glyph, title: &'static str, count: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! {
        <div class="flex items-center justify-between mb-4">
            <div class="card-title">
                <Icon glyph=glyph class="icon"/>
                <h2>{move || tr(title)}</h2>
            </div>
            <span class="note">{count}</span>
        </div>
    }
}

fn row(label: &'static str, value: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! {
        <div class="flex justify-between"><span class="text-dim">{move || tr(label)}</span><span class="font-medium" dir="auto">{value}</span></div>
    }
}

/// "3600 MHz" in the chosen language.
fn mhz(value: String) -> impl Fn() -> String + Send + Sync + 'static {
    move || format!("{value} {}", tr("mhz"))
}

fn picks_of<'a>(catalog: &'a Catalog, cpu: &Option<String>, ram: &Option<String>, sticks: f64) -> Picks<'a> {
    Picks {
        cpu: catalog.cpus.iter().find(|p| Some(&p.id) == cpu.as_ref()),
        ram: catalog.rams.iter().find(|p| Some(&p.id) == ram.as_ref()),
        sticks,
        ..Picks::default()
    }
}

#[component]
fn Calculator(parts: Parts) -> impl IntoView {
    let location = use_location();
    let level = expect_context::<Level>().0;
    let catalog = StoredValue::new(parts.catalog.clone());
    let catalog_arc: Arc<Catalog> = parts.catalog;

    let state = RwSignal::new(from_query(&pairs(&location.query.get_untracked()), &catalog_arc));
    let change = move |f: &dyn Fn(&mut CalculatorState)| state.update(|s| f(s));
    // The test mode is a view choice, so it stays.
    on_reset(move || {
        state.update(|s| {
            *s = CalculatorState {
                test_mode: s.test_mode,
                ..Default::default()
            }
        })
    });

    // The address follows the selection, 300 ms after the last change.
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let cancel = move || {
        if let Some(handle) = timer.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    };
    Effect::new(move |_| {
        state.track();
        cancel();
        let write = move || {
            let query = encode(&to_query(&state.get_untracked()));
            let mark = if query.is_empty() { "" } else { "?" };
            location.replace(&format!("/calculator{mark}{query}"));
        };
        timer.set_value(set_timeout_with_handle(write, Duration::from_millis(300)).ok());
    });
    on_cleanup(cancel);

    // The processor and memory chosen: the two picks that have to match here.
    let pair = Memo::new(move |_| state.with(|s| (s.cpu.clone(), s.ram.clone(), or(s.ram_quantity, 1.0))));
    let cpus = Memo::new(move |_| {
        let l = level.get();
        let (cpu, ram, sticks) = pair.get();
        catalog.with_value(|c| {
            let picks = picks_of(c, &cpu, &ram, sticks);
            c.cpus
                .iter()
                .filter(|p| available(&p.level, &p.percent_through, l) && (cpu.as_ref() == Some(&p.id) || offered(picks, Part::Cpu(p))))
                .map(|p| (p.id.clone(), format!("{} {}", p.manufacturer, p.part_name)))
                .collect::<Vec<_>>()
        })
    });
    let gpus = Memo::new(move |_| {
        let l = level.get();
        catalog.with_value(|c| {
            c.gpus
                .iter()
                .filter(|p| available(&p.level, &p.percent_through, l))
                .map(|p| (p.id.clone(), gpu_label(p)))
                .collect::<Vec<_>>()
        })
    });
    let rams = Memo::new(move |_| {
        let l = level.get();
        let (cpu, ram, sticks) = pair.get();
        catalog.with_value(|c| {
            let picks = picks_of(c, &cpu, &ram, sticks);
            c.rams
                .iter()
                .filter(|p| available(&p.level, &p.percent_through, l) && (ram.as_ref() == Some(&p.id) || offered(picks, Part::Ram(p))))
                .map(|p| {
                    (
                        p.id.clone(),
                        format!("{} {} {}GB {}MHz", p.manufacturer, p.part_name, p.total_size_gb.text(), p.frequency.text()),
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    let clash = Memo::new(move |_| {
        let (cpu, ram, sticks) = pair.get();
        catalog.with_value(|c| clash_names(&picks_of(c, &cpu, &ram, sticks)))
    });

    // Parts locked at the new level are deselected.
    Effect::new(move |_| {
        if level.get().is_none() {
            return;
        }
        let keep = |id: &Option<String>, list: &[(String, String)]| id.clone().filter(|id| list.iter().any(|p| &p.0 == id));
        let previous = state.get_untracked();
        let cpu = cpus.with(|l| keep(&previous.cpu, l));
        let gpu = gpus.with(|l| keep(&previous.gpu, l));
        let ram = rams.with(|l| keep(&previous.ram, l));
        if cpu == previous.cpu && gpu == previous.gpu && ram == previous.ram {
            return;
        }
        let (frequency, limit) = catalog.with_value(|c| {
            let found = cpu.as_ref().and_then(|id| c.cpus.iter().find(|p| &p.id == id));
            (found.map_or(0.0, |p| number_or(&p.frequency, 0.0)), max_ram_quantity(found))
        });
        state.update(|s| {
            s.cpu = cpu;
            s.gpu = gpu;
            s.ram = ram;
            s.cpu_freq = frequency;
            s.effective_ram_freq = None;
            s.ram_quantity = js_min(or(s.ram_quantity, 0.0), limit);
        });
    });

    let selected_cpu = Memo::new(move |_| {
        state
            .with(|s| s.cpu.clone())
            .and_then(|id| catalog.with_value(|c| c.cpus.iter().find(|p| p.id == id).cloned()))
    });
    let selected_gpu = Memo::new(move |_| {
        state
            .with(|s| s.gpu.clone())
            .and_then(|id| catalog.with_value(|c| c.gpus.iter().find(|p| p.id == id).cloned()))
    });
    let selected_ram = Memo::new(move |_| {
        state
            .with(|s| s.ram.clone())
            .and_then(|id| catalog.with_value(|c| c.rams.iter().find(|p| p.id == id).cloned()))
    });

    // One entry per benchmark, in the order of `TestMode::ALL`.
    let scores = Memo::new(move |_| {
        let (cpu, gpu, ram) = (selected_cpu.get()?, selected_gpu.get()?, selected_ram.get()?);
        if !clash.with(Vec::is_empty) {
            return None;
        }
        let s = state.get();
        let some = |x: f64| truthy(x).then_some(x);
        let quantity = Some(or(s.gpu_quantity, 1.0));
        Some(TestMode::ALL.map(|mode| {
            let cpu_score = calc_cpu_score_benchmark(&cpu, &ram, or(s.ram_quantity, 1.0), mode, some(s.cpu_freq), s.effective_ram_freq);
            let gpu_score = calc_gpu_score_benchmark(&gpu, mode, some(s.gpu_core_freq), some(s.gpu_mem_freq), quantity);
            let total = calc_total_score(cpu_score, gpu_score);
            Score {
                cpu: cpu_score,
                gpu: gpu_score,
                total,
                rank: get_rank(total),
            }
        }))
    });
    let mode = Memo::new(move |_| state.with(|s| s.test_mode));

    // Cinebench needs no graphics card.
    let cinebench_score = Memo::new(move |_| {
        let (cpu, ram) = (selected_cpu.get()?, selected_ram.get()?);
        if !clash.with(Vec::is_empty) {
            return None;
        }
        let s = state.get();
        let ram_mhz = s.effective_ram_freq.unwrap_or_else(|| default_ram_speed(&cpu, &ram, None));
        cinebench::score(&cpu, &ram, or(s.cpu_freq, cpu.frequency.num()), ram_mhz)
    });

    let count = |list: Memo<Vec<(String, String)>>, total: usize| move || format!("{}/{total}", list.with(Vec::len));
    let total_cpus = catalog_arc.cpus.len();
    let total_gpus = catalog_arc.gpus.len();
    let total_rams = catalog_arc.rams.len();

    let pick_cpu = Callback::new(move |id: String| {
        let (frequency, limit) = catalog.with_value(|c| {
            let found = c.cpus.iter().find(|p| p.id == id);
            (found.map_or(0.0, |p| number_or(&p.frequency, 0.0)), max_ram_quantity(found))
        });
        change(&|s| {
            s.cpu = Some(id.clone());
            s.cpu_freq = frequency;
            s.ram_quantity = js_min(or(s.ram_quantity, 1.0), limit);
        });
    });
    let pick_gpu = Callback::new(move |id: String| {
        let (sli, core, memory) = catalog.with_value(|c| match c.gpus.iter().find(|p| p.id == id) {
            Some(g) => (supports_sli(g), number_or(&g.base_core_clock_freq, 0.0), number_or(&g.base_mem_clock_freq, 0.0)),
            None => (false, 0.0, 0.0),
        });
        change(&|s| {
            s.gpu = Some(id.clone());
            if !sli {
                s.gpu_quantity = 1.0;
            }
            s.gpu_core_freq = core;
            s.gpu_mem_freq = memory;
        });
    });
    let pick_ram = Callback::new(move |id: String| {
        change(&|s| {
            s.ram = Some(id.clone());
            s.effective_ram_freq = None;
        });
    });

    let clear_cpu = Callback::new(move |()| {
        change(&|s| {
            s.cpu = None;
            s.cpu_freq = 0.0;
            s.effective_ram_freq = None;
        })
    });
    let clear_gpu = Callback::new(move |()| {
        change(&|s| {
            s.gpu = None;
            s.gpu_quantity = 1.0;
            s.gpu_core_freq = 0.0;
            s.gpu_mem_freq = 0.0;
        })
    });
    let clear_ram = Callback::new(move |()| {
        change(&|s| {
            s.ram = None;
            s.effective_ram_freq = None;
        })
    });

    view! {
        <div class="page-head"><h2 class="page-title">{move || tr("tab_calculator")}</h2></div>
        <div class="bench">
            <div>
                <ClashNotice names=clash/>
                <div class="slots numbered">
                    <div class="slot">
                        {card_header(icons::CPU, "cpu", count(cpus, total_cpus))}
                        <SearchableSelect options=cpus value=Signal::derive(move || state.with(|s| s.cpu.clone())) on_change=pick_cpu placeholder="select_cpu" on_clear=clear_cpu/>
                        {move || selected_cpu.get().map(|cpu| cpu_details(cpu, state))}
                    </div>

                    <div class="slot">
                        {card_header(icons::GPU, "gpu", count(gpus, total_gpus))}
                        <SearchableSelect options=gpus value=Signal::derive(move || state.with(|s| s.gpu.clone())) on_change=pick_gpu placeholder="select_gpu" on_clear=clear_gpu/>
                        {move || selected_gpu.get().map(|gpu| gpu_details(gpu, state))}
                    </div>

                    <div class="slot">
                        {card_header(icons::MEMORY_STICK, "ram", count(rams, total_rams))}
                        <SearchableSelect options=rams value=Signal::derive(move || state.with(|s| s.ram.clone())) on_change=pick_ram placeholder="select_ram" on_clear=clear_ram/>
                        {move || selected_ram.get().map(|ram| ram_details(ram, selected_cpu, state))}
                    </div>
                </div>
            </div>
            <aside class="xl:sticky xl:top-8">
                <ScoreCard scores=scores mode=mode
                    on_mode=Callback::new(move |m| state.update(|s| s.test_mode = m))
                    on_reset=Callback::new(move |()| state.set(CalculatorState::default()))/>
                <CinebenchCard score=cinebench_score/>
            </aside>
        </div>
    }
}

/// A number box that keeps its value within limits as it is typed.
fn bounded_input(
    min: f64,
    max: f64,
    step: &'static str,
    value: impl Fn() -> f64 + Copy + Send + Sync + 'static,
    set: impl Fn(f64) + 'static,
    class: &'static str,
    label: &'static str,
) -> impl IntoView {
    view! {
        <input type="number" min=num_str(min) max=num_str(max) step=step
            prop:value=move || num_str(value())
            on:input=move |e| {
                let text = event_target_value(&e);
                set(if text.is_empty() { min } else { js_min(js_max(parse_number(&text), min), max) });
                // Show the limited value even if it is the same as before.
                if let Some(input) = event_input(&e) {
                    input.set_value(&num_str(value()));
                }
            }
            class=class
            aria-label=move || tr(label)
        />
    }
}

fn mhz_suffix() -> impl IntoView {
    view! { <span class="absolute right-2 top-1/2 -translate-y-1/2 note pointer-events-none select-none">{move || tr("mhz")}</span> }
}

fn cpu_details(cpu: Cpu, state: RwSignal<CalculatorState>) -> impl IntoView {
    let base = number_or(&cpu.frequency, 0.0);
    let max = number_or(&cpu.max_freq, 0.0);
    let overclock = (cpu.can_overclock.truthy() && !(max <= base)).then(|| {
        let current = move || state.with(|s| or(s.cpu_freq, base));
        let step = move |by: f64| {
            state.update(|s| {
                let v = or(s.cpu_freq, base) + by;
                s.cpu_freq = if by < 0.0 { js_max(base, v) } else { js_min(max, v) };
            })
        };
        let button = "btn btn-sm";
        view! {
            <div class="pt-2 border-t border-line space-y-2">
                <div class="flex flex-wrap justify-between items-center gap-2">
                    <span class="text-dim">{move || tr("cpu_frequency")}</span>
                    <div class="flex items-center gap-1.5">
                        <button type="button" on:click=move |_| step(-25.0) class=button aria-label=move || tr("cpu_oc_decrease")>"−25"</button>
                        <div class="relative">
                            {bounded_input(base, max, "25", current, move |v| state.update(|s| s.cpu_freq = v),
                                "field-sm w-24",
                                "cpu_frequency")}
                            {mhz_suffix()}
                        </div>
                        <button type="button" on:click=move |_| step(25.0) class=button aria-label=move || tr("cpu_oc_increase")>"+25"</button>
                    </div>
                </div>
                <button type="button" on:click=move |_| state.update(|s| s.cpu_freq = 0.0)
                    class="btn btn-sm w-full text-xs" aria-pressed=move || (!state.with(|s| truthy(s.cpu_freq))).to_string()
                >{move || tr("default")}</button>
                <div class="flex justify-between note">
                    <span dir="auto">{move || format!("{} {}", num_str(base), tr("mhz"))}</span><span dir="auto">{move || format!("{} {}", num_str(max), tr("mhz"))}</span>
                </div>
            </div>
        }
    });
    let cores = cpu.cores.text();
    view! {
        <div class="inset">
            {row("cores", move || cores.clone())}
            {row("frequency", mhz(cpu.frequency.text()))}
            {overclock}
            {cpu.can_overclock.truthy().then(|| view! { <div class="text-good font-medium text-xs">{move || tr("overclockable")}</div> })}
        </div>
    }
}

fn gpu_details(gpu: Gpu, state: RwSignal<CalculatorState>) -> impl IntoView {
    let sli = supports_sli(&gpu);
    let vram = gpu.vram_gb.text();
    let watts = gpu.wattage.num();

    let quantity_button = move |n: f64, label: &'static str| {
        view! {
            <button type="button" on:click=move |_| state.update(|s| s.gpu_quantity = n)
                class="seg-item" aria-pressed=move || state.with(|s| s.gpu_quantity == n).to_string()
            >{label}</button>
        }
    };

    // `oc_score && base && max && max > base`, where a plain 0 would be shown as "0".
    let chain = [&gpu.base_core_clock_freq, &gpu.gpu_max_clock];
    let stray_zero = chain.into_iter().find(|v| !v.truthy()).is_some_and(|v| *v == Js::Num(0.0));
    let adjustable = chain.into_iter().all(Js::truthy) && gpu.gpu_max_clock.num() > gpu.base_core_clock_freq.num();

    let clock = |label: &'static str, base: &Js, max: &Js, get: fn(&CalculatorState) -> f64, set: fn(&mut CalculatorState, f64)| {
        let base_value = base.opt();
        let base_text = base.text();
        let max_text = max.text();
        let fallback = base.num_or(0.0);
        let shown = {
            let base_text = base_text.clone();
            move || {
                let v = state.with(get);
                format!("{} {}", if truthy(v) { num_str(v) } else { base_text.clone() }, tr("mhz"))
            }
        };
        view! {
            <div class="flex justify-between items-center">
                <span class="text-dim">{move || tr(label)}</span>
                <span class="font-medium" dir="auto">{shown}</span>
            </div>
            <Slider min=base_value max=max.opt() value=Signal::derive(move || or(state.with(get), fallback))
                on_change=Callback::new(move |v| state.update(|s| set(s, v)))
                class="w-full cursor-pointer"/>
            <div class="flex justify-between note">
                <span dir="auto">{mhz(base_text)}</span><span dir="auto">{mhz(max_text)}</span>
            </div>
        }
    };
    let sliders = adjustable.then(|| {
        view! {
            <div class="pt-2 border-t border-line space-y-2">
                {clock("core_clock", &gpu.base_core_clock_freq, &gpu.gpu_max_clock, |s| s.gpu_core_freq, |s, v| s.gpu_core_freq = v)}
                {clock("mem_clock", &gpu.base_mem_clock_freq, &gpu.gpu_max_mem_clock, |s| s.gpu_mem_freq, |s, v| s.gpu_mem_freq = v)}
            </div>
        }
    });

    view! {
        <div class="inset">
            {row("vram", move || format!("{vram} {}", tr("gb")))}
            {row("tdp", move || {
                let total = watts * if sli && state.with(|s| s.gpu_quantity == 2.0) { 2.0 } else { 1.0 };
                format!("{} {}", num_str(total), tr("w"))
            })}
            {sli.then(|| view! {
                <div class="flex items-center justify-between pt-2 border-t border-line">
                    <span class="flex items-center gap-2 text-dim">
                        <span class="badge bg-surface">"SLI"</span>
                        {move || tr("gpu_qty")}
                    </span>
                    <div class="seg">
                        {quantity_button(1.0, "1x")}
                        {quantity_button(2.0, "2x")}
                    </div>
                </div>
            })}
            {stray_zero.then_some("0")}
            {sliders}
        </div>
    }
}

fn ram_details(ram: Ram, selected_cpu: Memo<Option<Cpu>>, state: RwSignal<CalculatorState>) -> impl IntoView {
    let size = ram.total_size_gb.clone();
    let rated = ram.frequency.text();
    let quantity_button = "btn btn-sm";
    let total = {
        let size = size.clone();
        move || {
            let q = state.with(|s| s.ram_quantity);
            format!("{} {} ({}×{}GB)", num_str(size.num() * q), tr("gb"), num_str(q), size.text())
        }
    };

    // The CPU's memory limit decides the BIOS box, so it is rebuilt with the CPU.
    let bios = move || {
        let xmp = ram.frequency.num();
        let default = selected_cpu.get().map_or(xmp, |c| default_ram_speed(&c, &ram, None));
        let max = number_or(&ram.max_speed, xmp);
        let current = move || state.with(|s| s.effective_ram_freq.unwrap_or(default));
        let custom = move || state.with(|s| s.effective_ram_freq.is_some());
        let set = move |v: Option<f64>| state.update(|s| s.effective_ram_freq = v);
        view! {
            <div class="flex flex-wrap justify-between items-center gap-2">
                <span class="text-dim">{move || tr("frequency_bios")}</span>
                <div class="relative">
                    {bounded_input(default, max, "100", current, move |v| set(Some(v)),
                        "field-sm w-24",
                        "frequency_bios")}
                    {mhz_suffix()}
                </div>
            </div>
            <div class="seg">
                <button type="button" on:click=move |_| set(None) class="seg-item" aria-pressed=move || (!custom() && current() == default).to_string()>{move || tr("default")}</button>
                <button type="button" on:click=move |_| set(Some(xmp)) class="seg-item" aria-pressed=move || (custom() && current() == xmp).to_string()>{move || tr("xmp")}</button>
            </div>
            {move || (custom() && current() != xmp).then(|| view! {
                <div class="text-xs text-warn">
                    {move || tr_args("xmp_disabled", &[&num_str(current()), &num_str(xmp)])}
                </div>
            })}
            {move || (!custom() && xmp > default).then(|| view! {
                <div class="note">
                    {move || tr_args("capped", &[&num_str(default), &num_str(xmp)])}
                </div>
            })}
        }
    };

    view! {
        <div class="flex items-center gap-3 mb-3">
            <span class="text-sm text-dim">{move || tr("qty")}</span>
            <button type="button" on:click=move |_| state.update(|s| s.ram_quantity = js_max(1.0, or(s.ram_quantity, 1.0) - 1.0))
                class=quantity_button aria-label=move || tr("decrease")>"−"</button>
            <span class="w-6 text-center font-medium">{move || num_str(state.with(|s| or(s.ram_quantity, 1.0)))}</span>
            <button type="button" on:click=move |_| {
                let limit = selected_cpu.with_untracked(|c| max_ram_quantity(c.as_ref()));
                state.update(|s| s.ram_quantity = js_min(limit, or(s.ram_quantity, 1.0) + 1.0));
            } class=quantity_button aria-label=move || tr("increase")>"+"</button>
        </div>
        <div class="inset">
            {row("total", total)}
            {row("frequency_rated", mhz(rated))}
            {bios}
        </div>
    }
}
