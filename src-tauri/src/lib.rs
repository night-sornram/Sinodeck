#[cfg(desktop)]
mod sync_server;

use serde_json::{json, Value};
use sinodeck_core::strokes::StrokeEvaluation;
use sinodeck_core::*;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, State};

struct EngineState(Arc<SinodeckEngine>);

type CmdResult<T> = Result<T, String>;

fn map_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
fn get_settings(state: State<'_, EngineState>) -> CmdResult<UserSettings> {
    state.0.get_settings().map_err(map_err)
}

#[tauri::command]
fn update_settings(
    state: State<'_, EngineState>,
    settings: UserSettings,
) -> CmdResult<UserSettings> {
    state.0.update_settings(settings).map_err(map_err)
}

#[tauri::command]
fn list_decks(state: State<'_, EngineState>) -> CmdResult<Vec<DeckSummary>> {
    state.0.list_decks().map_err(map_err)
}

#[tauri::command]
fn create_deck(state: State<'_, EngineState>, input: CreateDeckInput) -> CmdResult<Deck> {
    state.0.create_deck(input).map_err(map_err)
}

#[tauri::command]
fn delete_deck(state: State<'_, EngineState>, deck_id: String) -> CmdResult<Value> {
    state.0.delete_deck(&deck_id).map_err(map_err)?;
    Ok(json!({ "ok": true }))
}

#[tauri::command]
fn list_notes(state: State<'_, EngineState>, deck_id: String) -> CmdResult<Vec<Note>> {
    state.0.list_notes(&deck_id).map_err(map_err)
}

#[tauri::command]
fn upsert_note(state: State<'_, EngineState>, input: UpsertNoteInput) -> CmdResult<Note> {
    state.0.upsert_note(input).map_err(map_err)
}

#[tauri::command]
fn delete_note(state: State<'_, EngineState>, note_id: String) -> CmdResult<Value> {
    state.0.delete_note(&note_id).map_err(map_err)?;
    Ok(json!({ "ok": true }))
}

#[tauri::command]
fn bulk_import_notes(
    state: State<'_, EngineState>,
    input: BulkImportInput,
) -> CmdResult<BulkImportReport> {
    state.0.bulk_import_notes(input).map_err(map_err)
}

#[tauri::command]
fn get_study_queue(
    state: State<'_, EngineState>,
    deck_id: Option<String>,
    card_type: Option<String>,
    limit: Option<usize>,
) -> CmdResult<Vec<StudyCardItem>> {
    let d_ref = deck_id.as_deref().filter(|s| !s.is_empty());
    let c_ref = card_type
        .as_deref()
        .filter(|s| !s.is_empty() && *s != "all");
    state
        .0
        .get_study_queue(d_ref, c_ref, limit.unwrap_or(50))
        .map_err(map_err)
}

#[tauri::command]
fn submit_review(state: State<'_, EngineState>, submission: ReviewSubmission) -> CmdResult<Card> {
    state.0.submit_review(submission).map_err(map_err)
}

#[tauri::command]
fn grade_stroke(
    state: State<'_, EngineState>,
    character: String,
    stroke_index: usize,
    points: Vec<[f64; 2]>,
) -> CmdResult<StrokeEvaluation> {
    state
        .0
        .grade_stroke(&character, stroke_index, &points)
        .map_err(map_err)
}

#[tauri::command]
fn get_characters(state: State<'_, EngineState>, text: String) -> CmdResult<Vec<HanziCharacter>> {
    state.0.get_characters(&text).map_err(map_err)
}

#[tauri::command]
fn search_dictionary(
    state: State<'_, EngineState>,
    query: String,
    limit: Option<usize>,
) -> CmdResult<Vec<DictEntry>> {
    state
        .0
        .search_dictionary(&query, limit.unwrap_or(36))
        .map_err(map_err)
}

#[tauri::command]
fn inspect_character(
    state: State<'_, EngineState>,
    character: String,
) -> CmdResult<CharacterInspection> {
    state.0.inspect_character(&character).map_err(map_err)
}

#[tauri::command]
fn get_dashboard_stats(state: State<'_, EngineState>) -> CmdResult<DashboardStats> {
    state.0.get_dashboard_stats().map_err(map_err)
}

#[tauri::command]
fn export_bundle(state: State<'_, EngineState>) -> CmdResult<SyncBundle> {
    state.0.export_bundle().map_err(map_err)
}

#[tauri::command]
fn import_bundle(state: State<'_, EngineState>, bundle: SyncBundle) -> CmdResult<MergeReport> {
    state.0.import_bundle(&bundle).map_err(map_err)
}

#[tauri::command]
fn sync_folder(state: State<'_, EngineState>, folder_path: String) -> CmdResult<MergeReport> {
    state.0.sync_with_folder(folder_path).map_err(map_err)
}

/// The address other devices enter to sync with this app; `None` on phones and tablets.
#[tauri::command]
fn get_sync_address(app: tauri::AppHandle) -> Option<String> {
    #[cfg(desktop)]
    return app
        .try_state::<sync_server::SyncCode>()
        .and_then(|code| sync_server::address(&code.0));
    #[cfg(mobile)]
    {
        let _ = app;
        None
    }
}

/// Android keeps resources compressed inside the APK, where SQLite cannot open them, so unpack once per app version.
#[cfg(target_os = "android")]
fn unpack_lexical_db(
    app: &tauri::App,
    data_dir: &std::path::Path,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    use tauri_plugin_fs::FsExt;
    let target = data_dir.join(format!("lexical-{}.db", app.package_info().version));
    if !target.exists() {
        std::fs::create_dir_all(data_dir)?;
        for entry in std::fs::read_dir(data_dir)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with("lexical-") {
                std::fs::remove_file(entry.path())?;
            }
        }
        let asset = app
            .path()
            .resolve("resources/lexical.db", tauri::path::BaseDirectory::Resource)?;
        let tmp = data_dir.join("lexical-unpacking");
        std::fs::write(&tmp, app.fs().read(asset)?)?;
        std::fs::rename(&tmp, &target)?;
    }
    Ok(target)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from(".sinodeck-data"));
            let user_db = app_data_dir.join("user.db");

            #[cfg(target_os = "android")]
            let resource_lex = Some(unpack_lexical_db(app, &app_data_dir)?);
            #[cfg(not(target_os = "android"))]
            let resource_lex = app
                .path()
                .resource_dir()
                .ok()
                .map(|d| d.join("resources").join("lexical.db"))
                .filter(|p| p.exists())
                .or_else(|| {
                    let dev_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("resources")
                        .join("lexical.db");
                    dev_path.exists().then_some(dev_path)
                });

            let engine = SinodeckEngine::open(&user_db, resource_lex.as_deref())
                .expect("Failed to initialize local-first Sinodeck SQLite engine");
            let engine = Arc::new(engine);
            #[cfg(desktop)]
            {
                let code = sync_server::load_or_create_code(&app_data_dir)?;
                sync_server::start(app.handle().clone(), engine.clone(), code.clone());
                app.manage(sync_server::SyncCode(code));
            }
            app.manage(EngineState(engine));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            list_decks,
            create_deck,
            delete_deck,
            list_notes,
            upsert_note,
            delete_note,
            bulk_import_notes,
            get_study_queue,
            submit_review,
            grade_stroke,
            get_characters,
            search_dictionary,
            inspect_character,
            get_dashboard_stats,
            export_bundle,
            import_bundle,
            sync_folder,
            get_sync_address,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sinodeck Tauri application");
}
