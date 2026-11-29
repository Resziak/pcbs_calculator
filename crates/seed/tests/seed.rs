use std::{fs, path::Path, process::Command};

fn data() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

#[test]
fn a_duplicate_id_fails_and_leaves_no_database() {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("data");
    fs::create_dir_all(copy.join("pcbs2")).unwrap();
    for entry in fs::read_dir(data().join("pcbs2")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), copy.join("pcbs2").join(entry.file_name())).unwrap();
    }
    let file = copy.join("pcbs2/cpu.json");
    let mut rows: Vec<serde_json::Value> = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    rows.push(rows[0].clone());
    fs::write(&file, serde_json::to_string(&rows).unwrap()).unwrap();

    let db = tmp.path().join("dup.db");
    let run = Command::new(env!("CARGO_BIN_EXE_seed")).arg(&db).env("SEED_DIR", &copy).output().unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("pcbs2/cpu.json"));
    assert!(!db.exists());
}
