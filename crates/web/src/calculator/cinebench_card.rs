use crate::text::tr;
use leptos::prelude::*;
use pcbs_core::cinebench::Cinebench;
use pcbs_core::format::format_number;

/// Shown only when there is a score: a CPU and memory chosen.
#[component]
pub fn CinebenchCard(#[prop(into)] score: Signal<Option<Cinebench>>) -> impl IntoView {
    let figure = |label: &'static str, value: f64| {
        view! {
            <div class="cb-row">
                <div class="text-sm text-muted">{move || tr(label)}</div>
                <div class="font-mono text-2xl cb-val">{format_number(value)}</div>
            </div>
        }
    };
    move || {
        score.get().map(|s| {
            view! {
                <div class="card cb-card mt-4">
                    <h2 class="card-title">"Cinebench"</h2>
                    <div class="cb-list">
                        {figure("cb_multi", s.multi)}
                        {figure("cb_single", s.single)}
                    </div>
                </div>
            }
        })
    }
}
