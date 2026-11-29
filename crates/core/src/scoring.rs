//! Scores as the game computes them, in single precision.
use crate::extra::{self, CpuMemory};
use crate::js::{js_min, or};
use crate::rules::supports_sli;
use crate::types::{Cpu, Gpu, Motherboard, Ram, Rank, Score, TestMode};

/// The game's Time Spy CPU score per frame of its CPU test.
const CPU_SCALE: f32 = 298.0;
/// Time Spy Extreme CPU score for a CPU without its own coefficients.
const TSE_CPU_FALLBACK: f32 = 0.46;
const TSE_CPU_DIVISOR: f32 = 350_000.0;
/// Graphics score: this times the harmonic mean of the two graphics tests.
const GRAPHICS_SCALE: f32 = 328.0;
const TSE_GPU_DIVISOR: f32 = 2.0653;
const PR_SCALE: i32 = 216;
const PR_BONUS: f32 = 0.07;
const PR_TWO_CARDS: f32 = 1.96;
/// The game never shows a Time Spy score below this.
const MIN_SCORE: f32 = 100.0;

/// `x && x > 0 ? x : fallback`
fn given(x: Option<f64>, fallback: f64) -> f64 {
    match x {
        Some(v) if v > 0.0 => v,
        _ => fallback,
    }
}

/// The CPU's figures for the memory generation of `ram`.
fn cpu_memory(cpu: &Cpu, ram: &Ram) -> CpuMemory {
    let known = extra::cpu_memory(&cpu.id);
    let kind = extra::ram_ddr(&ram.id);
    if let Some(found) = known.iter().find(|m| kind.is_some() && m.ddr == kind).or(known.first()) {
        return *found;
    }
    let four = |a: &crate::js::Js, b: &crate::js::Js, c: &crate::js::Js, d: &crate::js::Js| [a, b, c, d].map(|v| v.num_or(0.0));
    let tsx = four(
        &cpu.coreclockmultiplier_tsx,
        &cpu.memchannelsmultiplier_tsx,
        &cpu.memclockmultiplier_tsx,
        &cpu.finaladjustment_tsx,
    );
    CpuMemory {
        ddr: None,
        default_speed: cpu.default_memory_speed.num_or(0.0),
        ts: four(
            &cpu.coreclockmultiplier,
            &cpu.memchannelsmultiplier,
            &cpu.memclockmultiplier,
            &cpu.finaladjustment,
        ),
        tsx: (tsx[0] != 0.0).then_some(tsx),
    }
}

/// The speed memory runs at with XMP off: the slowest of the stick, the CPU's default
/// and, when a board is picked, the board's default.
// shortcut: not rounded down to the board's speed list; add it if a board lacks a CPU default.
pub fn default_ram_speed(cpu: &Cpu, ram: &Ram, board: Option<&Motherboard>) -> f64 {
    let rated = ram.frequency.num();
    let limits = [cpu_memory(cpu, ram).default_speed, board.map_or(0.0, |b| b.default_memory_speed.num_or(0.0))];
    limits.into_iter().filter(|&l| l > 0.0).fold(rated, js_min)
}

fn channels(cpu: &Cpu, ram_qty: f64) -> f64 {
    ram_qty.max(1.0).min(cpu.max_memory_channels.num_or(2.0))
}

fn whole(score: f32) -> f64 {
    f64::from(score.trunc())
}

fn cpu_fps([core, channel, memory, adjustment]: [f64; 4], mhz: f64, channels: f64, ram_mhz: f64) -> f32 {
    core as f32 * mhz as f32 + channel as f32 * channels as f32 + memory as f32 * ram_mhz as f32 + adjustment as f32
}

/// Port Royal and Speedway have no CPU score. A CPU without figures scores 0.
pub fn calc_cpu_score_benchmark(cpu: &Cpu, ram: &Ram, ram_qty: f64, mode: TestMode, cpu_freq: Option<f64>, effective: Option<f64>) -> f64 {
    if matches!(mode, TestMode::PortRoyal | TestMode::Speedway) {
        return 0.0;
    }
    let figures = cpu_memory(cpu, ram);
    if figures.ts == [0.0; 4] {
        return 0.0;
    }
    let stock = cpu.frequency.num_or(0.0);
    let ram_mhz = or(effective.unwrap_or_else(|| default_ram_speed(cpu, ram, None)), 0.0);
    let channels = channels(cpu, ram_qty);
    let fps = |four, mhz| cpu_fps(four, mhz, channels, ram_mhz);
    let time_spy = fps(figures.ts, given(cpu_freq, stock)) * CPU_SCALE;
    let score = match (mode, figures.tsx) {
        // The game works this test out at the stock clock, so overclocking does not show.
        (TestMode::TimespyExtreme, Some(four)) => TSE_CPU_DIVISOR / fps(four, stock),
        (TestMode::TimespyExtreme, None) => time_spy * TSE_CPU_FALLBACK,
        _ => time_spy,
    };
    if score.is_finite() {
        whole(score.max(MIN_SCORE))
    } else {
        0.0
    }
}

pub fn calc_cpu_score(cpu: &Cpu, ram: &Ram, ram_qty: f64, cpu_freq: Option<f64>, effective: Option<f64>) -> f64 {
    calc_cpu_score_benchmark(cpu, ram, ram_qty, TestMode::Standard, cpu_freq, effective)
}

/// The GPU alone for Port Royal and Speedway, which have no CPU score.
pub fn calc_total_score(cpu: f64, gpu: f64) -> f64 {
    if cpu <= 0.0 {
        return if gpu > 0.0 { gpu } else { 0.0 };
    }
    if gpu <= 0.0 {
        return cpu;
    }
    whole(1.0 / (0.15 / cpu as f32 + 0.85 / gpu as f32))
}

/// 0 for a test the card cannot run, or one it has no figures for.
pub fn calc_gpu_score_benchmark(gpu: &Gpu, mode: TestMode, core_freq: Option<f64>, mem_freq: Option<f64>, quantity: Option<f64>) -> f64 {
    let core = or(given(core_freq, gpu.base_core_clock_freq.num()), 0.0) as f32;
    let mem = or(given(mem_freq, gpu.base_mem_clock_freq.num()), 0.0) as f32;
    let two = quantity.is_some_and(|q| q > 1.0) && supports_sli(gpu);
    let line = |c: &crate::js::Js, m: &crate::js::Js, a: &crate::js::Js| c.num_or(0.0) as f32 * core + m.num_or(0.0) as f32 * mem + a.num_or(0.0) as f32;
    // The two graphics tests of Time Spy, combined.
    let graphics = || {
        let (first, second) = if two {
            (
                line(
                    &gpu.gt1_dual_core_clock_multiplier,
                    &gpu.gt1_dual_mem_clock_multiplier,
                    &gpu.gt1_dual_benchmark_adjustment,
                ),
                line(
                    &gpu.gt2_dual_core_clock_multiplier,
                    &gpu.gt2_dual_mem_clock_multiplier,
                    &gpu.gt2_dual_benchmark_adjustment,
                ),
            )
        } else {
            (
                line(
                    &gpu.gt1_single_core_clock_multiplier,
                    &gpu.gt1_single_mem_clock_multiplier,
                    &gpu.gt1_single_benchmark_adjustment,
                ),
                line(
                    &gpu.gt2_single_core_clock_multiplier,
                    &gpu.gt2_single_mem_clock_multiplier,
                    &gpu.gt2_single_benchmark_adjustment,
                ),
            )
        };
        (first > 0.0 && second > 0.0).then(|| GRAPHICS_SCALE / (1.0 / second + 1.0 / first))
    };
    match mode {
        TestMode::Standard => graphics().map_or(0.0, |s| whole(s.max(MIN_SCORE))),
        TestMode::TimespyExtreme => {
            if gpu.allow_timespy_extreme.is_false() {
                return 0.0;
            }
            let adjustment = gpu.tse_adjustment.num_or(1.0) as f32;
            graphics().map_or(0.0, |s| whole((s / TSE_GPU_DIVISOR).max(MIN_SCORE).trunc() * adjustment))
        }
        TestMode::PortRoyal => {
            if gpu.allow_port_royal.is_false() {
                return 0.0;
            }
            let fps = line(
                &gpu.pr_single_core_clock_multiplier,
                &gpu.pr_single_mem_clock_multiplier,
                &gpu.pr_single_benchmark_adjustment,
            );
            let fps = if two { fps * PR_TWO_CARDS } else { fps };
            let score = (fps.max(0.0) as i32 * PR_SCALE) as f32;
            whole(score * PR_BONUS + score)
        }
        // A second card adds nothing here.
        TestMode::Speedway => {
            if gpu.allow_speedway.is_false() {
                return 0.0;
            }
            whole(
                (line(
                    &gpu.speedway_core_clock_coefficient,
                    &gpu.speedway_memory_clock_coefficient,
                    &gpu.speedway_constant,
                ) * 100.0)
                    .max(0.0),
            )
        }
    }
}

pub fn calc_gpu_score(gpu: &Gpu, core_freq: Option<f64>, mem_freq: Option<f64>, quantity: Option<f64>) -> f64 {
    calc_gpu_score_benchmark(gpu, TestMode::Standard, core_freq, mem_freq, quantity)
}

pub fn get_rank(total: f64) -> Rank {
    TIERS.iter().rev().find(|(from, _)| total >= *from).map_or(Rank::Budget, |&(_, rank)| rank)
}

/// The total score each rank starts at, lowest first.
pub const TIERS: [(f64, Rank); 5] = [
    (0.0, Rank::Budget),
    (8000.0, Rank::Average),
    (15000.0, Rank::Good),
    (20000.0, Rank::Performance),
    (30000.0, Rank::Elite),
];

/// The CPU half of an estimate; it does not depend on the GPU.
pub fn estimate_cpu_score(cpu: &Cpu, ram: &Ram, ram_qty: f64, cpu_oc: bool, mode: TestMode) -> f64 {
    let cpu_freq = if cpu_oc && cpu.can_overclock.truthy() && cpu.max_freq.truthy() {
        &cpu.max_freq
    } else {
        &cpu.frequency
    }
    .opt();
    calc_cpu_score_benchmark(cpu, ram, ram_qty, mode, cpu_freq.filter(|_| cpu_oc), None)
}

/// The GPU half of an estimate; it does not depend on the CPU or RAM.
pub fn estimate_gpu_score(gpu: &Gpu, gpu_qty: f64, gpu_oc: bool, mode: TestMode) -> f64 {
    let core = if gpu_oc { gpu.gpu_max_clock.opt() } else { None };
    let mem = if gpu_oc { gpu.gpu_max_mem_clock.opt() } else { None };
    calc_gpu_score_benchmark(gpu, mode, core, mem, Some(gpu_qty))
}

pub fn combine(cpu: f64, gpu: f64) -> Score {
    let total = calc_total_score(cpu, gpu);
    Score {
        cpu,
        gpu,
        total,
        rank: get_rank(total),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn estimate_build_score(cpu: &Cpu, gpu: &Gpu, ram: &Ram, ram_qty: f64, gpu_qty: f64, cpu_oc: bool, gpu_oc: bool, mode: Option<TestMode>) -> Score {
    let mode = mode.unwrap_or_default();
    combine(
        estimate_cpu_score(cpu, ram, ram_qty, cpu_oc, mode),
        estimate_gpu_score(gpu, gpu_qty, gpu_oc, mode),
    )
}
