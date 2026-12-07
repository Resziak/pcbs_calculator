mod common;
use common::list;
use pcbs_core::calculator_state::{from_query, to_query, CalculatorState};
use pcbs_core::types::{Catalog, TestMode};

fn catalog() -> Catalog {
    Catalog {
        cpus: list("cpu"),
        gpus: list("gpu"),
        rams: list("ram"),
        ..Default::default()
    }
}

fn pairs(query: &str) -> Vec<(String, String)> {
    query.split('&').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect()
}

fn joined(state: &CalculatorState) -> String {
    to_query(state).iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join("&")
}

#[test]
fn a_bad_address_is_ignored() {
    let state = from_query(&pairs("cpu=nope&cpuFreq=abc&gpuQty=9&mode=bad"), &catalog());
    assert!(state.cpu_freq.is_nan());
    let default = CalculatorState::default();
    assert_eq!(
        (&state.cpu, state.gpu_quantity, state.test_mode),
        (&default.cpu, default.gpu_quantity, default.test_mode)
    );
    assert_eq!(joined(&state), "");
}

#[test]
fn a_full_address_survives_a_round_trip() {
    let c = catalog();
    let query = format!(
        "cpu={}&gpu={}&ram={}&mode=port_royal&cpuFreq=4050&gpuQty=2&gpuCore=1903&gpuMem=1153&ramQty=2&ramFreq=6400",
        c.cpus[0].id, c.gpus[0].id, c.rams[0].id
    );
    let state = from_query(&pairs(&query), &c);
    assert_eq!(state.test_mode, TestMode::PortRoyal);
    assert_eq!(state.effective_ram_freq, Some(6400.0));
    assert_eq!(joined(&state), query);
    assert_eq!(from_query(&pairs("ramQty=8"), &c).ram_quantity, 8.0);
    assert_eq!(from_query(&pairs("ramQty=99"), &c).ram_quantity, 8.0);
}
