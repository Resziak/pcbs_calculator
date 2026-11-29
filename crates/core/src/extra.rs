//! Part data from the game's tables that the part lists lack. PCBS2 only: the ids
//! repeat between the games. Regenerate `extra.json` with the `regenerate` example.
//! A player's own data (see `import`) can take its place.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CpuExtra {
    pub max_voltage: f64,
    pub multiplier_step: f64,
    pub dies: f64,
    pub thermal_limit: f64,
}

/// A memory generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ddr {
    #[serde(rename = "DDR4")]
    Four,
    #[serde(rename = "DDR5")]
    Five,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardExtra {
    pub ddr: Option<Ddr>,
    pub m2: bool,
    /// Width and depth.
    pub size_mm: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseExtra {
    pub allows_non_modular: bool,
    pub max_board_mm: Option<(f64, f64)>,
    pub radiators: Vec<u32>,
    /// A card longer than the first together with a supply longer than the second does not fit.
    pub gpu_psu_limit: Option<(f64, f64)>,
    /// Ids of parts the game never lets into this case.
    pub excluded: Vec<String>,
}

/// What the game's CPU score uses for one memory generation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuMemory {
    pub ddr: Option<Ddr>,
    pub default_speed: f64,
    /// Time Spy test: core clock, memory channels, memory clock, adjustment.
    pub ts: [f64; 4],
    /// The same for Time Spy Extreme; some CPUs have none.
    pub tsx: Option<[f64; 4]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuMore {
    pub ddr: Vec<Ddr>,
    pub cinebench: Option<(f64, f64)>,
    /// A CPU that takes both generations has one entry for each.
    pub memory: Vec<CpuMemory>,
}

/// Everything in `extra.json`, by part id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtraData {
    pub cpu: HashMap<String, CpuExtra>,
    pub cpu_more: HashMap<String, CpuMore>,
    pub ram: HashMap<String, String>,
    pub ram_ddr: HashMap<String, Ddr>,
    pub board: HashMap<String, BoardExtra>,
    pub case: HashMap<String, CaseExtra>,
    pub psu_length: HashMap<String, f64>,
    pub cooler_fans: HashMap<String, u32>,
    pub open_bench: HashSet<String>,
}

static EXTRA: OnceLock<ExtraData> = OnceLock::new();

/// The data shipped with the app.
pub fn builtin() -> ExtraData {
    serde_json::from_str(include_str!("extra.json")).expect("extra.json is generated and tested")
}

/// Uses `data` instead of the shipped data. Only works before the first lookup.
pub fn install(data: ExtraData) -> bool {
    EXTRA.set(data).is_ok()
}

fn extra() -> &'static ExtraData {
    EXTRA.get_or_init(builtin)
}

pub fn cpu_extra(id: &str) -> Option<CpuExtra> {
    extra().cpu.get(id).copied()
}

/// Empty for a CPU the tables do not have.
pub fn cpu_memory(cpu_id: &str) -> &'static [CpuMemory] {
    extra().cpu_more.get(cpu_id).map_or(&[], |c| &c.memory)
}

/// Factory timings, for example "17-19-19-69".
pub fn ram_timings(id: &str) -> Option<&'static str> {
    extra().ram.get(id).map(String::as_str)
}

pub fn is_open_bench(case_id: &str) -> bool {
    extra().open_bench.contains(case_id)
}

/// `None` for a CPU the tables do not have.
pub fn cpu_supports(cpu_id: &str, ddr: Ddr) -> Option<bool> {
    let types = &extra().cpu_more.get(cpu_id)?.ddr;
    (!types.is_empty()).then(|| types.contains(&ddr))
}

pub fn ram_ddr(ram_id: &str) -> Option<Ddr> {
    extra().ram_ddr.get(ram_id).copied()
}

pub fn board(id: &str) -> Option<&'static BoardExtra> {
    extra().board.get(id)
}

pub fn case(id: &str) -> Option<&'static CaseExtra> {
    extra().case.get(id)
}

pub fn psu_length(id: &str) -> Option<f64> {
    extra().psu_length.get(id).copied()
}

pub fn cooler_fans(id: &str) -> Option<u32> {
    extra().cooler_fans.get(id).copied()
}

/// The CPU table's "CB Slope" and "CB SC Pen".
pub fn cinebench(cpu_id: &str) -> Option<(f64, f64)> {
    extra().cpu_more.get(cpu_id)?.cinebench
}
