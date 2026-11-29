use crate::text::tr_args;
use leptos::prelude::*;

/// A warning for each set of picked parts that do not fit; nothing when all do.
#[component]
pub fn ClashNotice(#[prop(into)] names: Signal<Vec<String>>) -> impl IntoView {
    move || {
        let names = names.get();
        (!names.is_empty()).then(|| {
            view! {
                <div role="alert" class="mb-4 card text-sm text-warn">
                    {names.into_iter().map(|name| view! { <p>{move || tr_args("compat_clash", &[&name])}</p> }).collect_view()}
                </div>
            }
        })
    }
}
