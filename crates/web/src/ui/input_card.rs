use crate::icons::{Glyph, Icon};
use crate::text::tr;
use crate::ui::{event_input, field_id};
use leptos::prelude::*;
use pcbs_core::js::{js_max, num_str, parse_number};

/// A labelled number box that never goes below zero.
#[component]
pub fn InputCard(glyph: Glyph, label: &'static str, value: RwSignal<f64>, #[prop(optional)] children: Option<Children>) -> impl IntoView {
    // By key, so it stays put when the language changes.
    let id = field_id("input", label);
    // Follows a value set from outside (the reset button) without rewriting what is being typed.
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        let now = value.get();
        if let Some(input) = field.get() {
            let text = input.value();
            let shown = if text.is_empty() { 0.0 } else { parse_number(&text) };
            if shown != now {
                input.set_value(&num_str(now));
            }
        }
    });
    view! {
        <div class="slot">
            <label for=id.clone() class="label">
                <Icon glyph=glyph class="icon"/>
                {move || tr(label)}
            </label>
            <input node_ref=field id=id type="number" min="0" value=num_str(value.get_untracked())
                on:input=move |e| {
                    let Some(input) = event_input(&e) else { return };
                    let text = input.value();
                    let typed = if text.is_empty() { 0.0 } else { parse_number(&text) };
                    let limited = js_max(0.0, typed);
                    value.set(limited);
                    // Leave what was typed alone unless it stands for another number.
                    if text.is_empty() || limited != typed {
                        input.set_value(&num_str(limited));
                    }
                }
                class="field"
            />
            {children.map(|c| c())}
        </div>
    }
}
