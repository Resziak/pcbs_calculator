mod common;
use common::*;
use pcbs_core::compat::{fits, Part, Picks};
use pcbs_core::types::*;
use pcbs_core::{full_build, simple_build};
use serde_json::{json, Value};

fn by_id<'a, T>(list: &'a [T], id: &str, of: impl Fn(&T) -> &str) -> &'a T {
    list.iter().find(|p| of(p) == id).unwrap_or_else(|| panic!("{id}"))
}

fn full(c: &Catalog, body: Value) -> Vec<full_build::Build> {
    full_build::search(c, &serde_json::from_value(body).unwrap()).builds
}

fn simple(c: &Catalog, body: Value) -> Vec<simple_build::SimpleBuild> {
    simple_build::search(c, &serde_json::from_value(body).unwrap())
}

fn body(budget: f64, target: f64, kind: &str) -> Value {
    json!({"budget": budget, "targetScore": target, "scoreOffset": 0, "target": kind, "levelSandbox": true,
        // Both are ignored for a Cinebench target.
        "useSli": true, "gpuOc": true})
}

fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> bool {
    let all: Vec<_> = ids.collect();
    all.iter().enumerate().all(|(i, id)| !all[..i].contains(id))
}

#[test]
fn full_builds_reach_the_cinebench_target_cheaply() {
    let c = catalog();
    for (kind, target) in [("cb_multi", 1500.0), ("cb_single", 500.0), ("cb_multi", 0.0)] {
        let builds = full(&c, body(3000.0, target, kind));
        assert!(!builds.is_empty() && builds.len() <= 5, "{kind} {target}: {}", builds.len());
        assert!(distinct(builds.iter().map(|b| &b.cpu.id)));
        assert!(builds.windows(2).all(|w| w[0].total_price <= w[1].total_price));
        for b in &builds {
            let scores = b.cinebench.expect("scores");
            let reached = if kind == "cb_single" { scores.single } else { scores.multi };
            assert!(reached >= target && b.total_score == reached, "{b:?}");
            assert!(b.total_price <= 3000.0, "{b:?}");
            assert_eq!((b.gpu_qty, b.gpu_score), (1.0, 0.0));
            let picks = Picks::default()
                .with(Part::Cpu(by_id(&c.cpus, &b.cpu.id, |p| &p.id)))
                .with(Part::Ram(by_id(&c.rams, &b.ram.id, |p| &p.id)))
                .with(Part::Motherboard(by_id(&c.motherboards, &b.motherboard.id, |p| &p.id)))
                .with(Part::Cooler(by_id(&c.coolers, &b.cooler.id, |p| &p.id)))
                .with(Part::Psu(by_id(&c.psus, &b.psu.id, |p| &p.id)))
                .with(Part::Storage(by_id(&c.storage, &b.storage.id, |p| &p.id)))
                .with(Part::Case(by_id(&c.cases, &b.case.id, |p| &p.id)));
            let gpu = by_id(&c.gpus, &b.gpu.id, |p| &p.id);
            assert!(fits(&picks.with(Part::Gpu(gpu))), "{b:?}");
            let cheaper = c
                .gpus
                .iter()
                .find(|g| g.price.num() > 0.0 && g.price.num() < gpu.price.num() && fits(&picks.with(Part::Gpu(g))));
            assert!(cheaper.is_none(), "{} is cheaper than {}", cheaper.unwrap().id, gpu.id);
        }
    }
}

#[test]
fn simple_builds_reach_the_cinebench_target_cheaply() {
    let c = catalog();
    for (kind, target) in [("cb_multi", 1500.0), ("cb_single", 500.0), ("cb_multi", 0.0)] {
        let builds = simple(&c, body(3000.0, target, kind));
        assert!(!builds.is_empty() && builds.len() <= 10, "{kind} {target}: {}", builds.len());
        assert!(distinct(builds.iter().map(|b| &b.cpu.id)));
        assert!(builds.windows(2).all(|w| w[0].total_price <= w[1].total_price));
        for b in &builds {
            let scores = b.cinebench.expect("scores");
            assert!(if kind == "cb_single" { scores.single } else { scores.multi } >= target);
            assert!(b.total_price <= 3000.0 && b.gpu_qty == 1.0);
            assert!(fits(&Picks::default().with(Part::Cpu(&b.cpu)).with(Part::Ram(&b.ram)).with(Part::Gpu(&b.gpu))));
        }
    }
}

#[test]
fn an_offset_limits_how_far_over_the_target_a_build_goes() {
    let c = catalog();
    let mut request = body(10000.0, 3000.0, "cb_multi");
    request["scoreOffset"] = json!(500);
    let builds = full(&c, request.clone());
    assert!(!builds.is_empty());
    assert!(builds.iter().all(|b| (3000.0..=3500.0).contains(&b.total_score)));
    assert!(simple(&c, request).iter().all(|b| (3000.0..=3500.0).contains(&b.total_score)));
}

#[test]
fn unreachable_targets_give_nothing() {
    let c = catalog();
    assert!(full(&c, body(3000.0, 10_000_000.0, "cb_multi")).is_empty());
    assert!(simple(&c, body(3000.0, 10_000_000.0, "cb_multi")).is_empty());
}

#[test]
fn without_a_target_nothing_changes() {
    let c = catalog();
    let builds = full(&c, json!({"budget": 3000, "levelSandbox": true}));
    assert!(!builds.is_empty() && builds.iter().all(|b| b.cinebench.is_none()));
    assert!(simple(&c, json!({"budget": 3000})).iter().all(|b| b.cinebench.is_none()));
}

use pcbs_core::cinebench::Target;
use pcbs_core::upgrade::{current_cinebench, search_cinebench, Strategy, UpgradeRequest};

/// A Ryzen 5 1400 with two 16 GB sticks on the X570-I, and no graphics card given.
fn upgrade_request(target: f64) -> UpgradeRequest {
    serde_json::from_value(json!({
        "cpu": "CPU_AMD_10", "ram": "RAM_ThermalTake_02", "ramQuantity": 2, "motherboard": "Motherboard_ASUS_23",
        "budget": 2000, "targetScore": target, "offset": 100000,
    }))
    .unwrap()
}

#[test]
fn upgrades_reach_the_cinebench_target_with_cpu_and_memory_only() {
    let c = catalog();
    let now = current_cinebench(&c, &upgrade_request(0.0)).unwrap();
    // 3400 MHz with memory at the CPU's default of 2666.
    assert_eq!((now.multi, now.single), (1690.0, 424.0));
    let board = by_id(&c.motherboards, "Motherboard_ASUS_23", |p| &p.id);
    for (kind, step) in [(Target::Multi, 500.0), (Target::Single, 100.0)] {
        let target = now.of(kind) + step;
        let found = search_cinebench(&c, &upgrade_request(target), kind);
        assert!(!found.is_empty(), "{kind:?}");
        assert!(found.windows(2).all(|w| w[0].cost <= w[1].cost));
        for u in &found {
            assert!(u.new.of(kind) >= target && u.new.of(kind) > u.old.of(kind) && u.cost <= 2000.0);
            assert!(matches!(u.strategy, Strategy::Cpu | Strategy::Ram | Strategy::CpuRam));
            assert!(u.new_cpu || u.new_ram);
            assert!(fits(
                &Picks::default().with(Part::Cpu(&u.cpu)).with(Part::Ram(&u.ram)).with(Part::Motherboard(board))
            ));
        }
    }
}

#[test]
fn an_upgrade_must_beat_what_is_there_and_stay_within_the_offset() {
    let c = catalog();
    let mut request = upgrade_request(2500.0);
    request.offset = 200.0;
    assert!(search_cinebench(&c, &request, Target::Multi)
        .iter()
        .all(|u| (2500.0..=2700.0).contains(&u.new.multi)));
    let low = search_cinebench(&c, &upgrade_request(0.0), Target::Multi);
    assert!(low.iter().all(|u| u.new.multi > u.old.multi));
}
