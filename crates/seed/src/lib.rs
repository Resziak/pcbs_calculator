//! Builds the SQLite database from the part lists in data/pcbs2/*.json.
use rusqlite::{params, Connection};
use std::{fs, path::Path};

const TABLES: [&str; 8] = ["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"];

/// Replaces `db` with a fresh database. On any failure no database is left behind.
pub fn build(data: &Path, db: &Path) -> Result<(), String> {
    if let Some(dir) = db.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    let _ = fs::remove_file(db);
    let result = fill(data, db);
    if result.is_err() {
        let _ = fs::remove_file(db);
    }
    result
}

fn fill(data: &Path, db: &Path) -> Result<(), String> {
    let mut connection = Connection::open(db).map_err(|e| format!("Could not create {}: {e}", db.display()))?;
    for table in TABLES {
        let file = format!("pcbs2/{table}.json");
        let count = load(&mut connection, &data.join(&file), &format!("v2_{table}")).map_err(|e| format!("Could not load {file}: {e}"))?;
        println!("{file}: {count} parts");
    }
    Ok(())
}

fn load(connection: &mut Connection, file: &Path, table: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(&fs::read_to_string(file)?)?;
    let tx = connection.transaction()?;
    // Each part is kept as JSON so booleans and nulls survive (SQLite has no boolean type).
    tx.execute_batch(&format!(
        "CREATE TABLE {table} (pos INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, data TEXT NOT NULL)"
    ))?;
    {
        let mut insert = tx.prepare(&format!("INSERT INTO {table} (pos, id, data) VALUES (?, ?, ?)"))?;
        for (pos, row) in rows.iter().enumerate() {
            let id = row["id"].as_str().ok_or("a part has no id")?;
            insert.execute(params![pos as i64, id, serde_json::to_string(row)?])?;
        }
    }
    tx.commit()?;
    Ok(rows.len())
}
