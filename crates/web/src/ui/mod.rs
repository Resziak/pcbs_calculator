use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Closes a drop-down when the mouse goes down anywhere outside `container`.
pub fn close_on_outside_click(container: NodeRef<Div>, open: RwSignal<bool>) {
    let handle = window_event_listener(leptos::ev::mousedown, move |event| {
        let Some(element) = container.get_untracked() else { return };
        let target = event.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
        if !element.contains(target.as_ref()) && open.get_untracked() {
            open.set(false);
        }
    });
    on_cleanup(move || handle.remove());
}

mod clash_notice;
mod searchable_select;
mod target_switch;
pub use clash_notice::ClashNotice;
pub use target_switch::TargetSwitch;
mod slider;
pub use searchable_select::SearchableSelect;
pub use slider::Slider;

/// The input element an event came from.
pub fn event_input(event: &web_sys::Event) -> Option<web_sys::HtmlInputElement> {
    event.target().and_then(|t| t.dyn_into().ok())
}

mod input_card;
mod select_card;
mod toggle;
pub use input_card::InputCard;
pub use select_card::SelectCard;
pub use toggle::ToggleSwitch;

/// `'input-' + label.toLowerCase().replace(/\s+/g, '-')`
fn field_id(kind: &str, label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    format!("{kind}-{}", words.join("-").to_lowercase())
}
