use crate::js::Js;
use crate::types::Gpu;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LevelSettings {
    #[serde(serialize_with = "crate::js::serialize_num")]
    pub level: f64,
    #[serde(serialize_with = "crate::js::serialize_num")]
    pub percent: f64,
    #[serde(rename = "isSandbox", default)]
    pub is_sandbox: bool,
}

pub fn supports_sli(gpu: &Gpu) -> bool {
    let v = &gpu.double_gpu_graphics_score;
    !v.nullish() && v.as_str() != Some("false")
}

pub fn is_locked(level: &Js, percent: &Js, user_level: f64, user_percent: f64) -> bool {
    let level = level.num();
    if level < user_level {
        return false;
    }
    if level > user_level {
        return true;
    }
    if percent.is_true() || percent.nullish() {
        return false;
    }
    user_percent < percent.num()
}

/// True when the part may be offered at these settings.
pub fn available(level: &Js, percent: &Js, settings: Option<LevelSettings>) -> bool {
    match settings {
        Some(s) if !s.is_sandbox => !is_locked(level, percent, s.level, s.percent),
        _ => true,
    }
}
