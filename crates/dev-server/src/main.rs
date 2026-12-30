use axum::{
    extract::{Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use sinodeck_core::*;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    engine: Arc<SinodeckEngine>,
}

fn cors_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        "Access-Control-Allow-Origin",
        HeaderValue::from_static("*"),
    );
    headers.insert(
        "Access-Control-Allow-Methods",
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    headers.insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("Content-Type"),
    );
    headers
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let stats = state.engine.get_dashboard_stats().ok();
    (
        StatusCode::OK,
        cors_headers(),
        Json(json!({
            "ok": true,
            "device_id": stats.map(|s| s.device_id),
        })),
    )
}

async fn options_handler() -> impl IntoResponse {
    (StatusCode::NO_CONTENT, cors_headers())
}

async fn rpc_dispatch(
    State(state): State<AppState>,
    AxumPath(cmd): AxumPath<String>,
    body: Option<Json<Value>>,
) -> impl IntoResponse {
    let args = body.map(|Json(v)| v).unwrap_or_else(|| json!({}));
    let result = dispatch_command(&state.engine, &cmd, args);
    match result {
        Ok(val) => (StatusCode::OK, cors_headers(), Json(val)),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            cors_headers(),
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

fn dispatch_command(engine: &SinodeckEngine, cmd: &str, args: Value) -> CoreResult<Value> {
    match cmd {
        "get_settings" => Ok(serde_json::to_value(engine.get_settings()?)?),
        "update_settings" => {
            let settings: UserSettings =
                serde_json::from_value(args.get("settings").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.update_settings(settings)?)?)
        }
        "list_decks" => Ok(serde_json::to_value(engine.list_decks()?)?),
        "create_deck" => {
            let input: CreateDeckInput =
                serde_json::from_value(args.get("input").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.create_deck(input)?)?)
        }
        "delete_deck" => {
            let deck_id = args
                .get("deckId")
                .or_else(|| args.get("deck_id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing deckId".into()))?;
            engine.delete_deck(deck_id)?;
            Ok(json!({ "ok": true }))
        }
        "list_notes" => {
            let deck_id = args
                .get("deckId")
                .or_else(|| args.get("deck_id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing deckId".into()))?;
            Ok(serde_json::to_value(engine.list_notes(deck_id)?)?)
        }
        "upsert_note" => {
            let input: UpsertNoteInput =
                serde_json::from_value(args.get("input").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.upsert_note(input)?)?)
        }
        "delete_note" => {
            let note_id = args
                .get("noteId")
                .or_else(|| args.get("note_id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing noteId".into()))?;
            engine.delete_note(note_id)?;
            Ok(json!({ "ok": true }))
        }
        "bulk_import_notes" => {
            let input: BulkImportInput =
                serde_json::from_value(args.get("input").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.bulk_import_notes(input)?)?)
        }
        "get_study_queue" => {
            let deck_id = args
                .get("deckId")
                .or_else(|| args.get("deck_id"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty());
            let card_type = args
                .get("cardType")
                .or_else(|| args.get("card_type"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty() && *s != "all");
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(50) as usize;
            Ok(serde_json::to_value(engine.get_study_queue(
                deck_id, card_type, limit,
            )?)?)
        }
        "submit_review" => {
            let sub: ReviewSubmission =
                serde_json::from_value(args.get("submission").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.submit_review(sub)?)?)
        }
        "grade_stroke" => {
            let character = args
                .get("character")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing character".into()))?;
            let stroke_index = args
                .get("strokeIndex")
                .or_else(|| args.get("stroke_index"))
                .and_then(|v| v.as_u64())
                .ok_or_else(|| CoreError::Validation("Missing strokeIndex".into()))?
                as usize;
            let points: Vec<[f64; 2]> = serde_json::from_value(
                args.get("points").cloned().unwrap_or_else(|| json!([])),
            )?;
            Ok(serde_json::to_value(engine.grade_stroke(
                character,
                stroke_index,
                &points,
            )?)?)
        }
        "get_characters" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            Ok(serde_json::to_value(engine.get_characters(text)?)?)
        }
        "search_dictionary" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(36) as usize;
            Ok(serde_json::to_value(engine.search_dictionary(query, limit)?)?)
        }
        "inspect_character" => {
            let character = args
                .get("character")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing character".into()))?;
            Ok(serde_json::to_value(engine.inspect_character(character)?)?)
        }
        "get_dashboard_stats" => Ok(serde_json::to_value(engine.get_dashboard_stats()?)?),
        "export_bundle" => Ok(serde_json::to_value(engine.export_bundle()?)?),
        "import_bundle" => {
            let bundle: SyncBundle =
                serde_json::from_value(args.get("bundle").cloned().unwrap_or(args))?;
            Ok(serde_json::to_value(engine.import_bundle(&bundle)?)?)
        }
        "sync_folder" => {
            let folder = args
                .get("folderPath")
                .or_else(|| args.get("folder_path"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("Missing folderPath".into()))?;
            Ok(serde_json::to_value(engine.sync_with_folder(folder)?)?)
        }
        "sync_exchange" => {
            // Peer-to-peer LAN / Tailscale bidirectional oplog exchange endpoint
            let bundle: SyncBundle =
                serde_json::from_value(args.get("bundle").cloned().unwrap_or(args))?;
            let merge_report = engine.import_bundle(&bundle)?;
            let reply_bundle = engine.export_bundle()?;
            Ok(json!({
                "report": merge_report,
                "bundle": reply_bundle,
            }))
        }
        other => Err(CoreError::NotFound(format!("Unknown command: {other}"))),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let user_db = std::env::var("SINODECK_USER_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| workspace_root.join(".sinodeck-dev").join("user.db"));

    let lex_db = std::env::var("SINODECK_LEXICAL_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            workspace_root
                .join("src-tauri")
                .join("resources")
                .join("lexical.db")
        });

    let engine = Arc::new(SinodeckEngine::open(
        &user_db,
        Some(lex_db.as_path()),
    )?);

    let addr = std::env::var("SINODECK_BIND").unwrap_or_else(|_| "127.0.0.1:3456".to_string());
    let app = Router::new()
        .route("/api/health", get(health))
        .route(
            "/api/{cmd}",
            post(rpc_dispatch).options(options_handler),
        )
        .with_state(AppState { engine });

    let _ = Method::POST;
    println!("Sinodeck local-first core server listening on http://{addr} (DB: {:?})", user_db);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
