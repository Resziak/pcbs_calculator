use crate::text::tr;
use leptos::prelude::*;
use pcbs_core::js::{num_str, parse_number};

/// A range input that reports its value only when the pointer is released or leaves.
#[component]
pub fn Slider(min: Option<f64>, max: Option<f64>, #[prop(into)] value: Signal<f64>, on_change: Callback<f64>, class: &'static str) -> impl IntoView {
    let local = RwSignal::new(None::<f64>);
    let commit = move || {
        if let Some(v) = local.get_untracked() {
            on_change.run(v);
            local.set(None);
        }
    };
    view! {
        <input type="range" min=min.map(num_str) max=max.map(num_str) step="1"
            prop:value=move || num_str(local.get().unwrap_or_else(|| value.get()))
            aria-label=move || tr("slider")
            on:input=move |e| local.set(Some(parse_number(&event_target_value(&e))))
            on:pointerup=move |_| commit()
            on:pointerleave=move |_| commit()
            class=class
        />
    }
}
