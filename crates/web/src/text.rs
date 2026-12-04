//! The app's wording, looked up by key in the chosen language.
use crate::browser;
use leptos::prelude::*;
use pcbs_core::i18n::{t, Lang};

const SAVED: &str = "pcbs2_lang";

thread_local! {
    static LANG: ArcRwSignal<Lang> = ArcRwSignal::new(Lang::En);
}

/// The chosen language. Whatever reads it in a reactive closure follows a switch.
pub fn lang() -> Lang {
    LANG.with(|l| l.get())
}

pub fn set_lang(lang: Lang) {
    browser::save(SAVED, lang.code());
    show(lang);
}

/// The saved language, else the browser's, else English.
pub fn start() {
    let saved = browser::load(SAVED).and_then(|code| Lang::from_tag(&code));
    let asked = || browser::language().and_then(|tag| Lang::from_tag(&tag));
    show(saved.or_else(asked).unwrap_or(Lang::En));
}

fn show(lang: Lang) {
    if let Some(root) = browser::root() {
        let _ = root.set_attribute("lang", lang.code());
        let _ = root.set_attribute("dir", if lang.rtl() { "rtl" } else { "ltr" });
    }
    LANG.with(|l| l.set(lang));
}

pub fn tr(key: &str) -> String {
    t(lang(), key, &[])
}

pub fn tr_args(key: &str, args: &[&str]) -> String {
    t(lang(), key, args)
}

/// A message kept as its wording key, so it follows a switch while on screen.
pub type Message = Option<(&'static str, Vec<String>)>;

pub fn say(message: &(&'static str, Vec<String>)) -> String {
    let args: Vec<&str> = message.1.iter().map(String::as_str).collect();
    tr_args(message.0, &args)
}

/// A score's tier, as named by `Rank::name`.
pub fn rank_name(rank: &str) -> String {
    tr(match rank {
        "Elite" => "rank_Elite",
        "Performance" => "rank_Performance",
        "Good" => "rank_Good",
        "Average" => "rank_Average",
        "Budget" => "rank_Budget",
        _ => "rank_Error",
    })
}

/// Water-cooled cards share their names with the ordinary ones.
pub fn gpu_label(gpu: &pcbs_core::types::Gpu) -> String {
    let water = if gpu.needs_loop() {
        format!(" ({})", tr("water_cooled"))
    } else {
        String::new()
    };
    format!("{} {}{water}", gpu.manufacturer, gpu.part_name)
}
