pub mod db;
mod feedback;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Query, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use db::Store;
use pcbs_core::full_build::{self, FullRequest};
use serde::Deserialize;
use std::{path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};

/// A real request is a few hundred bytes.
const MAX_BODY: usize = 16 * 1024;
/// Searches burn a whole core each; the rest wait their turn.
static SEARCHES: Semaphore = Semaphore::const_new(4);

#[derive(Deserialize)]
struct PartsQuery {
    #[serde(default)]
    table: String,
}

async fn parts(State(store): State<Arc<Store>>, Query(q): Query<PartsQuery>) -> Response {
    match store.parts_json(&q.table) {
        Some(json) => ([(header::CONTENT_TYPE, "application/json")], Body::from(json.to_owned())).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn build_maker(State(store): State<Arc<Store>>, body: Bytes) -> Response {
    let Ok(request) = serde_json::from_slice::<FullRequest>(&body) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // The search takes a while for large budgets; keep other requests moving.
    let Ok(permit) = SEARCHES.acquire().await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let found = tokio::task::spawn_blocking(move || {
        // Held by the search itself, so it still counts if the client goes away.
        let _permit = permit;
        full_build::search(store.catalog(), &request)
    });
    match found.await {
        Ok(response) => Json(response).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

// shortcut: no script-src, the interface is started by an inline script whose hash changes with
// every build; hash it at start-up if the app ever renders text it did not ship with.
async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'none'; object-src 'none'; base-uri 'self'"),
    );
    response
}

/// Files named after their content never change; the page that names them must be rechecked.
async fn cache_headers(request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let hashed = [".js", ".wasm", ".css"].iter().any(|ext| path.ends_with(ext));
    let value = if hashed && response.status().is_success() {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    response
}

/// Without a `feedback` file the app cannot send reports.
pub fn router(store: Arc<Store>, web_dir: PathBuf, feedback: Option<PathBuf>) -> Router {
    let index = ServeFile::new(web_dir.join("index.html")).precompressed_br().precompressed_gzip();
    let files = ServeDir::new(web_dir).precompressed_br().precompressed_gzip().fallback(index);
    let inbox = feedback.map_or_else(Router::new, |path| {
        Router::new()
            .route("/api/feedback", post(feedback::receive))
            .with_state(feedback::Inbox::new(path))
    });
    let api = Router::new()
        .route("/api/parts", get(parts))
        .route("/api/build-maker", post(build_maker))
        .route("/api/{*rest}", any(|| async { StatusCode::NOT_FOUND }))
        .with_state(store)
        .merge(inbox)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(CompressionLayer::new());
    let pages = Router::new()
        .route("/", get(|| async { Redirect::temporary("/calculator") }))
        .fallback_service(files)
        .layer(middleware::from_fn(cache_headers));
    api.merge(pages).layer(middleware::from_fn(security_headers))
}
