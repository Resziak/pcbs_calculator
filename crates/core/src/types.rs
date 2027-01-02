//! Part records, field names as in the JSON lists.
use crate::js::Js;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cpu {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub basic_cpu_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub overclock_basic_cpu_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub cores: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub can_overclock: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub frequency: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_freq: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub multiplier_step: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub voltage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_voltage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub increase: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub overclock_cpu_score_increase: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub series: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub chipset: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub wattage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub default_memory_speed: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_memory_channels: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub cpu_socket: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub coreclockmultiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub memchannelsmultiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub memclockmultiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub finaladjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub basic_cpu_score_tsx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub coreclockmultiplier_tsx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub memchannelsmultiplier_tsx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub memclockmultiplier_tsx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub finaladjustment_tsx: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub single_gpu_graphics_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub oc_single_gpu_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub double_gpu_graphics_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub dual_gpu_performance_increase: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub oc_double_gpu_score: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gpu_power_increase: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub vram_gb: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub wattage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub chipset: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub chipset_series: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub length: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub base_core_clock_freq: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub base_mem_clock_freq: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gpu_max_clock: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gpu_max_mem_clock: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub allow_timespy_extreme: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_single_core_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_single_mem_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_single_benchmark_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_single_core_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_single_mem_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_single_benchmark_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub allow_port_royal: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub pr_single_core_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub pr_single_mem_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub pr_single_benchmark_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub allow_speedway: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub speedway_core_clock_coefficient: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub speedway_memory_clock_coefficient: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub speedway_constant: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub tse_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_dual_core_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_dual_mem_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt1_dual_benchmark_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_dual_core_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_dual_mem_clock_multiplier: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub gt2_dual_benchmark_adjustment: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub part_type: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lighting: Js,
}

impl Gpu {
    /// Sold without a cooler of its own: it runs only in a custom water loop.
    pub fn needs_loop(&self) -> bool {
        self.part_type.as_str() == Some("WaterCooledGPU")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ram {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub total_size_gb: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub frequency: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub voltage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_speed: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lighting: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Motherboard {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub chipset: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub cpu_socket: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub motherboard_size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub default_memory_speed: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_memory_speed: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub support_sli: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub support_crossfire: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub can_overclock: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lighting: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Psu {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub wattage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub modularity: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageDrive {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub size_gb: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    #[serde(rename = "type")]
    pub kind: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub speed: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub case_size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub motherboard_size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_gpu_length: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_cpu_fan_height: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub max_psu_length: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub psu_size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub mini_itx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub micro_atx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub s_atx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub e_atx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub xl_atx: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub restricted_gpu_length: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lighting: Js,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cooler {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub level: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub percent_through: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    #[serde(rename = "type")]
    pub kind: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub height: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub air_flow: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub no_fan: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub cpu_socket_list: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub am4: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub am3: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub fm2: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_1151_coffee_lake: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_1151_kaby_lake: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_1151_skylake: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_1200: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_2011_v3: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lga_2066: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub tr4: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub strx4: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub lighting: Js,
}

/// Lights in any colour; some parts have lights of one fixed colour instead.
pub fn is_rgb(lighting: &Js) -> bool {
    lighting.as_str() == Some("RGB")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TestMode {
    #[default]
    Standard,
    TimespyExtreme,
    PortRoyal,
    Speedway,
}

impl TestMode {
    pub const ALL: [TestMode; 4] = [Self::Standard, Self::TimespyExtreme, Self::PortRoyal, Self::Speedway];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::TimespyExtreme => "timespy_extreme",
            Self::PortRoyal => "port_royal",
            Self::Speedway => "speedway",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Rank {
    Elite,
    Performance,
    Good,
    Average,
    Budget,
    Error,
}

impl Rank {
    pub fn name(self) -> &'static str {
        match self {
            Self::Elite => "Elite",
            Self::Performance => "Performance",
            Self::Good => "Good",
            Self::Average => "Average",
            Self::Budget => "Budget",
            Self::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Score {
    pub cpu: f64,
    pub gpu: f64,
    pub total: f64,
    pub rank: Rank,
}

/// All parts of one game, in the order of the JSON lists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub cpus: Vec<Cpu>,
    pub gpus: Vec<Gpu>,
    pub rams: Vec<Ram>,
    pub motherboards: Vec<Motherboard>,
    pub psus: Vec<Psu>,
    pub storage: Vec<StorageDrive>,
    pub cases: Vec<Case>,
    pub coolers: Vec<Cooler>,
}
