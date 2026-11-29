//! The address bar: path and query, with history.
use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use web_sys::{window, UrlSearchParams};

#[derive(Clone, Copy)]
pub struct Location {
    pub path: RwSignal<String>,
    pub query: RwSignal<String>,
}

fn current() -> (String, String) {
    let location = window().map(|w| w.location());
    let path = location.as_ref().and_then(|l| l.pathname().ok()).unwrap_or_default();
    let query = location.as_ref().and_then(|l| l.search().ok()).unwrap_or_default();
    (path, query)
}

impl Location {
    pub fn new() -> Self {
        let (path, query) = current();
        let location = Self {
            path: RwSignal::new(path),
            query: RwSignal::new(query),
        };
        let popped = Closure::<dyn Fn()>::new(move || location.read_address());
        if let Some(w) = window() {
            let _ = w.add_event_listener_with_callback("popstate", popped.as_ref().unchecked_ref());
        }
        popped.forget();
        location
    }

    fn read_address(self) {
        let (path, query) = current();
        self.path.set(path);
        self.query.set(query);
    }

    /// A new history entry, shown from the top.
    pub fn push(self, url: &str) {
        let Some(w) = window() else { return };
        if let Ok(history) = w.history() {
            let _ = history.push_state_with_url(&JsValue::NULL, "", Some(url));
        }
        self.read_address();
        w.scroll_to_with_x_and_y(0.0, 0.0);
    }

    /// Changes the address without adding history or scrolling.
    pub fn replace(self, url: &str) {
        if let Some(history) = window().and_then(|w| w.history().ok()) {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(url));
        }
        self.read_address();
    }
}

/// The query as name and value pairs; for repeated names the first one counts.
pub fn pairs(query: &str) -> Vec<(String, String)> {
    let Ok(params) = UrlSearchParams::new_with_str(query) else {
        return Vec::new();
    };
    js_sys::Array::from(&params)
        .iter()
        .filter_map(|entry| {
            let entry = js_sys::Array::from(&entry);
            Some((entry.get(0).as_string()?, entry.get(1).as_string()?))
        })
        .collect()
}

pub fn encode(pairs: &[(String, String)]) -> String {
    let Ok(params) = UrlSearchParams::new() else { return String::new() };
    for (name, value) in pairs {
        params.append(name, value);
    }
    params.to_string().into()
}

pub fn use_location() -> Location {
    expect_context()
}
