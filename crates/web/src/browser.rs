//! Browser features. Every one is optional: if it is missing or blocked, nothing happens.
use js_sys::{Function, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::{window, Document, Element, Storage};

fn storage() -> Option<Storage> {
    window()?.local_storage().ok()?
}

pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

pub fn save(key: &str, value: &str) {
    try_save(key, value);
}

pub fn try_save(key: &str, value: &str) -> bool {
    storage().is_some_and(|s| s.set_item(key, value).is_ok())
}

pub fn remove(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

/// Drops the plain intro text of `index.html`; the app shows its own once it starts.
pub fn remove_seo_content() {
    if let Some(element) = window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("seo-content")) {
        element.remove();
    }
}

/// Points the canonical link at the page being shown, since every address serves the same HTML.
pub fn set_canonical(path: &str) {
    let link = window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector("link[rel=canonical]").ok().flatten());
    if let Some(link) = link {
        let _ = link.set_attribute("href", &format!("https://pcbs2calc.jfra.eu{path}"));
    }
}

pub fn reload() {
    if let Some(w) = window() {
        let _ = w.location().reload();
    }
}

/// The browser's preferred language tag.
pub fn language() -> Option<String> {
    window()?.navigator().language()
}

pub fn matches(query: &str) -> bool {
    window().and_then(|w| w.match_media(query).ok().flatten()).is_some_and(|m| m.matches())
}

pub fn document() -> Option<Document> {
    window()?.document()
}

pub fn root() -> Option<Element> {
    document()?.document_element()
}

pub fn set_dark_class(dark: bool) {
    if let Some(r) = root() {
        let _ = r.class_list().toggle_with_force("dark", dark);
    }
}

pub fn set_classic_class(classic: bool) {
    if let Some(r) = root() {
        let _ = r.class_list().toggle_with_force("classic", classic);
    }
    if let Some(link) = document().and_then(|d| d.get_element_by_id("favicon")) {
        let _ = link.set_attribute("href", if classic { "/icon-classic.svg" } else { "/icon.svg" });
    }
}

fn get(target: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(target, &name.into()).ok().filter(|v| !v.is_undefined())
}

fn object(entries: &[(&str, JsValue)]) -> Object {
    let o = Object::new();
    for (key, value) in entries {
        let _ = Reflect::set(&o, &(*key).into(), value);
    }
    o
}

/// Runs `apply`, revealing the result as a circle growing from `button` where the
/// browser supports view transitions.
pub fn reveal_from(button: Option<Element>, apply: impl Fn() + 'static) {
    let start = document().and_then(|d| get(&d, "startViewTransition").and_then(|f| f.dyn_into::<Function>().ok()).map(|f| (d, f)));
    let Some((document, start)) = start.filter(|_| !matches("(prefers-reduced-motion: reduce)")) else {
        apply();
        return;
    };
    let update = Closure::once_into_js(apply);
    let Ok(transition) = start.call1(&document, &update) else { return };
    let Some(ready) = get(&transition, "ready").and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(ready).await.is_err() {
            return;
        }
        let (Some(button), Some(window), Some(root)) = (button, window(), root()) else {
            return;
        };
        let rect = button.get_bounding_client_rect();
        let x = rect.left() + rect.width() / 2.0;
        let y = rect.top() + rect.height() / 2.0;
        let width = window.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or_default();
        let height = window.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or_default();
        let radius = x.max(width - x).hypot(y.max(height - y));
        let frames = js_sys::Array::of2(
            &format!("circle(0px at {x}px {y}px)").into(),
            &format!("circle({radius}px at {x}px {y}px)").into(),
        );
        let keyframes = object(&[("clipPath", frames.into())]);
        let options = object(&[
            ("duration", 500.into()),
            ("easing", "ease-in-out".into()),
            ("pseudoElement", "::view-transition-new(root)".into()),
        ]);
        if let Some(animate) = get(&root, "animate").and_then(|f| f.dyn_into::<Function>().ok()) {
            let _ = animate.call2(&root, &keyframes, &options);
        }
    });
}

fn session() -> Option<Storage> {
    window()?.session_storage().ok()?
}

fn scroll_key() -> Option<String> {
    let location = window()?.location();
    Some(format!("scroll:{}{}", location.pathname().ok()?, location.search().ok()?))
}

/// A reload keeps the scroll position. The browser cannot do that alone, because
/// the page is still empty when it tries.
pub fn remember_scroll() {
    let leaving = Closure::<dyn Fn()>::new(|| {
        let y = window().and_then(|w| w.scroll_y().ok()).unwrap_or_default();
        if let (Some(s), Some(key)) = (session(), scroll_key()) {
            let _ = s.set_item(&key, &y.to_string());
        }
    });
    if let Some(w) = window() {
        let _ = w.add_event_listener_with_callback("pagehide", leaving.as_ref().unchecked_ref());
    }
    leaving.forget();
}

/// Applies a remembered position once, after the first content is on screen.
pub fn restore_scroll() {
    let (Some(s), Some(key)) = (session(), scroll_key()) else { return };
    let Some(y) = s.get_item(&key).ok().flatten().and_then(|v| v.parse::<f64>().ok()) else {
        return;
    };
    let _ = s.remove_item(&key);
    let apply = Closure::once_into_js(move || {
        if let Some(w) = window() {
            w.scroll_to_with_x_and_y(0.0, y);
        }
    });
    if let Some(w) = window() {
        let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(apply.unchecked_ref(), 0);
    }
}
