use server::db::Store;
use std::{net::Ipv4Addr, path::PathBuf, sync::Arc};
use tokio::signal::unix::{signal, SignalKind};

fn var(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(Store::open(&PathBuf::from(var("SQLITE_PATH", "data/parts.db")))?);
    let feedback = std::env::var_os("FEEDBACK_PATH").map(PathBuf::from);
    let app = server::router(store, PathBuf::from(var("WEB_DIR", "web")), feedback);
    let port: u16 = var("PORT", "3000").parse()?;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    println!("Listening on port {port}");
    // Without this the container ignores `docker stop` until it is killed.
    let mut terminate = signal(SignalKind::terminate())?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        })
        .await?;
    Ok(())
}
