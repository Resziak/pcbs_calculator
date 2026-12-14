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
    let feedback = tmp.path().join("feedback.jsonl");
    (tmp, server::router(store.clone(), web, Some(feedback)), store)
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

fn report(message: &str) -> Value {
    json!({"kind": "bug", "message": message, "contact": "", "page": "/calculator", "lang": "en", "version": "1.0.0", "website": ""})
}

async fn send(app: &Router, report: &Value) -> StatusCode {
    call(app, "POST", "/api/feedback", &report.to_string()).await.0
}

fn saved(tmp: &tempfile::TempDir) -> Vec<Value> {
    let text = std::fs::read_to_string(tmp.path().join("feedback.jsonl")).unwrap_or_default();
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

#[tokio::test]
async fn a_report_is_kept_as_one_line() {
    let (tmp, app, _) = app();
    assert_eq!(send(&app, &report("  first\nsecond  ")).await, StatusCode::NO_CONTENT);
    let lines = saved(&tmp);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["message"], "first\nsecond");
    assert_eq!(lines[0]["kind"], "bug");
    assert_eq!(lines[0]["page"], "/calculator");
    assert!(lines[0]["time"].as_u64().unwrap() > 0);
    assert!(lines[0].get("website").is_none());
}

#[tokio::test]
async fn bad_reports_and_bots_leave_nothing() {
    let (tmp, app, _) = app();
    let mut unknown = report("x");
    unknown["kind"] = json!("praise");
    let mut long_contact = report("x");
    long_contact["contact"] = json!("c".repeat(201));
    let mut long_page = report("x");
    long_page["page"] = json!("p".repeat(101));
    for bad in [report("   "), report(&"x".repeat(2001)), unknown, long_contact, long_page, json!({})] {
        assert_eq!(send(&app, &bad).await, StatusCode::BAD_REQUEST, "{bad}");
    }
    let mut bot = report("buy now");
    bot["website"] = json!("http://spam.example");
    assert_eq!(send(&app, &bot).await, StatusCode::NO_CONTENT);
    assert!(saved(&tmp).is_empty());
}

#[tokio::test]
async fn reports_are_capped_per_minute_and_by_file_size() {
    let (tmp, router, _) = app();
    for _ in 0..20 {
        assert_eq!(send(&router, &report("again")).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(send(&router, &report("again")).await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(saved(&tmp).len(), 20);

    let (tmp, router, _) = app();
    std::fs::write(tmp.path().join("feedback.jsonl"), vec![b'x'; 5 * 1024 * 1024]).unwrap();
    assert_eq!(send(&router, &report("full")).await, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn feedback_is_off_without_a_file_and_says_when_it_cannot_write() {
    let (tmp, _, store) = app();
    let web = tmp.path().join("web");
    let off = server::router(store.clone(), web.clone(), None);
    assert_eq!(send(&off, &report("x")).await, StatusCode::NOT_FOUND);
    let broken = server::router(store, web, Some(tmp.path().join("missing/feedback.jsonl")));
    assert_eq!(send(&broken, &report("x")).await, StatusCode::INTERNAL_SERVER_ERROR);
}
