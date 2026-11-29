// Usage: seed [dbPath]   (lists are read from SEED_DIR, default data/)
use std::path::PathBuf;

fn main() {
    let data = PathBuf::from(std::env::var("SEED_DIR").unwrap_or_else(|_| "data".into()));
    let db = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| data.join("parts.db"));
    if let Err(error) = seed::build(&data, &db) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
