//! The manual page.
use crate::text::tr;
use leptos::prelude::*;

/// Heading and step keys. Keep the texts in line with what the pages really do.
const SECTIONS: [(&str, &[&str]); 8] = [
    ("help_0", &["help_0_0", "help_0_1", "help_0_2"]),
    ("help_1", &["help_1_0", "help_1_1", "help_1_2", "help_1_3", "help_1_4", "help_1_5"]),
    ("help_2", &["help_2_0", "help_2_1", "help_2_2", "help_2_3", "help_2_4"]),
    ("help_3", &["help_3_0", "help_3_1", "help_3_2", "help_3_3"]),
    ("help_4", &["help_4_0", "help_4_1", "help_4_2", "help_4_3"]),
    ("help_5", &["help_5_0", "help_5_1", "help_5_2", "help_5_3", "help_5_4"]),
    ("help_6", &["help_6_0", "help_6_1", "help_6_2", "help_6_3"]),
    ("help_7", &["help_7_0", "help_7_1"]),
];

#[component]
pub fn HelpRoute() -> impl IntoView {
    view! {
        <div class="mx-auto max-w-2xl">
            <div class="page-head"><h2 class="page-title">{move || tr("tab_help")}</h2></div>
            <div class="slots">
                {SECTIONS.map(|(title, steps)| view! {
                    <section class="slot">
                        <h3 class="mb-2 font-medium">{move || tr(title)}</h3>
                        <ul class="list-disc space-y-1 pl-5 text-sm text-dim">
                            {steps.iter().map(|&step| view! { <li>{move || tr(step)}</li> }).collect_view()}
                        </ul>
                    </section>
                })}
            </div>
        </div>
    }
}
