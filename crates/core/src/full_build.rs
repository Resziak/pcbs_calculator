//! The full build search behind `POST /api/build-maker`.
use crate::cinebench::{self, Cinebench, Target};
use crate::compat::{case_fits, cooler_fits, fits, Part, Picks};
use crate::extra;
use crate::js::{js_max, serialize_num, Js};
use crate::jssort;
use crate::overclock::preset::processor_watts;
use crate::rules::{is_locked, supports_sli};
use crate::scoring::{combine, estimate_cpu_score, estimate_gpu_score};
use crate::types::*;
use crate::water::{self, blocks, loop_parts};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FullRequest {
    pub budget: Js,
    pub target_score: Js,
    pub score_offset: Js,
    pub socket: Js,
    pub cpu_brand: Js,
    pub gpu_brand: Js,
    pub use_sli: Js,
    pub cpu_oc: Js,
    pub gpu_oc: Js,
    pub min_ram_gb: Js,
    pub min_storage_gb: Js,
    pub mobo_size: Js,
    pub storage_type: Js,
    pub level: Js,
    pub level_percent: Js,
    pub level_sandbox: Js,
    pub test_mode: Js,
    /// "cb_multi" or "cb_single"; anything else means 3DMark.
    pub target: Js,
    /// Which parts are to be watercooled; any of them adds a loop.
    pub water_cpu: Js,
    pub water_gpu: Js,
    pub water_ram: Js,
    pub water_mobo: Js,
    /// The cheapest builds that reach the 3DMark target, not the strongest. Cinebench builds always are.
    pub cheapest: Js,
    /// Only an RGB case, cooler, board, memory and card. Few supplies and drives have lights.
    pub rgb: Js,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FullResponse {
    pub builds: Vec<Build>,
}

/// A part as the API sends it: only the fields the result card uses.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PartSummary {
    pub id: String,
    pub part_name: String,
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub price: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub total_size_gb: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub frequency: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub motherboard_size: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub wattage: Js,
    #[serde(default, skip_serializing_if = "Js::is_missing")]
    pub size_gb: Js,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub cpu: PartSummary,
    pub gpu: PartSummary,
    pub ram: PartSummary,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub ram_qty: f64,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub gpu_qty: f64,
    pub motherboard: PartSummary,
    pub cooler: PartSummary,
    pub psu: PartSummary,
    pub case: PartSummary,
    pub storage: PartSummary,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub total_price: f64,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub cpu_score: f64,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub gpu_score: f64,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub total_score: f64,
    pub rank: String,
    #[serde(serialize_with = "serialize_num", deserialize_with = "number_or_zero")]
    pub total_tdp: f64,
    /// Only for a Cinebench target; `total_score` is then the targeted one of the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cinebench: Option<Cinebench>,
    /// Blocks, radiator, pump and coolant of a custom water loop; a CPU block is `cooler`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loop_parts: Vec<PartSummary>,
}

/// A null number is shown as 0.
fn number_or_zero<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(0.0))
}

macro_rules! summary {
    ($p:expr $(, $field:ident)*) => {
        PartSummary {
            id: $p.id.clone(),
            part_name: $p.part_name.clone(),
            manufacturer: $p.manufacturer.clone(),
            price: $p.price.clone(),
            $($field: $p.$field.clone(),)*
            ..Default::default()
        }
    };
}
pub(crate) use summary;

struct Options {
    cpu_oc: bool,
    gpu_oc: bool,
    mode: String,
    gpu_qty: f64,
}

/// `list.sort((a, b) => Number(a.price) - Number(b.price))`
fn cheapest_first<T>(mut list: Vec<&T>, price: impl Fn(&T) -> &Js) -> Vec<&T> {
    jssort::sort_by(&mut list, |a, b| price(a).num() - price(b).num());
    list
}

/// The parts that are chosen after the CPU, GPU, memory and board.
pub(crate) struct Shelves<'a, 'b> {
    pub(crate) coolers: &'b IndexMap<String, Vec<&'a Cooler>>,
    pub(crate) cases: &'b IndexMap<String, Vec<&'a Case>>,
    pub(crate) psus: &'b [&'a Psu],
    pub(crate) drives: &'b [&'a StorageDrive],
    /// With a water loop, the radiator that goes in each case.
    pub(crate) radiators: Option<&'b IndexMap<String, &'a Cooler>>,
    /// Boards whose own block is the CPU cooler too, by board id.
    pub(crate) board_blocks: Option<&'b IndexMap<String, &'a Cooler>>,
}

pub(crate) struct Rest<'a> {
    pub(crate) cooler: &'a Cooler,
    pub(crate) psu: &'a Psu,
    pub(crate) case: &'a Case,
    pub(crate) drive: &'a StorageDrive,
    pub(crate) radiator: Option<&'a Cooler>,
}

impl Rest<'_> {
    pub(crate) fn price(&self) -> f64 {
        self.cooler.price.num() + self.psu.price.num() + self.case.price.num() + self.drive.price.num() + self.radiator.map_or(0.0, |r| r.price.num())
    }
}

fn key(v: &Js) -> String {
    if v.truthy() {
        v.text()
    } else {
        String::new()
    }
}

impl<'a> Shelves<'a, '_> {
    /// The cheapest cooler, the cheapest supply for which there is also a case, and the
    /// cheapest drive that all fit and can be paid for out of `rest`.
    pub(crate) fn complete(&self, chosen: Picks<'a>, mb: &'a Motherboard, tdp: f64, mut rest: f64) -> Option<Rest<'a>> {
        let cases = self.cases.get(&key(&mb.motherboard_size))?;
        let cooler = match self.board_blocks.and_then(|b| b.get(&mb.id)) {
            Some(&block) => Some(block).filter(|c| c.price.num() <= rest),
            None => self
                .coolers
                .get(&key(&mb.cpu_socket))?
                .iter()
                .copied()
                .find(|c| c.price.num() <= rest && fits(&chosen.with(Part::Cooler(c)))),
        }?;
        rest -= cooler.price.num();
        let chosen = chosen.with(Part::Cooler(cooler));
        let max_watt = js_max(tdp * 1.5, tdp + 300.0);
        let radiator = |c: &Case| self.radiators.and_then(|r| r.get(&c.id)).copied();
        let cooled = |c: &Case| c.price.num() + radiator(c).map_or(0.0, |r| r.price.num());
        let (psu, case) = self
            .psus
            .iter()
            .copied()
            .filter(|p| p.wattage.num() >= tdp && p.wattage.num() <= max_watt && p.price.num() <= rest)
            .filter(|p| fits(&chosen.with(Part::Psu(p))))
            .find_map(|p| {
                let left = rest - p.price.num();
                let with_psu = chosen.with(Part::Psu(p));
                let case = cases.iter().copied().find(|c| !(cooled(c) > left) && fits(&with_psu.with(Part::Case(c))))?;
                Some((p, case))
            })?;
        rest -= psu.price.num() + cooled(case);
        let chosen = chosen.with(Part::Psu(psu)).with(Part::Case(case));
        let drive = self
            .drives
            .iter()
            .copied()
            .find(|s| s.price.num() <= rest && fits(&chosen.with(Part::Storage(s))))?;
        Some(Rest {
            cooler,
            psu,
            case,
            drive,
            radiator: radiator(case),
        })
    }
}

/// What a water loop adds around the parts; empty without one.
#[derive(Default)]
struct Water {
    /// Pump and coolant.
    pump: Vec<&'static Cooler>,
    /// The block for each card and board that needs one, by part id.
    gpu: IndexMap<String, &'static Cooler>,
    board: IndexMap<String, &'static Cooler>,
    ram: Option<&'static Cooler>,
}

impl Water {
    /// A card with its block, if it needs one.
    fn card_price(&self, gpu: &Gpu) -> f64 {
        gpu.price.num() + self.gpu.get(&gpu.id).map_or(0.0, |b| b.price.num())
    }

    /// A board's own block; one that is the CPU cooler too is counted as the cooler.
    fn board_only(&self, mb: &Motherboard) -> Option<&'static Cooler> {
        self.board.get(&mb.id).copied().filter(|b| !water::covers_cpu(b))
    }

    /// Everything but the cards' blocks, the radiator and the CPU cooler.
    fn price(&self, mb: &Motherboard) -> f64 {
        self.pump
            .iter()
            .copied()
            .chain(self.ram)
            .chain(self.board_only(mb))
            .map(|p| p.price.num())
            .sum()
    }

    fn parts(&self, gpu: &Gpu, gpu_qty: f64, mb: &Motherboard, radiator: Option<&Cooler>) -> Vec<PartSummary> {
        let cards = self.gpu.get(&gpu.id).into_iter().flat_map(|&b| std::iter::repeat_n(b, gpu_qty as usize));
        cards
            .chain(self.board_only(mb))
            .chain(self.ram)
            .chain(radiator)
            .chain(self.pump.iter().copied())
            .map(|p| summary!(p))
            .collect()
    }
}

struct Candidates<'a, 'b> {
    cpus: Vec<&'a Cpu>,
    gpus: Vec<&'a Gpu>,
    rams: Vec<&'a Ram>,
    boards: &'b IndexMap<String, Vec<&'a Motherboard>>,
}

/// One build for each CPU that reaches the target, with the cheapest other parts; the
/// cheapest builds first. The graphics card only has to be there.
fn cinebench_builds(
    budget: f64,
    kind: Target,
    (target, offset): (f64, f64),
    cpu_oc: bool,
    candidates: Candidates,
    shelves: &Shelves,
    water: &Water,
) -> FullResponse {
    let mut gpus: Vec<&Gpu> = candidates.gpus.into_iter().filter(|g| g.price.num() > 0.0).collect();
    jssort::sort_by(&mut gpus, |a, b| water.card_price(a) - water.card_price(b));
    let rams = cheapest_first(candidates.rams, |r: &Ram| &r.price);
    let build = |cpu: &Cpu| {
        let mbs = cheapest_first(candidates.boards.get(&key(&cpu.cpu_socket))?.clone(), |m: &Motherboard| &m.price);
        // A board that no card completes will not do better with dearer memory of the same kind.
        let mut dead = std::collections::HashSet::new();
        rams.iter().copied().find_map(|ram| {
            let scores = cinebench::estimate(cpu, ram, cpu_oc)?;
            let reached = scores.of(kind);
            if reached < target || (offset > 0.0 && reached > target + offset) {
                return None;
            }
            let memory = Picks::default().with(Part::Cpu(cpu)).with(Part::Ram(ram));
            if !fits(&memory) {
                return None;
            }
            mbs.iter().copied().find_map(|mb| {
                let board = memory.with(Part::Motherboard(mb));
                let kind = (mb.id.as_str(), extra::ram_ddr(&ram.id).map(|d| d as u8));
                if dead.contains(&kind) || !fits(&board) {
                    return None;
                }
                let found = gpus.iter().copied().find_map(|gpu| {
                    let chosen = board.with(Part::Gpu(gpu));
                    let core = cpu.price.num() + water.card_price(gpu) + ram.price.num() * 2.0 + mb.price.num() + water.price(mb);
                    if core > budget || !fits(&chosen) {
                        return None;
                    }
                    let watts = processor_watts(cpu, gpu, 1.0, cpu_oc, false);
                    let tdp = watts + 100.0;
                    let rest = shelves.complete(chosen, mb, tdp, budget - core)?;
                    let total_price = core + rest.price();
                    let Rest {
                        cooler,
                        psu,
                        case,
                        drive,
                        radiator,
                    } = rest;
                    Some(Build {
                        cpu: summary!(cpu),
                        gpu: summary!(gpu),
                        ram: summary!(ram, total_size_gb, frequency),
                        ram_qty: 2.0,
                        gpu_qty: 1.0,
                        motherboard: summary!(mb, motherboard_size),
                        cooler: summary!(cooler),
                        psu: summary!(psu, wattage),
                        case: summary!(case),
                        storage: summary!(drive, size_gb),
                        total_price,
                        loop_parts: water.parts(gpu, 1.0, mb, radiator),
                        cpu_score: reached,
                        gpu_score: 0.0,
                        total_score: reached,
                        rank: String::new(),
                        total_tdp: watts,
                        cinebench: Some(scores),
                    })
                });
                if found.is_none() {
                    dead.insert(kind);
                }
                found
            })
        })
    };
    let mut builds: Vec<Build> = candidates.cpus.into_iter().filter_map(build).collect();
    builds.sort_by(|a, b| a.total_price.total_cmp(&b.total_price));
    builds.truncate(5);
    FullResponse { builds }
}

/// A build with a 3DMark score, as the API sends it.
fn three_d_build(
    (cpu, gpu, ram, mb): (&Cpu, &Gpu, &Ram, &Motherboard),
    rest: Rest,
    gpu_qty: f64,
    total_price: f64,
    score: Score,
    watts: f64,
    water: &Water,
) -> Build {
    Build {
        cpu: summary!(cpu),
        gpu: summary!(gpu),
        ram: summary!(ram, total_size_gb, frequency),
        ram_qty: 2.0,
        gpu_qty,
        motherboard: summary!(mb, motherboard_size),
        cooler: summary!(rest.cooler),
        psu: summary!(rest.psu, wattage),
        case: summary!(rest.case),
        storage: summary!(rest.drive, size_gb),
        total_price,
        loop_parts: water.parts(gpu, gpu_qty, mb, rest.radiator),
        cpu_score: score.cpu,
        gpu_score: score.gpu,
        total_score: score.total,
        rank: score.rank.name().into(),
        total_tdp: watts,
        cinebench: None,
    }
}

/// The cheapest build for each CPU that reaches the 3DMark target, the cheapest five first.
// shortcut: cooler and supply are taken cheapest first, not weighed against the case they need;
// try every pair in `Shelves::complete` if a cheaper build is ever reported.
fn cheapest_builds(
    budget: f64,
    (target, offset): (f64, f64),
    o: &Options,
    mode: TestMode,
    candidates: Candidates,
    shelves: &Shelves,
    water: &Water,
) -> FullResponse {
    const SHOWN: usize = 5;
    let ram_qty = 2.0;
    let mut gpus: Vec<(&Gpu, f64, f64)> = candidates
        .gpus
        .into_iter()
        .filter(|g| g.price.num() > 0.0)
        .map(|g| (g, water.card_price(g) * o.gpu_qty, estimate_gpu_score(g, o.gpu_qty, o.gpu_oc, mode)))
        .collect();
    gpus.sort_by(|a, b| a.1.total_cmp(&b.1));
    let rams = cheapest_first(candidates.rams.into_iter().filter(|r| r.price.num() > 0.0).collect(), |r: &Ram| &r.price);
    let cpus = cheapest_first(candidates.cpus.into_iter().filter(|c| c.price.num() > 0.0).collect(), |c: &Cpu| &c.price);
    let (Some(ram), Some(psu), Some(drive)) = (rams.first(), shelves.psus.first(), shelves.drives.first()) else {
        return FullResponse::default();
    };
    let least_rest = ram.price.num() * ram_qty + psu.price.num() + drive.price.num();

    let mut builds: Vec<Build> = Vec::new();
    for cpu in cpus {
        let Some(mbs) = candidates.boards.get(&key(&cpu.cpu_socket)) else { continue };
        let mbs = cheapest_first(mbs.iter().copied().filter(|m| m.price.num() > 0.0).collect(), |m: &Motherboard| &m.price);
        let Some(least_mb) = mbs.first().map(|m| m.price.num()) else { continue };
        let memory: Vec<(&Ram, f64)> = rams
            .iter()
            .filter(|ram| fits(&Picks::default().with(Part::Cpu(cpu)).with(Part::Ram(ram))))
            .map(|&ram| (ram, estimate_cpu_score(cpu, ram, ram_qty, o.cpu_oc, mode)))
            .collect();
        // Dearer than this cannot be shown.
        let mut limit = if builds.len() < SHOWN { budget } else { builds[SHOWN - 1].total_price };
        let mut best: Option<Build> = None;
        for &(gpu, gpu_price, gpu_score) in &gpus {
            if cpu.price.num() + gpu_price + least_mb + least_rest > limit {
                break;
            }
            let watts = processor_watts(cpu, gpu, o.gpu_qty, o.cpu_oc, o.gpu_oc);
            // Dearer memory of the same kind changes nothing but the price.
            let mut tried = Vec::new();
            for &(ram, cpu_score) in &memory {
                let score = combine(cpu_score, gpu_score);
                let ddr = extra::ram_ddr(&ram.id).map(|d| d as u8);
                if score.total < target || (offset > 0.0 && score.total > target + offset) || tried.contains(&ddr) {
                    continue;
                }
                tried.push(ddr);
                let chosen = Picks {
                    gpu_qty: o.gpu_qty,
                    sticks: ram_qty,
                    ..Picks::default()
                }
                .with(Part::Cpu(cpu))
                .with(Part::Gpu(gpu))
                .with(Part::Ram(ram));
                for &mb in &mbs {
                    let core = cpu.price.num() + gpu_price + ram.price.num() * ram_qty + mb.price.num();
                    if core > limit {
                        break;
                    }
                    let core = core + water.price(mb);
                    let chosen = chosen.with(Part::Motherboard(mb));
                    if core > limit || !fits(&chosen) {
                        continue;
                    }
                    let Some(rest) = shelves.complete(chosen, mb, watts + 100.0, limit - core) else {
                        continue;
                    };
                    let total_price = core + rest.price();
                    if best.as_ref().is_none_or(|b| total_price < b.total_price) {
                        limit = total_price;
                        best = Some(three_d_build((cpu, gpu, ram, mb), rest, o.gpu_qty, total_price, score, watts, water));
                    }
                }
            }
        }
        builds.extend(best);
        builds.sort_by(|a, b| a.total_price.total_cmp(&b.total_price));
        builds.truncate(SHOWN);
    }
    FullResponse { builds }
}

pub fn search(catalog: &Catalog, request: &FullRequest) -> FullResponse {
    let or_default = |v: &Js, d: f64| if v.is_missing() { d } else { v.num() };
    let budget = or_default(&request.budget, 0.0);
    // A budget that is not a number must stop here too, or every combination gets tried.
    if !(budget > 0.0) {
        return FullResponse::default();
    }
    let target = or_default(&request.target_score, 0.0);
    let offset = or_default(&request.score_offset, 0.0);
    let min_ram = or_default(&request.min_ram_gb, 0.0);
    let level = or_default(&request.level, 0.0);
    let level_percent = or_default(&request.level_percent, 0.0);
    let restricted = level > 0.0 && !request.level_sandbox.truthy();
    let locked = |l: &Js, p: &Js| restricted && is_locked(l, p, level, level_percent);
    let wanted = |filter: &Js, value: &Js| filter.truthy() && value != filter;
    let target_kind = Target::parse(&request.target.text());
    let for_cinebench = target_kind != Target::ThreeDMark;
    // shortcut: a card, board or memory block's own lights are not read; blocks.json does not hold them.
    let lit = |lighting: &Js| !request.rgb.truthy() || is_rgb(lighting);
    let use_sli = request.use_sli.truthy() && !for_cinebench;
    let cheapest = request.cheapest.truthy() && !for_cinebench;
    // How much of the budget one part may take. The cheapest build must not depend on the budget.
    let share = |usual: f64| if cheapest { 1.0 } else { usual };
    let o = Options {
        cpu_oc: request.cpu_oc.truthy(),
        gpu_oc: request.gpu_oc.truthy() && !for_cinebench,
        mode: if request.test_mode.is_missing() {
            "standard".into()
        } else if request.test_mode.truthy() {
            request.test_mode.text()
        } else {
            String::new()
        },
        gpu_qty: if use_sli { 2.0 } else { 1.0 },
    };
    let (gpu_qty, ram_qty) = (o.gpu_qty, 2.0);

    let water_cpu = request.water_cpu.truthy();
    let water_gpu = request.water_gpu.truthy();
    let water_ram = request.water_ram.truthy();
    let water_mobo = request.water_mobo.truthy();
    let looped = water_cpu || water_gpu || water_ram || water_mobo;
    let sold = |p: &Cooler| p.price.num() > 0.0 && !locked(&p.level, &p.percent_through);
    let mut water = Water::default();
    if looped {
        for list in [&loop_parts().pumps, &loop_parts().coolants] {
            let cheapest = list.iter().filter(|p| sold(p)).min_by(|a, b| a.price.num().total_cmp(&b.price.num()));
            let Some(part) = cheapest else { return FullResponse::default() };
            water.pump.push(part);
        }
    }
    if water_gpu {
        water.gpu = blocks()
            .gpu
            .iter()
            .filter_map(|(id, fits)| Some((id.clone(), blocks().cheapest(fits, sold)?)))
            .collect();
    }
    if water_mobo {
        water.board = blocks()
            .board
            .iter()
            .filter_map(|(id, fits)| Some((id.clone(), blocks().cheapest(fits, sold)?)))
            .collect();
    }
    if water_ram {
        water.ram = blocks().memory(ram_qty, sold);
        if water.ram.is_none() {
            return FullResponse::default();
        }
    }
    // A board sold watercooled has no block to buy.
    let takes_water = |id: &str| water.board.contains_key(id) || blocks().board.get(id).is_some_and(Vec::is_empty);

    let cpu_candidates: Vec<&Cpu> = catalog
        .cpus
        .iter()
        .filter(|c| {
            !wanted(&request.socket, &c.cpu_socket)
                && !(request.cpu_brand.truthy() && request.cpu_brand.as_str() != Some(c.manufacturer.as_str()))
                && !(c.price.num() > budget * if for_cinebench { 1.0 } else { share(0.35) })
                && !(o.cpu_oc && !c.can_overclock.truthy())
                && !locked(&c.level, &c.percent_through)
        })
        .collect();
    // "AMD" and "NVIDIA" name the chip; most cards carry another maker's name.
    let chip = match request.gpu_brand.as_str() {
        Some("AMD") => "Radeon",
        Some("NVIDIA") => "GeForce",
        _ => "",
    };
    let gpu_candidates: Vec<&Gpu> = catalog
        .gpus
        .iter()
        .filter(|g| {
            // A watercooled card is either sold so or takes a block.
            (if water_gpu {
                g.needs_loop() || water.gpu.contains_key(&g.id)
            } else {
                !g.needs_loop()
            }) && (chip.is_empty() || g.chipset.text().to_lowercase().contains(&chip.to_lowercase()))
                && !(use_sli && !supports_sli(g))
                && !(g.price.num() > budget * share(0.40))
                && !locked(&g.level, &g.percent_through)
                && lit(&g.lighting)
        })
        .collect();
    let ram_candidates: Vec<&Ram> = catalog
        .rams
        .iter()
        .filter(|r| {
            !(r.total_size_gb.num() < min_ram)
                && !(r.price.num() * 2.0 > budget * share(0.10))
                && !locked(&r.level, &r.percent_through)
                && lit(&r.lighting)
                && (!water_ram || blocks().ram.contains(&r.id))
        })
        .collect();
    let mb_candidates = catalog.motherboards.iter().filter(|m| {
        !wanted(&request.socket, &m.cpu_socket)
            && !wanted(&request.mobo_size, &m.motherboard_size)
            // So few boards take water, all dear ones, that the usual share would rule them out.
            && !(m.price.num() > budget * if water_mobo { 1.0 } else { share(0.18) })
            && (!water_mobo || takes_water(&m.id))
            && !(o.cpu_oc && !m.can_overclock.truthy())
            && !locked(&m.level, &m.percent_through)
            && lit(&m.lighting)
    });
    let in_range = |price: &Js, share: f64| !(price.num() <= 0.0 || price.num() > budget * share);
    let psus = cheapest_first(
        catalog
            .psus
            .iter()
            .filter(|p| in_range(&p.price, share(0.12)) && !locked(&p.level, &p.percent_through))
            .collect(),
        |p: &Psu| &p.price,
    );
    let drives = cheapest_first(
        catalog
            .storage
            .iter()
            .filter(|s| {
                !wanted(&request.storage_type, &s.kind)
                    && !(request.min_storage_gb.truthy() && s.size_gb.num() < request.min_storage_gb.num())
                    && !(s.price.num() > budget * share(0.08))
                    && !locked(&s.level, &s.percent_through)
            })
            .collect(),
        |s: &StorageDrive| &s.price,
    );
    let case_candidates: Vec<&Case> = catalog
        .cases
        .iter()
        .filter(|c| in_range(&c.price, share(0.12)) && !locked(&c.level, &c.percent_through) && lit(&c.lighting))
        .collect();
    // In a loop the CPU block stands where the cooler would.
    let (cooling, cooling_share): (&[Cooler], f64) = if water_cpu {
        (&loop_parts().cpu_blocks, 1.0)
    } else {
        (&catalog.coolers, share(0.08))
    };
    let cooler_candidates: Vec<&Cooler> = cooling
        .iter()
        .filter(|c| in_range(&c.price, cooling_share) && !locked(&c.level, &c.percent_through) && lit(&c.lighting))
        .collect();
    let radiators = looped.then(|| water::radiators(&case_candidates, sold));
    let board_blocks: IndexMap<String, &Cooler> = water
        .board
        .iter()
        .filter(|(_, b)| water::covers_cpu(b))
        .map(|(id, &b)| (id.clone(), b))
        .collect();

    let sockets: IndexSet<String> = catalog.cpus.iter().filter(|c| c.cpu_socket.truthy()).map(|c| c.cpu_socket.text()).collect();
    let coolers_by_socket: IndexMap<String, Vec<&Cooler>> = sockets
        .into_iter()
        .map(|socket| {
            let fitting = cooler_candidates.iter().copied().filter(|c| cooler_fits(&socket, c)).collect();
            let sorted = cheapest_first(fitting, |c: &Cooler| &c.price);
            (socket, sorted)
        })
        .collect();
    let sizes: IndexSet<String> = catalog
        .motherboards
        .iter()
        .filter(|m| m.motherboard_size.truthy())
        .map(|m| m.motherboard_size.text())
        .collect();
    let cases_by_size: IndexMap<String, Vec<&Case>> = sizes
        .into_iter()
        .map(|size| {
            let roomy = |c: &Case| radiators.as_ref().is_none_or(|r| r.contains_key(&c.id));
            let fitting = case_candidates.iter().copied().filter(|c| case_fits(c, &size) && roomy(c)).collect();
            let sorted = cheapest_first(fitting, |c: &Case| &c.price);
            (size, sorted)
        })
        .collect();
    let mut mbs_by_socket: IndexMap<String, Vec<&Motherboard>> = IndexMap::new();
    for m in mb_candidates {
        mbs_by_socket.entry(key(&m.cpu_socket)).or_default().push(m);
    }

    // Nothing can be completed without these; do not try every combination to find that out.
    if psus.is_empty() || drives.is_empty() || case_candidates.is_empty() {
        return FullResponse::default();
    }

    let shelves = Shelves {
        coolers: &coolers_by_socket,
        cases: &cases_by_size,
        psus: &psus,
        drives: &drives,
        radiators: radiators.as_ref(),
        board_blocks: Some(&board_blocks),
    };
    if target_kind != Target::ThreeDMark {
        let candidates = Candidates {
            cpus: cpu_candidates,
            gpus: gpu_candidates,
            rams: ram_candidates,
            boards: &mbs_by_socket,
        };
        return cinebench_builds(budget, target_kind, (target, offset), o.cpu_oc, candidates, &shelves, &water);
    }

    let mode = TestMode::parse(&o.mode).unwrap_or_default();
    if cheapest {
        let candidates = Candidates {
            cpus: cpu_candidates,
            gpus: gpu_candidates,
            rams: ram_candidates,
            boards: &mbs_by_socket,
        };
        return cheapest_builds(budget, (target, offset), &o, mode, candidates, &shelves, &water);
    }

    const MAX_TOTAL: usize = 200;
    let cpu_count = cpu_candidates.len().min(8);
    if cpu_count == 0 {
        return FullResponse::default();
    }
    let max_per_cpu = MAX_TOTAL.div_ceil(cpu_count);

    let standard = mode == TestMode::Standard;
    let cpu_value = |c: &Cpu| {
        let score = if !standard && c.basic_cpu_score_tsx.truthy() {
            c.basic_cpu_score_tsx.num()
        } else {
            c.basic_cpu_score.num_or(0.0)
        };
        score / c.price.num_or(1.0)
    };
    let gpu_value = |g: &Gpu| estimate_gpu_score(g, gpu_qty, o.gpu_oc, mode) / Some(water.card_price(g)).filter(|p| *p > 0.0).unwrap_or(1.0);
    let mut cpus = cpu_candidates.clone();
    jssort::sort_by(&mut cpus, |a, b| cpu_value(b) - cpu_value(a));
    let mut gpus = gpu_candidates;
    jssort::sort_by(&mut gpus, |a, b| gpu_value(b) - gpu_value(a));

    let mut found: Vec<Build> = Vec::new();

    for cpu in cpus {
        if found.len() >= MAX_TOTAL {
            break;
        }
        let mut for_cpu = 0;
        let socket = key(&cpu.cpu_socket);
        let Some(mbs) = mbs_by_socket.get(&socket) else { continue };
        if board_blocks.is_empty() && coolers_by_socket.get(&socket).is_none_or(Vec::is_empty) {
            continue;
        }

        // Neither half of a score depends on the other part, so each is worked out once.
        let cpu_scores: Vec<f64> = ram_candidates.iter().map(|ram| estimate_cpu_score(cpu, ram, ram_qty, o.cpu_oc, mode)).collect();
        for gpu in gpus.iter().copied() {
            if for_cpu >= max_per_cpu || found.len() >= MAX_TOTAL {
                break;
            }
            let mut for_gpu = 0;
            let gpu_score = estimate_gpu_score(gpu, gpu_qty, o.gpu_oc, mode);
            let watts = processor_watts(cpu, gpu, gpu_qty, o.cpu_oc, o.gpu_oc);
            let tdp = watts + 100.0;

            for (ram, &cpu_score) in ram_candidates.iter().copied().zip(&cpu_scores) {
                if for_gpu >= 3 || for_cpu >= max_per_cpu || found.len() >= MAX_TOTAL {
                    break;
                }
                let chosen = Picks {
                    gpu_qty,
                    sticks: ram_qty,
                    ..Picks::default()
                }
                .with(Part::Cpu(cpu))
                .with(Part::Gpu(gpu))
                .with(Part::Ram(ram));
                let score = combine(cpu_score, gpu_score);
                if score.total < target || (offset > 0.0 && score.total > target + offset) || !fits(&chosen) {
                    continue;
                }
                let core_price = (cpu.price.num(), water.card_price(gpu) * gpu_qty, ram.price.num() * ram_qty);
                let mut for_mb = 0;

                for mb in mbs.iter().copied() {
                    if for_mb >= 2 || for_gpu >= 3 || for_cpu >= max_per_cpu || found.len() >= MAX_TOTAL {
                        break;
                    }
                    let core_total = core_price.0 + core_price.1 + core_price.2 + mb.price.num() + water.price(mb);
                    let rest = budget - core_total;
                    if rest < 0.0 {
                        continue;
                    }
                    let chosen = chosen.with(Part::Motherboard(mb));
                    if !fits(&chosen) {
                        continue;
                    }
                    let Some(rest) = shelves.complete(chosen, mb, tdp, rest) else {
                        continue;
                    };
                    let total_price = core_total + rest.price();
                    found.push(three_d_build((cpu, gpu, ram, mb), rest, gpu_qty, total_price, score, watts, &water));
                    for_mb += 1;
                    for_gpu += 1;
                    for_cpu += 1;
                }
            }
        }
    }

    FullResponse { builds: diverse(found, 5) }
}

fn diverse(builds: Vec<Build>, max: usize) -> Vec<Build> {
    if builds.len() <= 1 {
        return builds;
    }
    let mut by_pair: IndexMap<(&str, &str), usize> = IndexMap::new();
    for (i, b) in builds.iter().enumerate() {
        by_pair.entry((&b.cpu.id, &b.gpu.id)).or_insert(i);
    }
    let by_score = |a: &usize, b: &usize| builds[*b].total_score - builds[*a].total_score;
    let mut candidates: Vec<usize> = by_pair.into_values().collect();
    jssort::sort_by(&mut candidates, by_score);
    let mut selected = vec![candidates[0]];
    for &i in &candidates[1..] {
        if selected.len() >= max {
            break;
        }
        let b = &builds[i];
        let used = selected.iter().any(|&s| builds[s].cpu.id == b.cpu.id || builds[s].gpu.id == b.gpu.id);
        let different = selected.iter().all(|&s| {
            let s = &builds[s];
            [
                (&b.cpu, &s.cpu),
                (&b.gpu, &s.gpu),
                (&b.ram, &s.ram),
                (&b.motherboard, &s.motherboard),
                (&b.cooler, &s.cooler),
                (&b.psu, &s.psu),
                (&b.case, &s.case),
                (&b.storage, &s.storage),
            ]
            .iter()
            .filter(|(x, y)| x.id != y.id)
            .count()
                >= 3
        });
        if !used && different {
            selected.push(i);
        }
    }
    if selected.len() < max {
        let mut all: Vec<usize> = (0..builds.len()).collect();
        jssort::sort_by(&mut all, by_score);
        for i in all {
            if selected.len() >= max {
                break;
            }
            if !selected.contains(&i) {
                selected.push(i);
            }
        }
    }
    selected.into_iter().map(|i| builds[i].clone()).collect()
}
