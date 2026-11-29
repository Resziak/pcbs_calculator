#![allow(dead_code)]
use serde::de::DeserializeOwned;
use serde_json::Value;

pub fn list<T: DeserializeOwned>(name: &str) -> Vec<T> {
    let path = format!("{}/../../data/pcbs2/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Equal as JSON, comparing all numbers as f64.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

pub fn catalog() -> pcbs_core::types::Catalog {
    pcbs_core::types::Catalog {
        cpus: list("cpu"),
        gpus: list("gpu"),
        rams: list("ram"),
        motherboards: list("motherboard"),
        psus: list("psu"),
        storage: list("storage"),
        cases: list("cases"),
        coolers: list("coolers"),
    }
}
