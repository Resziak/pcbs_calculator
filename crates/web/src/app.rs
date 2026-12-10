//! The layout shared by the pages: level settings, shell and routing.
use crate::browser;
use crate::build_maker::BuildMakerRoute;
use crate::calculator::CalculatorRoute;
use crate::data::DataRoute;
use crate::help::HelpRoute;
use crate::level_modal::LevelSettingsModal;
use crate::location::Location;
use crate::overclock::OverclockRoute;
use crate::shell::AppShell;
use crate::upgrader::UpgraderRoute;
use crate::will_it_run::WillItRunRoute;
use leptos::prelude::*;
use pcbs_core::rules::LevelSettings;
use pcbs_core::settings::parse_level;

/// The saved level settings, `None` until chosen.
#[derive(Clone, Copy)]
pub struct Level(pub Signal<Option<LevelSettings>>);

// The name predates the removal of the first game; kept so saved settings survive.
/// Fired by the side menu's reset button.
#[derive(Clone, Copy)]
pub struct Reset(pub Trigger);

/// Runs `clear` on every press of the reset button, as long as the page is open.
pub fn on_reset(clear: impl Fn() + 'static) {
    let reset = expect_context::<Reset>().0;
    Effect::new(move |previous: Option<()>| {
        reset.track();
        if previous.is_some() {
            untrack(&clear);
        }
    });
}

const LEVEL_KEY: &str = "pcbs2_level_pcbs2";

#[component]
pub fn App() -> impl IntoView {
    browser::remember_scroll();
    let location = Location::new();
    provide_context(location);

    let saved = parse_level(browser::load(LEVEL_KEY).as_deref());
    let level = RwSignal::new(saved);
    let show = RwSignal::new(saved.is_none());
    provide_context(Level(level.into()));
    provide_context(Reset(Trigger::new()));

    let on_save = Callback::new(move |(lvl, percent, is_sandbox): (f64, f64, bool)| {
        let settings = LevelSettings {
            level: lvl,
            percent,
            is_sandbox,
        };
        if let Ok(text) = serde_json::to_string(&settings) {
            browser::save(LEVEL_KEY, &text);
        }
        level.set(Some(settings));
        show.set(false);
    });
    let on_close = Callback::new(move |()| {
        if level.get_untracked().is_some() {
            show.set(false);
        }
    });

    // A memo, so that a change of query alone does not rebuild the page.
    let path = Memo::new(move |_| location.path.get());
    Effect::new(move |_| {
        let page = path.get();
        let known = ["/build-maker", "/upgrader", "/will-it-run", "/overclock", "/data", "/help"];
        browser::set_canonical(known.iter().find(|&&k| k == page).unwrap_or(&"/calculator"));
    });
    view! {
        {move || show.get().then(|| {
            let current = level.get_untracked();
            view! {
                <LevelSettingsModal
                    initial_level=current.map_or(1.0, |l| l.level) initial_percent=current.map_or(0.0, |l| l.percent)
                    initial_sandbox=current.is_some_and(|l| l.is_sandbox)
                    max_level=Signal::derive(|| 30)
                    has_existing=Signal::derive(move || level.with(Option::is_some)) on_close=on_close on_save=on_save/>
            }
        })}
        <AppShell on_open_settings=Callback::new(move |()| show.set(true))>
            // Rebuilt when the page changes (which replays the fade), not when only the query does.
            {move || {
                let page = match path.get().as_str() {
                    "/build-maker" => view! { <BuildMakerRoute/> }.into_any(),
                    "/upgrader" => view! { <UpgraderRoute/> }.into_any(),
                    "/will-it-run" => view! { <WillItRunRoute/> }.into_any(),
                    "/overclock" => view! { <OverclockRoute/> }.into_any(),
                    "/data" => view! { <DataRoute/> }.into_any(),
                    "/help" => view! { <HelpRoute/> }.into_any(),
                    _ => view! { <CalculatorRoute/> }.into_any(),
                };
                view! { <div class="animate-fadeIn">{page}</div> }
            }}
        </AppShell>
    }
}
