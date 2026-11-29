//! The player's own parts, kept in this browser only. Read once, when the app starts.
use crate::browser;
use pcbs_core::extra;
use pcbs_core::import::Dataset;
use pcbs_core::types::Catalog;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;

const KEY: &str = "pcbs2_data";

#[derive(Serialize, Deserialize)]
pub struct Saved {
    pub files: Vec<String>,
    pub data: Dataset,
}

#[derive(Clone)]
pub struct Active {
    pub files: Vec<String>,
    pub catalog: Arc<Catalog>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = RefCell::default();
}

/// Call before the first part lookup. Data this version cannot read is ignored.
pub fn start() {
    let Some(saved) = browser::load(KEY).and_then(|text| serde_json::from_str::<Saved>(&text).ok()) else {
        return;
    };
    extra::install(saved.data.extra);
    ACTIVE.with(|a| {
        *a.borrow_mut() = Some(Active {
            files: saved.files,
            catalog: Arc::new(saved.data.catalog),
        })
    });
}

/// `None` while the built-in parts are in use.
pub fn active() -> Option<Active> {
    ACTIVE.with(|a| a.borrow().clone())
}

/// False if the browser refused, for example because its storage is full or blocked.
pub fn store(saved: &Saved) -> bool {
    serde_json::to_string(saved).is_ok_and(|text| browser::try_save(KEY, &text))
}

pub fn clear() {
    browser::remove(KEY);
}
