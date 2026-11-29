//! Cinebench in PCBS2, as the game's code computes it. No graphics card and no
//! memory channels are involved.
use crate::extra;
use crate::types::{Cpu, Ram};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cinebench {
    pub multi: f64,
    pub single: f64,
}

/// Which score a search aims for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    ThreeDMark,
    Multi,
    Single,
}

impl Target {
    pub fn parse(s: &str) -> Self {
        match s {
            "cb_multi" => Self::Multi,
            "cb_single" => Self::Single,
            _ => Self::ThreeDMark,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ThreeDMark => "3dmark",
            Self::Multi => "cb_multi",
            Self::Single => "cb_single",
        }
    }
}

impl Cinebench {
    /// The targeted score; multi-core unless single-core is asked for.
    pub fn of(self, target: Target) -> f64 {
        if target == Target::Single {
            self.single
        } else {
            self.multi
        }
    }
}

/// The stick's factory CL at its rated speed, otherwise what the game sets by itself.
fn cas_latency(ram: &Ram, ram_mhz: f64) -> f64 {
    let factory = extra::ram_timings(&ram.id).and_then(|t| t.split('-').next()?.parse::<f64>().ok());
    match factory {
        Some(cl) if ram.frequency.num() == ram_mhz => cl,
        _ => (ram_mhz * 0.003239 + 5.038).round(),
    }
}

/// `None` without game data for the CPU, or without a speed.
pub fn score(cpu: &Cpu, ram: &Ram, cpu_mhz: f64, ram_mhz: f64) -> Option<Cinebench> {
    if !(cpu_mhz > 0.0 && ram_mhz > 0.0) {
        return None;
    }
    let (slope, single_penalty) = extra::cinebench(&cpu.id)?;
    // The game computes in single precision.
    let base = cpu_mhz as f32 * slope as f32;
    let latency_ns = cas_latency(ram, ram_mhz) as f32 * 2000.0 / ram_mhz as f32;
    let latency_bonus = 0.05 - latency_ns * (0.05 / (60.0 / 1066.5 * 1000.0));
    let timed = base.max(0.0) * latency_bonus + base.max(0.0);
    let frequency_bonus = 0.15 / 7000.0 * ram_mhz as f32;
    let multi = (timed * frequency_bonus + timed).trunc();
    let single = (multi - single_penalty as f32 * multi).trunc();
    Some(Cinebench {
        multi: f64::from(multi),
        single: f64::from(single),
    })
}

/// What the searches use: the highest clock when overclocking an unlocked CPU, and the
/// memory at the speed the CPU runs it by default.
pub fn estimate(cpu: &Cpu, ram: &Ram, cpu_oc: bool) -> Option<Cinebench> {
    let mhz = if cpu_oc && cpu.can_overclock.truthy() && cpu.max_freq.truthy() {
        &cpu.max_freq
    } else {
        &cpu.frequency
    }
    .num();
    score(cpu, ram, mhz, crate::scoring::default_ram_speed(cpu, ram, None))
}
