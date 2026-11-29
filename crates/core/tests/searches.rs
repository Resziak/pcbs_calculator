mod common;
use common::*;
use pcbs_core::full_build;

#[test]
fn full_search_with_empty_body_is_empty() {
    let out = full_build::search(&catalog(), &serde_json::from_str("{}").unwrap());
    assert!(out.builds.is_empty());
}

/// An unreadable price makes a total NaN, which travels as null and is read back as 0.
#[test]
fn a_build_with_null_numbers_is_still_readable() {
    let part = r#"{"id":"a","part_name":"p","manufacturer":"m"}"#;
    let text = format!(
        r#"{{"cpu":{part},"gpu":{part},"ram":{part},"ramQty":2,"gpuQty":1,"motherboard":{part},"cooler":{part},"psu":{part},"case":{part},"storage":{part},"totalPrice":null,"cpuScore":1,"gpuScore":2,"totalScore":3,"rank":"Budget","totalTdp":null}}"#
    );
    let build: full_build::Build = serde_json::from_str(&text).unwrap();
    assert_eq!((build.total_price, build.total_tdp), (0.0, 0.0));
    assert_eq!(serde_json::to_value(&build).unwrap()["ramQty"].to_string(), "2");
}
