//! The upgrader search.
use crate::cinebench::{self, Cinebench, Target};
use crate::compat::{clashes, Picks, Slot};
use crate::extra;
use crate::js::{or, Js};
use crate::rules::{available, supports_sli, LevelSettings};
use crate::scoring::{calc_cpu_score, calc_gpu_score, calc_total_score, default_ram_speed, get_rank};
use crate::types::*;
use indexmap::IndexMap;
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpgradeRequest {
    pub cpu: String,
    pub gpu: String,
    pub ram: String,
    pub motherboard: Option<String>,
    /// Budget left after the reserve.
    #[serde(rename = "budget")]
    pub available: f64,
    pub target_score: f64,
    pub offset: f64,
    pub use_sli: bool,
    pub ram_quantity: f64,
    pub effective_ram_freq: Option<f64>,
    pub level_settings: Option<LevelSettings>,
    pub case: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Strategy {
    Cpu,
    Gpu,
    Ram,
    CpuGpu,
    CpuRam,
    GpuRam,
    All,
}

impl Strategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::Ram => "ram",
            Self::CpuGpu => "cpu_gpu",
            Self::CpuRam => "cpu_ram",
            Self::GpuRam => "gpu_ram",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpgradeResult {
    pub strategy: Strategy,
    pub cost: f64,
    pub old_total_score: f64,
    pub new_total_score: f64,
    pub score_delta: f64,
    pub cpu: Cpu,
    pub gpu: Gpu,
    pub ram: Ram,
    pub ram_qty: f64,
    pub gpu_qty: f64,
    pub rank: Rank,
    pub new_cpu: Option<Cpu>,
    pub new_gpu: Option<Gpu>,
    pub new_ram: Option<Ram>,
    pub new_ram_qty: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct UpgradeOutcome {
    pub results: Vec<UpgradeResult>,
    /// CPUs, GPUs and RAM kits that were considered.
    pub candidate_counts: (usize, usize, usize),
}

struct Current<'a> {
    cpu: &'a Cpu,
    gpu: &'a Gpu,
    ram: &'a Ram,
}

fn current<'a>(catalog: &'a Catalog, r: &UpgradeRequest) -> Option<Current<'a>> {
    Some(Current {
        cpu: catalog.cpus.iter().find(|p| p.id == r.cpu)?,
        gpu: catalog.gpus.iter().find(|p| p.id == r.gpu)?,
        ram: catalog.rams.iter().find(|p| p.id == r.ram)?,
    })
}

fn sli_quantity(r: &UpgradeRequest, gpu: &Gpu) -> f64 {
    if r.use_sli && supports_sli(gpu) {
        2.0
    } else {
        1.0
    }
}

/// The BIOS speed belongs to the kit that is there; any other runs at its default on the board.
fn ram_speed(r: &UpgradeRequest, cpu: &Cpu, ram: &Ram, board: Option<&Motherboard>) -> f64 {
    r.effective_ram_freq
        .filter(|_| ram.id == r.ram)
        .unwrap_or_else(|| default_ram_speed(cpu, ram, board))
}

fn board_of<'a>(catalog: &'a Catalog, r: &UpgradeRequest) -> Option<&'a Motherboard> {
    r.motherboard.as_ref().and_then(|id| catalog.motherboards.iter().find(|m| &m.id == id))
}

fn cpu_score(r: &UpgradeRequest, cpu: &Cpu, ram: &Ram, quantity: f64, board: Option<&Motherboard>) -> f64 {
    calc_cpu_score(cpu, ram, quantity, None, Some(ram_speed(r, cpu, ram, board)))
}

fn gpu_score(gpu: &Gpu, quantity: f64) -> f64 {
    calc_gpu_score(gpu, None, None, Some(quantity))
}

/// Score of the system as it is; 0 until CPU, GPU and RAM are all chosen.
pub fn current_total_score(catalog: &Catalog, r: &UpgradeRequest) -> f64 {
    current(catalog, r).map_or(0.0, |c| {
        calc_total_score(
            cpu_score(r, c.cpu, c.ram, or(r.ram_quantity, 1.0), board_of(catalog, r)),
            gpu_score(c.gpu, sli_quantity(r, c.gpu)),
        )
    })
}

/// A part considered for a swap, with the score the system would get from it alone.
struct Swap<'a, T> {
    part: &'a T,
    alone: f64,
    /// Position among the candidates of its kind.
    index: usize,
    price: f64,
    /// For a GPU: the number of cards and their score, which no other swap changes.
    cards: f64,
    score: f64,
}

impl<T> Clone for Swap<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Swap<'_, T> {}

struct Best<'a> {
    cost: f64,
    total: f64,
    cpu: Option<&'a Cpu>,
    gpu: Option<&'a Gpu>,
    ram: Option<&'a Ram>,
}

/// The board and case that stay, and what they say about replacement parts.
struct System<'a> {
    board: Option<&'a Motherboard>,
    case: Option<&'a Case>,
    socket: Option<&'a Js>,
    memory: Option<extra::Ddr>,
}

impl<'a> System<'a> {
    fn of(catalog: &'a Catalog, r: &UpgradeRequest, cpu: &'a Cpu, ram: &Ram) -> Self {
        let board = r.motherboard.as_ref().and_then(|id| catalog.motherboards.iter().find(|m| &m.id == id));
        let case = r.case.as_ref().and_then(|id| catalog.cases.iter().find(|c| &c.id == id));
        // An unpicked board is still there: it keeps the socket and the memory type.
        let implied = board.is_none();
        let socket = board.map(|m| &m.cpu_socket).or(implied.then_some(&cpu.cpu_socket)).filter(|s| s.truthy());
        let memory = implied.then(|| extra::ram_ddr(&ram.id)).flatten();
        System { board, case, socket, memory }
    }

    /// Allowed, affordable and on the right socket; whether it is any faster is the search's question.
    fn may_replace_cpu(&self, c: &Cpu, now: &Cpu, budget: f64, settings: Option<LevelSettings>) -> bool {
        available(&c.level, &c.percent_through, settings) && c.id != now.id && c.price.num() <= budget && self.socket.is_none_or(|s| &c.cpu_socket == s)
    }

    /// Faster or larger than the current kit, and neither slower nor smaller.
    fn may_replace_ram(&self, m: &Ram, now: &Ram, budget: f64, quantity: f64, settings: Option<LevelSettings>) -> bool {
        let (speed, size) = (m.frequency.num(), m.total_size_gb.num());
        let (had_speed, had_size) = (now.frequency.num(), now.total_size_gb.num());
        available(&m.level, &m.percent_through, settings)
            && m.id != now.id
            && m.price.num() * quantity <= budget
            && self.memory.is_none_or(|d| extra::ram_ddr(&m.id) == Some(d))
            && speed >= had_speed
            && size >= had_size
            && (speed > had_speed || size > had_size)
    }
}

pub fn search<'a>(catalog: &'a Catalog, r: &UpgradeRequest) -> UpgradeOutcome {
    let Some(now) = current(catalog, r) else { return UpgradeOutcome::default() };
    let budget = r.available;
    if budget <= 0.0 {
        return UpgradeOutcome::default();
    }
    let settings = r.level_settings;
    let system = System::of(catalog, r, now.cpu, now.ram);
    let (board, case) = (system.board, system.case);
    let quantity = or(r.ram_quantity, 1.0);
    let old_total = current_total_score(catalog, r);
    let base_cpu = cpu_score(r, now.cpu, now.ram, quantity, board);
    let base_gpu = gpu_score(now.gpu, sli_quantity(r, now.gpu));
    let num = |v: &Js| v.num();

    let cpus: Vec<_> = catalog
        .cpus
        .iter()
        .filter(|c| system.may_replace_cpu(c, now.cpu, budget, settings) && num(&c.basic_cpu_score) > num(&now.cpu.basic_cpu_score))
        .enumerate()
        .map(|(index, part)| Swap {
            part,
            index,
            price: num(&part.price),
            cards: 0.0,
            score: 0.0,
            alone: calc_total_score(cpu_score(r, part, now.ram, quantity, board), base_gpu),
        })
        .collect();
    let gpus: Vec<_> = catalog
        .gpus
        .iter()
        .filter(|g| {
            available(&g.level, &g.percent_through, settings)
                && !g.needs_loop()
                && g.id != now.gpu.id
                && num(&g.price) <= budget
                && (!r.use_sli || supports_sli(g))
                && num(&g.single_gpu_graphics_score) > num(&now.gpu.single_gpu_graphics_score)
        })
        .enumerate()
        .map(|(index, part)| {
            let cards = sli_quantity(r, part);
            let score = gpu_score(part, cards);
            Swap {
                part,
                index,
                price: num(&part.price),
                cards,
                score,
                alone: calc_total_score(base_cpu, score),
            }
        })
        .collect();
    let rams: Vec<_> = catalog
        .rams
        .iter()
        .filter(|m| system.may_replace_ram(m, now.ram, budget, quantity, settings))
        .enumerate()
        .map(|(index, part)| Swap {
            part,
            index,
            price: num(&part.price),
            cards: 0.0,
            score: 0.0,
            alone: calc_total_score(cpu_score(r, now.cpu, part, quantity, board), base_gpu),
        })
        .collect();

    let now_cards = sli_quantity(r, now.gpu);
    let now_gpu_score = gpu_score(now.gpu, now_cards);
    // CPU score of each CPU and RAM pair, worked out once. Slot 0 is the current part.
    let width = rams.len() + 1;
    let mut pairs: Vec<Option<f64>> = vec![None; (cpus.len() + 1) * width];

    let mut best: IndexMap<Strategy, Best> = IndexMap::new();
    let mut attempt = |strategy: Strategy, new_cpu: Option<Swap<'a, Cpu>>, new_gpu: Option<Swap<'a, Gpu>>, new_ram: Option<Swap<'a, Ram>>| {
        let cpu = new_cpu.map_or(now.cpu, |o| o.part);
        let ram = new_ram.map_or(now.ram, |o| o.part);
        let gq = new_gpu.map_or(now_cards, |o| o.cards);
        let cost = new_cpu.map_or(0.0, |o| o.price) + new_gpu.map_or(0.0, |o| o.price * gq) + new_ram.map_or(0.0, |o| o.price * r.ram_quantity);
        if cost > budget {
            return;
        }
        let slot = new_cpu.map_or(0, |o| o.index + 1) * width + new_ram.map_or(0, |o| o.index + 1);
        let cs = *pairs[slot].get_or_insert_with(|| cpu_score(r, cpu, ram, r.ram_quantity, board));
        let gs = new_gpu.map_or(now_gpu_score, |o| o.score);
        let total = calc_total_score(cs, gs);
        if total < r.target_score || total > r.target_score + r.offset || total <= old_total {
            return;
        }
        // With several swaps, each must add something over making it alone.
        let swapped = usize::from(new_cpu.is_some()) + usize::from(new_gpu.is_some()) + usize::from(new_ram.is_some());
        if swapped > 1 {
            let alone = [new_cpu.map(|o| o.alone), new_gpu.map(|o| o.alone), new_ram.map(|o| o.alone)];
            if alone.into_iter().flatten().any(|a| total <= a) {
                return;
            }
        }
        if let (Strategy::All, Some(c), Some(g), Some(_)) = (strategy, new_cpu, new_gpu, new_ram) {
            if total <= calc_total_score(cs, base_gpu) || total <= calc_total_score(base_cpu, gs) {
                return;
            }
            let pair = calc_total_score(cpu_score(r, c.part, now.ram, quantity, board), g.score);
            if total <= pair {
                return;
            }
        }
        let delta = total - old_total;
        let better = best.get(&strategy).is_none_or(|b| {
            let old_delta = b.total - old_total;
            delta > old_delta || (delta == old_delta && cost < b.cost)
        });
        if better {
            // Only the new parts are judged; a clash among parts already owned is not the search's doing.
            let picks = Picks {
                cpu: Some(cpu),
                ram: Some(ram),
                gpu: Some(new_gpu.map_or(now.gpu, |o| o.part)),
                motherboard: board,
                case,
                gpu_qty: gq,
                sticks: quantity,
                ..Picks::default()
            };
            let swapped = [(Slot::Cpu, new_cpu.is_some()), (Slot::Gpu, new_gpu.is_some()), (Slot::Ram, new_ram.is_some())];
            if clashes(&picks)
                .iter()
                .any(|c| swapped.iter().any(|&(slot, new)| new && c.slots.contains(&slot)))
            {
                return;
            }
            best.insert(
                strategy,
                Best {
                    cost,
                    total,
                    cpu: new_cpu.map(|o| o.part),
                    gpu: new_gpu.map(|o| o.part),
                    ram: new_ram.map(|o| o.part),
                },
            );
        }
    };

    for &c in &cpus {
        attempt(Strategy::Cpu, Some(c), None, None);
    }
    for &g in &gpus {
        attempt(Strategy::Gpu, None, Some(g), None);
    }
    for &m in &rams {
        attempt(Strategy::Ram, None, None, Some(m));
    }
    for &c in &cpus {
        for &g in &gpus {
            attempt(Strategy::CpuGpu, Some(c), Some(g), None);
        }
    }
    for &c in &cpus {
        for &m in &rams {
            attempt(Strategy::CpuRam, Some(c), None, Some(m));
        }
    }
    for &g in &gpus {
        for &m in &rams {
            attempt(Strategy::GpuRam, None, Some(g), Some(m));
        }
    }
    for &c in &cpus {
        for &g in &gpus {
            for &m in &rams {
                attempt(Strategy::All, Some(c), Some(g), Some(m));
            }
        }
    }

    let mut results: Vec<UpgradeResult> = best
        .into_iter()
        .map(|(strategy, b)| {
            let gpu = b.gpu.unwrap_or(now.gpu);
            UpgradeResult {
                strategy,
                cost: b.cost,
                old_total_score: old_total,
                new_total_score: b.total,
                score_delta: b.total - old_total,
                cpu: b.cpu.unwrap_or(now.cpu).clone(),
                gpu: gpu.clone(),
                ram: b.ram.unwrap_or(now.ram).clone(),
                ram_qty: r.ram_quantity,
                gpu_qty: sli_quantity(r, gpu),
                rank: get_rank(b.total),
                new_cpu: b.cpu.cloned(),
                new_gpu: b.gpu.cloned(),
                new_ram: b.ram.cloned(),
                new_ram_qty: b.ram.map(|_| r.ram_quantity),
            }
        })
        .collect();
    results.sort_by(|a, b| {
        a.cost
            .partial_cmp(&b.cost)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.score_delta.partial_cmp(&a.score_delta).unwrap_or(std::cmp::Ordering::Equal))
    });
    UpgradeOutcome {
        results,
        candidate_counts: (cpus.len(), gpus.len(), rams.len()),
    }
}

#[derive(Debug, Clone)]
pub struct CinebenchUpgrade {
    /// `Cpu`, `Ram` or `CpuRam`.
    pub strategy: Strategy,
    pub cost: f64,
    pub old: Cinebench,
    pub new: Cinebench,
    /// The parts after the upgrade.
    pub cpu: Cpu,
    pub ram: Ram,
    pub ram_qty: f64,
    pub new_cpu: bool,
    pub new_ram: bool,
}

/// Memory at its default speed unless a BIOS speed is given.
fn cinebench_with(cpu: &Cpu, ram: &Ram, bios_mhz: Option<f64>, board: Option<&Motherboard>) -> Option<Cinebench> {
    let ram_mhz = bios_mhz.unwrap_or_else(|| default_ram_speed(cpu, ram, board));
    cinebench::score(cpu, ram, cpu.frequency.num(), ram_mhz)
}

/// Cinebench of the system as it is; no graphics card needed.
pub fn current_cinebench(catalog: &Catalog, r: &UpgradeRequest) -> Option<Cinebench> {
    let cpu = catalog.cpus.iter().find(|p| p.id == r.cpu)?;
    let ram = catalog.rams.iter().find(|p| p.id == r.ram)?;
    cinebench_with(cpu, ram, r.effective_ram_freq, board_of(catalog, r))
}

/// The best CPU, memory, and CPU with memory swaps that land on the target.
pub fn search_cinebench(catalog: &Catalog, r: &UpgradeRequest, target: Target) -> Vec<CinebenchUpgrade> {
    let find = || {
        let cpu = catalog.cpus.iter().find(|p| p.id == r.cpu)?;
        let ram = catalog.rams.iter().find(|p| p.id == r.ram)?;
        Some((cpu, ram, current_cinebench(catalog, r)?))
    };
    let Some((now_cpu, now_ram, old)) = find() else { return Vec::new() };
    let budget = r.available;
    if budget <= 0.0 {
        return Vec::new();
    }
    let system = System::of(catalog, r, now_cpu, now_ram);
    let quantity = or(r.ram_quantity, 1.0);
    let gpu = catalog.gpus.iter().find(|p| p.id == r.gpu);
    let cpus: Vec<&Cpu> = catalog
        .cpus
        .iter()
        .filter(|c| system.may_replace_cpu(c, now_cpu, budget, r.level_settings))
        .collect();
    let rams: Vec<&Ram> = catalog
        .rams
        .iter()
        .filter(|m| system.may_replace_ram(m, now_ram, budget, quantity, r.level_settings))
        .collect();

    let score = |cpu: &Cpu, ram: Option<&Ram>| match ram {
        // The BIOS speed belongs to the kit that is there, not to a new one.
        Some(new) => cinebench_with(cpu, new, None, system.board),
        None => cinebench_with(cpu, now_ram, r.effective_ram_freq, system.board),
    };
    let mut best: IndexMap<Strategy, CinebenchUpgrade> = IndexMap::new();
    let mut attempt = |strategy: Strategy, new_cpu: Option<&Cpu>, new_ram: Option<&Ram>| {
        let cpu = new_cpu.unwrap_or(now_cpu);
        let ram = new_ram.unwrap_or(now_ram);
        let cost = new_cpu.map_or(0.0, |c| c.price.num()) + new_ram.map_or(0.0, |m| m.price.num() * quantity);
        if cost > budget {
            return;
        }
        let Some(new) = score(cpu, new_ram) else { return };
        let reached = new.of(target);
        if reached < r.target_score || reached > r.target_score + r.offset || reached <= old.of(target) {
            return;
        }
        // With both swapped, each must add something over making it alone.
        if let (Some(c), Some(m)) = (new_cpu, new_ram) {
            let alone = [score(c, None), score(now_cpu, Some(m))];
            if alone.into_iter().flatten().any(|a| reached <= a.of(target)) {
                return;
            }
        }
        let better = best
            .get(&strategy)
            .is_none_or(|b| reached > b.new.of(target) || (reached == b.new.of(target) && cost < b.cost));
        let swapped = [(Slot::Cpu, new_cpu.is_some()), (Slot::Ram, new_ram.is_some())];
        let picks = Picks {
            cpu: Some(cpu),
            gpu,
            ram: Some(ram),
            motherboard: system.board,
            case: system.case,
            sticks: quantity,
            ..Picks::default()
        };
        if better
            && !clashes(&picks)
                .iter()
                .any(|c| swapped.iter().any(|&(slot, new)| new && c.slots.contains(&slot)))
        {
            best.insert(
                strategy,
                CinebenchUpgrade {
                    strategy,
                    cost,
                    old,
                    new,
                    cpu: cpu.clone(),
                    ram: ram.clone(),
                    ram_qty: quantity,
                    new_cpu: new_cpu.is_some(),
                    new_ram: new_ram.is_some(),
                },
            );
        }
    };
    for &c in &cpus {
        attempt(Strategy::Cpu, Some(c), None);
    }
    for &m in &rams {
        attempt(Strategy::Ram, None, Some(m));
    }
    for &c in &cpus {
        for &m in &rams {
            attempt(Strategy::CpuRam, Some(c), Some(m));
        }
    }

    let mut results: Vec<CinebenchUpgrade> = best.into_values().collect();
    results.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(b.new.of(target).total_cmp(&a.new.of(target))));
    results
}
