//! The parts data page: load the game file or mod part files, kept in this browser.
use crate::api;
use crate::browser;
use crate::custom::{self, Saved};
use crate::icons::{self, Icon};
use crate::text::{tr, tr_args};
use crate::ui::event_input;
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos::task::spawn_local;
use pcbs_core::extra;
use pcbs_core::import::Dataset;
use pcbs_core::types::Catalog;
use wasm_bindgen_futures::JsFuture;
use web_sys::File;

/// The game file is about 11 MB; anything this large is not a parts file.
const MAX_FILE: f64 = 64.0 * 1024.0 * 1024.0;

fn is_game_file(file: &File) -> bool {
    // Other .assets files in a mod must not make the built-in parts disappear.
    file.name().eq_ignore_ascii_case("sharedassets0.assets")
}

async fn bytes(file: &File) -> Result<Vec<u8>, String> {
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| tr_args("data_unreadable", &[&file.name()]))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Builds a dataset from the files and stores it. Nothing changes unless all of it works.
async fn import(mut files: Vec<File>) -> Result<(), String> {
    // The game file first, then the mods that change it.
    files.sort_by_key(|f| (!is_game_file(f), f.name()));
    let whole_game = files.iter().any(is_game_file);
    let mut data = if whole_game {
        Dataset::default()
    } else {
        let catalog: Catalog = api::builtin().await?;
        Dataset {
            catalog,
            extra: extra::builtin(),
        }
    };
    let mut used = Vec::new();
    for file in &files {
        if file.size() > MAX_FILE {
            continue;
        }
        if data.add(&bytes(file).await?) > 0 {
            used.push(file.name());
        }
    }
    if used.is_empty() {
        return Err(tr("data_nothing"));
    }
    if let Some(list) = data.missing() {
        return Err(tr_args("data_incomplete", &[list]));
    }
    if custom::store(&Saved { files: used, data }) {
        Ok(())
    } else {
        Err(tr("data_not_saved"))
    }
}

fn counts(c: &Catalog) -> String {
    let counts = [
        c.cpus.len(),
        c.gpus.len(),
        c.rams.len(),
        c.motherboards.len(),
        c.psus.len(),
        c.storage.len(),
        c.cases.len(),
        c.coolers.len(),
    ];
    let counts = counts.map(|n| n.to_string());
    tr_args("data_counts", &counts.each_ref().map(String::as_str))
}

#[component]
pub fn DataRoute() -> impl IntoView {
    let picked = RwSignal::new_local(Vec::<File>::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());

    let pick = move |event: web_sys::Event| {
        let Some(input) = event_input(&event) else { return };
        let Some(list) = input.files() else { return };
        picked.update(|all| all.extend((0..list.length()).filter_map(|i| list.get(i))));
        error.set(String::new());
        // So that picking the same file again is noticed.
        input.set_value("");
    };
    let load = move |_| {
        busy.set(true);
        error.set(String::new());
        let files = picked.get_untracked();
        spawn_local(async move {
            // Let "Loading..." appear before the work starts.
            TimeoutFuture::new(50).await;
            match import(files).await {
                Ok(()) => browser::reload(),
                Err(message) => {
                    let _ = error.try_set(message);
                    let _ = busy.try_set(false);
                }
            }
        });
    };
    let reset = move |_| {
        custom::clear();
        browser::reload();
    };
    let active = custom::active();
    let own = active.is_some();

    view! {
        <div class="mx-auto max-w-2xl space-y-4">
            <div class="card space-y-2">
                <h2 class="card-title"><Icon glyph=icons::HARD_DRIVE class="icon"/>{tr("data_title")}</h2>
                <p class="text-sm">{match &active {
                    Some(a) => tr_args("data_using_own", &[&a.files.join(", ")]),
                    None => tr("data_using_builtin"),
                }}</p>
                {active.map(|a| view! { <p class="note">{counts(&a.catalog)}</p> })}
                {own.then(|| view! { <button type="button" class="btn" on:click=reset>{tr("data_reset")}</button> })}
            </div>

            <div class="card space-y-4">
                <p class="text-sm text-dim">{tr("data_help_game")}</p>
                <p class="text-sm text-dim">{tr("data_help_mods")}</p>
                <p class="note">{tr("data_help_private")}</p>
                <div>
                    <label class="label" for="data-files">{tr("data_pick_files")}</label>
                    <input id="data-files" type="file" multiple accept=".assets,.xml,.txt" class="text-sm" on:change=pick/>
                </div>
                <div>
                    <label class="label" for="data-folder">{tr("data_pick_folder")}</label>
                    <input id="data-folder" type="file" multiple prop:webkitdirectory=true class="text-sm" on:change=pick/>
                </div>
                {move || (!picked.with(Vec::is_empty)).then(|| view! {
                    <div class="inset">
                        <p class="break-words">{picked.with(|files| files.iter().map(File::name).collect::<Vec<_>>().join(", "))}</p>
                        <button type="button" class="btn btn-sm" on:click=move |_| picked.set(Vec::new())>{tr("data_clear")}</button>
                    </div>
                })}
                <button type="button" class="btn btn-primary" on:click=load disabled=move || busy.get() || picked.with(Vec::is_empty)>
                    {move || tr(if busy.get() { "data_loading" } else { "data_load" })}
                </button>
                {move || (!error.with(String::is_empty)).then(|| view! {
                    <div role="alert" class="text-sm text-bad font-medium">{error.get()}</div>
                })}
            </div>
        </div>
    }
}
