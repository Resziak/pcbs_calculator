mod common;
use common::*;
use pcbs_core::compat::{clashes, fits, Part, Picks};
use pcbs_core::overclock::preset::processor_watts;
use pcbs_core::types::*;
use pcbs_core::{full_build, scoring, simple_build, upgrade};
use serde_json::json;

fn by_id<'a, T>(list: &'a [T], id: &str, of: impl Fn(&T) -> &str) -> &'a T {
    list.iter().find(|p| of(p) == id).unwrap_or_else(|| panic!("{id}"))
}

fn picks_of<'a>(c: &'a Catalog, b: &full_build::Build) -> Picks<'a> {
    Picks {
        gpu_qty: b.gpu_qty,
        sticks: b.ram_qty,
        ..Picks::default()
    }
    .with(Part::Cpu(by_id(&c.cpus, &b.cpu.id, |p| &p.id)))
    .with(Part::Gpu(by_id(&c.gpus, &b.gpu.id, |p| &p.id)))
    .with(Part::Ram(by_id(&c.rams, &b.ram.id, |p| &p.id)))
    .with(Part::Motherboard(by_id(&c.motherboards, &b.motherboard.id, |p| &p.id)))
    .with(Part::Cooler(by_id(&c.coolers, &b.cooler.id, |p| &p.id)))
    .with(Part::Psu(by_id(&c.psus, &b.psu.id, |p| &p.id)))
    .with(Part::Storage(by_id(&c.storage, &b.storage.id, |p| &p.id)))
    .with(Part::Case(by_id(&c.cases, &b.case.id, |p| &p.id)))
}

fn full(c: &Catalog, body: serde_json::Value) -> Vec<full_build::Build> {
    full_build::search(c, &serde_json::from_value(body).unwrap()).builds
}

const BUDGETS: [f64; 3] = [1000.0, 3000.0, 20000.0];
const TARGETS: [f64; 3] = [0.0, 5000.0, 15000.0];

#[test]
fn full_builds_fit_and_stay_within_budget() {
    let mut seen = 0;
    let c = catalog();
    for budget in BUDGETS {
        for target in TARGETS {
            for sli in [false, true] {
                for b in full(&c, json!({"budget": budget, "targetScore": target, "useSli": sli, "levelSandbox": true})) {
                    seen += 1;
                    let found = clashes(&picks_of(&c, &b));
                    assert!(found.is_empty(), "{budget} {target} {sli}: {found:?} {b:?}");
                    assert!(b.total_price <= budget, "{budget} {target} {sli}: {} {b:?}", b.total_price);
                }
            }
        }
    }
    assert!(seen > 50, "{seen}");
}

/// The search that put DDR4 memory on DDR5 boards.
#[test]
fn a_large_budget_still_finds_builds_with_matching_memory() {
    let c = catalog();
    let builds = full(&c, json!({"budget": 20000, "targetScore": 15000, "levelSandbox": true}));
    assert!(!builds.is_empty());
    assert!(builds.iter().all(|b| fits(&picks_of(&c, b))));
}

/// Nothing the usual search finds may cost less, and more money may not change the answer.
#[test]
fn cheapest_builds_come_first_and_reach_the_target() {
    let c = catalog();
    for (target, offset, sli, water) in [
        (5000.0, 0.0, false, false),
        (8000.0, 1000.0, false, false),
        (15000.0, 0.0, true, false),
        (8000.0, 0.0, false, true),
    ] {
        let ask = |budget: f64, cheapest: bool| {
            let body = json!({"budget": budget, "targetScore": target, "scoreOffset": offset, "useSli": sli, "waterCpu": water, "waterMobo": water, "cheapest": cheapest});
            full(&c, body)
        };
        let found = ask(20000.0, true);
        assert_eq!(found.len(), 5, "{target}");
        assert!(found.windows(2).all(|w| w[0].total_price <= w[1].total_price && w[0].cpu.id != w[1].cpu.id));
        for b in &found {
            assert!(b.total_score >= target && (offset == 0.0 || b.total_score <= target + offset), "{b:?}");
            assert!(water || fits(&picks_of(&c, b)), "{b:?}");
        }
        let least = found[0].total_price;
        for budget in [least, 6000.0] {
            assert!(ask(budget, false).iter().all(|b| b.total_price >= least), "{target} {budget}");
            assert!(budget < least || ask(budget, true)[0].total_price == least, "{target} {budget}");
        }
        assert!(ask(least - 1.0, true).is_empty());

        let simple = |budget: f64, cheapest: bool| {
            let body = json!({"budget": budget, "targetScore": target, "scoreOffset": offset, "useSli": sli, "cheapest": cheapest});
            simple_build::search(&c, &serde_json::from_value(body).unwrap())
        };
        let found = simple(20000.0, true);
        assert!(!found.is_empty() && found.iter().all(|b| b.total_score >= target));
        assert!(found.windows(2).all(|w| w[0].total_price <= w[1].total_price && w[0].cpu.id != w[1].cpu.id));
        assert!(simple(3000.0, false).iter().all(|b| b.total_price >= found[0].total_price));
    }
}

#[test]
fn rgb_builds_have_only_rgb_parts() {
    let c = catalog();
    for (cheapest, water, target) in [(false, false, ""), (true, false, ""), (false, true, ""), (false, false, "cb_multi")] {
        let body = json!({"budget": 6000, "targetScore": 3000, "rgb": true, "cheapest": cheapest, "waterCpu": water, "target": target});
        let found = full(&c, body);
        assert!(!found.is_empty(), "{cheapest} {water} {target}");
        for b in &found {
            let coolers = if water { &pcbs_core::water::loop_parts().cpu_blocks } else { &c.coolers };
            let lights = [
                &by_id(&c.gpus, &b.gpu.id, |p| &p.id).lighting,
                &by_id(&c.rams, &b.ram.id, |p| &p.id).lighting,
                &by_id(&c.motherboards, &b.motherboard.id, |p| &p.id).lighting,
                &by_id(&c.cases, &b.case.id, |p| &p.id).lighting,
                &by_id(coolers, &b.cooler.id, |p| &p.id).lighting,
            ];
            assert!(lights.iter().all(|l| is_rgb(l)), "{b:?}");
        }
    }
}

/// A search that finds nothing tries the most combinations.
#[test]
fn a_hopeless_cheapest_search_ends_empty() {
    let c = catalog();
    for body in [
        json!({"budget": 20000, "targetScore": 1_000_000, "cheapest": true}),
        json!({"budget": 20000, "targetScore": 5000, "minRamGb": 9999, "cheapest": true}),
    ] {
        assert!(full(&c, body.clone()).is_empty(), "{body}");
    }
}

#[test]
fn simple_builds_pair_memory_the_cpu_takes() {
    let c = catalog();
    let mut seen = 0;
    for budget in BUDGETS {
        for target in TARGETS {
            let r = serde_json::from_value(json!({"budget": budget, "targetScore": target})).unwrap();
            for b in simple_build::search(&c, &r) {
                seen += 1;
                let picks = Picks::default().with(Part::Cpu(&b.cpu)).with(Part::Gpu(&b.gpu)).with(Part::Ram(&b.ram));
                assert!(fits(&picks), "{budget} {target}: {} {}", b.cpu.id, b.ram.id);
            }
        }
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn upgrades_fit_what_is_kept() {
    let c = catalog();
    let cpu = by_id(&c.cpus, "CPU_AMD_10", |p| &p.id);
    let gpu = by_id(&c.gpus, "GPU_AMD_5", |p| &p.id);
    let ram = by_id(&c.rams, "RAM_ThermalTake_02", |p| &p.id);
    let board = by_id(&c.motherboards, "Motherboard_ASUS_23", |p| &p.id);
    let case = by_id(&c.cases, "Case_OBT_6", |p| &p.id);
    let now = scoring::calc_total_score(
        scoring::calc_cpu_score(cpu, ram, 2.0, None, None),
        scoring::calc_gpu_score(gpu, None, None, Some(1.0)),
    );
    for with_parts in [true, false] {
        for step in [200.0, 2000.0, 6000.0] {
            let r: upgrade::UpgradeRequest = serde_json::from_value(json!({
                "cpu": cpu.id, "gpu": gpu.id, "ram": ram.id, "ramQuantity": 2,
                "motherboard": with_parts.then_some(&board.id), "case": with_parts.then_some(&case.id),
                "budget": 6000, "targetScore": now + step, "offset": 1_000_000,
            }))
            .unwrap();
            let results = upgrade::search(&c, &r).results;
            assert!(step > 2000.0 || !results.is_empty());
            for u in results {
                let picks = Picks {
                    sticks: 2.0,
                    gpu_qty: u.gpu_qty,
                    ..Picks::default()
                }
                .with(Part::Cpu(&u.cpu))
                .with(Part::Gpu(&u.gpu))
                .with(Part::Ram(&u.ram))
                // Without a board picked the current one is still there.
                .with(Part::Motherboard(board));
                let picks = if with_parts { picks.with(Part::Case(case)) } else { picks };
                let found = clashes(&picks);
                let socket_ok = with_parts || u.cpu.cpu_socket == cpu.cpu_socket;
                assert!(
                    socket_ok && found.is_empty(),
                    "{with_parts} {step}: {found:?} {} {} {}",
                    u.cpu.id,
                    u.gpu.id,
                    u.ram.id
                );
            }
        }
    }
}

#[test]
fn an_overclocked_build_gets_a_supply_for_the_overclocked_draw() {
    let c = catalog();
    let request = serde_json::from_value(serde_json::json!({"budget": 3000, "targetScore": 8000, "cpuOc": true, "gpuOc": true})).unwrap();
    let found = pcbs_core::full_build::search(&c, &request);
    assert!(!found.builds.is_empty());
    for build in found.builds {
        let cpu = c.cpus.iter().find(|p| p.id == build.cpu.id).unwrap();
        let gpu = c.gpus.iter().find(|p| p.id == build.gpu.id).unwrap();
        let draw = processor_watts(cpu, gpu, 1.0, true, true);
        assert!(draw > processor_watts(cpu, gpu, 1.0, false, false));
        assert!(build.psu.wattage.num() >= draw + 100.0, "{} W for {draw} W", build.psu.wattage.num());
    }
}

#[test]
fn the_gpu_brand_means_the_chip() {
    let c = catalog();
    for (brand, chip) in [("NVIDIA", "GeForce"), ("AMD", "Radeon")] {
        let request = serde_json::from_value(serde_json::json!({"budget": 3000, "targetScore": 8000, "gpuBrand": brand})).unwrap();
        let found = pcbs_core::full_build::search(&c, &request);
        assert!(!found.builds.is_empty(), "{brand}");
        for build in found.builds {
            let gpu = c.gpus.iter().find(|g| g.id == build.gpu.id).unwrap();
            assert!(gpu.chipset.text().contains(chip), "{brand}: {}", gpu.part_name);
        }
    }
}
