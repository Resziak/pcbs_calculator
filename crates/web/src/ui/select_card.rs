use crate::icons::{self, Glyph, Icon};
use crate::text::tr;
use crate::ui::field_id;
use leptos::prelude::*;

/// A labelled drop-down whose first entry means "any".
#[component]
pub fn SelectCard(
    glyph: Glyph,
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    on_change: Callback<String>,
    #[prop(into)] options: Signal<Vec<String>>,
) -> impl IntoView {
    // By key, so it stays put when the language changes.
    let id = field_id("select", label);
    view! {
        <div class="slot">
            <label for=id.clone() class="label">
                <Icon glyph=glyph class="icon"/>
                {move || tr(label)}
            </label>
            <div class="relative">
                <select id=id
                    on:change=move |e| on_change.run(event_target_value(&e))
                    class="field pr-10 appearance-none cursor-pointer"
                >
                    <option value="" prop:selected=move || value.with(String::is_empty)>{move || tr("bm_any")}</option>
                    {move || options.get().into_iter().map(|option| {
                        let mine = option.clone();
                        view! { <option value=option.clone() prop:selected=move || value.with(|v| *v == mine)>{option.clone()}</option> }
                    }).collect_view()}
                </select>
                <Icon glyph=icons::CHEVRON_DOWN class="absolute right-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted pointer-events-none"/>
            </div>
        </div>
    }
}
