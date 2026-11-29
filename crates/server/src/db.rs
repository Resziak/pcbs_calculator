//! Reads the parts database once, at start.
use pcbs_core::types::Catalog;
use rusqlite::{Connection, OpenFlags};
use serde::de::DeserializeOwned;
use std::path::Path;

pub const TABLES: [&str; 8] = ["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"];

pub struct Store {
    /// JSON array per entry of `TABLES`.
    json: Vec<String>,
    catalog: Catalog,
}

fn list<T: DeserializeOwned>(json: &str, table: &str) -> Result<Vec<T>, String> {
    serde_json::from_str(json).map_err(|e| format!("Unreadable part in {table}: {e}"))
}

fn read(connection: &Connection) -> Result<Store, String> {
    let mut json = Vec::new();
    for table in TABLES {
        let fail = |e: rusqlite::Error| format!("Could not read table v2_{table}: {e}");
        let mut query = connection.prepare(&format!("SELECT data FROM v2_{table} ORDER BY pos")).map_err(fail)?;
        let rows: Vec<String> = query.query_map([], |row| row.get(0)).and_then(Iterator::collect).map_err(fail)?;
        json.push(format!("[{}]", rows.join(",")));
    }
    let catalog = Catalog {
        cpus: list(&json[0], "cpu")?,
        gpus: list(&json[1], "gpu")?,
        rams: list(&json[2], "ram")?,
        motherboards: list(&json[3], "motherboard")?,
        psus: list(&json[4], "psu")?,
        storage: list(&json[5], "storage")?,
        cases: list(&json[6], "cases")?,
        coolers: list(&json[7], "coolers")?,
    };
    Ok(Store { json, catalog })
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        if !path.exists() {
            return Err(format!("No database at {0}. Create it with: seed {0}", path.display()));
        }
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        read(&connection)
    }

    /// `None` for a table that does not exist.
    pub fn parts_json(&self, table: &str) -> Option<&str> {
        let index = TABLES.iter().position(|t| *t == table)?;
        Some(&self.json[index])
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
}
