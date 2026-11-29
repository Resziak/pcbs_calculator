//! The Detailed view: narrow down one chip from pass, crash and temperature reports.
use super::preset::{cpu_best, gpu_best, CpuSetting, GpuSetting};
use super::rules::*;
use serde::{Deserialize, Serialize};

/// GPU clock step taken off after a failure, in MHz.
const GPU_STEP: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub clock: f64,
    /// Zero for a CPU.
    pub mem: f64,
    pub voltage: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tune {
    /// The chip's lottery value lies in `low..=high`.
    pub low: f64,
    pub high: f64,
    pub temp_offset: f64,
    pub ceiling: Option<f64>,
    pub best: Option<Trial>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Report {
    Passed,
    Crashed,
    TooHot(Option<f64>),
}

impl Tune {
    pub fn new(mode: Mode) -> Self {
        Self {
            low: mode.worst_lottery(),
            high: mode.best_lottery(),
            temp_offset: 0.0,
            ceiling: None,
            best: None,
        }
    }

    /// A saved state, or a fresh one if it is missing or does not make sense.
    pub fn load(text: Option<&str>, mode: Mode) -> Self {
        let fresh = Self::new(mode);
        let saved = text.and_then(|t| serde_json::from_str::<Self>(t).ok());
        saved
            .filter(|s| s.low >= fresh.low && s.high <= fresh.high && s.low <= s.high && s.temp_offset.is_finite())
            .unwrap_or(fresh)
    }

    /// The value the next suggestion assumes. Until something has passed it is the
    /// worst chip, which is what Simple shows; after that, the middle of the range.
    pub fn lottery(&self) -> f64 {
        if self.best.is_none() {
            self.low
        } else {
            (self.low + self.high) / 2.0
        }
    }

    fn limit(&self) -> f64 {
        self.ceiling.unwrap_or(f64::INFINITY)
    }

    /// The smallest lottery value in range at which a setting passes.
    fn needed(&self, passes: impl Fn(f64) -> bool) -> f64 {
        let (mut low, mut high) = (self.low, self.high);
        if passes(low) {
            return low;
        }
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if passes(middle) {
                high = middle;
            } else {
                low = middle;
            }
        }
        high
    }

    fn passed(&mut self, needed: f64, trial: Trial) {
        self.low = self.low.max(needed);
        if self.best.is_none_or(|b| trial.clock > b.clock) {
            self.best = Some(trial);
        }
    }

    fn crashed(&mut self, needed: f64) {
        if needed > self.low {
            self.high = self.high.min(needed);
        }
    }

    /// Caps the clock, and learns from a reported temperature above the prediction.
    fn too_hot(&mut self, seen: Option<f64>, predicted: f64, below: f64) {
        if let Some(t) = seen.filter(|t| (20.0..=120.0).contains(t) && *t > predicted) {
            self.temp_offset += t - predicted;
        }
        self.ceiling = Some(below);
    }
}

pub fn next_cpu(tune: &Tune, spec: &CpuSpec, cooler_factor: f64) -> CpuSetting {
    cpu_best(spec, tune.lottery(), cooler_factor, tune.limit(), tune.temp_offset)
}

pub fn next_gpu(tune: &Tune, spec: &GpuSpec) -> GpuSetting {
    gpu_best(spec, tune.lottery(), tune.limit(), tune.temp_offset)
}

pub fn report_cpu(tune: &mut Tune, spec: &CpuSpec, cooler_factor: f64, tried: &CpuSetting, report: Report) {
    let needed = tune.needed(|l| tried.voltage + 0.05 >= cpu_required_voltage(spec, tried.mhz, l));
    let below = tried.mhz - spec.step_mhz;
    match report {
        Report::Passed => tune.passed(
            needed,
            Trial {
                clock: tried.mhz,
                mem: 0.0,
                voltage: tried.voltage,
            },
        ),
        Report::Crashed => {
            tune.crashed(needed);
            let next = next_cpu(tune, spec, cooler_factor);
            // A narrower range alone may suggest the same thing again.
            if (next.mhz, next.voltage) == (tried.mhz, tried.voltage) {
                tune.ceiling = Some(below);
            }
        }
        Report::TooHot(seen) => tune.too_hot(seen, tried.temp, below),
    }
}

pub fn report_gpu(tune: &mut Tune, spec: &GpuSpec, tried: &GpuSetting, report: Report) {
    let needed = tune.needed(|l| tried.voltage >= gpu_voltage(spec, tried.core, tried.mem, l));
    let below = tried.core - GPU_STEP;
    match report {
        Report::Passed => tune.passed(
            needed,
            Trial {
                clock: tried.core,
                mem: tried.mem,
                voltage: tried.voltage,
            },
        ),
        Report::Crashed => {
            tune.crashed(needed);
            let next = next_gpu(tune, spec);
            if (next.core, next.mem, next.voltage) == (tried.core, tried.mem, tried.voltage) {
                tune.ceiling = Some(below);
            }
        }
        Report::TooHot(seen) => tune.too_hot(seen, tried.temp, below),
    }
}
