//! The window that sends a bug report or an idea to whoever runs this copy of the app.
use crate::icons::{self, Icon};
use crate::location::use_location;
use crate::text::{lang, tr};
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::json;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Writing,
    Sending,
    Sent,
    /// The wording key of what went wrong. What was typed stays.
    Failed(&'static str),
}

async fn send(report: String) -> Result<(), &'static str> {
    let request = Request::post("/api/feedback").header("content-type", "application/json").body(report);
    match request.map_err(|_| "feedback_failed")?.send().await {
        Ok(response) if response.ok() => Ok(()),
        Ok(response) if response.status() == 429 => Err("feedback_busy"),
        _ => Err("feedback_failed"),
    }
}

#[component]
pub fn FeedbackModal(on_close: Callback<()>) -> impl IntoView {
    let kind = RwSignal::new("bug".to_string());
    let message = RwSignal::new(String::new());
    let contact = RwSignal::new(String::new());
    let website = RwSignal::new(String::new());
    let state = RwSignal::new(State::Writing);
    let location = use_location();
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        if message.with_untracked(|m| m.trim().is_empty()) || state.get_untracked() == State::Sending {
            return;
        }
        state.set(State::Sending);
        let report = json!({
            "kind": kind.get_untracked(),
            "message": message.get_untracked(),
            "contact": contact.get_untracked(),
            "page": location.path.get_untracked(),
            "lang": lang().code(),
            "version": env!("CARGO_PKG_VERSION"),
            "website": website.get_untracked(),
        });
        leptos::task::spawn_local(async move {
            let next = send(report.to_string()).await.map_or_else(State::Failed, |()| State::Sent);
            // The window may have been closed meanwhile.
            let _ = state.try_set(next);
        });
    };
    view! {
        <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4">
            <div role="dialog" aria-modal="true" aria-labelledby="feedback-title" class="card sm:p-6 shadow-2xl w-full max-w-md relative max-h-[90vh] overflow-y-auto">
                <button type="button" on:click=move |_| on_close.run(()) class="absolute top-4 end-4 text-muted hover:text-text transition-colors" aria-label=move || tr("close")>
                    <Icon glyph=icons::X class="h-5 w-5"/>
                </button>
                <h2 id="feedback-title" class="text-xl font-medium mb-4 pe-8">{move || tr("feedback")}</h2>
                {move || (state.get() == State::Sent).then(|| view! { <p role="status" class="text-sm text-dim">{move || tr("feedback_sent")}</p> })}
                <form on:submit=submit class="space-y-4" class:hidden=move || state.get() == State::Sent>
                    <select id="feedback-kind" class="field" aria-labelledby="feedback-title" on:change=move |e| kind.set(event_target_value(&e))>
                        <option value="bug">{move || tr("feedback_bug")}</option>
                        <option value="idea">{move || tr("feedback_idea")}</option>
                    </select>
                    <div>
                        <label for="feedback-message" class="label">{move || tr("feedback_message")}</label>
                        <textarea id="feedback-message" class="field h-32 py-2" maxlength="2000" required
                            on:input=move |e| message.set(event_target_value(&e))></textarea>
                    </div>
                    <div>
                        <label for="feedback-contact" class="label">{move || tr("feedback_contact")}</label>
                        <input id="feedback-contact" type="text" class="field" maxlength="200"
                            on:input=move |e| contact.set(event_target_value(&e))/>
                    </div>
                    // Out of sight and out of the tab order: only a bot fills it in.
                    <input type="text" name="website" class="hidden" tabindex="-1" autocomplete="off" aria-hidden="true"
                        on:input=move |e| website.set(event_target_value(&e))/>
                    <p class="note">{move || tr("feedback_note")}</p>
                    {move || match state.get() {
                        State::Failed(key) => Some(view! { <p role="alert" class="text-sm font-medium">{move || tr(key)}</p> }),
                        _ => None,
                    }}
                    <button type="submit" class="btn btn-primary w-full" disabled=move || state.get() == State::Sending>
                        {move || tr("feedback_send")}
                    </button>
                </form>
            </div>
        </div>
    }
}
