//! The full build search behind `POST /api/build-maker`.
use crate::cinebench::{self, Cinebench, Target};
use crate::compat::{case_fits, cooler_fits, fits, Part, Picks};
use crate::js::{js_max, serialize_num, Js};
use crate::jssort;
use crate::overclock::preset::processor_watts;
use crate::rules::{is_locked, supports_sli};
use crate::scoring::{combine, estimate_cpu_score, estimate_gpu_score};
use crate::types::*;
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
}

pub(crate) struct Rest<'a> {
    pub(crate) cooler: &'a Cooler,
    pub(crate) psu: &'a Psu,
    pub(crate) case: &'a Case,
    pub(crate) drive: &'a StorageDrive,
}

impl Rest<'_> {
    pub(crate) fn price(&self) -> f64 {
        self.cooler.price.num() + self.psu.price.num() + self.case.price.num() + self.drive.price.num()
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
        let cooler = self
            .coolers
            .get(&key(&mb.cpu_socket))?
            .iter()
            .copied()
            .find(|c| c.price.num() <= rest && fits(&chosen.with(Part::Cooler(c))))?;
        rest -= cooler.price.num();
        let chosen = chosen.with(Part::Cooler(cooler));
        let max_watt = js_max(tdp * 1.5, tdp + 300.0);
        let (psu, case) = self
            .psus
            .iter()
            .copied()
            .filter(|p| p.wattage.num() >= tdp && p.wattage.num() <= max_watt && p.price.num() <= rest)
            .filter(|p| fits(&chosen.with(Part::Psu(p))))
            .find_map(|p| {
                let left = rest - p.price.num();
                let with_psu = chosen.with(Part::Psu(p));
                let case = cases.iter().copied().find(|c| !(c.price.num() > left) && fits(&with_psu.with(Part::Case(c))))?;
                Some((p, case))
            })?;
        rest -= psu.price.num() + case.price.num();
        let chosen = chosen.with(Part::Psu(psu)).with(Part::Case(case));
        let drive = self
            .drives
            .iter()
            .copied()
            .find(|s| s.price.num() <= rest && fits(&chosen.with(Part::Storage(s))))?;
        Some(Rest { cooler, psu, case, drive })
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
fn cinebench_builds(budget: f64, kind: Target, (target, offset): (f64, f64), cpu_oc: bool, candidates: Candidates, shelves: &Shelves) -> FullResponse {
    let gpus = cheapest_first(candidates.gpus.into_iter().filter(|g| g.price.num() > 0.0).collect(), |g: &Gpu| &g.price);
    let rams = cheapest_first(candidates.rams, |r: &Ram| &r.price);
    let build = |cpu: &Cpu| {
        let mbs = cheapest_first(candidates.boards.get(&key(&cpu.cpu_socket))?.clone(), |m: &Motherboard| &m.price);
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
                if !fits(&board) {
                    return None;
                }
                gpus.iter().copied().find_map(|gpu| {
                    let chosen = board.with(Part::Gpu(gpu));
                    let core = cpu.price.num() + gpu.price.num() + ram.price.num() * 2.0 + mb.price.num();
                    if core > budget || !fits(&chosen) {
                        return None;
                    }
                    let watts = processor_watts(cpu, gpu, 1.0, cpu_oc, false);
                    let tdp = watts + 100.0;
                    let Rest { cooler, psu, case, drive } = shelves.complete(chosen, mb, tdp, budget - core)?;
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
                        total_price: core + cooler.price.num() + psu.price.num() + case.price.num() + drive.price.num(),
                        cpu_score: reached,
                        gpu_score: 0.0,
                        total_score: reached,
                        rank: String::new(),
                        total_tdp: watts,
                        cinebench: Some(scores),
                    })
                })
            })
        })
    };
    let mut builds: Vec<Build> = candidates.cpus.into_iter().filter_map(build).collect();
    builds.sort_by(|a, b| a.total_price.total_cmp(&b.total_price));
    builds.truncate(5);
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
    let use_sli = request.use_sli.truthy() && !for_cinebench;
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

    let cpu_candidates: Vec<&Cpu> = catalog
        .cpus
        .iter()
        .filter(|c| {
            !wanted(&request.socket, &c.cpu_socket)
                && !(request.cpu_brand.truthy() && request.cpu_brand.as_str() != Some(c.manufacturer.as_str()))
                && !(c.price.num() > budget * if for_cinebench { 1.0 } else { 0.35 })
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
            !g.needs_loop()
                && (chip.is_empty() || g.chipset.text().to_lowercase().contains(&chip.to_lowercase()))
                && !(use_sli && !supports_sli(g))
                && !(g.price.num() > budget * 0.40)
                && !locked(&g.level, &g.percent_through)
        })
        .collect();
    let ram_candidates: Vec<&Ram> = catalog
        .rams
        .iter()
        .filter(|r| !(r.total_size_gb.num() < min_ram) && !(r.price.num() * 2.0 > budget * 0.10) && !locked(&r.level, &r.percent_through))
        .collect();
    let mb_candidates = catalog.motherboards.iter().filter(|m| {
        !wanted(&request.socket, &m.cpu_socket)
            && !wanted(&request.mobo_size, &m.motherboard_size)
            && !(m.price.num() > budget * 0.18)
            && !(o.cpu_oc && !m.can_overclock.truthy())
            && !locked(&m.level, &m.percent_through)
    });
    let in_range = |price: &Js, share: f64| !(price.num() <= 0.0 || price.num() > budget * share);
    let psus = cheapest_first(
        catalog
            .psus
            .iter()
            .filter(|p| in_range(&p.price, 0.12) && !locked(&p.level, &p.percent_through))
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
                    && !(s.price.num() > budget * 0.08)
                    && !locked(&s.level, &s.percent_through)
            })
            .collect(),
        |s: &StorageDrive| &s.price,
    );
    let case_candidates: Vec<&Case> = catalog
        .cases
        .iter()
        .filter(|c| in_range(&c.price, 0.12) && !locked(&c.level, &c.percent_through))
        .collect();
    let cooler_candidates: Vec<&Cooler> = catalog
        .coolers
        .iter()
        .filter(|c| in_range(&c.price, 0.08) && !locked(&c.level, &c.percent_through))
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
            let fitting = case_candidates.iter().copied().filter(|c| case_fits(c, &size)).collect();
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
    };
    if target_kind != Target::ThreeDMark {
        let candidates = Candidates {
            cpus: cpu_candidates,
            gpus: gpu_candidates,
            rams: ram_candidates,
            boards: &mbs_by_socket,
        };
        return cinebench_builds(budget, target_kind, (target, offset), o.cpu_oc, candidates, &shelves);
    }

    const MAX_TOTAL: usize = 200;
    let cpu_count = cpu_candidates.len().min(8);
    if cpu_count == 0 {
        return FullResponse::default();
    }
    let max_per_cpu = MAX_TOTAL.div_ceil(cpu_count);

    let mode = TestMode::parse(&o.mode).unwrap_or_default();
    let standard = mode == TestMode::Standard;
    let cpu_value = |c: &Cpu| {
        let score = if !standard && c.basic_cpu_score_tsx.truthy() {
            c.basic_cpu_score_tsx.num()
        } else {
            c.basic_cpu_score.num_or(0.0)
        };
        score / c.price.num_or(1.0)
    };
    let gpu_value = |g: &Gpu| estimate_gpu_score(g, gpu_qty, o.gpu_oc, mode) / g.price.num_or(1.0);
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
        if coolers_by_socket.get(&socket).is_none_or(Vec::is_empty) {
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
                let core_price = (cpu.price.num(), gpu.price.num() * gpu_qty, ram.price.num() * ram_qty);
                let mut for_mb = 0;

                for mb in mbs.iter().copied() {
                    if for_mb >= 2 || for_gpu >= 3 || for_cpu >= max_per_cpu || found.len() >= MAX_TOTAL {
                        break;
                    }
                    let core_total = core_price.0 + core_price.1 + core_price.2 + mb.price.num();
                    let rest = budget - core_total;
                    if rest < 0.0 {
                        continue;
                    }
                    let chosen = chosen.with(Part::Motherboard(mb));
                    if !fits(&chosen) {
                        continue;
                    }
                    let Some(Rest { cooler, psu, case, drive }) = shelves.complete(chosen, mb, tdp, rest) else {
                        continue;
                    };

                    found.push(Build {
                        cpu: summary!(cpu),
                        gpu: summary!(gpu),
                        ram: summary!(ram, total_size_gb, frequency),
                        ram_qty,
                        gpu_qty,
                        motherboard: summary!(mb, motherboard_size),
                        cooler: summary!(cooler),
                        psu: summary!(psu, wattage),
                        case: summary!(case),
                        storage: summary!(drive, size_gb),
                        total_price: core_total + cooler.price.num() + psu.price.num() + case.price.num() + drive.price.num(),
                        cpu_score: score.cpu,
                        gpu_score: score.gpu,
                        total_score: score.total,
                        rank: score.rank.name().into(),
                        total_tdp: watts,
                        cinebench: None,
                    });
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
