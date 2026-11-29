//! The Simple view: the highest settings that stay stable and under the heat limit.
use super::rules::*;
use crate::cinebench::{self, Cinebench};
use crate::extra::{is_open_bench, ram_timings};
use crate::scoring::{calc_cpu_score, calc_gpu_score, combine};
use crate::types::*;

/// Simple keeps predictions this far under the thermal limit.
const MARGIN: f64 = 1.0;

pub struct Rig<'a> {
    pub mode: Mode,
    pub cpu: &'a Cpu,
    pub gpu: &'a Gpu,
    pub ram: &'a Ram,
    pub sticks: f64,
    pub motherboard: &'a Motherboard,
    pub cooler: &'a Cooler,
    pub psu: &'a Psu,
    pub storage: &'a StorageDrive,
    pub case: &'a Case,
}

/// What stopped a setting from going higher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Voltage,
    Temperature,
    Board,
    NotOverclockable,
    TooHotAtStock,
    /// Held back by what the player reported.
    Tested,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuSetting {
    pub mhz: f64,
    pub voltage: f64,
    pub temp: f64,
    pub limit: Limit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuSetting {
    pub core: f64,
    pub mem: f64,
    pub voltage: f64,
    pub temp: f64,
    pub limit: Limit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RamSetting {
    pub mhz: f64,
    /// The XMP speed; above `mhz` when the board holds it back.
    pub rated: f64,
    pub voltage: f64,
    pub timings: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub cpu: Option<CpuSetting>,
    pub gpu: Option<GpuSetting>,
    pub ram: RamSetting,
    pub watts: f64,
    pub psu_watts: f64,
    pub low_headroom: bool,
    pub checked: bool,
}

fn cpu_at(spec: &CpuSpec, mhz: f64, lottery: f64, cooler_factor: f64, temp_offset: f64, limit: Limit) -> CpuSetting {
    CpuSetting {
        mhz,
        voltage: cpu_voltage(spec, mhz, lottery),
        temp: cpu_temp(spec, mhz, lottery, cooler_factor) + temp_offset,
        limit,
    }
}

/// `ceiling` caps the clock; `temp_offset` is added to every predicted temperature.
pub fn cpu_best(spec: &CpuSpec, lottery: f64, cooler_factor: f64, ceiling: f64, temp_offset: f64) -> CpuSetting {
    let hot = spec.limit - MARGIN;
    let stock = cpu_at(spec, spec.base, lottery, cooler_factor, temp_offset, Limit::Voltage);
    if !spec.can_overclock {
        return CpuSetting {
            limit: Limit::NotOverclockable,
            ..stock
        };
    }
    if stock.temp > hot {
        return CpuSetting {
            limit: Limit::TooHotAtStock,
            ..stock
        };
    }
    let mut best = stock;
    loop {
        let mhz = best.mhz + spec.step_mhz;
        if cpu_x(spec, mhz, lottery) > 1.0 {
            return CpuSetting { limit: Limit::Voltage, ..best };
        }
        let next = cpu_at(spec, mhz, lottery, cooler_factor, temp_offset, Limit::Voltage);
        if next.temp > hot {
            return CpuSetting {
                limit: Limit::Temperature,
                ..best
            };
        }
        // A ceiling only ever comes from a report.
        if mhz > ceiling {
            return CpuSetting { limit: Limit::Tested, ..best };
        }
        best = next;
    }
}

pub fn gpu_best(spec: &GpuSpec, lottery: f64, ceiling: f64, temp_offset: f64) -> GpuSetting {
    let at = |step: u32| {
        let p = f64::from(step) / 1000.0;
        let clock = |base: f64, max: f64| (base + p * (max * lottery + 1.0 - base) + 1e-9).floor();
        let (core, mem) = (clock(spec.base_core, spec.max_core), clock(spec.base_mem, spec.max_mem));
        let temp = gpu_temp(gpu_factor(spec, core, mem, lottery)) + temp_offset;
        GpuSetting {
            core,
            mem,
            voltage: gpu_voltage(spec, core, mem, lottery),
            temp,
            limit: Limit::Temperature,
        }
    };
    let cool = |s: &GpuSetting| s.temp <= GPU_LIMIT - MARGIN;
    let fits = |step: &u32| {
        let s = at(*step);
        cool(&s) && s.core <= ceiling
    };
    let Some(step) = (0..=1000).rev().find(fits) else {
        // Nothing fits: either stock runs too hot, or the reports cap it below stock.
        let stock = at(0);
        return GpuSetting {
            limit: if cool(&stock) { Limit::Tested } else { Limit::TooHotAtStock },
            ..stock
        };
    };
    let best = at(step);
    if step == 1000 {
        return GpuSetting { limit: Limit::Voltage, ..best };
    }
    let next = at(step + 1);
    GpuSetting {
        limit: if cool(&next) { Limit::Tested } else { Limit::Temperature },
        ..best
    }
}

fn is_water(cooler: &Cooler) -> bool {
    cooler.kind.text() == "Water Cooling"
}

/// The cooling factor, if the cooler's airflow is known.
pub fn rig_cooler_factor(cooler: &Cooler) -> Option<f64> {
    let air_flow = cooler.air_flow.num();
    (air_flow > 0.0).then(|| cooler_factor(air_flow, is_water(cooler)))
}

pub fn rig_cpu(rig: &Rig) -> Option<(CpuSpec, f64)> {
    Some((CpuSpec::from_part(rig.cpu)?, rig_cooler_factor(rig.cooler)?))
}

fn ram_setting(rig: &Rig) -> RamSetting {
    let rated = rig.ram.frequency.num_or(0.0);
    let board = rig.motherboard.max_memory_speed.num_or(rated);
    RamSetting {
        mhz: rated.min(board),
        rated,
        voltage: rig.ram.voltage.num_or(0.0),
        timings: ram_timings(&rig.ram.id).unwrap_or(""),
    }
}

/// Estimated draw with the CPU at `cpu_mhz` and the GPU at `gpu_factor`.
pub fn power(rig: &Rig, cpu_mhz: f64, gpu_factor: f64, lottery: f64) -> f64 {
    let cpu = match CpuSpec::from_part(rig.cpu) {
        Some(spec) if cpu_mhz > 0.0 => cpu_power(&spec, cpu_mhz, lottery),
        _ => rig.cpu.wattage.num_or(0.0),
    };
    let gpu = GpuSpec::from_part(rig.gpu).map_or_else(|| rig.gpu.wattage.num_or(0.0), |spec| gpu_power(&spec, gpu_factor));
    // Each RAM entry is one stick, so its total size is the stick size.
    cpu + gpu
        + board_power(&rig.motherboard.motherboard_size.text())
        + ram_power(rig.ram.total_size_gb.num_or(0.0), rig.sticks)
        + storage_power(&rig.storage.kind.text())
}

/// CPU plus graphics watts, each overclocked to its listed maximum when asked, on the
/// weakest chip. The game shuts the PC down when the supply is smaller than the draw.
pub fn processor_watts(cpu: &Cpu, gpu: &Gpu, gpu_qty: f64, cpu_oc: bool, gpu_oc: bool) -> f64 {
    let lottery = Mode::Career.worst_lottery();
    let cpu_watts = CpuSpec::from_part(cpu)
        .filter(|s| cpu_oc && s.can_overclock)
        .map_or_else(|| cpu.wattage.num_or(0.0), |s| cpu_power(&s, s.max, lottery));
    let gpu_watts = GpuSpec::from_part(gpu)
        .filter(|_| gpu_oc)
        .map_or_else(|| gpu.wattage.num_or(0.0), |s| gpu_power(&s, gpu_factor(&s, s.max_core, s.max_mem, lottery)));
    (cpu_watts + gpu_watts * gpu_qty).round()
}

/// Time Spy and Cinebench with one card. A clock of 0 means stock.
pub fn scores(rig: &Rig, cpu_mhz: f64, gpu_core: f64, gpu_mem: f64) -> (Score, Option<Cinebench>) {
    let cpu_mhz = if cpu_mhz > 0.0 { cpu_mhz } else { rig.cpu.frequency.num_or(0.0) };
    let ram_mhz = ram_setting(rig).mhz;
    let cpu = calc_cpu_score(rig.cpu, rig.ram, rig.sticks, Some(cpu_mhz), Some(ram_mhz));
    let gpu = calc_gpu_score(rig.gpu, Some(gpu_core), Some(gpu_mem), None);
    (combine(cpu, gpu), cinebench::score(rig.cpu, rig.ram, cpu_mhz, ram_mhz))
}

pub fn preset(rig: &Rig) -> Preset {
    let lottery = rig.mode.worst_lottery();
    let locked_board = !rig.motherboard.can_overclock.truthy();
    let cpu_spec = rig_cpu(rig);
    let cpu = cpu_spec.map(|(spec, cooling)| {
        let best = cpu_best(&spec, lottery, cooling, if locked_board { spec.base } else { f64::INFINITY }, 0.0);
        // On a locked board it stays at stock, whatever else would have stopped it first.
        if locked_board && !matches!(best.limit, Limit::NotOverclockable | Limit::TooHotAtStock) {
            CpuSetting { limit: Limit::Board, ..best }
        } else {
            best
        }
    });
    let gpu_spec = GpuSpec::from_part(rig.gpu);
    let gpu = gpu_spec.map(|spec| gpu_best(&spec, lottery, f64::INFINITY, 0.0));

    // A part with no prediction counts at its rated watts.
    let cpu_mhz = cpu.map_or(0.0, |c| c.mhz);
    let factor = match (gpu_spec, gpu) {
        (Some(spec), Some(g)) => gpu_factor(&spec, g.core, g.mem, lottery),
        _ => 0.0,
    };
    let watts = power(rig, cpu_mhz, factor, lottery);
    let psu_watts = rig.psu.wattage.num_or(0.0);

    Preset {
        cpu,
        gpu,
        ram: ram_setting(rig),
        watts,
        psu_watts,
        low_headroom: watts > psu_watts * 0.9,
        checked: rig.mode == Mode::FreeBuild && !is_water(rig.cooler) && is_open_bench(&rig.case.id),
    }
}
