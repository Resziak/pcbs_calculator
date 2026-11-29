use crate::text::tr;
use leptos::prelude::*;
use pcbs_core::cinebench::Target;

/// What a search should reach: 3DMark, or one of the two Cinebench scores.
#[component]
pub fn TargetSwitch(value: RwSignal<Target>) -> impl IntoView {
    let button = move |target: Target, label: &'static str| {
        view! {
            <button type="button" on:click=move |_| value.set(target) aria-pressed=move || (value.get() == target).to_string()
                class="seg-item"
            >
                {move || if target == Target::ThreeDMark { "3DMark".to_string() } else { format!("Cinebench · {}", tr(label)) }}
            </button>
        }
    };
    view! {
        <div class="seg">
            {button(Target::ThreeDMark, "")}
            {button(Target::Multi, "cb_multi")}
            {button(Target::Single, "cb_single")}
        </div>
    }
}
