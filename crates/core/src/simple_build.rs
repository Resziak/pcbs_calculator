//! The "simple" build search (CPU, GPU and RAM only) run in the browser.
use crate::cinebench::{self, Cinebench, Target};
use crate::compat::{fits, Part, Picks};
use crate::js::Js;
use crate::overclock::preset::processor_watts;
use crate::rules::{available, supports_sli, LevelSettings};
use crate::scoring::{combine, estimate_cpu_score, estimate_gpu_score};
use crate::types::*;
use indexmap::IndexMap;
use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::HashSet;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SimpleRequest {
    pub level_settings: Option<LevelSettings>,
    pub budget: f64,
    pub remaining: f64,
    pub target_score: f64,
    pub score_offset: f64,
    pub use_sli: bool,
    pub cpu_oc: bool,
    pub gpu_oc: bool,
    pub min_ram_gb: f64,
    /// "cb_multi" or "cb_single"; anything else means 3DMark.
    pub target: String,
    /// The cheapest builds that reach the 3DMark target, not the strongest. Cinebench builds always are.
    pub cheapest: bool,
}

#[derive(Debug, Clone)]
pub struct SimpleBuild {
    pub cpu: Cpu,
    pub gpu: Gpu,
    pub ram: Ram,
    pub ram_qty: f64,
    pub gpu_qty: f64,
    pub total_price: f64,
    pub cpu_score: f64,
    pub gpu_score: f64,
    pub total_score: f64,
    pub rank: Rank,
    pub total_tdp: f64,
    /// Only for a Cinebench target; `total_score` is then the targeted one of the two.
    pub cinebench: Option<Cinebench>,
}

struct Found<'a> {
    cpu: &'a Cpu,
    gpu: &'a Gpu,
    ram: &'a Ram,
    price: f64,
    score: Score,
}

pub fn search(catalog: &Catalog, r: &SimpleRequest) -> Vec<SimpleBuild> {
    let budget = r.budget - r.remaining;
    if budget <= 0.0 {
        return Vec::new();
    }
    if Target::parse(&r.target) != Target::ThreeDMark {
        return cinebench_builds(catalog, r, budget);
    }
    let settings = r.level_settings;
    // How much of the budget one part may take. The cheapest build must not depend on the budget.
    let share = |usual: f64| if r.cheapest { 1.0 } else { usual };
    // A mod part without a price would always be the cheapest.
    let priced = |price: &Js| !r.cheapest || price.num() > 0.0;
    let cpus: Vec<&Cpu> = catalog
        .cpus
        .iter()
        .filter(|c| {
            priced(&c.price)
                && !(c.price.num() > budget * share(0.6))
                && !(r.cpu_oc && !c.can_overclock.truthy())
                && available(&c.level, &c.percent_through, settings)
        })
        .collect();
    let gpus: Vec<&Gpu> = catalog
        .gpus
        .iter()
        .filter(|g| {
            !g.needs_loop()
                && !(r.use_sli && !supports_sli(g))
                && priced(&g.price)
                && !(g.price.num() > budget * share(0.6))
                && available(&g.level, &g.percent_through, settings)
        })
        .collect();
    let rams: Vec<&Ram> = catalog
        .rams
        .iter()
        .filter(|m| {
            !(m.total_size_gb.num() < r.min_ram_gb)
                && priced(&m.price)
                && !(m.price.num() > budget * share(0.2))
                && available(&m.level, &m.percent_through, settings)
        })
        .collect();

    let gpu_qty = if r.use_sli { 2.0 } else { 1.0 };
    let ram_qty = 2.0;
    // Scores and prices that do not change from one combination to the next are worked out once.
    let gpu_facts: Vec<(f64, f64)> = gpus
        .iter()
        .map(|g| (g.price.num() * gpu_qty, estimate_gpu_score(g, gpu_qty, r.gpu_oc, TestMode::Standard)))
        .collect();
    let ram_prices: Vec<f64> = rams.iter().map(|m| m.price.num() * ram_qty).collect();
    // One entry per CPU and GPU pair: the RAM giving the highest score, or the lowest price.
    let mut found: IndexMap<(&str, &str), Found> = IndexMap::new();
    for &cpu in &cpus {
        let cpu_price = cpu.price.num();
        let takes: Vec<bool> = rams.iter().map(|m| fits(&Picks::default().with(Part::Cpu(cpu)).with(Part::Ram(m)))).collect();
        let cpu_scores: Vec<f64> = rams.iter().map(|m| estimate_cpu_score(cpu, m, ram_qty, r.cpu_oc, TestMode::Standard)).collect();
        for (&gpu, &(gpu_price, gpu_score)) in gpus.iter().zip(&gpu_facts) {
            let mut best: Option<Found> = None;
            for (((&ram, &ram_price), &cpu_score), &taken) in rams.iter().zip(&ram_prices).zip(&cpu_scores).zip(&takes) {
                if !taken {
                    continue;
                }
                let price = cpu_price + gpu_price + ram_price;
                if price > budget {
                    continue;
                }
                let score = combine(cpu_score, gpu_score);
                if score.total < r.target_score || (r.score_offset > 0.0 && score.total > r.target_score + r.score_offset) {
                    continue;
                }
                if best
                    .as_ref()
                    .is_none_or(|e| if r.cheapest { price < e.price } else { score.total > e.score.total })
                {
                    best = Some(Found { cpu, gpu, ram, price, score });
                }
            }
            if let Some(best) = best {
                found.insert((cpu.id.as_str(), gpu.id.as_str()), best);
            }
        }
    }

    let mut found: Vec<Found> = found.into_values().collect();
    let chosen = if r.cheapest {
        // One build for each CPU, as for a Cinebench target.
        found.sort_by(|a, b| a.price.total_cmp(&b.price));
        let mut used = HashSet::new();
        found.retain(|f| used.insert(f.cpu.id.as_str()));
        found.truncate(10);
        found
    } else {
        diverse(found, 10)
    };
    chosen
        .into_iter()
        .map(|f| SimpleBuild {
            cpu: f.cpu.clone(),
            gpu: f.gpu.clone(),
            ram: f.ram.clone(),
            ram_qty,
            gpu_qty,
            total_price: f.price,
            cpu_score: f.score.cpu,
            gpu_score: f.score.gpu,
            total_score: f.score.total,
            rank: f.score.rank,
            total_tdp: processor_watts(f.cpu, f.gpu, gpu_qty, r.cpu_oc, r.gpu_oc),
            cinebench: None,
        })
        .collect()
}

/// One build for each CPU that reaches the target, with the cheapest memory that does
/// and the cheapest graphics card; the cheapest builds first.
fn cinebench_builds(catalog: &Catalog, r: &SimpleRequest, budget: f64) -> Vec<SimpleBuild> {
    let kind = Target::parse(&r.target);
    let settings = r.level_settings;
    let cheapest = |a: f64, b: f64| a.total_cmp(&b);
    let mut gpus: Vec<&Gpu> = catalog
        .gpus
        .iter()
        .filter(|g| !g.needs_loop() && g.price.num() > 0.0 && !(g.price.num() > budget * 0.6) && available(&g.level, &g.percent_through, settings))
        .collect();
    gpus.sort_by(|a, b| cheapest(a.price.num(), b.price.num()));
    let mut rams: Vec<&Ram> = catalog
        .rams
        .iter()
        .filter(|m| !(m.total_size_gb.num() < r.min_ram_gb) && !(m.price.num() > budget * 0.2) && available(&m.level, &m.percent_through, settings))
        .collect();
    rams.sort_by(|a, b| cheapest(a.price.num(), b.price.num()));
    let Some(&gpu) = gpus.first() else { return Vec::new() };

    let mut builds: Vec<SimpleBuild> = catalog
        .cpus
        .iter()
        .filter(|c| !(r.cpu_oc && !c.can_overclock.truthy()) && available(&c.level, &c.percent_through, settings))
        .filter_map(|cpu| {
            rams.iter().find_map(|&ram| {
                let scores = cinebench::estimate(cpu, ram, r.cpu_oc)?;
                let reached = scores.of(kind);
                let over = r.score_offset > 0.0 && reached > r.target_score + r.score_offset;
                let price = cpu.price.num() + gpu.price.num() + ram.price.num() * 2.0;
                if reached < r.target_score || over || price > budget || !fits(&Picks::default().with(Part::Cpu(cpu)).with(Part::Ram(ram))) {
                    return None;
                }
                Some(SimpleBuild {
                    cpu: cpu.clone(),
                    gpu: gpu.clone(),
                    ram: ram.clone(),
                    ram_qty: 2.0,
                    gpu_qty: 1.0,
                    total_price: price,
                    cpu_score: reached,
                    gpu_score: 0.0,
                    total_score: reached,
                    rank: Rank::Error,
                    total_tdp: processor_watts(cpu, gpu, 1.0, r.cpu_oc, false),
                    cinebench: Some(scores),
                })
            })
        })
        .collect();
    builds.sort_by(|a, b| cheapest(a.total_price, b.total_price));
    builds.truncate(10);
    builds
}

fn diverse(mut sorted: Vec<Found>, max: usize) -> Vec<Found> {
    if sorted.len() <= 1 {
        return sorted;
    }
    sorted.sort_by(|a, b| b.score.total.partial_cmp(&a.score.total).unwrap_or(Ordering::Equal));
    let mut selected = vec![0];
    for i in 1..sorted.len() {
        if selected.len() >= max {
            break;
        }
        let b = &sorted[i];
        let used = selected.iter().any(|&s| sorted[s].cpu.id == b.cpu.id || sorted[s].gpu.id == b.gpu.id);
        let different = selected.iter().all(|&s| {
            let s = &sorted[s];
            usize::from(b.cpu.id != s.cpu.id) + usize::from(b.gpu.id != s.gpu.id) + usize::from(b.ram.id != s.ram.id) >= 2
        });
        if !used && different {
            selected.push(i);
        }
    }
    for i in 0..sorted.len() {
        if selected.len() >= max {
            break;
        }
        if !selected.contains(&i) {
            selected.push(i);
        }
    }
    let mut slots: Vec<Option<Found>> = sorted.into_iter().map(Some).collect();
    selected.into_iter().filter_map(|i| slots[i].take()).collect()
}
