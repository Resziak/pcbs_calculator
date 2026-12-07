//! Which parts work together. Every picker and every search asks here.
use crate::extra::{self, Ddr};
use crate::js::Js;
use crate::overclock::rules::{board_power, ram_power, storage_power};
use crate::rules::supports_sli;
use crate::types::*;

/// Most RAM sticks any picker offers, whatever the board or CPU.
pub const MAX_STICKS: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Cpu,
    Gpu,
    Ram,
    Motherboard,
    Cooler,
    Psu,
    Storage,
    Case,
}

#[derive(Clone, Copy)]
pub enum Part<'a> {
    Cpu(&'a Cpu),
    Gpu(&'a Gpu),
    Ram(&'a Ram),
    Motherboard(&'a Motherboard),
    Cooler(&'a Cooler),
    Psu(&'a Psu),
    Storage(&'a StorageDrive),
    Case(&'a Case),
}

impl Part<'_> {
    pub fn slot(&self) -> Slot {
        match self {
            Self::Cpu(_) => Slot::Cpu,
            Self::Gpu(_) => Slot::Gpu,
            Self::Ram(_) => Slot::Ram,
            Self::Motherboard(_) => Slot::Motherboard,
            Self::Cooler(_) => Slot::Cooler,
            Self::Psu(_) => Slot::Psu,
            Self::Storage(_) => Slot::Storage,
            Self::Case(_) => Slot::Case,
        }
    }
}

/// What has been chosen so far.
#[derive(Clone, Copy)]
pub struct Picks<'a> {
    pub cpu: Option<&'a Cpu>,
    pub gpu: Option<&'a Gpu>,
    pub ram: Option<&'a Ram>,
    pub motherboard: Option<&'a Motherboard>,
    pub cooler: Option<&'a Cooler>,
    pub psu: Option<&'a Psu>,
    pub storage: Option<&'a StorageDrive>,
    pub case: Option<&'a Case>,
    pub gpu_qty: f64,
    pub sticks: f64,
}

impl Default for Picks<'_> {
    fn default() -> Self {
        Picks {
            cpu: None,
            gpu: None,
            ram: None,
            motherboard: None,
            cooler: None,
            psu: None,
            storage: None,
            case: None,
            gpu_qty: 1.0,
            sticks: 2.0,
        }
    }
}

impl<'a> Picks<'a> {
    pub fn with(mut self, part: Part<'a>) -> Self {
        match part {
            Part::Cpu(p) => self.cpu = Some(p),
            Part::Gpu(p) => self.gpu = Some(p),
            Part::Ram(p) => self.ram = Some(p),
            Part::Motherboard(p) => self.motherboard = Some(p),
            Part::Cooler(p) => self.cooler = Some(p),
            Part::Psu(p) => self.psu = Some(p),
            Part::Storage(p) => self.storage = Some(p),
            Part::Case(p) => self.case = Some(p),
        }
        self
    }
}

/// Picked parts that do not work together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub slots: Vec<Slot>,
}

fn listed(list: &Js, wanted: &str) -> bool {
    list.truthy() && list.text().split(',').map(str::trim).any(|s| !s.is_empty() && s == wanted)
}

pub(crate) fn cooler_fits(socket: &str, cooler: &Cooler) -> bool {
    if listed(&cooler.cpu_socket_list, socket) {
        return true;
    }
    let flag = match socket {
        "AM4" => &cooler.am4,
        "AM3" => &cooler.am3,
        "FM2" => &cooler.fm2,
        "LGA 1151 (Coffee Lake)" => &cooler.lga_1151_coffee_lake,
        "LGA 1151 (Kaby Lake)" => &cooler.lga_1151_kaby_lake,
        "LGA 1151 (Skylake)" => &cooler.lga_1151_skylake,
        "LGA 1200" => &cooler.lga_1200,
        "LGA 2011 v3" => &cooler.lga_2011_v3,
        "LGA 2066" => &cooler.lga_2066,
        "TR4" => &cooler.tr4,
        "sTRX4" => &cooler.strx4,
        _ => return false,
    };
    flag.is_true()
}

pub(crate) fn case_fits(case: &Case, size: &str) -> bool {
    if listed(&case.motherboard_size, size) {
        return true;
    }
    let flag = match size {
        "Mini-ITX" => &case.mini_itx,
        "Micro-ATX" => &case.micro_atx,
        "S-ATX" => &case.s_atx,
        "E-ATX" => &case.e_atx,
        "XL-ATX" => &case.xl_atx,
        _ => return false,
    };
    flag.is_true()
}

fn kind_is(cooler: &Cooler, word: &str) -> bool {
    cooler.kind.text().to_lowercase().contains(word)
}

/// Both given, and the first is larger.
fn longer(length: &Js, limit: &Js) -> bool {
    length.truthy() && limit.truthy() && length.num() > limit.num()
}

/// Rated and typical watts of what is picked, with the slots that count.
fn draw(p: &Picks) -> (f64, Vec<Slot>) {
    let mut slots = Vec::new();
    let mut watts = 0.0;
    let mut add = |slot: Slot, w: Option<f64>| {
        if let Some(w) = w {
            slots.push(slot);
            watts += w;
        }
    };
    add(Slot::Cpu, p.cpu.map(|c| c.wattage.num_or(0.0)));
    add(Slot::Gpu, p.gpu.map(|g| g.wattage.num_or(0.0) * p.gpu_qty));
    add(Slot::Ram, p.ram.map(|r| ram_power(r.total_size_gb.num_or(0.0), p.sticks)));
    add(Slot::Motherboard, p.motherboard.map(|m| board_power(&m.motherboard_size.text())));
    add(Slot::Storage, p.storage.map(|s| storage_power(&s.kind.text())));
    (watts, slots)
}

/// Rules the part lists alone can answer.
fn common_rules(p: &Picks, add: &mut impl FnMut(&[Slot])) {
    use Slot as S;
    if let (Some(cpu), Some(mb)) = (p.cpu, p.motherboard) {
        if cpu.cpu_socket.truthy() && mb.cpu_socket.truthy() && cpu.cpu_socket.text() != mb.cpu_socket.text() {
            add(&[S::Cpu, S::Motherboard]);
        }
    }
    if let Some(cooler) = p.cooler {
        let clashes = |socket: &Js| socket.truthy() && !cooler_fits(&socket.text(), cooler);
        match (p.cpu, p.motherboard) {
            (Some(cpu), _) if clashes(&cpu.cpu_socket) => add(&[S::Cpu, S::Cooler]),
            // Without a CPU the board says which socket the cooler goes on.
            (None, Some(mb)) if clashes(&mb.cpu_socket) => add(&[S::Cooler, S::Motherboard]),
            _ => {}
        }
    }
    if let (Some(mb), Some(case)) = (p.motherboard, p.case) {
        if mb.motherboard_size.truthy() && !case_fits(case, &mb.motherboard_size.text()) {
            add(&[S::Motherboard, S::Case]);
        }
    }
    if let (Some(cooler), Some(case)) = (p.cooler, p.case) {
        if kind_is(cooler, "air") && longer(&cooler.height, &case.max_cpu_fan_height) {
            add(&[S::Cooler, S::Case]);
        }
    }
    if let (Some(gpu), Some(case)) = (p.gpu, p.case) {
        if longer(&gpu.length, &case.max_gpu_length) {
            add(&[S::Gpu, S::Case]);
        }
    }
    if let (Some(psu), Some(case)) = (p.psu, p.case) {
        if psu.size.truthy() && case.psu_size.truthy() && !listed(&case.psu_size, &psu.size.text()) {
            add(&[S::Psu, S::Case]);
        }
    }
    if let Some(psu) = p.psu {
        let (watts, mut slots) = draw(p);
        if psu.wattage.truthy() && watts > psu.wattage.num() {
            slots.insert(0, S::Psu);
            add(&slots);
        }
    }
}

/// Rules that need the tables taken from the game files.
fn table_rules(p: &Picks, add: &mut impl FnMut(&[Slot])) {
    use Slot as S;
    let board = p.motherboard.and_then(|m| extra::board(&m.id));
    let ddr: Option<Ddr> = p.ram.and_then(|r| extra::ram_ddr(&r.id));
    let case = p.case.and_then(|c| extra::case(&c.id));
    let cpu_refuses = |d: Option<Ddr>| p.cpu.zip(d).is_some_and(|(c, d)| extra::cpu_supports(&c.id, d) == Some(false));

    if cpu_refuses(board.and_then(|b| b.ddr)) {
        add(&[S::Cpu, S::Motherboard]);
    }
    if cpu_refuses(ddr) {
        add(&[S::Cpu, S::Ram]);
    }
    if board.and_then(|b| b.ddr).zip(ddr).is_some_and(|(a, b)| a != b) {
        add(&[S::Ram, S::Motherboard]);
    }
    if let (Some(size), Some(max)) = (board.and_then(|b| b.size_mm), case.and_then(|c| c.max_board_mm)) {
        if size.0 > max.0 || size.1 > max.1 {
            add(&[S::Motherboard, S::Case]);
        }
    }
    if p.storage.is_some_and(|s| s.kind.text() == "M2") && board.is_some_and(|b| !b.m2) {
        add(&[S::Storage, S::Motherboard]);
    }
    if let (Some(gpu), Some(mb)) = (p.gpu, p.motherboard) {
        // The chip decides, not the maker of the card.
        let chip = gpu.chipset.text().to_lowercase();
        let link = if chip.contains("geforce") {
            Some(&mb.support_sli)
        } else {
            chip.contains("radeon").then_some(&mb.support_crossfire)
        };
        if p.gpu_qty > 1.0 && supports_sli(gpu) && link.is_some_and(|l| !l.is_missing() && !l.is_true()) {
            add(&[S::Gpu, S::Motherboard]);
        }
    }
    let Some(case) = case else { return };
    if let Some(psu) = p.psu {
        let length = extra::psu_length(&psu.id);
        let max = p.case.map(|c| &c.max_psu_length).filter(|m| m.truthy()).map(Js::num);
        if length.zip(max).is_some_and(|(l, m)| l > m) {
            add(&[S::Psu, S::Case]);
        }
        if !case.allows_non_modular && psu.modularity.text() == "None" {
            add(&[S::Psu, S::Case]);
        }
        let card = p.gpu.map(|g| g.length.num());
        if case
            .gpu_psu_limit
            .zip(card.zip(length))
            .is_some_and(|((gpu_max, psu_max), (gpu, psu))| gpu > gpu_max && psu > psu_max)
        {
            add(&[S::Gpu, S::Psu, S::Case]);
        }
    }
    if let Some(cooler) = p.cooler.filter(|c| kind_is(c, "water") && c.size.truthy()) {
        let radiator = extra::cooler_fans(&cooler.id).map(|fans| (cooler.size.num() as u32).saturating_mul(fans));
        if radiator.is_some_and(|r| !case.radiators.is_empty() && !case.radiators.contains(&r)) {
            add(&[S::Cooler, S::Case]);
        }
    }
    let picked = [
        (S::Cpu, p.cpu.map(|x| &x.id)),
        (S::Gpu, p.gpu.map(|x| &x.id)),
        (S::Ram, p.ram.map(|x| &x.id)),
        (S::Motherboard, p.motherboard.map(|x| &x.id)),
        (S::Cooler, p.cooler.map(|x| &x.id)),
        (S::Psu, p.psu.map(|x| &x.id)),
        (S::Storage, p.storage.map(|x| &x.id)),
    ];
    for (slot, id) in picked {
        if id.is_some_and(|id| case.excluded.contains(id)) {
            add(&[slot, S::Case]);
        }
    }
}

pub fn clashes(picks: &Picks) -> Vec<Clash> {
    let mut found: Vec<Clash> = Vec::new();
    let mut add = |slots: &[Slot]| {
        if !found.iter().any(|c| c.slots == slots) {
            found.push(Clash { slots: slots.to_vec() });
        }
    };
    common_rules(picks, &mut add);
    table_rules(picks, &mut add);
    found
}

pub fn fits(picks: &Picks) -> bool {
    clashes(picks).is_empty()
}

/// True when no clash involves `part`'s slot once it is put in place.
pub fn offered<'a>(picks: Picks<'a>, part: Part<'a>) -> bool {
    let slot = part.slot();
    !clashes(&picks.with(part)).iter().any(|c| c.slots.contains(&slot))
}

/// The CPU sockets of this game's parts.
pub fn sockets(catalog: &Catalog) -> Vec<String> {
    let mut found: Vec<String> = catalog.cpus.iter().filter(|c| c.cpu_socket.truthy()).map(|c| c.cpu_socket.text()).collect();
    found.sort();
    found.dedup();
    found
}

/// One line for each clash: the names of the parts that take part.
pub fn clash_names(picks: &Picks) -> Vec<String> {
    macro_rules! name {
        ($part:expr) => {
            $part.map(|p| format!("{} {}", p.manufacturer, p.part_name))
        };
    }
    let of = |slot: &Slot| match slot {
        Slot::Cpu => name!(picks.cpu),
        Slot::Gpu => name!(picks.gpu),
        Slot::Ram => name!(picks.ram),
        Slot::Motherboard => name!(picks.motherboard),
        Slot::Cooler => name!(picks.cooler),
        Slot::Psu => name!(picks.psu),
        Slot::Storage => name!(picks.storage),
        Slot::Case => name!(picks.case),
    };
    clashes(picks)
        .iter()
        .map(|c| c.slots.iter().filter_map(of).collect::<Vec<_>>().join(" + "))
        .collect()
}
