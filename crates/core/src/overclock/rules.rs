//! Stability, temperature and power as the game computes them.
use crate::extra::cpu_extra;
use crate::types::{Cpu, Gpu};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    FreeBuild,
    Career,
}

impl Mode {
    /// The weakest chip lottery value a part can have.
    pub fn worst_lottery(self) -> f64 {
        match self {
            Self::FreeBuild => 1.1,
            Self::Career => 1.0,
        }
    }
    pub fn best_lottery(self) -> f64 {
        match self {
            Self::FreeBuild => 1.1,
            Self::Career => 1.081,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuSpec {
    pub base: f64,
    pub max: f64,
    pub voltage: f64,
    pub max_voltage: f64,
    pub step_mhz: f64,
    pub watts: f64,
    pub dies: f64,
    pub limit: f64,
    pub can_overclock: bool,
}

/// All of them usable numbers above zero.
fn positive(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v > 0.0)
}

impl CpuSpec {
    pub fn from_part(cpu: &Cpu) -> Option<Self> {
        let extra = cpu_extra(&cpu.id)?;
        let spec = Self {
            base: cpu.frequency.num(),
            max: cpu.max_freq.num(),
            voltage: cpu.voltage.num(),
            max_voltage: extra.max_voltage,
            step_mhz: if extra.multiplier_step > 0.0 {
                (extra.multiplier_step * 100.0).max(1.0)
            } else {
                100.0
            },
            watts: cpu.wattage.num(),
            dies: extra.dies,
            limit: extra.thermal_limit,
            can_overclock: cpu.can_overclock.truthy(),
        };
        // The search climbs from base until past max, so a mod's clocks have to allow that.
        let reachable = spec.max + 1.0 > spec.base && spec.base.max(spec.max) <= 100_000.0;
        (reachable && positive(&[spec.base, spec.max, spec.voltage, spec.max_voltage, spec.watts, spec.dies, spec.limit])).then_some(spec)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuSpec {
    pub base_core: f64,
    pub base_mem: f64,
    pub max_core: f64,
    pub max_mem: f64,
    pub power_increase: f64,
    pub watts: f64,
}

impl GpuSpec {
    pub fn from_part(gpu: &Gpu) -> Option<Self> {
        let spec = Self {
            base_core: gpu.base_core_clock_freq.num(),
            base_mem: gpu.base_mem_clock_freq.num(),
            max_core: gpu.gpu_max_clock.num(),
            max_mem: gpu.gpu_max_mem_clock.num(),
            power_increase: gpu.gpu_power_increase.num(),
            watts: gpu.wattage.num(),
        };
        positive(&[spec.base_core, spec.base_mem, spec.max_core, spec.max_mem, spec.power_increase, spec.watts]).then_some(spec)
    }
}

/// Past the chip's maximum the demand rises three times as fast; below stock it barely falls.
pub fn curve(x: f64) -> f64 {
    if x > 1.0 {
        (x - 1.0) * 3.0 + 1.0
    } else if x < 0.0 {
        x * 0.1
    } else {
        x
    }
}

fn position(clock: f64, base: f64, max: f64, lottery: f64) -> f64 {
    (clock - base) / (max * lottery + 1.0 - base)
}

pub fn cpu_x(spec: &CpuSpec, mhz: f64, lottery: f64) -> f64 {
    position(mhz, spec.base, spec.max, lottery)
}

pub fn cpu_required_voltage(spec: &CpuSpec, mhz: f64, lottery: f64) -> f64 {
    spec.voltage + (spec.max_voltage - spec.voltage) * curve(cpu_x(spec, mhz, lottery))
}

/// The voltage to set: the game allows 0.05 V short. Never below stock.
pub fn cpu_voltage(spec: &CpuSpec, mhz: f64, lottery: f64) -> f64 {
    let lowest = cpu_required_voltage(spec, mhz, lottery) - 0.05;
    spec.voltage.max((lowest * 20.0 - 1e-9).ceil() / 20.0)
}

pub fn gpu_factor(spec: &GpuSpec, core: f64, mem: f64, lottery: f64) -> f64 {
    (curve(position(core, spec.base_core, spec.max_core, lottery)) + curve(position(mem, spec.base_mem, spec.max_mem, lottery))) / 2.0
}

/// The voltage slider, in whole percent.
pub fn gpu_voltage(spec: &GpuSpec, core: f64, mem: f64, lottery: f64) -> f64 {
    (100.0 + gpu_factor(spec, core, mem, lottery) * spec.power_increase - 1e-9).ceil().max(100.0)
}

pub fn cooler_factor(air_flow: f64, water: bool) -> f64 {
    (0.45 + air_flow * 0.0007) * if water { 1.1 } else { 1.0 }
}

/// Open bench with no case fans.
const AIRFLOW: f64 = 1.4;
/// The cooler the game rates a CPU's thermal limit against leaves this much of the heat.
const REFERENCE: f64 = 0.445;
/// How far measured CPU temperatures sit above the formula.
const CPU_OFFSET: f64 = 0.6;
pub const GPU_LIMIT: f64 = 95.0;
const GPU_LOAD: f64 = 50.0;

/// Reference and overclocked temperature under the reference cooler.
fn cpu_heat(spec: &CpuSpec, mhz: f64, lottery: f64) -> (f64, f64) {
    let load = ((spec.watts - 10.0) * 1.25 + 25.0) * AIRFLOW / spec.dies;
    let reference = load * REFERENCE;
    (reference, reference + curve(cpu_x(spec, mhz, lottery)) * (spec.limit - reference))
}

pub fn cpu_temp(spec: &CpuSpec, mhz: f64, lottery: f64, cooler_factor: f64) -> f64 {
    cpu_heat(spec, mhz, lottery).1 / REFERENCE * (1.0 - cooler_factor) + CPU_OFFSET
}

pub fn gpu_temp(factor: f64) -> f64 {
    let load = GPU_LOAD * AIRFLOW;
    load + factor * (GPU_LIMIT - load)
}

pub fn cpu_power(spec: &CpuSpec, mhz: f64, lottery: f64) -> f64 {
    let (reference, hot) = cpu_heat(spec, mhz, lottery);
    spec.watts * hot / reference
}

pub fn gpu_power(spec: &GpuSpec, factor: f64) -> f64 {
    spec.watts * (GPU_LOAD + factor * (GPU_LIMIT - GPU_LOAD)) / GPU_LOAD
}

pub fn board_power(size: &str) -> f64 {
    match size {
        "Mini-ITX" => 30.0,
        "Micro-ATX" => 35.0,
        "E-ATX" => 50.0,
        _ => 40.0,
    }
}

pub fn ram_power(gb_per_stick: f64, sticks: f64) -> f64 {
    let each = match gb_per_stick as u32 {
        4 => 2.0,
        8 => 3.0,
        32 => 12.0,
        64 => 24.0,
        _ => 5.0,
    };
    each * sticks
}

pub fn storage_power(kind: &str) -> f64 {
    match kind {
        "HDD" => 7.5,
        "M2" | "M.2" => 5.1,
        _ => 3.1,
    }
}
