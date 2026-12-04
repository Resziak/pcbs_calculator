use crate::icons::{self, Icon};
use crate::text::tr;
use crate::ui::close_on_outside_click;
use leptos::html::Div;
use leptos::prelude::*;

/// A text box that filters a drop-down list. Options are (id, label).
#[component]
pub fn SearchableSelect(
    #[prop(into)] options: Signal<Vec<(String, String)>>,
    #[prop(into)] value: Signal<Option<String>>,
    on_change: Callback<String>,
    placeholder: &'static str,
    /// Shows a button that takes the choice back.
    #[prop(optional)]
    on_clear: Option<Callback<()>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let container = NodeRef::<Div>::new();
    close_on_outside_click(container, open);

    let shown = move || {
        if open.get() {
            return search.get();
        }
        let Some(id) = value.get() else { return String::new() };
        options.with(|o| o.iter().find(|p| p.0 == id).map(|p| p.1.clone()).unwrap_or_default())
    };
    let filtered = move || {
        let needle = search.get().to_lowercase();
        options.with(|o| {
            o.iter()
                .filter(|p| needle.is_empty() || p.1.to_lowercase().contains(&needle))
                .cloned()
                .collect::<Vec<_>>()
        })
    };

    view! {
        <div node_ref=container class="relative mb-4 last:mb-0">
            <input type="text" prop:value=shown
                on:input=move |e| { search.set(event_target_value(&e)); open.set(true); }
                on:focus=move |_| { open.set(true); search.set(String::new()); }
                placeholder=move || tr(placeholder)
                class="field pr-16 cursor-pointer text-ellipsis"
            />
            <Icon glyph=icons::CHEVRON_DOWN class="absolute right-3 top-1/2 -translate-y-1/2 h-4 w-4 text-muted pointer-events-none"/>
            {on_clear.map(|clear| view! {
                {move || value.with(Option::is_some).then(|| view! {
                    <button type="button" aria-label=move || tr("compat_clear") title=move || tr("compat_clear")
                        on:click=move |_| { clear.run(()); open.set(false); search.set(String::new()); }
                        class="absolute right-9 top-1/2 -translate-y-1/2 p-0.5 rounded text-muted hover:text-bad transition-colors"
                    ><Icon glyph=icons::X class="h-4 w-4"/></button>
                })}
            })}
            {move || open.get().then(|| view! {
                <div data-lenis-prevent="" class="absolute z-10 w-full mt-1 bg-surface border border-line-strong rounded-lg shadow-lg max-h-60 overflow-y-auto">
                    {move || {
                        let list = filtered();
                        if list.is_empty() {
                            return view! { <div class="p-3 text-muted text-sm">{move || tr("no_results")}</div> }.into_any();
                        }
                        list.into_iter().map(|(id, label)| {
                            let mine = id.clone();
                            view! {
                                <button type="button"
                                    class=move || format!("w-full text-start px-3 py-2 text-sm hover:bg-raised transition-colors {}",
                                        if value.with(|v| v.as_deref() == Some(mine.as_str())) { "bg-raised font-medium text-accent-ink" } else { "" })
                                    on:click=move |_| { on_change.run(id.clone()); open.set(false); search.set(String::new()); }
                                >
                                    {label}
                                </button>
                            }
                        }).collect_view().into_any()
                    }}
                </div>
            })}
        </div>
    }
}
