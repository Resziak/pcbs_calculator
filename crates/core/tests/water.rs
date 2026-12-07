mod common;
use common::*;
use pcbs_core::full_build::{self, Build};
use pcbs_core::water::{blocks, loop_parts};
use serde_json::{json, Value};

/// Reading the part lists is slow in a debug build; once is enough.
fn parts() -> &'static pcbs_core::types::Catalog {
    static PARTS: std::sync::OnceLock<pcbs_core::types::Catalog> = std::sync::OnceLock::new();
    PARTS.get_or_init(catalog)
}

fn search(extra: &Value) -> Vec<Build> {
    let mut body = json!({"budget": 20000, "targetScore": 3000, "scoreOffset": 0});
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    full_build::search(parts(), &serde_json::from_value(body).unwrap()).builds
}

/// Builds found, each priced as the sum of its parts.
fn builds(extra: Value) -> Vec<Build> {
    let found = search(&extra);
    assert!(!found.is_empty(), "{extra}");
    for b in &found {
        let parts = [&b.cpu, &b.motherboard, &b.cooler, &b.psu, &b.case, &b.storage];
        let total: f64 = parts.iter().map(|p| p.price.num()).sum::<f64>()
            + b.gpu.price.num() * b.gpu_qty
            + b.ram.price.num() * b.ram_qty
            + b.loop_parts.iter().map(|p| p.price.num()).sum::<f64>();
        assert_eq!(b.total_price, total);
        assert!(total <= 20000.0);
    }
    found
}

fn has(b: &Build, part: &str) -> bool {
    b.loop_parts.iter().any(|p| p.id.contains(part))
}

fn cpu_block(b: &Build) -> bool {
    loop_parts().cpu_blocks.iter().any(|p| p.id == b.cooler.id)
}

#[test]
fn no_switch_means_no_loop() {
    assert!(builds(json!({})).iter().all(|b| b.loop_parts.is_empty()));
}

#[test]
fn each_switch_waters_its_own_part() {
    for target in ["", "cb_multi"] {
        for b in builds(json!({"waterCpu": true, "target": target})) {
            assert!(cpu_block(&b));
            assert!(has(&b, "RADIATOR") && has(&b, "PUMP") && has(&b, "COOLANT"));
        }
        for b in builds(json!({"waterRam": true, "target": target})) {
            assert!(blocks().ram.contains(&b.ram.id) && has(&b, "ALPHACOOL_RAM_WC_BLOCK_1") && !cpu_block(&b));
        }
        for b in builds(json!({"waterGpu": true, "target": target})) {
            let preblocked = parts().gpus.iter().any(|g| g.id == b.gpu.id && g.needs_loop());
            assert!(preblocked || has(&b, "GPU_WC_BLOCK"), "{}", b.gpu.id);
        }
        for b in builds(json!({"waterMobo": true, "target": target})) {
            let fit = &blocks().board[&b.motherboard.id];
            assert!(fit.is_empty() || fit.contains(&b.cooler.id) || b.loop_parts.iter().any(|p| fit.contains(&p.id)));
        }
    }
}

#[test]
fn two_cards_take_two_blocks() {
    for b in builds(json!({"waterGpu": true, "useSli": true, "targetScore": 10000})) {
        let n = b.loop_parts.iter().filter(|p| p.id.contains("GPU_WC_BLOCK")).count();
        assert!(n == 0 || n == 2);
    }
}

#[test]
fn a_locked_level_offers_no_loop() {
    assert!(search(&json!({"waterCpu": true, "level": 1})).is_empty());
}
