//! Part lists: the player's own if loaded, otherwise from the server, each fetched once.
use crate::browser::restore_scroll;
use crate::custom;
use gloo_net::http::Request;
use leptos::prelude::*;
use pcbs_core::types::Catalog;
use serde_json::from_str;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, String>> = RefCell::default();
}

async fn text(table: &'static str) -> Result<String, String> {
    if let Some(saved) = CACHE.with(|c| c.borrow().get(table).cloned()) {
        return Ok(saved);
    }
    let url = format!("/api/parts?table={table}");
    let response = Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    let body = response.text().await.map_err(|e| e.to_string())?;
    CACHE.with(|c| c.borrow_mut().insert(table, body.clone()));
    Ok(body)
}

const TABLES: [&str; 8] = ["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"];

/// Every list the app ships with, whatever the player has loaded.
pub async fn builtin() -> Result<Catalog, String> {
    fetch(&TABLES).await
}

/// A catalog holding at least the listed tables.
async fn load(tables: &[&'static str]) -> Result<Arc<Catalog>, String> {
    match custom::active() {
        Some(own) => Ok(own.catalog),
        None => fetch(tables).await.map(Arc::new),
    }
}

/// A catalog holding only the listed tables.
async fn fetch(tables: &[&'static str]) -> Result<Catalog, String> {
    let mut catalog = Catalog::default();
    for &table in tables {
        let json = text(table).await?;
        let fail = |e: serde_json::Error| format!("{table}: {e}");
        match table {
            "cpu" => catalog.cpus = from_str(&json).map_err(fail)?,
            "gpu" => catalog.gpus = from_str(&json).map_err(fail)?,
            "ram" => catalog.rams = from_str(&json).map_err(fail)?,
            "motherboard" => catalog.motherboards = from_str(&json).map_err(fail)?,
            "psu" => catalog.psus = from_str(&json).map_err(fail)?,
            "storage" => catalog.storage = from_str(&json).map_err(fail)?,
            "cases" => catalog.cases = from_str(&json).map_err(fail)?,
            "coolers" => catalog.coolers = from_str(&json).map_err(fail)?,
            _ => return Err(format!("unknown table {table}")),
        }
    }
    Ok(catalog)
}

#[derive(Clone)]
pub struct Parts {
    pub catalog: Arc<Catalog>,
}

/// The listed tables, `None` until they arrive.
pub fn use_parts(tables: &'static [&'static str]) -> RwSignal<Option<Parts>> {
    let parts = RwSignal::new(None::<Parts>);
    leptos::task::spawn_local(async move {
        match load(tables).await {
            // The page may have been left meanwhile.
            Ok(catalog) => {
                if parts.try_set(Some(Parts { catalog })).is_none() {
                    restore_scroll();
                }
            }
            Err(error) => leptos::logging::error!("Could not load the parts: {error}"),
        }
    });
    parts
}
