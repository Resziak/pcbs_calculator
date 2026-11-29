mod common;
use common::*;
use pcbs_core::upgrade::{self, UpgradeRequest};
use serde_json::{json, Value};

fn request(body: Value) -> UpgradeRequest {
    serde_json::from_value(body).unwrap()
}

#[test]
fn strategies_have_distinct_names() {
    use upgrade::Strategy::*;
    let names = [Cpu, Gpu, Ram, CpuGpu, CpuRam, GpuRam, All].map(upgrade::Strategy::as_str);
    assert_eq!(names, ["cpu", "gpu", "ram", "cpu_gpu", "cpu_ram", "gpu_ram", "all"]);
}

#[test]
fn nothing_is_offered_without_a_system_or_a_budget() {
    let c = catalog();
    let owned = json!({"cpu": "CPU_AMD_10", "gpu": "GPU_AMD_5", "ram": "RAM_ThermalTake_02", "ramQuantity": 2});
    assert_eq!(upgrade::current_total_score(&c, &request(json!({}))), 0.0);
    assert!(upgrade::search(&c, &request(json!({"budget": 5000}))).results.is_empty());
    assert!(upgrade::current_total_score(&c, &request(owned.clone())) > 0.0);
    assert!(upgrade::search(&c, &request(owned)).results.is_empty());
}

#[test]
fn every_offer_is_in_range_affordable_and_cheapest_first() {
    let c = catalog();
    let mut seen = std::collections::HashSet::new();
    for (sli, sandbox) in [(false, true), (false, false), (true, true)] {
        let mut body = json!({"cpu": "CPU_AMD_10", "gpu": "GPU_AMD_5", "ram": "RAM_ThermalTake_02", "ramQuantity": 2,
            "useSli": sli, "budget": 6000, "offset": 500,
            "levelSettings": {"level": 15, "percent": 0, "isSandbox": sandbox}});
        let now = upgrade::current_total_score(&c, &request(body.clone()));
        for step in (1..=30).map(|n| f64::from(n) * 300.0) {
            body["targetScore"] = json!(now + step);
            let results = upgrade::search(&c, &request(body.clone())).results;
            assert!(results.windows(2).all(|w| w[0].cost <= w[1].cost));
            for u in results {
                seen.insert(u.strategy);
                assert!(u.cost <= 6000.0, "{u:?}");
                assert!(u.new_total_score >= now + step && u.new_total_score <= now + step + 500.0, "{u:?}");
                assert_eq!(u.score_delta, u.new_total_score - u.old_total_score);
            }
        }
    }
    assert!(seen.len() >= 3, "{seen:?}");
}
