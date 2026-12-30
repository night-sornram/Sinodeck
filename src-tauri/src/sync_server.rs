//! Lets phones and tablets on the same network sync with the desktop app.
//! The secret code in the URL is what authorizes a device.

use axum::{
    extract::{DefaultBodyLimit, Path as UrlPath, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use sinodeck_core::{SinodeckEngine, SyncBundle};
use std::net::UdpSocket;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

const PORT: u16 = 3457;
const MAX_BUNDLE_BYTES: usize = 64 * 1024 * 1024;

pub struct SyncCode(pub String);

pub fn load_or_create_code(data_dir: &Path) -> std::io::Result<String> {
    let path = data_dir.join("sync-code");
    if let Ok(code) = std::fs::read_to_string(&path) {
        if !code.trim().is_empty() {
            return Ok(code.trim().to_string());
        }
    }
    let code = uuid::Uuid::new_v4().simple().to_string()[..10].to_string();
    std::fs::write(&path, &code)?;
    Ok(code)
}

/// `None` when this computer is not on a network.
pub fn address(code: &str) -> Option<String> {
    // Connecting a UDP socket sends nothing; it only asks the OS which local IP it would use.
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(format!("http://{}:{PORT}/{code}", socket.local_addr().ok()?.ip()))
}

type OnSynced = Arc<dyn Fn() + Send + Sync>;

fn router(engine: Arc<SinodeckEngine>, code: String, on_synced: OnSynced) -> Router {
    Router::new()
        .route("/{code}/api/sync_exchange", post(exchange))
        .layer(DefaultBodyLimit::max(MAX_BUNDLE_BYTES))
        .with_state((engine, code, on_synced))
}

async fn exchange(
    State((engine, code, on_synced)): State<(Arc<SinodeckEngine>, String, OnSynced)>,
    UrlPath(given): UrlPath<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    if given != code {
        return Err(StatusCode::FORBIDDEN);
    }
    let bundle: SyncBundle =
        serde_json::from_value(body["bundle"].take()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let failed = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let report = engine.import_bundle(&bundle).map_err(failed)?;
    let reply = engine.export_bundle().map_err(failed)?;
    on_synced();
    Ok(Json(json!({ "report": report, "bundle": reply })))
}

pub fn start(app: AppHandle, engine: Arc<SinodeckEngine>, code: String) {
    tauri::async_runtime::spawn(async move {
        let on_synced: OnSynced = Arc::new(move || {
            let _ = app.emit("data-synced", ());
        });
        let served = async {
            let listener = tokio::net::TcpListener::bind(("0.0.0.0", PORT)).await?;
            axum::serve(listener, router(engine, code, on_synced)).await
        };
        if let Err(err) = served.await {
            eprintln!("Wi-Fi sync is unavailable: {err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn post(port: u16, code: &str, body: &str) -> String {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "POST /{code}/api/sync_exchange HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn only_the_right_code_can_sync() {
        let dir = std::env::temp_dir().join(format!("sinodeck_sync_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let code = load_or_create_code(&dir).unwrap();
        assert_eq!(code, load_or_create_code(&dir).unwrap());

        let engine = Arc::new(SinodeckEngine::open(dir.join("user.db"), None).unwrap());
        let body = json!({ "bundle": engine.export_bundle().unwrap() }).to_string();
        let app = router(engine, code.clone(), Arc::new(|| {}));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        tauri::async_runtime::spawn(async move {
            axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), app).await
        });

        let denied = post(port, "wrong", &body);
        assert!(denied.starts_with("HTTP/1.1 403") && !denied.contains("ops"));
        let ok = post(port, &code, &body);
        assert!(ok.starts_with("HTTP/1.1 200") && ok.contains("\"ops\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
