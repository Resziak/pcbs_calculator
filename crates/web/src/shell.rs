//! The side menu around every page (a top bar on narrow screens).
use crate::app::{Level, Reset};
use crate::browser;
use crate::custom;
use crate::feedback::FeedbackModal;
use crate::icons::{self, Glyph, Icon};
use crate::location::use_location;
use crate::smooth_scroll;
use crate::text::{lang, set_lang, tr, tr_args};
use leptos::prelude::*;
use pcbs_core::i18n::Lang;
use pcbs_core::settings::parse_classic;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy)]
pub struct ClassicUi(pub RwSignal<bool>);

const TABS: [(&str, &str, Glyph); 6] = [
    ("/calculator", "tab_calculator", icons::CALCULATOR),
    ("/build-maker", "tab_build_maker", icons::WRENCH),
    ("/upgrader", "tab_build_upgrader", icons::ARROW_UP),
    ("/will-it-run", "tab_will_it_run", icons::TARGET),
    ("/overclock", "tab_overclock", icons::ZAP),
    ("/help", "tab_help", icons::INFO),
];

fn active_tab(path: &str) -> &'static str {
    if path.starts_with("/data") {
        ""
    } else if path.starts_with("/help") {
        "/help"
    } else if path.starts_with("/overclock") {
        "/overclock"
    } else if path.starts_with("/build-maker") {
        "/build-maker"
    } else if path.starts_with("/upgrader") {
        "/upgrader"
    } else if path.starts_with("/will-it-run") {
        "/will-it-run"
    } else {
        "/calculator"
    }
}

#[component]
fn GitBadge() -> impl IntoView {
    view! {
        <a href="https://github.com/Resziak/pcbs_calculator" target="_blank" rel="noopener noreferrer" class="btn lg:flex-1" aria-label="GitHub">
            <svg viewBox="0 0 16 16" class="h-4 w-4" fill="currentColor" aria-hidden="true"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>
        </a>
    }
}

#[component]
fn ActionButtons(on_open_settings: Callback<()>, dark: RwSignal<bool>, feedback: RwSignal<bool>) -> impl IntoView {
    let level = expect_context::<Level>().0;
    let classic = expect_context::<ClassicUi>().0;
    let toggle = move |event: web_sys::MouseEvent| {
        let next = !browser::root().is_some_and(|r| r.class_list().contains("dark"));
        let button = event.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        browser::reveal_from(button, move || {
            browser::set_dark_class(next);
            browser::save("pcbs2_dark", &next.to_string());
            dark.set(next);
        });
    };
    let toggle_classic = move |event: web_sys::MouseEvent| {
        let next = !browser::root().is_some_and(|r| r.class_list().contains("classic"));
        let button = event.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        browser::reveal_from(button, move || {
            browser::set_classic_class(next);
            browser::save("pcbs2_classic", &next.to_string());
            classic.set(next);
        });
    };
    let location = use_location();
    let own = custom::active().is_some();
    let reset = expect_context::<Reset>().0;
    // Help and data have nothing to reset.
    let has_entries = Memo::new(move |_| location.path.with(|p| !matches!(active_tab(p), "" | "/help")));
    view! {
        <div class="ml-auto flex flex-wrap justify-end items-center gap-2 lg:order-last lg:ml-0 lg:mt-auto lg:flex-wrap">
            {move || has_entries.get().then(|| view! {
                <button type="button" on:click=move |_| reset.notify() class="btn lg:w-full lg:justify-start">
                    <Icon glyph=icons::ROTATE_CCW class="h-4 w-4"/>
                    {move || tr("reset")}
                </button>
            })}
            {move || level.get().map(|l| view! {
                <button type="button" on:click=move |_| on_open_settings.run(()) class="btn lg:w-full lg:justify-start" title=move || tr("change_level")>
                    <Icon glyph=icons::SETTINGS class="h-4 w-4"/>
                    {move || if l.is_sandbox { tr("sandbox_mode") } else { tr_args("level_badge", &[&l.level.to_string(), &l.percent.to_string()]) }}
                </button>
            })}
            <button type="button" role="switch"
                aria-checked=move || classic.get().to_string()
                on:click=toggle_classic
                class="btn lg:w-full lg:justify-between"
                title=move || tr("classic_ui")
            >
                <span class="truncate">{move || tr("classic_ui")}</span>
                <span aria-hidden="true" class="mini-switch"></span>
            </button>
            <button type="button" on:click=move |_| feedback.set(true) class="btn lg:w-full lg:justify-start" title=move || tr("feedback") aria-label=move || tr("feedback")>
                <Icon glyph=icons::MESSAGE class="h-4 w-4"/>
                <span class="hidden lg:inline">{move || tr("feedback")}</span>
            </button>
            <select id="language" class="btn cursor-pointer lg:w-full" aria-label=move || tr("language") title=move || tr("language")
                on:change=move |e| { if let Some(next) = Lang::from_tag(&event_target_value(&e)) { set_lang(next); } }
            >
                {Lang::ALL.map(|l| view! { <option value=l.code() selected=l == lang()>{l.name()}</option> })}
            </select>
            <button type="button" on:click=move |_| location.push("/data") class="btn lg:flex-1" title=move || tr("data_title") aria-label=move || tr("data_title")>
                <Icon glyph=icons::HARD_DRIVE class="h-4 w-4"/>
                {own.then(|| view! { <span class="text-accent-ink">{move || tr("data_custom_badge")}</span> })}
            </button>
            <button type="button" on:click=toggle class="btn lg:flex-1" title=move || tr("toggle_dark") aria-label=move || tr("toggle_dark")>
                {move || if dark.get() { view! { <Icon glyph=icons::SUN class="h-4 w-4"/> } } else { view! { <Icon glyph=icons::MOON class="h-4 w-4"/> } }}
            </button>
            <GitBadge/>
        </div>
    }
}

#[component]
fn NavTabs() -> impl IntoView {
    let location = use_location();
    TABS.iter()
        .map(|&(route, label, glyph)| {
            view! {
                <button type="button" on:click=move |_| location.push(route) class="nav-item"
                    aria-pressed=move || location.path.with(|p| active_tab(p) == route).to_string()
                >
                    <Icon glyph=glyph class="h-4 w-4 shrink-0"/>
                    {move || tr(label)}
                </button>
            }
        })
        .collect_view()
}
/// Applies the saved theme, or follows the system's while none is saved.
fn use_dark_mode() -> RwSignal<bool> {
    let saved = browser::load("pcbs2_dark").filter(|s| s == "true" || s == "false");
    let start = saved
        .as_deref()
        .map_or_else(|| browser::matches("(prefers-color-scheme: dark)"), |s| s == "true");
    browser::set_dark_class(start);
    let dark = RwSignal::new(start);
    if saved.is_none() {
        let query = web_sys::window().and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten());
        if let Some(query) = query {
            let changed = Closure::<dyn Fn(web_sys::Event)>::new(move |_| {
                let system = browser::matches("(prefers-color-scheme: dark)");
                browser::set_dark_class(system);
                dark.set(system);
            });
            let _ = query.add_event_listener_with_callback("change", changed.as_ref().unchecked_ref());
            changed.forget();
        }
    }
    dark
}

fn use_classic_mode() -> RwSignal<bool> {
    let start = parse_classic(browser::load("pcbs2_classic").as_deref());
    browser::set_classic_class(start);
    RwSignal::new(start)
}

#[component]
pub fn AppShell(on_open_settings: Callback<()>, children: Children) -> impl IntoView {
    let dark = use_dark_mode();
    let classic = use_classic_mode();
    provide_context(ClassicUi(classic));
    smooth_scroll::start();
    let feedback = RwSignal::new(false);

    view! {
        <div class="min-h-screen lg:flex">
            <header class="flex flex-wrap items-center gap-3 border-b border-line bg-surface p-4 lg:sticky lg:top-0 lg:h-screen lg:w-60 lg:shrink-0 lg:flex-col lg:items-stretch lg:overflow-y-auto lg:border-b-0 lg:border-e">
                <h1 class="flex items-center gap-2.5 text-base font-medium lg:px-2 lg:pb-3">
                    <img src="/icon.svg" alt="" class="lab-only h-7 w-7 shrink-0"/>
                    <img src="/icon-classic.svg" alt="" class="classic-only h-7 w-7"/>
                    <span class="hidden sm:inline">"PCBS2 " {move || tr("calculator")}</span>
                    <span class="sm:hidden">"PCBS2"</span>
                </h1>
                <ActionButtons on_open_settings=on_open_settings dark=dark feedback=feedback/>
                <nav class="grid w-full grid-cols-2 gap-1 sm:grid-cols-3 lg:grid-cols-1">
                    <NavTabs/>
                </nav>
            </header>

            <main class="min-w-0 flex-1 p-4 sm:p-6 lg:p-8">
                <div class="mx-auto max-w-[100rem]">{children()}</div>
            </main>
            {move || feedback.get().then(|| view! { <FeedbackModal on_close=Callback::new(move |()| feedback.set(false))/> })}
        </div>
    }
}
