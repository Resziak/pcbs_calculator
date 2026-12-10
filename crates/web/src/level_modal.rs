use crate::icons::{self, Icon};
use crate::text::tr;
use leptos::prelude::*;

#[component]
pub fn LevelSettingsModal(
    initial_level: f64,
    initial_percent: f64,
    initial_sandbox: bool,
    // These two follow the game, which can change while the window is open.
    #[prop(into)] max_level: Signal<u32>,
    #[prop(into)] has_existing: Signal<bool>,
    on_close: Callback<()>,
    on_save: Callback<(f64, f64, bool)>,
) -> impl IntoView {
    let sandbox = RwSignal::new(initial_sandbox);
    let level = RwSignal::new(initial_level);
    let percent = RwSignal::new(initial_percent);
    let slider = "w-full cursor-pointer";
    view! {
        <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4">
            <div class="card sm:p-6 shadow-2xl w-full max-w-md relative max-h-[90vh] overflow-y-auto">
                <button type="button" on:click=move |_| on_close.run(()) class="absolute top-4 right-4 text-muted hover:text-text transition-colors" aria-label=move || tr("close")>
                    <Icon glyph=icons::X class="h-5 w-5"/>
                </button>

                <div class="mb-6 pr-8">
                    <h2 class="text-xl font-medium">{move || tr("your_level")}</h2>
                    <p class="text-sm text-muted mt-1">{move || tr("level_desc")}</p>
                </div>

                <div class="space-y-6">
                    <div class="flex items-center justify-between">
                        <span class="text-sm text-dim">{move || tr("sandbox_mode")}</span>
                        <button type="button" on:click=move |_| sandbox.update(|s| *s = !*s) role="switch" aria-checked=move || sandbox.get().to_string() class="switch"></button>
                    </div>

                    <div class=move || format!("space-y-6 {}", if sandbox.get() { "hidden" } else { "" })>
                        <div>
                            <label for="level-slider" class="flex justify-between text-sm text-dim mb-2">
                                <span>{move || tr("level")}</span>
                                <span class="text-text font-medium text-lg spec-val">{move || level.get().to_string()}</span>
                            </label>
                            <input id="level-slider" type="range" min="1" max=move || max_level.get().to_string() prop:value=move || level.get().to_string()
                                on:input=move |e| level.set(pcbs_core::js::parse_number(&event_target_value(&e)))
                                class=slider aria-label=move || tr("level")/>
                            <div class="flex justify-between note mt-1 spec-val">
                                <span>"1"</span>
                                <span>{move || max_level.get()}</span>
                            </div>
                        </div>

                        <div>
                            <label for="percent-slider" class="flex justify-between text-sm text-dim mb-2">
                                <span>{move || tr("progress_through")}</span>
                                <span class="text-text font-medium text-lg spec-val">{move || format!("{}%", percent.get())}</span>
                            </label>
                            <input id="percent-slider" type="range" min="0" max="100" prop:value=move || percent.get().to_string()
                                on:input=move |e| percent.set(pcbs_core::js::parse_number(&event_target_value(&e)))
                                class=slider aria-label=move || tr("progress_through")/>
                            <div class="flex justify-between note mt-1 spec-val">
                                <span>"0%"</span>
                                <span>"100%"</span>
                            </div>
                        </div>
                    </div>

                    <button type="button" on:click=move |_| on_save.run((level.get_untracked(), percent.get_untracked(), sandbox.get_untracked()))
                        class="btn btn-primary w-full"
                    >
                        {move || tr(if has_existing.get() { "save" } else { "get_started" })}
                    </button>
                </div>
            </div>
        </div>
    }
}
