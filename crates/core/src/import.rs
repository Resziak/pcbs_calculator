//! Reads parts from the game's `sharedassets0.assets` or from mod part files. Both hold
//! HTML-style tables: the game's have a header row, mods name each cell with `div`.
use crate::extra::{BoardExtra, CaseExtra, CpuExtra, CpuMemory, CpuMore, Ddr, ExtraData};
use crate::js::parse_number;
use crate::types::Catalog;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

/// The part lists and the compatibility data that goes with them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Dataset {
    pub catalog: Catalog,
    pub extra: ExtraData,
}

type Row = HashMap<String, String>;

fn unescape(cell: &str) -> String {
    let cell = cell.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    cell.replace("&nbsp;", " ").replace("&amp;", "&").trim().to_string()
}

/// The pieces of `text` between `<tag ...>` and `</tag>`, each with its attributes.
fn elements<'a>(mut text: &'a str, open: &'a str, close: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    std::iter::from_fn(move || loop {
        let after = &text[text.find(open)? + open.len()..];
        // "<tr" must not match "<track".
        if !after.starts_with(|c: char| c == '>' || c == '/' || c.is_ascii_whitespace()) {
            text = after;
            continue;
        }
        let end = after.find('>')?;
        let attributes = &after[..end];
        if let Some(attributes) = attributes.strip_suffix('/') {
            text = &after[end + 1..];
            return Some((attributes, ""));
        }
        let body = &after[end + 1..];
        let length = body.find(close)?;
        text = &body[length + close.len()..];
        return Some((attributes, &body[..length]));
    })
}

fn div_name(attributes: &str) -> Option<String> {
    let value = attributes[attributes.find("div=")? + 4..].trim_start();
    let quote = value.chars().next().filter(|&c| c == '"' || c == '\'')?;
    let name = unescape(value[1..].split(quote).next()?);
    (!name.is_empty()).then_some(name)
}

/// Every table row that has an ID and a part type.
fn rows(text: &str) -> Vec<Row> {
    let mut found = Vec::new();
    for (_, table) in elements(text, "<table", "</table>") {
        let mut header: Vec<String> = Vec::new();
        for (_, line) in elements(table, "<tr", "</tr>") {
            let cells: Vec<(Option<String>, String)> = elements(line, "<td", "</td>")
                .map(|(attributes, body)| (div_name(attributes), unescape(body)))
                .collect();
            let row: Row = if cells.iter().any(|(name, _)| name.is_some()) {
                cells.into_iter().filter_map(|(name, value)| Some((name?, value))).collect()
            } else if header.is_empty() {
                header = cells.into_iter().map(|(_, value)| value).collect();
                continue;
            } else {
                header.iter().cloned().zip(cells.into_iter().map(|(_, value)| value)).collect()
            };
            if row.contains_key("ID") && row.contains_key("Part Type") {
                found.push(row);
            }
        }
    }
    found
}

fn get<'a>(row: &'a Row, column: &str) -> &'a str {
    row.get(column).map_or("", String::as_str)
}

fn number(row: &Row, column: &str) -> Option<f64> {
    let cell = get(row, column);
    Some(parse_number(cell)).filter(|n| !cell.is_empty() && n.is_finite())
}

fn words(row: &Row, column: &str) -> Vec<String> {
    get(row, column).split(',').map(str::trim).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn pair(row: &Row, column: &str) -> Option<(f64, f64)> {
    match words(row, column).as_slice() {
        [a, b] => Some((a.parse().ok()?, b.parse().ok()?)),
        _ => None,
    }
    // Storage writes infinity and NaN as null, which cannot be read back.
    .filter(|(a, b): &(f64, f64)| a.is_finite() && b.is_finite())
}

fn ddr(word: &str) -> Option<Ddr> {
    match word {
        "DDR4" => Some(Ddr::Four),
        "DDR5" => Some(Ddr::Five),
        _ => None,
    }
}

/// `None` for a row without the score coefficients.
fn cpu_memory(row: &Row) -> Option<CpuMemory> {
    let four = |suffix: &str| {
        let mut out = [0.0; 4];
        for (slot, name) in out
            .iter_mut()
            .zip(["Core Clock Multiplier", "Mem Channels Multiplier", "Mem Clock Multiplier", "Final Adjustment"])
        {
            *slot = number(row, &format!("{name} ({suffix})"))?;
        }
        Some(out)
    };
    Some(CpuMemory {
        ddr: ddr(get(row, "Mem Type Performance Target")),
        default_speed: number(row, "Default Memory Speed").unwrap_or(0.0),
        ts: four("TS")?,
        tsx: four("TSX"),
    })
}

/// How a cell becomes a value, matching the types in data/pcbs2.
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Number,
    Flag,
    /// Percent through a level: the lists write 1 and 0 as "true" and "false".
    Percent,
    /// Dual card scores: "false" means the card cannot be paired.
    Pair,
}
use Kind::{Flag, Number, Pair, Percent, Text};

fn value(cell: &str, kind: Kind) -> Value {
    match (kind, cell) {
        (Pair, "" | "0") => "false".into(),
        (_, "") => Value::Null,
        (Percent, "1") => "true".into(),
        (Percent, "0") => "false".into(),
        (Flag, "Yes" | "1") => true.into(),
        (Flag, "No" | "0") => false.into(),
        (Flag, _) => Value::Null,
        (Number, _) => Some(parse_number(cell)).filter(|n| n.is_finite()).map_or(Value::Null, Value::from),
        _ => cell.into(),
    }
}

type Columns = &'static [(&'static str, &'static str, Kind)];

const COMMON: Columns = &[("level", "Level", Text), ("percent_through", "Percent Through", Percent)];

const CPU: Columns = &[
    ("price", "Price", Number),
    ("chipset", "Chipset (Lookup)", Text),
    ("series", "CPU Series", Text),
    ("frequency", "Frequency", Number),
    ("basic_cpu_score", "Basic CPU Score (TS)", Number),
    ("overclock_basic_cpu_score", "Overclock Basic CPU Score", Number),
    ("cores", "Cores", Number),
    ("can_overclock", "Can Overclock", Flag),
    ("max_freq", "Max Freq", Number),
    ("wattage", "Wattage", Number),
    ("voltage", "Voltage", Text),
    ("increase", "% increase", Text),
    ("overclock_cpu_score_increase", "Overclock CPU score increase", Text),
    ("default_memory_speed", "Default Memory Speed", Number),
    ("max_memory_channels", "Max Memory Channels", Number),
    ("cpu_socket", "CPU Socket", Text),
    ("coreclockmultiplier", "Core Clock Multiplier (TS)", Text),
    ("memchannelsmultiplier", "Mem Channels Multiplier (TS)", Text),
    ("memclockmultiplier", "Mem Clock Multiplier (TS)", Text),
    ("finaladjustment", "Final Adjustment (TS)", Text),
    ("basic_cpu_score_tsx", "Basic CPU Score (TSX)", Text),
    ("coreclockmultiplier_tsx", "Core Clock Multiplier (TSX)", Text),
    ("memchannelsmultiplier_tsx", "Mem Channels Multiplier (TSX)", Text),
    ("memclockmultiplier_tsx", "Mem Clock Multiplier (TSX)", Text),
    ("finaladjustment_tsx", "Final Adjustment (TSX)", Text),
];

const GPU: Columns = &[
    ("price", "Price", Number),
    ("chipset", "Chipset", Text),
    ("single_gpu_graphics_score", "Single GPU Graphics Score", Number),
    ("oc_single_gpu_score", "OC Single GPU score", Number),
    ("double_gpu_graphics_score", "Double GPU Graphics Score", Pair),
    ("dual_gpu_performance_increase", "Dual GPU performance increase", Text),
    ("oc_double_gpu_score", "OC Double GPU score", Pair),
    ("gpu_power_increase", "GPU % Power Increase", Number),
    ("vram_gb", "VRAM (GB)", Number),
    ("wattage", "Wattage", Number),
    ("length", "Length", Number),
    ("base_core_clock_freq", "Base Core Clock Freq", Number),
    ("base_mem_clock_freq", "Base Mem Clock Freq", Number),
    ("gpu_max_clock", "GPU max clock", Number),
    ("gpu_max_mem_clock", "GPU max mem clock", Number),
    ("allow_timespy_extreme", "Allow Timespy Extreme", Flag),
    ("gt1_single_core_clock_multiplier", "GT1 Single Core Clock Multiplier", Text),
    ("gt1_single_mem_clock_multiplier", "GT1 Single Mem Clock Multiplier", Text),
    ("gt1_single_benchmark_adjustment", "GT1 Single Benchmark Adjustment", Text),
    ("gt2_single_core_clock_multiplier", "GT2 Single Core Clock Multiplier", Text),
    ("gt2_single_mem_clock_multiplier", "GT2 Single Mem Clock Multiplier", Text),
    ("gt2_single_benchmark_adjustment", "GT2 Single Benchmark Adjustment", Text),
    ("allow_port_royal", "Allow Port Royal", Flag),
    ("pr_single_core_clock_multiplier", "PR Single Core Clock Multiplier", Text),
    ("pr_single_mem_clock_multiplier", "PR Single Mem Clock Multiplier", Text),
    ("pr_single_benchmark_adjustment", "PR Single Benchmark Adjustment", Text),
    ("allow_speedway", "Allow Speedway", Flag),
    ("speedway_core_clock_coefficient", "Speedway Core Clock Coefficient", Text),
    ("speedway_memory_clock_coefficient", "Speedway Memory Clock Coefficient", Text),
    ("speedway_constant", "Speedway Constant", Text),
    ("tse_adjustment", "TSX Adjustment", Text),
    ("part_type", "Part Type", Text),
    ("gt1_dual_core_clock_multiplier", "GT1 Dual Core Clock Multiplier", Text),
    ("gt1_dual_mem_clock_multiplier", "GT1 Dual Mem Clock Multiplier", Text),
    ("gt1_dual_benchmark_adjustment", "GT1 Dual Benchmark Adjustment", Text),
    ("gt2_dual_core_clock_multiplier", "GT2 Dual Core Clock Multiplier", Text),
    ("gt2_dual_mem_clock_multiplier", "GT2 Dual Mem Clock Multiplier", Text),
    ("gt2_dual_benchmark_adjustment", "GT2 Dual Benchmark Adjustment", Text),
    ("lighting", "Component Lighting", Text),
];

const RAM: Columns = &[
    ("price", "Price", Number),
    ("total_size_gb", "Total Size (GB)", Number),
    ("frequency", "Frequency", Number),
    ("voltage", "Voltage", Text),
    ("max_speed", "Max Speed", Number),
    ("lighting", "Component Lighting", Text),
];

const BOARD: Columns = &[
    ("price", "Price", Number),
    ("chipset", "Chipset", Text),
    ("cpu_socket", "CPU Socket", Text),
    ("motherboard_size", "Motherboard Size", Text),
    ("default_memory_speed", "Default Memory Speed", Number),
    ("max_memory_speed", "Max Memory Speed", Number),
    ("support_sli", "Support SLI", Flag),
    ("support_crossfire", "Support Crossfire", Flag),
    ("can_overclock", "Can Overclock", Flag),
    ("lighting", "Component Lighting", Text),
];

const PSU: Columns = &[
    ("price", "Price", Number),
    ("wattage", "Wattage", Number),
    ("size", "Size", Text),
    ("modularity", "Modularity", Text),
];

const STORAGE: Columns = &[
    ("price", "Price", Number),
    ("size_gb", "Size (GB)", Number),
    ("type", "Type", Text),
    ("speed", "Speed", Number),
];

const CASE: Columns = &[
    ("price", "Price", Text),
    ("case_size", "Case Size", Text),
    ("motherboard_size", "Motherboard Size", Text),
    ("max_gpu_length", "Max GPU length", Number),
    ("max_cpu_fan_height", "Max CPU Fan Height", Number),
    ("max_psu_length", "Max PSU length", Number),
    ("psu_size", "PSU size", Text),
    ("mini_itx", "Mini-ITX", Flag),
    ("micro_atx", "Micro-ATX", Flag),
    ("s_atx", "S-ATX", Flag),
    ("e_atx", "E-ATX", Flag),
    ("xl_atx", "XL-ATX", Flag),
    ("restricted_gpu_length", "Restricted GPU length", Number),
    ("lighting", "Component Lighting", Text),
];

const COOLER: Columns = &[
    ("price", "Price", Number),
    ("type", "Type", Text),
    ("height", "Height", Number),
    ("air_flow", "Air Flow", Text),
    ("size", "Size", Number),
    ("no_fan", "No Fan", Flag),
    ("cpu_socket_list", "CPU Socket List", Text),
    ("am4", "AM4", Flag),
    ("am3", "AM3+", Flag),
    ("fm2", "FM2+", Flag),
    ("lga_1151_coffee_lake", "LGA 1151 (Coffee Lake)", Flag),
    ("lga_1151_kaby_lake", "LGA 1151 (Kaby Lake)", Flag),
    ("lga_1151_skylake", "LGA 1151 (Skylake)", Flag),
    ("lga_1200", "LGA 1200", Flag),
    ("lga_2011_v3", "LGA 2011-V3", Flag),
    ("lga_2066", "LGA 2066", Flag),
    ("tr4", "TR4", Flag),
    ("strx4", "sTRX4", Flag),
    ("lighting", "Component Lighting", Text),
];

/// Replaces the part with the same ID, or adds it at the end.
fn put<T: DeserializeOwned>(list: &mut Vec<T>, id_of: fn(&T) -> &str, row: &Row, columns: Columns) -> bool {
    let mut part = Map::new();
    for (key, column) in [("id", "ID"), ("part_name", "Part Name"), ("manufacturer", "Manufacturer")] {
        part.insert(key.into(), get(row, column).into());
    }
    for &(key, column, kind) in COMMON.iter().chain(columns) {
        part.insert(key.into(), value(get(row, column), kind));
    }
    let Ok(part) = serde_json::from_value::<T>(Value::Object(part)) else {
        return false;
    };
    match list.iter_mut().find(|p| id_of(p) == id_of(&part)) {
        Some(old) => *old = part,
        None => list.push(part),
    }
    true
}

fn listed(row: &Row) -> bool {
    !get(row, "ID").is_empty()
        && !get(row, "Part Name").is_empty()
        && !get(row, "Manufacturer").is_empty()
        && get(row, "In Game") == "Yes"
        && get(row, "Class") != "Dummy"
        // The game keeps some cases out of the shop that can still be built in.
        && (get(row, "In Shop") != "No" || get(row, "Part Type") == "Case")
        && number(row, "Price").is_some()
        // The game lists a backplate as a cooler; it moves no air.
        && (get(row, "Part Type") != "Air Cooler" || number(row, "Air Flow").is_some_and(|f| f > 0.0))
}

impl Dataset {
    /// Adds the parts of one file, replacing those with the same ID. Returns how many
    /// parts it took; 0 for a file that holds none.
    pub fn add(&mut self, file: &[u8]) -> usize {
        let text = String::from_utf8_lossy(file);
        let mut seen = HashSet::new();
        let mut taken = 0;
        for row in rows(&text).iter().filter(|r| listed(r)) {
            let id = get(row, "ID").to_string();
            // A CPU that takes both memory generations has one row for each.
            let first = seen.insert(id.clone());
            let c = &mut self.catalog;
            let e = &mut self.extra;
            match get(row, "Part Type") {
                "CPU" => {
                    if first {
                        if !put(&mut c.cpus, |p| &p.id, row, CPU) {
                            continue;
                        }
                        e.cpu.remove(&id);
                        e.cpu_more.insert(id.clone(), CpuMore::default());
                    }
                    if let (Some(max_voltage), Some(dies), Some(thermal_limit)) =
                        (number(row, "Max Voltage"), number(row, "Number of dies"), number(row, "Thermal Throttling"))
                    {
                        let multiplier_step = number(row, "Multiplier Step").unwrap_or(0.0);
                        e.cpu.insert(
                            id.clone(),
                            CpuExtra {
                                max_voltage,
                                multiplier_step,
                                dies,
                                thermal_limit,
                            },
                        );
                    }
                    let more = e.cpu_more.entry(id).or_default();
                    more.ddr.extend(
                        words(row, "Supported Memory Types")
                            .iter()
                            .filter_map(|w| ddr(w))
                            .filter(|d| !more.ddr.contains(d))
                            .collect::<Vec<_>>(),
                    );
                    more.ddr.sort_by_key(|d| *d == Ddr::Five);
                    if let (Some(slope), Some(penalty)) = (number(row, "CB Slope"), number(row, "CB SC Pen")) {
                        more.cinebench = Some((slope, penalty));
                    }
                    more.memory.extend(cpu_memory(row));
                }
                "GPU" | "WaterCooledGPU" if first && put(&mut c.gpus, |p| &p.id, row, GPU) => {}
                "RAM" if first && put(&mut c.rams, |p| &p.id, row, RAM) => {
                    e.ram.insert(id.clone(), get(row, "Factory Timings").into());
                    match ddr(get(row, "Ram Type")) {
                        Some(kind) => e.ram_ddr.insert(id, kind),
                        None => e.ram_ddr.remove(&id),
                    };
                }
                "Motherboard" if first && put(&mut c.motherboards, |p| &p.id, row, BOARD) => {
                    let board = BoardExtra {
                        ddr: ddr(get(row, "Ram Type")),
                        m2: get(row, "Has M.2") != "No",
                        size_mm: pair(row, "Dimensions"),
                    };
                    e.board.insert(id, board);
                }
                "PSU" if first && put(&mut c.psus, |p| &p.id, row, PSU) => {
                    match number(row, "Length") {
                        Some(length) => e.psu_length.insert(id, length),
                        None => e.psu_length.remove(&id),
                    };
                }
                "HDD" | "SSD" | "M2" if first && put(&mut c.storage, |p| &p.id, row, STORAGE) => {}
                "Case" if first && put(&mut c.cases, |p| &p.id, row, CASE) => {
                    let case = CaseExtra {
                        // The table names the supply length first; the game reads it that way round.
                        gpu_psu_limit: pair(row, "Restricted PSU with GPU").map(|(psu, gpu)| (gpu, psu)),
                        allows_non_modular: get(row, "Allow Non Modular") != "No",
                        max_board_mm: (get(row, "Has Max Mobo Size") == "Yes").then(|| pair(row, "Max Motherboard Size")).flatten(),
                        radiators: words(row, "Max Radiator Sizes").iter().filter_map(|w| w.parse().ok()).collect(),
                        excluded: words(row, "Incompatible PC Parts IDs"),
                    };
                    if get(row, "Is Open Bench") == "Yes" {
                        e.open_bench.insert(id.clone());
                    } else {
                        e.open_bench.remove(&id);
                    }
                    e.case.insert(id, case);
                }
                "Air Cooler" | "Liquid Cooler" if first && put(&mut c.coolers, |p| &p.id, row, COOLER) => {
                    match number(row, "Slots") {
                        Some(fans) => e.cooler_fans.insert(id, fans as u32),
                        None => e.cooler_fans.remove(&id),
                    };
                }
                _ => continue,
            }
            taken += usize::from(first);
        }
        taken
    }

    /// The first list with no parts, if any: a dataset like that cannot be used.
    pub fn missing(&self) -> Option<&'static str> {
        let c = &self.catalog;
        [
            ("CPU", c.cpus.is_empty()),
            ("GPU", c.gpus.is_empty()),
            ("RAM", c.rams.is_empty()),
            ("Motherboard", c.motherboards.is_empty()),
            ("PSU", c.psus.is_empty()),
            ("Storage", c.storage.is_empty()),
            ("Case", c.cases.is_empty()),
            ("Cooler", c.coolers.is_empty()),
        ]
        .into_iter()
        .find_map(|(name, empty)| empty.then_some(name))
    }
}
