use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use server::db::Store;
use std::{path::Path, sync::Arc};
use tower::ServiceExt;

const TABLES: [&str; 8] = ["cpu", "gpu", "ram", "motherboard", "psu", "storage", "cases", "coolers"];

fn data() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn file(table: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(data().join("pcbs2").join(format!("{table}.json"))).unwrap()).unwrap()
}

fn app() -> (tempfile::TempDir, Router, Arc<Store>) {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("parts.db");
    seed::build(&data(), &db).unwrap();
    let web = tmp.path().join("web");
    std::fs::create_dir(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html><title>t</title>").unwrap();
    std::fs::write(web.join("app-1a2b.js"), "1").unwrap();
    let store = Arc::new(Store::open(&db).unwrap());
    (tmp, server::router(store.clone(), web), store)
}

async fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    (status, headers, to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec())
}

#[test]
fn every_part_list_reaches_the_app_unchanged() {
    let (_tmp, _, store) = app();
    for table in TABLES {
        let got: Value = serde_json::from_str(store.parts_json(table).unwrap()).unwrap();
        assert_eq!(got, file(table), "{table}");
        // The build search relies on this to try each combination only once.
        let parts = got.as_array().unwrap();
        let ids: std::collections::HashSet<_> = parts.iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), parts.len(), "{table} has a repeated id");
    }
}

#[test]
fn a_missing_database_says_how_to_create_it() {
    let error = Store::open(Path::new("/nonexistent/parts.db")).err().unwrap();
    assert!(error.contains("Create it with"), "{error}");
}

#[tokio::test]
async fn build_maker_api() {
    let (_tmp, app, _) = app();
    // The last two would run for minutes if the search did not give up at once.
    for body in ["{}", r#"{"budget":0}"#, r#"{"budget":"NaN"}"#, r#"{"budget":1e308,"minStorageGb":1e99}"#] {
        let (status, _, out) = call(&app, "POST", "/api/build-maker", body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_slice::<Value>(&out).unwrap(), json!({"builds": []}));
    }
    assert_eq!(call(&app, "POST", "/api/build-maker", "nonsense").await.0, StatusCode::INTERNAL_SERVER_ERROR);
    let (_, _, out) = call(&app, "POST", "/api/build-maker", r#"{"budget":3000,"version":"pcbs2"}"#).await;
    assert_eq!(serde_json::from_slice::<Value>(&out).unwrap()["builds"].as_array().unwrap().len(), 5);
}

#[tokio::test]
async fn oversized_requests_are_refused() {
    let (_tmp, app, _) = app();
    let body = format!(r#"{{"budget":3000,"testMode":"{}"}}"#, "x".repeat(20_000));
    assert_eq!(call(&app, "POST", "/api/build-maker", &body).await.0, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn every_response_carries_security_headers() {
    let (_tmp, app, _) = app();
    for uri in ["/", "/calculator", "/app-1a2b.js", "/api/parts?table=cpu", "/api/other"] {
        let (_, headers, _) = call(&app, "GET", uri, "").await;
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff", "{uri}");
        assert_eq!(headers[header::REFERRER_POLICY], "no-referrer", "{uri}");
        assert!(
            headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("frame-ancestors 'none'"),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn parts_api() {
    let (_tmp, app, _) = app();
    // Old links may still carry a version; it is ignored.
    for uri in ["/api/parts?table=cpu", "/api/parts?version=pcbs&table=cpu"] {
        let (status, _, out) = call(&app, "GET", uri, "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_slice::<Value>(&out).unwrap(), file("cpu"), "{uri}");
    }
    assert_eq!(call(&app, "GET", "/api/parts?table=sqlite_master", "").await.0, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, "GET", "/api/other", "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn pages() {
    let (_tmp, app, _) = app();
    let (status, headers, _) = call(&app, "GET", "/", "").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(headers[header::LOCATION], "/calculator");
    for page in ["/calculator", "/upgrader?version=pcbs2", "/build-maker"] {
        let (status, headers, _) = call(&app, "GET", page, "").await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
        assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    }
    let (_, headers, _) = call(&app, "GET", "/app-1a2b.js", "").await;
    assert!(headers[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));
}

#[test]
fn crawler_files_list_every_page_and_the_sitemap() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web");
    let robots = std::fs::read_to_string(web.join("robots.txt")).unwrap();
    assert!(robots.contains("Sitemap: https://pcbs2calc.jfra.eu/sitemap.xml"));
    let sitemap = std::fs::read_to_string(web.join("sitemap.xml")).unwrap();
    let index = std::fs::read_to_string(web.join("index.html")).unwrap();
    for page in ["calculator", "build-maker", "upgrader", "will-it-run", "overclock", "data", "help"] {
        assert!(sitemap.contains(&format!("<loc>https://pcbs2calc.jfra.eu/{page}</loc>")), "{page}");
        // Visitors without WebAssembly and crawlers get a link to each page.
        assert!(index.contains(&format!("href=\"/{page}\"")), "{page}");
    }
}
