//! What the calculator page has selected, and how it is kept in the address.
use crate::compat::MAX_STICKS;
use crate::js::{js_min, num_str, parse_number, truthy};
use crate::types::{Catalog, TestMode};

#[derive(Debug, Clone, PartialEq)]
pub struct CalculatorState {
    pub cpu: Option<String>,
    pub gpu: Option<String>,
    pub ram: Option<String>,
    pub ram_quantity: f64,
    /// 0 means the part's default.
    pub cpu_freq: f64,
    pub gpu_quantity: f64,
    pub gpu_core_freq: f64,
    pub gpu_mem_freq: f64,
    pub effective_ram_freq: Option<f64>,
    pub test_mode: TestMode,
}

impl Default for CalculatorState {
    fn default() -> Self {
        Self {
            cpu: None,
            gpu: None,
            ram: None,
            ram_quantity: 1.0,
            cpu_freq: 0.0,
            gpu_quantity: 1.0,
            gpu_core_freq: 0.0,
            gpu_mem_freq: 0.0,
            effective_ram_freq: None,
            test_mode: TestMode::Standard,
        }
    }
}

pub fn from_query(query: &[(String, String)], catalog: &Catalog) -> CalculatorState {
    let get = |name: &str| query.iter().find(|p| p.0 == name).map(|p| p.1.as_str()).filter(|v| !v.is_empty());
    let known = |name: &str, has: &dyn Fn(&str) -> bool| get(name).filter(|id| has(id)).map(String::from);
    let mut s = CalculatorState {
        cpu: known("cpu", &|id| catalog.cpus.iter().any(|p| p.id == id)),
        gpu: known("gpu", &|id| catalog.gpus.iter().any(|p| p.id == id)),
        ram: known("ram", &|id| catalog.rams.iter().any(|p| p.id == id)),
        ..CalculatorState::default()
    };
    if let Some(mode) = get("mode").and_then(TestMode::parse) {
        s.test_mode = mode;
    }
    if let Some(v) = get("cpuFreq") {
        s.cpu_freq = parse_number(v);
    }
    match get("gpuQty") {
        Some("1") => s.gpu_quantity = 1.0,
        Some("2") => s.gpu_quantity = 2.0,
        _ => {}
    }
    if let Some(v) = get("gpuCore") {
        s.gpu_core_freq = parse_number(v);
    }
    if let Some(v) = get("gpuMem") {
        s.gpu_mem_freq = parse_number(v);
    }
    if let Some(v) = get("ramQty") {
        s.ram_quantity = js_min(parse_number(v), MAX_STICKS);
    }
    if let Some(v) = get("ramFreq") {
        s.effective_ram_freq = Some(parse_number(v));
    }
    s
}

pub fn to_query(s: &CalculatorState) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut set = |name: &str, value: String| out.push((name.to_string(), value));
    if let Some(id) = &s.cpu {
        set("cpu", id.clone());
    }
    if let Some(id) = &s.gpu {
        set("gpu", id.clone());
    }
    if let Some(id) = &s.ram {
        set("ram", id.clone());
    }
    if s.test_mode != TestMode::Standard {
        set("mode", s.test_mode.as_str().into());
    }
    if truthy(s.cpu_freq) {
        set("cpuFreq", num_str(s.cpu_freq));
    }
    if s.gpu_quantity > 1.0 {
        set("gpuQty", num_str(s.gpu_quantity));
    }
    if truthy(s.gpu_core_freq) {
        set("gpuCore", num_str(s.gpu_core_freq));
    }
    if truthy(s.gpu_mem_freq) {
        set("gpuMem", num_str(s.gpu_mem_freq));
    }
    if s.ram_quantity > 1.0 {
        set("ramQty", num_str(s.ram_quantity));
    }
    if let Some(v) = s.effective_ram_freq {
        set("ramFreq", num_str(v));
    }
    out
}
