//! Bug reports and ideas from the app, one JSON line each in a file the owner reads.
use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Shared by everyone, as no address is kept: enough for real players, too few to flood the owner.
const PER_MINUTE: u32 = 20;
/// Keeps a spammer from filling the disk.
const MAX_FILE: u64 = 5 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Bug,
    Idea,
}

#[derive(Deserialize, Serialize)]
pub struct Report {
    #[serde(skip_deserializing)]
    time: u64,
    kind: Kind,
    message: String,
    #[serde(default)]
    contact: String,
    page: String,
    lang: String,
    version: String,
    /// Hidden from people, so only a bot fills it in.
    #[serde(default, skip_serializing)]
    website: String,
}

pub struct Inbox {
    path: PathBuf,
    /// Start of the current minute and the reports taken in it. Also keeps writes apart.
    window: Mutex<(Instant, u32)>,
}

impl Inbox {
    pub fn new(path: PathBuf) -> Arc<Inbox> {
        Arc::new(Inbox {
            path,
            window: Mutex::new((Instant::now(), 0)),
        })
    }

    fn add(&self, report: &Report) -> Result<(), StatusCode> {
        let fail = |e: std::io::Error| {
            eprintln!("Could not save feedback to {}: {e}", self.path.display());
            StatusCode::INTERNAL_SERVER_ERROR
        };
        let mut line = serde_json::to_string(report).map_err(|e| fail(e.into()))?;
        line.push('\n');
        let mut window = self.window.lock().unwrap_or_else(|e| e.into_inner());
        if window.0.elapsed().as_secs() >= 60 {
            *window = (Instant::now(), 0);
        }
        if window.1 >= PER_MINUTE {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        if std::fs::metadata(&self.path).is_ok_and(|m| m.len() >= MAX_FILE) {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).map_err(fail)?;
        file.write_all(line.as_bytes()).map_err(fail)?;
        window.1 += 1;
        Ok(())
    }
}

fn fits(report: &Report) -> bool {
    (1..=2000).contains(&report.message.chars().count())
        && report.contact.chars().count() <= 200
        && [&report.page, &report.lang, &report.version].iter().all(|s| s.chars().count() <= 100)
}

pub async fn receive(State(inbox): State<Arc<Inbox>>, body: Result<Json<Report>, JsonRejection>) -> StatusCode {
    let Ok(Json(mut report)) = body else {
        return StatusCode::BAD_REQUEST;
    };
    if !report.website.is_empty() {
        return StatusCode::NO_CONTENT;
    }
    report.message = report.message.trim().to_owned();
    if !fits(&report) {
        return StatusCode::BAD_REQUEST;
    }
    report.time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    inbox.add(&report).map_or_else(|status| status, |()| StatusCode::NO_CONTENT)
}
