//! Complete computers that run what is asked for, within a budget.
use crate::compat::{case_fits, cooler_fits, fits, Part, Picks};
use crate::extra;
use crate::full_build::{summary, Build, PartSummary, Rest, Shelves};
use crate::js::Js;
use crate::overclock::preset::processor_watts;
use crate::rules::{available, supports_sli, LevelSettings};
use crate::scoring::{combine, estimate_cpu_score, estimate_gpu_score};
use crate::types::*;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// What a computer has to reach; 0 asks for nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Needs {
    pub cpu_score: f64,
    pub gpu_score: f64,
    pub vram_gb: f64,
    pub ram_gb: f64,
    pub storage_gb: f64,
}

impl Needs {
    /// Both at once: the higher need of each, and both installed side by side.
    pub fn and(self, other: Needs) -> Needs {
        Needs {
            cpu_score: self.cpu_score.max(other.cpu_score),
            gpu_score: self.gpu_score.max(other.gpu_score),
            vram_gb: self.vram_gb.max(other.vram_gb),
            ram_gb: self.ram_gb.max(other.ram_gb),
            storage_gb: self.storage_gb + other.storage_gb,
        }
    }
}

/// One row of the game's own "Will It Run" table.
#[derive(Debug, Clone, Deserialize)]
pub struct Program {
    pub name: String,
    /// "min", "rec" or "4k".
    pub tier: String,
    #[serde(flatten)]
    pub needs: Needs,
}

pub fn programs() -> &'static [Program] {
    static PROGRAMS: OnceLock<Vec<Program>> = OnceLock::new();
    PROGRAMS.get_or_init(|| serde_json::from_str(include_str!("software.json")).expect("software.json"))
}

/// Custom loop parts from the game; the records reuse the cooler's fields.
#[derive(Debug, Deserialize)]
pub struct LoopParts {
    pub cpu_blocks: Vec<Cooler>,
    /// `size` is the whole length in mm.
    pub radiators: Vec<Cooler>,
    pub pumps: Vec<Cooler>,
    pub coolants: Vec<Cooler>,
}

pub fn loop_parts() -> &'static LoopParts {
    static PARTS: OnceLock<LoopParts> = OnceLock::new();
    PARTS.get_or_init(|| serde_json::from_str(include_str!("loop.json")).expect("loop.json"))
}

#[derive(Debug, Clone, Default)]
pub struct Request {
    pub budget: f64,
    pub needs: Needs,
    /// Filters; empty means any.
    pub socket: String,
    pub cpu_brand: String,
    pub gpu_brand: String,
    pub mobo_size: String,
    pub storage_type: String,
    pub cpu_oc: bool,
    pub gpu_oc: bool,
    pub sli: bool,
    pub water_loop: bool,
    pub level: Option<LevelSettings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Cheapest,
    Middle,
    Strongest,
}

#[derive(Debug, Clone)]
pub struct Found {
    pub tier: Tier,
    pub build: Build,
    /// Radiator, pump and coolant; the CPU block is the build's cooler.
    pub loop_parts: Vec<PartSummary>,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Builds(Vec<Found>),
    /// The cheapest computer that runs it costs this much.
    TooExpensive(f64),
    Impossible,
}

struct Memory<'a> {
    cpu: &'a Cpu,
    ram: &'a Ram,
    sticks: f64,
    score: f64,
}

struct Cards<'a> {
    gpu: &'a Gpu,
    qty: f64,
    score: f64,
}

/// A CPU with its memory and the graphics: everything that sets the score.
#[derive(Clone, Copy)]
struct Core {
    memory: usize,
    cards: usize,
    price: f64,
    /// No computer around it costs less than this.
    least: f64,
    total: f64,
}

struct Search<'a> {
    memories: Vec<Memory<'a>>,
    cards: Vec<Cards<'a>>,
    boards: IndexMap<String, Vec<&'a Motherboard>>,
    coolers: IndexMap<String, Vec<&'a Cooler>>,
    cases: IndexMap<String, Vec<&'a Case>>,
    psus: Vec<&'a Psu>,
    drives: Vec<&'a StorageDrive>,
    /// Cheapest radiator for each case, by case id; `None` without a water loop.
    radiators: Option<IndexMap<String, &'static Cooler>>,
    /// Cheapest pump and coolant.
    pump: Option<(&'static Cooler, &'static Cooler)>,
    cpu_oc: bool,
    gpu_oc: bool,
}

fn by_price<T>(mut list: Vec<&T>, price: impl Fn(&T) -> &Js) -> Vec<&T> {
    list.sort_by(|a, b| price(a).num().total_cmp(&price(b).num()));
    list
}

/// For each CPU the memory worth considering: a dearer stick only if it scores more.
fn memories<'a>(cpus: &[&'a Cpu], rams: &[&'a Ram], r: &Request) -> Vec<Memory<'a>> {
    let mut found = Vec::new();
    for &cpu in cpus {
        let mut best: IndexMap<_, f64> = IndexMap::new();
        for &ram in rams {
            let size = ram.total_size_gb.num();
            // shortcut: two or four equal sticks, and any board but Mini-ITX is taken to have four slots.
            let sticks = if size * 2.0 >= r.needs.ram_gb { 2.0 } else { 4.0 };
            if size * sticks < r.needs.ram_gb {
                continue;
            }
            let score = estimate_cpu_score(cpu, ram, sticks, r.cpu_oc, TestMode::Standard);
            let kind = (extra::ram_ddr(&ram.id).map(|d| d as u8), sticks as u8);
            if score <= 0.0 || score < r.needs.cpu_score || best.get(&kind).is_some_and(|&b| score <= b) {
                continue;
            }
            if !fits(&Picks { sticks, ..Picks::default() }.with(Part::Cpu(cpu)).with(Part::Ram(ram))) {
                continue;
            }
            best.insert(kind, score);
            found.push(Memory { cpu, ram, sticks, score });
        }
    }
    found
}

impl<'a> Search<'a> {
    fn new(catalog: &'a Catalog, r: &Request) -> Option<Self> {
        let open = |level: &Js, percent: &Js| available(level, percent, r.level);
        let wanted = |filter: &str, value: &str| filter.is_empty() || filter == value;
        macro_rules! shop {
            ($list:expr) => {
                $list.iter().filter(|p| p.price.num() > 0.0 && open(&p.level, &p.percent_through))
            };
        }

        let cpus: Vec<&Cpu> = shop!(catalog.cpus)
            .filter(|c| wanted(&r.socket, &c.cpu_socket.text()) && wanted(&r.cpu_brand, &c.manufacturer))
            .filter(|c| !r.cpu_oc || c.can_overclock.truthy())
            .collect();
        let rams = by_price(shop!(catalog.rams).collect(), |m: &Ram| &m.price);
        // "AMD" and "NVIDIA" name the chip; most cards carry another maker's name.
        let chip = match r.gpu_brand.as_str() {
            "AMD" => "Radeon",
            "NVIDIA" => "GeForce",
            _ => "",
        };
        let mut cards = Vec::new();
        for gpu in shop!(catalog.gpus) {
            if (gpu.needs_loop() && !r.water_loop) || !gpu.chipset.text().to_lowercase().contains(&chip.to_lowercase()) || gpu.vram_gb.num() < r.needs.vram_gb {
                continue;
            }
            let most = if r.sli && supports_sli(gpu) { 2 } else { 1 };
            for qty in 1..=most {
                let qty = f64::from(qty);
                let score = estimate_gpu_score(gpu, qty, r.gpu_oc, TestMode::Standard);
                if score > 0.0 && score >= r.needs.gpu_score {
                    cards.push(Cards { gpu, qty, score });
                }
            }
        }

        let mut boards: IndexMap<String, Vec<&Motherboard>> = IndexMap::new();
        let all_boards = shop!(catalog.motherboards)
            .filter(|m| wanted(&r.socket, &m.cpu_socket.text()) && wanted(&r.mobo_size, &m.motherboard_size.text()))
            .filter(|m| !r.cpu_oc || m.can_overclock.truthy())
            .collect();
        for board in by_price(all_boards, |m: &Motherboard| &m.price) {
            boards.entry(board.cpu_socket.text()).or_default().push(board);
        }

        let loops = loop_parts();
        // In a loop the CPU block stands where the cooler would.
        let cooling: &[Cooler] = if r.water_loop { &loops.cpu_blocks } else { &catalog.coolers };
        let cooling = by_price(shop!(cooling).collect(), |c: &Cooler| &c.price);
        let coolers = boards
            .keys()
            .map(|socket| (socket.clone(), cooling.iter().copied().filter(|c| cooler_fits(socket, c)).collect()))
            .collect();

        let mut cases = by_price(shop!(catalog.cases).collect(), |c: &Case| &c.price);
        let mut radiators = None;
        let mut pump = None;
        if r.water_loop {
            let cheapest = |list: &'static [Cooler]| by_price(shop!(list).collect(), |c: &Cooler| &c.price).first().copied();
            pump = Some((cheapest(&loops.pumps)?, cheapest(&loops.coolants)?));
            let sorted = by_price(shop!(loops.radiators).collect(), |c: &Cooler| &c.price);
            // shortcut: the cheapest radiator that fits; its cooling power is not weighed against the heat.
            let found: IndexMap<String, &Cooler> = cases
                .iter()
                .filter_map(|case| {
                    let known = extra::case(&case.id);
                    let fits_case = |rad: &Cooler| {
                        known.is_none_or(|k| !k.excluded.contains(&rad.id) && (k.radiators.is_empty() || k.radiators.contains(&(rad.size.num() as u32))))
                    };
                    Some((case.id.clone(), sorted.iter().copied().find(|rad| fits_case(rad))?))
                })
                .collect();
            cases.retain(|c| found.contains_key(&c.id));
            radiators = Some(found);
        }
        let cases = boards
            .values()
            .flatten()
            .map(|m| m.motherboard_size.text())
            .map(|size| (size.clone(), cases.iter().copied().filter(|c| case_fits(c, &size)).collect()))
            .collect();

        let drives = shop!(catalog.storage)
            .filter(|s| wanted(&r.storage_type, &s.kind.text()) && s.size_gb.num() >= r.needs.storage_gb)
            .collect();
        Some(Search {
            memories: memories(&cpus, &rams, r),
            cards,
            boards,
            coolers,
            cases,
            psus: by_price(shop!(catalog.psus).collect(), |p: &Psu| &p.price),
            drives: by_price(drives, |s: &StorageDrive| &s.price),
            radiators,
            pump,
            cpu_oc: r.cpu_oc,
            gpu_oc: r.gpu_oc,
        })
    }

    fn cores(&self) -> Vec<Core> {
        let mut cores = Vec::with_capacity(self.memories.len() * self.cards.len());
        // The cheapest of each other part, whether or not they go together.
        let case = self.cases.values().flatten().map(|c| c.price.num()).fold(f64::INFINITY, f64::min);
        let shared = case
            + self.psus.first().map_or(0.0, |p| p.price.num())
            + self.drives.first().map_or(0.0, |d| d.price.num())
            + self.pump.map_or(0.0, |(pump, coolant)| pump.price.num() + coolant.price.num());
        for (m, memory) in self.memories.iter().enumerate() {
            let socket = memory.cpu.cpu_socket.text();
            let board = self.boards.get(&socket).and_then(|b| b.first());
            let cooler = self.coolers.get(&socket).and_then(|c| c.first());
            let (Some(board), Some(cooler)) = (board, cooler) else {
                continue;
            };
            let others = shared + board.price.num() + cooler.price.num();
            for (c, card) in self.cards.iter().enumerate() {
                let price = memory.cpu.price.num() + memory.ram.price.num() * memory.sticks + card.gpu.price.num() * card.qty;
                cores.push(Core {
                    memory: m,
                    cards: c,
                    price,
                    least: price + others,
                    total: combine(memory.score, card.score).total,
                });
            }
        }
        cores
    }

    /// The cheapest way to make a computer around `core` for less than `limit`.
    fn complete(&self, core: Core, limit: f64) -> Option<Found> {
        let (memory, card) = (&self.memories[core.memory], &self.cards[core.cards]);
        let (cpu, gpu, ram) = (memory.cpu, card.gpu, memory.ram);
        let chosen = Picks {
            gpu_qty: card.qty,
            sticks: memory.sticks,
            ..Picks::default()
        }
        .with(Part::Cpu(cpu))
        .with(Part::Gpu(gpu))
        .with(Part::Ram(ram));
        let watts = processor_watts(cpu, gpu, card.qty, self.cpu_oc, self.gpu_oc);
        let loop_price = self.pump.map_or(0.0, |(pump, coolant)| pump.price.num() + coolant.price.num());
        let shelves = Shelves {
            coolers: &self.coolers,
            cases: &self.cases,
            psus: &self.psus,
            drives: &self.drives,
        };
        // A hungry build needs a dearer supply; this spares trying every board for one that cannot be paid.
        let supply = self.psus.iter().find(|p| p.wattage.num() >= watts + 100.0)?;
        if core.least - self.psus[0].price.num() + supply.price.num() > limit {
            return None;
        }
        let socket = cpu.cpu_socket.text();
        let mut best: Option<(f64, &Motherboard, Rest)> = None;
        let mut under = limit;
        for &board in self.boards.get(&socket)? {
            let with_board = core.price + board.price.num() + loop_price;
            if with_board > under {
                break;
            }
            if (memory.sticks > 2.0 && board.motherboard_size.text() == "Mini-ITX") || !fits(&chosen.with(Part::Motherboard(board))) {
                continue;
            }
            let with_chosen = chosen.with(Part::Motherboard(board));
            let Some(rest) = shelves.complete(with_chosen, board, watts + 100.0, under - with_board) else {
                continue;
            };
            let radiator = self.radiators.as_ref().map_or(0.0, |r| r[&rest.case.id].price.num());
            let price = with_board + rest.price() + radiator;
            if price <= limit && best.as_ref().is_none_or(|b| price < b.0) {
                under = price;
                best = Some((price, board, rest));
            }
        }
        let (price, board, Rest { cooler, psu, case, drive }) = best?;
        let score = combine(memory.score, card.score);
        let loop_parts = match (&self.radiators, self.pump) {
            (Some(radiators), Some((pump, coolant))) => {
                let radiator = radiators[&case.id];
                vec![summary!(radiator), summary!(pump), summary!(coolant)]
            }
            _ => Vec::new(),
        };
        Some(Found {
            tier: Tier::Cheapest,
            build: Build {
                cpu: summary!(cpu),
                gpu: summary!(gpu),
                ram: summary!(ram, total_size_gb, frequency),
                ram_qty: memory.sticks,
                gpu_qty: card.qty,
                motherboard: summary!(board, motherboard_size),
                cooler: summary!(cooler),
                psu: summary!(psu, wattage),
                case: summary!(case),
                storage: summary!(drive, size_gb),
                total_price: price,
                cpu_score: score.cpu,
                gpu_score: score.gpu,
                total_score: score.total,
                rank: score.rank.name().into(),
                total_tdp: watts,
                cinebench: None,
            },
            loop_parts,
        })
    }

    /// `cores` must be sorted by `least`.
    fn cheapest(&self, cores: &[Core]) -> Option<Found> {
        let mut best: Option<Found> = None;
        for &core in cores {
            let limit = best.as_ref().map_or(f64::INFINITY, |b| b.build.total_price);
            if core.least >= limit {
                break;
            }
            if let Some(found) = self.complete(core, limit) {
                if found.build.total_price < limit {
                    best = Some(found);
                }
            }
        }
        best
    }

    /// `cores` must be sorted by score, highest first.
    fn strongest(&self, cores: &[Core], budget: f64) -> Option<Found> {
        cores.iter().filter(|c| c.least <= budget).find_map(|&c| self.complete(c, budget))
    }
}

pub fn search(catalog: &Catalog, r: &Request) -> Outcome {
    // Written this way so that a budget that is not a number stops here too.
    if !(r.budget > 0.0) {
        return Outcome::Impossible;
    }
    let Some(search) = Search::new(catalog, r) else { return Outcome::Impossible };
    // Nothing can be completed without these; do not try every combination to find that out.
    if search.psus.is_empty() || search.drives.is_empty() || search.cases.values().all(Vec::is_empty) {
        return Outcome::Impossible;
    }
    let mut cores = search.cores();
    cores.sort_by(|a, b| a.least.total_cmp(&b.least));
    let Some(cheapest) = search.cheapest(&cores) else {
        return Outcome::Impossible;
    };
    let low = cheapest.build.total_price;
    if low > r.budget {
        return Outcome::TooExpensive(low);
    }
    // Stable, so equal scores stay cheapest first.
    cores.sort_by(|a, b| b.total.total_cmp(&a.total));
    let mut found = vec![cheapest];
    if let Some(strongest) = search.strongest(&cores, r.budget) {
        let middle = search.strongest(&cores, (low + strongest.build.total_price) / 2.0);
        for (tier, next) in [(Tier::Middle, middle), (Tier::Strongest, Some(strongest))] {
            let Some(next) = next else { continue };
            let last = found.len() - 1;
            let (price, score) = (found[last].build.total_price, found[last].build.total_score);
            // A tier that adds no score over the one before it is not an option of its own,
            // and one that scores more for no more money takes its place.
            if next.build.total_score <= score {
                continue;
            }
            if next.build.total_price > price {
                found.push(Found { tier, ..next });
            } else {
                let tier = if found[last].tier == Tier::Cheapest { Tier::Cheapest } else { tier };
                found[last] = Found { tier, ..next };
            }
        }
    }
    Outcome::Builds(found)
}
