use crate::fsrs::{CardState, RatingPreview};
use crate::pinyin::PinyinToken;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
}

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExampleSentence {
    pub hanzi: String,
    #[serde(default)]
    pub traditional: Option<String>,
    pub pinyin: String,
    pub english: String,
    #[serde(default)]
    pub thai: Option<String>,
    /// Pronunciation spelled in Thai script (คำอ่านไทย)
    #[serde(default)]
    pub reading_th: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deck {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_th: Option<String>,
    pub description: String,
    #[serde(default)]
    pub description_th: Option<String>,
    pub category: String,
    pub target_retention: f64,
    pub new_per_day: u32,
    pub created_at: String,
    pub updated_hlc: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckSummary {
    pub deck: Deck,
    pub total_notes: usize,
    pub total_cards: usize,
    pub due_count: usize,
    pub new_count: usize,
    pub learning_count: usize,
    pub mastered_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDeckInput {
    pub name: String,
    #[serde(default)]
    pub name_th: Option<String>,
    pub description: String,
    #[serde(default)]
    pub description_th: Option<String>,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_retention")]
    pub target_retention: f64,
    #[serde(default = "default_new_per_day")]
    pub new_per_day: u32,
}

fn default_category() -> String {
    "Custom".to_string()
}
fn default_retention() -> f64 {
    0.90
}
fn default_new_per_day() -> u32 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub deck_id: String,
    pub simplified: String,
    pub traditional: String,
    pub pinyin_numbered: String,
    pub pinyin_marks: String,
    pub pinyin_tokens: Vec<PinyinToken>,
    pub meanings: Vec<String>,
    #[serde(default)]
    pub meanings_th: Vec<String>,
    /// Pronunciation spelled in Thai script (คำอ่านไทย)
    #[serde(default)]
    pub reading_th: Option<String>,
    pub examples: Vec<ExampleSentence>,
    pub tags: Vec<String>,
    pub hsk_level: Option<u8>,
    pub created_at: String,
    pub updated_hlc: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertNoteInput {
    pub id: Option<String>,
    pub deck_id: String,
    pub simplified: String,
    #[serde(default)]
    pub traditional: Option<String>,
    pub pinyin: String,
    #[serde(default)]
    pub meanings: Vec<String>,
    #[serde(default)]
    pub meanings_th: Vec<String>,
    #[serde(default)]
    pub reading_th: Option<String>,
    #[serde(default)]
    pub examples: Vec<ExampleSentence>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub hsk_level: Option<u8>,
    #[serde(default = "default_true")]
    pub include_writing_card: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub note_id: String,
    /// "recognition" (Hanzi -> Pinyin + Meaning) or "writing" (Meaning + Pinyin hint -> Scratchpad Hanzi)
    pub card_type: String,
    pub state: CardState,
    pub stability: f64,
    pub difficulty: f64,
    pub due_at: String,
    pub last_review_at: Option<String>,
    pub reps: u32,
    pub lapses: u32,
    pub created_at: String,
    pub updated_hlc: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewLog {
    pub id: String,
    pub card_id: String,
    pub rating: u8,
    pub duration_ms: u32,
    pub stroke_mistakes: Option<u32>,
    pub scratchpad_mode: String,
    pub reviewed_at: String,
    pub hlc_ts: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HanziCharacter {
    pub character: String,
    pub strokes: Vec<String>,
    pub medians: Vec<Vec<[f64; 2]>>,
    pub rad_strokes: Vec<usize>,
    pub stroke_count: usize,
    pub radical: Option<String>,
    pub decomposition: Option<String>,
    pub etymology_hint: Option<String>,
    #[serde(default)]
    pub etymology_hint_th: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyCardItem {
    pub card: Card,
    pub note: Note,
    pub deck_name: String,
    #[serde(default)]
    pub deck_name_th: Option<String>,
    pub intervals: RatingPreview,
    pub characters: Vec<HanziCharacter>,
    pub traditional_characters: Vec<HanziCharacter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewSubmission {
    pub card_id: String,
    pub rating: u8,
    pub duration_ms: u32,
    #[serde(default)]
    pub stroke_mistakes: Option<u32>,
    #[serde(default = "default_scratchpad_mode")]
    pub scratchpad_mode: String,
}

fn default_scratchpad_mode() -> String {
    "freehand".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictEntry {
    pub id: i64,
    pub simplified: String,
    pub traditional: String,
    pub pinyin_numbered: String,
    pub pinyin_marks: String,
    pub pinyin_tokens: Vec<PinyinToken>,
    pub meanings: Vec<String>,
    #[serde(default)]
    pub meanings_th: Vec<String>,
    pub hsk_level: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInspection {
    pub character: String,
    pub stroke_data: Option<HanziCharacter>,
    pub exact_entries: Vec<DictEntry>,
    pub compound_words: Vec<DictEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyCount {
    pub date: String,
    pub count: usize,
    pub correct_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeechItem {
    pub note_id: String,
    pub simplified: String,
    pub traditional: String,
    pub pinyin_marks: String,
    pub meaning: String,
    #[serde(default)]
    pub meaning_th: Option<String>,
    pub lapses: u32,
    pub avg_stroke_mistakes: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub device_id: String,
    pub due_today: usize,
    pub reviewed_today: usize,
    pub retention_rate: f64,
    pub streak_days: usize,
    pub total_cards: usize,
    pub new_cards: usize,
    pub learning_cards: usize,
    pub young_cards: usize,
    pub mature_cards: usize,
    pub writing_reviews: usize,
    pub heatmap: Vec<DailyCount>,
    pub leeches: Vec<LeechItem>,
    pub oplog_count: usize,
    pub last_sync_hlc: Option<String>,
}

fn default_ui_language() -> String {
    "th".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    /// "en" | "th"
    #[serde(default = "default_ui_language")]
    pub ui_language: String,
    /// "simplified" | "traditional" | "both"
    pub script_mode: String,
    /// "guided" | "freehand"
    pub scratchpad_default_mode: String,
    /// "mizige" | "tianzige" | "jiugongge" | "blank"
    pub grid_style: String,
    pub tone_colors: bool,
    pub auto_audio: bool,
    pub show_pinyin_on_writing: bool,
    pub sync_folder: Option<String>,
    pub peer_sync_url: Option<String>,
    pub updated_hlc: String,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            ui_language: "th".to_string(),
            script_mode: "both".to_string(),
            scratchpad_default_mode: "guided".to_string(),
            grid_style: "mizige".to_string(),
            tone_colors: true,
            auto_audio: false,
            show_pinyin_on_writing: false,
            sync_folder: None,
            peer_sync_url: None,
            updated_hlc: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncOp {
    pub op_id: String,
    pub hlc_ts: String,
    pub device_id: String,
    /// "deck_upsert" | "note_upsert" | "card_upsert" | "review_append" | "settings_upsert"
    pub entity_kind: String,
    pub entity_id: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncBundle {
    pub format_version: u32,
    pub exported_at: String,
    pub source_device_id: String,
    pub latest_hlc: Option<String>,
    pub ops: Vec<SyncOp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MergeReport {
    pub received_ops: usize,
    pub applied_ops: usize,
    pub skipped_ops: usize,
    pub replayed_cards: usize,
    pub exported_ops: usize,
    pub latest_hlc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkImportInput {
    pub deck_id: String,
    /// TSV, CSV, or pipe/semicolon lines: `simplified | pinyin | meaning (EN or TH)`
    pub raw_text: String,
    #[serde(default = "default_true")]
    pub include_writing_card: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkImportReport {
    pub imported_notes: usize,
    pub created_cards: usize,
    pub skipped_lines: usize,
}
