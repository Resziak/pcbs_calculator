//! Writes the part lists and `extra.json` from the game's `sharedassets0.assets`.
//!
//! Usage: cargo run -p pcbs_core --example regenerate -- <sharedassets0.assets>
use pcbs_core::import::Dataset;
use serde_json::Value;
use std::path::Path;

/// Same input, same bytes: the maps have no order of their own.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(list) => Value::Array(list.into_iter().map(sorted).collect()),
        other => other,
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("path to sharedassets0.assets");
    let mut data = Dataset::default();
    let read = data.add(&std::fs::read(&path).expect("readable game file"));
    assert!(data.missing().is_none(), "no parts of one kind in {path}: {read} read");
    // A set has no order either.
    let mut extra = serde_json::to_value(&data.extra).expect("extra data");
    if let Some(bench) = extra["open_bench"].as_array_mut() {
        bench.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let write = |file: &str, text: String| std::fs::write(root.join(file), text + "\n").expect("writable repository");
    write("src/extra.json", serde_json::to_string(&sorted(extra)).expect("json"));
    let catalog = serde_json::to_value(&data.catalog).expect("catalog");
    for (list, file) in [
        ("cpus", "cpu"),
        ("gpus", "gpu"),
        ("rams", "ram"),
        ("motherboards", "motherboard"),
        ("psus", "psu"),
        ("storage", "storage"),
        ("cases", "cases"),
        ("coolers", "coolers"),
    ] {
        let parts = &catalog[list];
        println!("{file}: {}", parts.as_array().map_or(0, Vec::len));
        write(&format!("../../data/pcbs2/{file}.json"), serde_json::to_string_pretty(parts).expect("json"));
    }
}
