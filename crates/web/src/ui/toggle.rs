use crate::text::tr;
use leptos::prelude::*;

#[component]
pub fn ToggleSwitch(label: &'static str, checked: RwSignal<bool>) -> impl IntoView {
    view! {
        <label class="flex items-center justify-between gap-3 text-sm text-dim">
            <span>{move || tr(label)}</span>
            <button type="button" on:click=move |_| checked.update(|c| *c = !*c) role="switch" aria-checked=move || checked.get().to_string() class="switch"></button>
        </label>
    }
}
