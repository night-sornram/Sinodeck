use crate::fsrs::{
    preview_intervals, replay_reviews, schedule_card, CardState, FsrsCard, Rating, ReplayEvent,
};
use crate::hlc::HlcClock;
use crate::models::*;
use crate::pinyin::{parse_numbered_pinyin, strip_pinyin_tones};
use crate::strokes::{evaluate_user_stroke, StrokeEvaluation};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

pub(crate) struct EngineInner {
    pub user_conn: Connection,
    pub lex_conn: Option<Connection>,
    pub clock: HlcClock,
}

pub struct SinodeckEngine {
    pub(crate) inner: Mutex<EngineInner>,
}

fn contains_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

impl SinodeckEngine {
    pub fn open(user_db_path: impl AsRef<Path>, lexical_db_path: Option<&Path>) -> CoreResult<Self> {
        let user_path = user_db_path.as_ref().to_path_buf();
        if let Some(parent) = user_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let user_conn = Connection::open(&user_path)?;
        user_conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            ",
        )?;

        Self::init_user_schema(&user_conn)?;

        let device_id = Self::load_or_create_device_id(&user_conn)?;
        let mut clock = HlcClock::new(device_id);
        if let Some(max_hlc) = Self::max_stored_hlc(&user_conn)? {
            let _ = clock.observe(&max_hlc);
        }

        let lex_conn = match lexical_db_path {
            Some(p) if p.exists() => Some(Connection::open_with_flags(
                p,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?),
            _ => None,
        };

        let engine = Self {
            inner: Mutex::new(EngineInner {
                user_conn,
                lex_conn,
                clock,
            }),
        };

        engine.seed_starter_content_if_empty()?;
        engine.backfill_thai_starter_content()?;
        Ok(engine)
    }

    fn has_column(conn: &Connection, table: &str, column: &str) -> CoreResult<bool> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(cols.iter().any(|c| c == column))
    }

    fn ensure_column(conn: &Connection, table: &str, column: &str, col_def: &str) -> CoreResult<()> {
        if !Self::has_column(conn, table, column)? {
            conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {col_def}"), [])?;
        }
        Ok(())
    }

    fn init_user_schema(conn: &Connection) -> CoreResult<()> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS device_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS user_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                json TEXT NOT NULL,
                updated_hlc TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS decks (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                name_th TEXT,
                description TEXT NOT NULL,
                description_th TEXT,
                category TEXT NOT NULL DEFAULT 'Custom',
                target_retention REAL NOT NULL DEFAULT 0.90,
                new_per_day INTEGER NOT NULL DEFAULT 20,
                created_at TEXT NOT NULL,
                updated_hlc TEXT NOT NULL,
                deleted_at TEXT
            );

            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY,
                deck_id TEXT NOT NULL,
                simplified TEXT NOT NULL,
                traditional TEXT NOT NULL,
                pinyin_numbered TEXT NOT NULL,
                pinyin_marks TEXT NOT NULL,
                meanings_json TEXT NOT NULL,
                meanings_th_json TEXT NOT NULL DEFAULT '[]',
                examples_json TEXT NOT NULL,
                tags_json TEXT NOT NULL,
                hsk_level INTEGER,
                created_at TEXT NOT NULL,
                updated_hlc TEXT NOT NULL,
                deleted_at TEXT,
                reading_th TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_notes_deck ON notes(deck_id);

            CREATE TABLE IF NOT EXISTS cards (
                id TEXT PRIMARY KEY,
                note_id TEXT NOT NULL,
                card_type TEXT NOT NULL,
                state INTEGER NOT NULL DEFAULT 0,
                stability REAL NOT NULL DEFAULT 0.0,
                difficulty REAL NOT NULL DEFAULT 0.0,
                due_at TEXT NOT NULL,
                last_review_at TEXT,
                reps INTEGER NOT NULL DEFAULT 0,
                lapses INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_hlc TEXT NOT NULL,
                deleted_at TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_cards_note ON cards(note_id);
            CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(due_at);

            CREATE TABLE IF NOT EXISTS review_logs (
                id TEXT PRIMARY KEY,
                card_id TEXT NOT NULL,
                rating INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                stroke_mistakes INTEGER,
                scratchpad_mode TEXT NOT NULL,
                reviewed_at TEXT NOT NULL,
                hlc_ts TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_reviews_card ON review_logs(card_id);
            CREATE INDEX IF NOT EXISTS idx_reviews_date ON review_logs(reviewed_at);

            CREATE TABLE IF NOT EXISTS sync_oplog (
                op_id TEXT PRIMARY KEY,
                hlc_ts TEXT NOT NULL,
                device_id TEXT NOT NULL,
                entity_kind TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                payload_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_oplog_hlc ON sync_oplog(hlc_ts);
            ",
        )?;

        // Non-destructive upgrade migrations for pre-Thai user.db installations
        Self::ensure_column(conn, "decks", "name_th", "TEXT")?;
        Self::ensure_column(conn, "decks", "description_th", "TEXT")?;
        Self::ensure_column(conn, "notes", "meanings_th_json", "TEXT NOT NULL DEFAULT '[]'")?;
        Self::ensure_column(conn, "notes", "reading_th", "TEXT")?;

        Ok(())
    }

    fn load_or_create_device_id(conn: &Connection) -> CoreResult<String> {
        if let Some(existing) = conn
            .query_row(
                "SELECT value FROM device_meta WHERE key = 'device_id'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(existing);
        }
        let short = Uuid::new_v4().simple().to_string()[..10].to_string();
        let dev_id = format!("dev_{short}");
        conn.execute(
            "INSERT INTO device_meta (key, value) VALUES ('device_id', ?1)",
            params![dev_id],
        )?;
        Ok(dev_id)
    }

    fn max_stored_hlc(conn: &Connection) -> CoreResult<Option<String>> {
        let hlc = conn
            .query_row("SELECT MAX(hlc_ts) FROM sync_oplog", [], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten();
        Ok(hlc)
    }

    fn seed_starter_content_if_empty(&self) -> CoreResult<()> {
        let mut guard = self.inner.lock().unwrap();
        let deck_count: i64 =
            guard
                .user_conn
                .query_row("SELECT COUNT(*) FROM decks", [], |r| r.get(0))?;
        let op_count: i64 =
            guard
                .user_conn
                .query_row("SELECT COUNT(*) FROM sync_oplog", [], |r| r.get(0))?;
        if deck_count > 0 || op_count > 0 {
            return Ok(());
        }

        let seed_hlc = "000000000000001-0000-seed".to_string();
        let seed_time = "2026-01-01T00:00:00Z".to_string();

        let lex_seed_data = if let Some(ref lex) = guard.lex_conn {
            let has_table: bool = lex
                .query_row(
                    "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='starter_notes'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(false);

            if has_table {
                let mut d_stmt = lex.prepare(
                    "SELECT id, name, name_th, description, description_th, category, target_retention, new_per_day FROM starter_decks ORDER BY sort_order ASC",
                )?;
                let decks: Vec<(
                    String,
                    String,
                    Option<String>,
                    String,
                    Option<String>,
                    String,
                    f64,
                    u32,
                )> = d_stmt
                    .query_map([], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                        ))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;

                let mut n_stmt = lex.prepare(
                    "SELECT id, deck_id, simplified, traditional, pinyin_numbered, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level FROM starter_notes ORDER BY sort_order ASC",
                )?;
                let notes: Vec<(
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                    Option<u8>,
                )> = n_stmt
                    .query_map([], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                            r.get(8)?,
                            r.get(9)?,
                        ))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;

                Some((decks, notes))
            } else {
                None
            }
        } else {
            None
        };

        let mut seeded_from_lex = false;
        if let Some((decks, notes)) = lex_seed_data {
            let tx = guard.user_conn.transaction()?;
            for (id, name, name_th, desc, desc_th, cat, ret, npd) in decks {
                tx.execute(
                    "INSERT INTO decks (id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
                    params![id, name, name_th, desc, desc_th, cat, ret, npd, seed_time, seed_hlc],
                )?;
            }
            for (id, deck_id, simp, trad, py_num, meanings, meanings_th, examples, tags, hsk) in
                notes
            {
                let parsed = parse_numbered_pinyin(&py_num);
                tx.execute(
                    "INSERT INTO notes (id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL)",
                    params![
                        id,
                        deck_id,
                        simp,
                        trad,
                        py_num,
                        parsed.display,
                        meanings,
                        meanings_th,
                        examples,
                        tags,
                        hsk,
                        seed_time,
                        seed_hlc
                    ],
                )?;
                for (suffix, ctype) in [("rec", "recognition"), ("wrt", "writing")] {
                    let cid = format!("{id}-{suffix}");
                    tx.execute(
                        "INSERT INTO cards (id, note_id, card_type, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_hlc, deleted_at)
                         VALUES (?1, ?2, ?3, 0, 0.0, 0.0, ?4, NULL, 0, 0, ?4, ?5, NULL)",
                        params![cid, id, ctype, seed_time, seed_hlc],
                    )?;
                }
            }
            tx.commit()?;
            seeded_from_lex = true;
        }

        if !seeded_from_lex {
            let tx = guard.user_conn.transaction()?;
            tx.execute(
                "INSERT INTO decks (id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at)
                 VALUES ('deck-hsk1', 'HSK 1 — Core Foundations', 'HSK 1 · พื้นฐานภาษาจีนในชีวิตประจำวัน', 'Essential everyday Mandarin vocabulary and writing fundamentals.', 'คำศัพท์พื้นฐานและการฝึกคัดตัวอักษรจีนที่ใช้บ่อยในชีวิตประจำวัน', 'HSK', 0.90, 20, ?1, ?2, NULL)",
                params![seed_time, seed_hlc],
            )?;
            let fallback_notes = [
                (
                    "note-nihao",
                    "你好",
                    "你好",
                    "ni3 hao3",
                    vec!["hello", "hi"],
                    vec!["สวัสดี"],
                    "你好，很高兴认识你！",
                    "Nǐ hǎo, hěn gāoxìng rènshi nǐ!",
                    "Hello, nice to meet you!",
                    "สวัสดี ยินดีที่ได้รู้จัก!",
                ),
                (
                    "note-hanzi",
                    "汉字",
                    "漢字",
                    "han4 zi4",
                    vec!["Chinese character", "Hanzi"],
                    vec!["อักษรจีน", "ตัวอักษรฮั่นจื้อ"],
                    "我每天练习写汉字。",
                    "Wǒ měitiān liànxí xiě Hànzì.",
                    "I practice writing Chinese characters every day.",
                    "ฉันฝึกเขียนตัวอักษรจีนทุกวัน",
                ),
            ];
            for (nid, simp, trad, py, meanings, meanings_th, ex_zh, ex_py, ex_en, ex_th) in
                fallback_notes
            {
                let parsed = parse_numbered_pinyin(py);
                let ex = serde_json::to_string(&vec![ExampleSentence {
                    hanzi: ex_zh.to_string(),
                    traditional: None,
                    pinyin: ex_py.to_string(),
                    english: ex_en.to_string(),
                    thai: Some(ex_th.to_string()),
                    reading_th: None,
                }])?;
                tx.execute(
                    "INSERT INTO notes (id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at)
                     VALUES (?1, 'deck-hsk1', ?2, ?3, ?4, ?5, ?6, ?7, ?8, '[\"HSK1\"]', 1, ?9, ?10, NULL)",
                    params![
                        nid,
                        simp,
                        trad,
                        py,
                        parsed.display,
                        serde_json::to_string(&meanings)?,
                        serde_json::to_string(&meanings_th)?,
                        ex,
                        seed_time,
                        seed_hlc
                    ],
                )?;
                for (suffix, ctype) in [("rec", "recognition"), ("wrt", "writing")] {
                    let cid = format!("{nid}-{suffix}");
                    tx.execute(
                        "INSERT INTO cards (id, note_id, card_type, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_hlc, deleted_at)
                         VALUES (?1, ?2, ?3, 0, 0.0, 0.0, ?4, NULL, 0, 0, ?4, ?5, NULL)",
                        params![cid, nid, ctype, seed_time, seed_hlc],
                    )?;
                }
            }
            tx.commit()?;
        }

        let settings_exists: bool = guard
            .user_conn
            .query_row(
                "SELECT COUNT(*) > 0 FROM user_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )?;
        if !settings_exists {
            let mut def = UserSettings::default();
            def.updated_hlc = seed_hlc.clone();
            guard.user_conn.execute(
                "INSERT INTO user_settings (id, json, updated_hlc) VALUES (1, ?1, ?2)",
                params![serde_json::to_string(&def)?, seed_hlc],
            )?;
        }

        Ok(())
    }

    /// Backfills Thai translations (`name_th`, `description_th`, `meanings_th_json`, and Thai example sentences)
    /// onto existing starter decks/notes in `user.db` without disturbing user review history or edits.
    fn backfill_thai_starter_content(&self) -> CoreResult<()> {
        let mut guard = self.inner.lock().unwrap();
        let backfill_data = if let Some(ref lex) = guard.lex_conn {
            let has_col = Self::has_column(lex, "starter_notes", "meanings_th_json")?;
            if !has_col {
                None
            } else {
                let mut d_stmt = lex.prepare(
                    "SELECT id, name_th, description_th FROM starter_decks WHERE name_th IS NOT NULL",
                )?;
                let decks: Vec<(String, Option<String>, Option<String>)> = d_stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<Vec<_>, _>>()?;

                let mut n_stmt = lex.prepare(
                    "SELECT id, meanings_th_json, examples_json FROM starter_notes",
                )?;
                let notes: Vec<(String, String, String)> = n_stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                Some((decks, notes))
            }
        } else {
            None
        };

        if let Some((decks, notes)) = backfill_data {
            let tx = guard.user_conn.transaction()?;
            for (id, name_th, desc_th) in decks {
                tx.execute(
                    "UPDATE decks SET name_th = COALESCE(name_th, ?1), description_th = COALESCE(description_th, ?2) WHERE id = ?3",
                    params![name_th, desc_th, id],
                )?;
            }
            for (id, meanings_th, examples_json) in notes {
                tx.execute(
                    "UPDATE notes
                     SET meanings_th_json = CASE WHEN meanings_th_json = '[]' OR meanings_th_json = '' THEN ?1 ELSE meanings_th_json END,
                         examples_json = CASE WHEN examples_json NOT LIKE '%\"thai\"%' THEN ?2 ELSE examples_json END
                     WHERE id = ?3",
                    params![meanings_th, examples_json, id],
                )?;
            }
            tx.commit()?;
        }
        Ok(())
    }

    pub(crate) fn append_oplog(
        conn: &Connection,
        hlc_ts: &str,
        device_id: &str,
        entity_kind: &str,
        entity_id: &str,
        payload_json: &str,
    ) -> CoreResult<()> {
        let op_id = Uuid::now_v7().to_string();
        conn.execute(
            "INSERT INTO sync_oplog (op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json],
        )?;
        Ok(())
    }

    pub fn get_settings(&self) -> CoreResult<UserSettings> {
        let guard = self.inner.lock().unwrap();
        let row: Option<(String, String)> = guard
            .user_conn
            .query_row(
                "SELECT json, updated_hlc FROM user_settings WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            Some((json, hlc)) => {
                let mut s: UserSettings = serde_json::from_str(&json).unwrap_or_default();
                s.updated_hlc = hlc;
                Ok(s)
            }
            None => Ok(UserSettings::default()),
        }
    }

    pub fn update_settings(&self, mut settings: UserSettings) -> CoreResult<UserSettings> {
        let mut guard = self.inner.lock().unwrap();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();
        settings.updated_hlc = hlc.clone();
        let json = serde_json::to_string(&settings)?;
        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "INSERT INTO user_settings (id, json, updated_hlc) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_hlc = excluded.updated_hlc",
            params![json, hlc],
        )?;
        Self::append_oplog(&tx, &hlc, &dev_id, "settings_upsert", "singleton", &json)?;
        tx.commit()?;
        Ok(settings)
    }

    pub fn list_decks(&self) -> CoreResult<Vec<DeckSummary>> {
        let guard = self.inner.lock().unwrap();
        let now_str = Utc::now().to_rfc3339();
        let mut stmt = guard.user_conn.prepare(
            "
            SELECT
                d.id, d.name, d.name_th, d.description, d.description_th, d.category, d.target_retention, d.new_per_day,
                d.created_at, d.updated_hlc, d.deleted_at,
                (SELECT COUNT(*) FROM notes n WHERE n.deck_id = d.id AND n.deleted_at IS NULL) AS total_notes,
                (SELECT COUNT(*) FROM cards c JOIN notes n ON c.note_id = n.id WHERE n.deck_id = d.id AND n.deleted_at IS NULL AND c.deleted_at IS NULL) AS total_cards,
                (SELECT COUNT(*) FROM cards c JOIN notes n ON c.note_id = n.id WHERE n.deck_id = d.id AND n.deleted_at IS NULL AND c.deleted_at IS NULL AND c.due_at <= ?1) AS due_count,
                (SELECT COUNT(*) FROM cards c JOIN notes n ON c.note_id = n.id WHERE n.deck_id = d.id AND n.deleted_at IS NULL AND c.deleted_at IS NULL AND c.state = 0) AS new_count,
                (SELECT COUNT(*) FROM cards c JOIN notes n ON c.note_id = n.id WHERE n.deck_id = d.id AND n.deleted_at IS NULL AND c.deleted_at IS NULL AND c.state IN (1, 3)) AS learning_count,
                (SELECT COUNT(*) FROM cards c JOIN notes n ON c.note_id = n.id WHERE n.deck_id = d.id AND n.deleted_at IS NULL AND c.deleted_at IS NULL AND c.state = 2 AND c.stability >= 21.0) AS mastered_count
            FROM decks d
            WHERE d.deleted_at IS NULL
            ORDER BY d.created_at ASC, d.name ASC
            ",
        )?;

        let rows = stmt
            .query_map(params![now_str], |r| {
                let deck = Deck {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    name_th: r.get(2)?,
                    description: r.get(3)?,
                    description_th: r.get(4)?,
                    category: r.get(5)?,
                    target_retention: r.get(6)?,
                    new_per_day: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_hlc: r.get(9)?,
                    deleted_at: r.get(10)?,
                };
                Ok(DeckSummary {
                    deck,
                    total_notes: r.get::<_, i64>(11)? as usize,
                    total_cards: r.get::<_, i64>(12)? as usize,
                    due_count: r.get::<_, i64>(13)? as usize,
                    new_count: r.get::<_, i64>(14)? as usize,
                    learning_count: r.get::<_, i64>(15)? as usize,
                    mastered_count: r.get::<_, i64>(16)? as usize,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rows)
    }

    pub fn create_deck(&self, input: CreateDeckInput) -> CoreResult<Deck> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(CoreError::Validation("Deck name cannot be empty.".into()));
        }
        let mut guard = self.inner.lock().unwrap();
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();

        let name_th = input
            .name_th
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| contains_thai(name).then(|| name.to_string()));
        let desc_th = input
            .description_th
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| {
                let d = input.description.trim();
                contains_thai(d).then(|| d.to_string())
            });

        let deck = Deck {
            id: id.clone(),
            name: name.to_string(),
            name_th,
            description: input.description.trim().to_string(),
            description_th: desc_th,
            category: if input.category.trim().is_empty() {
                "Custom".to_string()
            } else {
                input.category.trim().to_string()
            },
            target_retention: input.target_retention.clamp(0.75, 0.97),
            new_per_day: input.new_per_day.clamp(1, 500),
            created_at: now,
            updated_hlc: hlc.clone(),
            deleted_at: None,
        };

        let payload = serde_json::to_string(&deck)?;
        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "INSERT INTO decks (id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
            params![
                deck.id,
                deck.name,
                deck.name_th,
                deck.description,
                deck.description_th,
                deck.category,
                deck.target_retention,
                deck.new_per_day,
                deck.created_at,
                deck.updated_hlc
            ],
        )?;
        Self::append_oplog(&tx, &hlc, &dev_id, "deck_upsert", &deck.id, &payload)?;
        tx.commit()?;
        Ok(deck)
    }

    pub fn delete_deck(&self, deck_id: &str) -> CoreResult<()> {
        let mut guard = self.inner.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();

        let mut existing: Deck = guard
            .user_conn
            .query_row(
                "SELECT id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at FROM decks WHERE id = ?1",
                params![deck_id],
                |r| {
                    Ok(Deck {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        name_th: r.get(2)?,
                        description: r.get(3)?,
                        description_th: r.get(4)?,
                        category: r.get(5)?,
                        target_retention: r.get(6)?,
                        new_per_day: r.get(7)?,
                        created_at: r.get(8)?,
                        updated_hlc: r.get(9)?,
                        deleted_at: r.get(10)?,
                    })
                },
            )
            .map_err(|_| CoreError::NotFound(format!("Deck {deck_id}")))?;

        existing.deleted_at = Some(now.clone());
        existing.updated_hlc = hlc.clone();

        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "UPDATE decks SET deleted_at = ?1, updated_hlc = ?2 WHERE id = ?3",
            params![now, hlc, deck_id],
        )?;
        Self::append_oplog(
            &tx,
            &hlc,
            &dev_id,
            "deck_upsert",
            deck_id,
            &serde_json::to_string(&existing)?,
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_notes(&self, deck_id: &str) -> CoreResult<Vec<Note>> {
        let guard = self.inner.lock().unwrap();
        let mut stmt = guard.user_conn.prepare(
            "SELECT id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at, reading_th
             FROM notes
             WHERE deck_id = ?1 AND deleted_at IS NULL
             ORDER BY created_at DESC, simplified ASC",
        )?;
        let notes = stmt
            .query_map(params![deck_id], Self::row_to_note)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(notes)
    }

    fn row_to_note(r: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
        let py_num: String = r.get(4)?;
        let parsed = parse_numbered_pinyin(&py_num);
        let meanings_str: String = r.get(6)?;
        let meanings_th_str: String = r.get(7)?;
        let examples_str: String = r.get(8)?;
        let tags_str: String = r.get(9)?;
        Ok(Note {
            id: r.get(0)?,
            deck_id: r.get(1)?,
            simplified: r.get(2)?,
            traditional: r.get(3)?,
            pinyin_numbered: py_num,
            pinyin_marks: r.get(5)?,
            pinyin_tokens: parsed.tokens,
            meanings: serde_json::from_str(&meanings_str).unwrap_or_default(),
            meanings_th: serde_json::from_str(&meanings_th_str).unwrap_or_default(),
            examples: serde_json::from_str(&examples_str).unwrap_or_default(),
            tags: serde_json::from_str(&tags_str).unwrap_or_default(),
            hsk_level: r.get(10)?,
            created_at: r.get(11)?,
            updated_hlc: r.get(12)?,
            deleted_at: r.get(13)?,
            reading_th: r.get(14)?,
        })
    }

    pub fn upsert_note(&self, input: UpsertNoteInput) -> CoreResult<Note> {
        let simp = input.simplified.trim().to_string();
        if simp.is_empty() {
            return Err(CoreError::Validation(
                "Simplified Chinese characters cannot be empty.".into(),
            ));
        }

        let mut meanings: Vec<String> = input
            .meanings
            .into_iter()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .collect();
        let mut meanings_th: Vec<String> = input
            .meanings_th
            .into_iter()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .collect();

        if meanings.is_empty() && meanings_th.is_empty() {
            return Err(CoreError::Validation(
                "At least one meaning (Thai or English) is required.".into(),
            ));
        }

        // If user entered Thai directly into primary meanings, populate meanings_th automatically
        if meanings_th.is_empty() {
            let extracted_th: Vec<String> = meanings
                .iter()
                .filter(|m| contains_thai(m))
                .cloned()
                .collect();
            if !extracted_th.is_empty() {
                meanings_th = extracted_th;
            }
        }
        // Ensure `meanings` always has a fallback even when user enters Thai-only notes
        if meanings.is_empty() {
            meanings = meanings_th.clone();
        }

        let mut guard = self.inner.lock().unwrap();
        let trad = match input
            .traditional
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(t) => t.to_string(),
            None => Self::lookup_traditional_in_lex(guard.lex_conn.as_ref(), &simp)
                .unwrap_or_else(|| simp.clone()),
        };

        // Auto-enrich Thai meanings from lexical DB if omitted when adding from dictionary
        if meanings_th.is_empty() {
            if let Some(lex_th) = Self::lookup_thai_meanings_in_lex(guard.lex_conn.as_ref(), &simp)
            {
                if !lex_th.is_empty() {
                    meanings_th = lex_th;
                }
            }
        }

        let parsed_py = parse_numbered_pinyin(&input.pinyin);
        let now = Utc::now().to_rfc3339();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();

        let is_new = input.id.is_none();
        let note_id = input.id.unwrap_or_else(|| Uuid::now_v7().to_string());

        let created_at = if is_new {
            now.clone()
        } else {
            guard
                .user_conn
                .query_row(
                    "SELECT created_at FROM notes WHERE id = ?1",
                    params![note_id],
                    |r| r.get::<_, String>(0),
                )
                .unwrap_or_else(|_| now.clone())
        };

        let note = Note {
            id: note_id.clone(),
            deck_id: input.deck_id.clone(),
            simplified: simp,
            traditional: trad,
            pinyin_numbered: parsed_py.numbered.clone(),
            pinyin_marks: if parsed_py.display.is_empty() {
                input.pinyin.trim().to_string()
            } else {
                parsed_py.display
            },
            pinyin_tokens: parsed_py.tokens,
            meanings,
            meanings_th,
            reading_th: input
                .reading_th
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            examples: input.examples,
            tags: input.tags,
            hsk_level: input.hsk_level,
            created_at,
            updated_hlc: hlc.clone(),
            deleted_at: None,
        };

        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "INSERT INTO notes (id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at, reading_th)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL, ?14)
             ON CONFLICT(id) DO UPDATE SET
                deck_id = excluded.deck_id,
                simplified = excluded.simplified,
                traditional = excluded.traditional,
                pinyin_numbered = excluded.pinyin_numbered,
                pinyin_marks = excluded.pinyin_marks,
                meanings_json = excluded.meanings_json,
                meanings_th_json = excluded.meanings_th_json,
                examples_json = excluded.examples_json,
                tags_json = excluded.tags_json,
                hsk_level = excluded.hsk_level,
                reading_th = excluded.reading_th,
                updated_hlc = excluded.updated_hlc,
                deleted_at = NULL",
            params![
                note.id,
                note.deck_id,
                note.simplified,
                note.traditional,
                note.pinyin_numbered,
                note.pinyin_marks,
                serde_json::to_string(&note.meanings)?,
                serde_json::to_string(&note.meanings_th)?,
                serde_json::to_string(&note.examples)?,
                serde_json::to_string(&note.tags)?,
                note.hsk_level,
                note.created_at,
                note.updated_hlc,
                note.reading_th
            ],
        )?;
        Self::append_oplog(
            &tx,
            &hlc,
            &dev_id,
            "note_upsert",
            &note.id,
            &serde_json::to_string(&note)?,
        )?;

        let mut desired_types = vec!["recognition"];
        if input.include_writing_card {
            desired_types.push("writing");
        }
        for ctype in desired_types {
            let existing_cid: Option<String> = tx
                .query_row(
                    "SELECT id FROM cards WHERE note_id = ?1 AND card_type = ?2",
                    params![note.id, ctype],
                    |r| r.get(0),
                )
                .optional()?;
            if existing_cid.is_none() {
                let card = Card {
                    id: Uuid::now_v7().to_string(),
                    note_id: note.id.clone(),
                    card_type: ctype.to_string(),
                    state: CardState::New,
                    stability: 0.0,
                    difficulty: 0.0,
                    due_at: now.clone(),
                    last_review_at: None,
                    reps: 0,
                    lapses: 0,
                    created_at: now.clone(),
                    updated_hlc: hlc.clone(),
                    deleted_at: None,
                };
                tx.execute(
                    "INSERT INTO cards (id, note_id, card_type, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_hlc, deleted_at)
                     VALUES (?1, ?2, ?3, 0, 0.0, 0.0, ?4, NULL, 0, 0, ?4, ?5, NULL)",
                    params![card.id, card.note_id, card.card_type, card.created_at, card.updated_hlc],
                )?;
                Self::append_oplog(
                    &tx,
                    &hlc,
                    &dev_id,
                    "card_upsert",
                    &card.id,
                    &serde_json::to_string(&card)?,
                )?;
            }
        }

        tx.commit()?;
        Ok(note)
    }

    pub fn delete_note(&self, note_id: &str) -> CoreResult<()> {
        let mut guard = self.inner.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();

        let mut note = guard
            .user_conn
            .query_row(
                "SELECT id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at, reading_th FROM notes WHERE id = ?1",
                params![note_id],
                Self::row_to_note,
            )
            .map_err(|_| CoreError::NotFound(format!("Note {note_id}")))?;
        note.deleted_at = Some(now.clone());
        note.updated_hlc = hlc.clone();

        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "UPDATE notes SET deleted_at = ?1, updated_hlc = ?2 WHERE id = ?3",
            params![now, hlc, note_id],
        )?;
        tx.execute(
            "UPDATE cards SET deleted_at = ?1, updated_hlc = ?2 WHERE note_id = ?3",
            params![now, hlc, note_id],
        )?;
        Self::append_oplog(
            &tx,
            &hlc,
            &dev_id,
            "note_upsert",
            note_id,
            &serde_json::to_string(&note)?,
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn bulk_import_notes(&self, input: BulkImportInput) -> CoreResult<BulkImportReport> {
        let mut imported_notes = 0;
        let mut created_cards = 0;
        let mut skipped_lines = 0;

        for raw_line in input.raw_text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = if line.contains('\t') {
                line.split('\t').collect()
            } else if line.contains('|') {
                line.split('|').collect()
            } else if line.contains(';') {
                line.split(';').collect()
            } else {
                line.split(',').collect()
            };

            if parts.len() < 3 {
                skipped_lines += 1;
                continue;
            }
            let simp = parts[0].trim();
            let pinyin = parts[1].trim();
            let glosses: Vec<String> = parts[2]
                .split('/')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            if simp.is_empty() || glosses.is_empty() {
                skipped_lines += 1;
                continue;
            }

            let mut meanings_en = Vec::new();
            let mut meanings_th = Vec::new();
            for g in &glosses {
                if contains_thai(g) {
                    meanings_th.push(g.clone());
                } else {
                    meanings_en.push(g.clone());
                }
            }
            // Optional 4th column can provide second-language glosses (`绿茶 | lu:4 cha2 | ชาเขียว | green tea`)
            if parts.len() == 4 {
                for g in parts[3].split('/').map(str::trim).filter(|s| !s.is_empty()) {
                    if contains_thai(g) {
                        meanings_th.push(g.to_string());
                    } else {
                        meanings_en.push(g.to_string());
                    }
                }
            }

            let examples = if parts.len() >= 5 && !parts[3].trim().is_empty() {
                let tr = parts[4].trim();
                vec![ExampleSentence {
                    hanzi: parts[3].trim().to_string(),
                    traditional: None,
                    pinyin: String::new(),
                    english: if contains_thai(tr) {
                        String::new()
                    } else {
                        tr.to_string()
                    },
                    thai: contains_thai(tr).then(|| tr.to_string()),
                    reading_th: None,
                }]
            } else {
                Vec::new()
            };

            self.upsert_note(UpsertNoteInput {
                id: None,
                deck_id: input.deck_id.clone(),
                simplified: simp.to_string(),
                traditional: None,
                pinyin: pinyin.to_string(),
                meanings: meanings_en,
                meanings_th,
                reading_th: None,
                examples,
                tags: vec!["Imported".to_string()],
                hsk_level: None,
                include_writing_card: input.include_writing_card,
            })?;
            imported_notes += 1;
            created_cards += if input.include_writing_card { 2 } else { 1 };
        }

        Ok(BulkImportReport {
            imported_notes,
            created_cards,
            skipped_lines,
        })
    }

    pub fn get_study_queue(
        &self,
        deck_id: Option<&str>,
        card_type_filter: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<StudyCardItem>> {
        let guard = self.inner.lock().unwrap();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let lim = limit.clamp(1, 200) as i64;

        let sql = "
            SELECT
                c.id, c.note_id, c.card_type, c.state, c.stability, c.difficulty,
                c.due_at, c.last_review_at, c.reps, c.lapses, c.created_at, c.updated_hlc, c.deleted_at,
                n.id, n.deck_id, n.simplified, n.traditional, n.pinyin_numbered, n.pinyin_marks,
                n.meanings_json, n.meanings_th_json, n.examples_json, n.tags_json, n.hsk_level, n.created_at, n.updated_hlc, n.deleted_at,
                d.name, d.name_th, d.target_retention, n.reading_th
            FROM cards c
            JOIN notes n ON c.note_id = n.id
            JOIN decks d ON n.deck_id = d.id
            WHERE c.deleted_at IS NULL
              AND n.deleted_at IS NULL
              AND d.deleted_at IS NULL
              AND c.due_at <= ?1
              AND (?2 IS NULL OR d.id = ?2)
              AND (?3 IS NULL OR c.card_type = ?3)
            ORDER BY
              CASE WHEN c.state IN (1, 3) THEN 0 WHEN c.state = 2 THEN 1 ELSE 2 END ASC,
              c.due_at ASC,
              n.created_at ASC
            LIMIT ?4
        ";

        let mut stmt = guard.user_conn.prepare(sql)?;
        let rows = stmt
            .query_map(params![now_str, deck_id, card_type_filter, lim], |r| {
                let card = Card {
                    id: r.get(0)?,
                    note_id: r.get(1)?,
                    card_type: r.get(2)?,
                    state: CardState::from_i64(r.get(3)?),
                    stability: r.get(4)?,
                    difficulty: r.get(5)?,
                    due_at: r.get(6)?,
                    last_review_at: r.get(7)?,
                    reps: r.get::<_, i64>(8)? as u32,
                    lapses: r.get::<_, i64>(9)? as u32,
                    created_at: r.get(10)?,
                    updated_hlc: r.get(11)?,
                    deleted_at: r.get(12)?,
                };
                let py_num: String = r.get(17)?;
                let parsed_py = parse_numbered_pinyin(&py_num);
                let meanings_str: String = r.get(19)?;
                let meanings_th_str: String = r.get(20)?;
                let examples_str: String = r.get(21)?;
                let tags_str: String = r.get(22)?;
                let note = Note {
                    id: r.get(13)?,
                    deck_id: r.get(14)?,
                    simplified: r.get(15)?,
                    traditional: r.get(16)?,
                    pinyin_numbered: py_num,
                    pinyin_marks: r.get(18)?,
                    pinyin_tokens: parsed_py.tokens,
                    meanings: serde_json::from_str(&meanings_str).unwrap_or_default(),
                    meanings_th: serde_json::from_str(&meanings_th_str).unwrap_or_default(),
                    examples: serde_json::from_str(&examples_str).unwrap_or_default(),
                    tags: serde_json::from_str(&tags_str).unwrap_or_default(),
                    hsk_level: r.get(23)?,
                    created_at: r.get(24)?,
                    updated_hlc: r.get(25)?,
                    deleted_at: r.get(26)?,
                    reading_th: r.get(30)?,
                };
                let deck_name: String = r.get(27)?;
                let deck_name_th: Option<String> = r.get(28)?;
                let target_retention: f64 = r.get(29)?;
                Ok((card, note, deck_name, deck_name_th, target_retention))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut items = Vec::with_capacity(rows.len());
        for (card, note, deck_name, deck_name_th, target_retention) in rows {
            let fsrs_state = Self::card_to_fsrs(&card, now);
            let intervals = preview_intervals(&fsrs_state, now, target_retention);
            let characters =
                Self::load_word_characters(guard.lex_conn.as_ref(), &note.simplified)?;
            let traditional_characters = if note.traditional == note.simplified {
                characters.clone()
            } else {
                Self::load_word_characters(guard.lex_conn.as_ref(), &note.traditional)?
            };
            items.push(StudyCardItem {
                card,
                note,
                deck_name,
                deck_name_th,
                intervals,
                characters,
                traditional_characters,
            });
        }

        Ok(items)
    }

    fn card_to_fsrs(card: &Card, fallback_now: DateTime<Utc>) -> FsrsCard {
        let due_at = DateTime::parse_from_rfc3339(&card.due_at)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(fallback_now);
        let last_review_at = card
            .last_review_at
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        FsrsCard {
            state: card.state,
            stability: card.stability,
            difficulty: card.difficulty,
            due_at,
            last_review_at,
            reps: card.reps,
            lapses: card.lapses,
        }
    }

    pub fn submit_review(&self, sub: ReviewSubmission) -> CoreResult<Card> {
        let rating = Rating::from_i64(sub.rating as i64)
            .ok_or_else(|| CoreError::Validation("Rating must be 1..=4.".into()))?;

        let mut guard = self.inner.lock().unwrap();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let hlc = guard.clock.now();
        let dev_id = guard.clock.node_id.clone();

        let (mut card, target_retention): (Card, f64) = guard
            .user_conn
            .query_row(
                "SELECT
                    c.id, c.note_id, c.card_type, c.state, c.stability, c.difficulty,
                    c.due_at, c.last_review_at, c.reps, c.lapses, c.created_at, c.updated_hlc, c.deleted_at,
                    d.target_retention
                 FROM cards c
                 JOIN notes n ON c.note_id = n.id
                 JOIN decks d ON n.deck_id = d.id
                 WHERE c.id = ?1",
                params![sub.card_id],
                |r| {
                    Ok((
                        Card {
                            id: r.get(0)?,
                            note_id: r.get(1)?,
                            card_type: r.get(2)?,
                            state: CardState::from_i64(r.get(3)?),
                            stability: r.get(4)?,
                            difficulty: r.get(5)?,
                            due_at: r.get(6)?,
                            last_review_at: r.get(7)?,
                            reps: r.get::<_, i64>(8)? as u32,
                            lapses: r.get::<_, i64>(9)? as u32,
                            created_at: r.get(10)?,
                            updated_hlc: r.get(11)?,
                            deleted_at: r.get(12)?,
                        },
                        r.get::<_, f64>(13)?,
                    ))
                },
            )
            .map_err(|_| CoreError::NotFound(format!("Card {}", sub.card_id)))?;

        let current_fsrs = Self::card_to_fsrs(&card, now);
        let next_fsrs = schedule_card(&current_fsrs, rating, now, target_retention);

        card.state = next_fsrs.state;
        card.stability = next_fsrs.stability;
        card.difficulty = next_fsrs.difficulty;
        card.due_at = next_fsrs.due_at.to_rfc3339();
        card.last_review_at = Some(now_str.clone());
        card.reps = next_fsrs.reps;
        card.lapses = next_fsrs.lapses;
        card.updated_hlc = hlc.clone();

        let review = ReviewLog {
            id: Uuid::now_v7().to_string(),
            card_id: card.id.clone(),
            rating: sub.rating,
            duration_ms: sub.duration_ms.min(600_000),
            stroke_mistakes: sub.stroke_mistakes,
            scratchpad_mode: sub.scratchpad_mode,
            reviewed_at: now_str,
            hlc_ts: hlc.clone(),
        };

        let tx = guard.user_conn.transaction()?;
        tx.execute(
            "INSERT INTO review_logs (id, card_id, rating, duration_ms, stroke_mistakes, scratchpad_mode, reviewed_at, hlc_ts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                review.id,
                review.card_id,
                review.rating,
                review.duration_ms,
                review.stroke_mistakes,
                review.scratchpad_mode,
                review.reviewed_at,
                review.hlc_ts
            ],
        )?;
        tx.execute(
            "UPDATE cards
             SET state = ?1, stability = ?2, difficulty = ?3, due_at = ?4, last_review_at = ?5, reps = ?6, lapses = ?7, updated_hlc = ?8
             WHERE id = ?9",
            params![
                card.state as i64,
                card.stability,
                card.difficulty,
                card.due_at,
                card.last_review_at,
                card.reps as i64,
                card.lapses as i64,
                card.updated_hlc,
                card.id
            ],
        )?;

        Self::append_oplog(
            &tx,
            &hlc,
            &dev_id,
            "review_append",
            &review.id,
            &serde_json::to_string(&review)?,
        )?;
        tx.commit()?;

        Ok(card)
    }

    pub(crate) fn recompute_card_from_reviews(
        tx: &Connection,
        card_id: &str,
        hlc_ts: &str,
    ) -> CoreResult<()> {
        let meta: Option<(String, f64)> = tx
            .query_row(
                "SELECT c.created_at, COALESCE(d.target_retention, 0.90)
                 FROM cards c
                 LEFT JOIN notes n ON c.note_id = n.id
                 LEFT JOIN decks d ON n.deck_id = d.id
                 WHERE c.id = ?1",
                params![card_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let Some((created_str, target_retention)) = meta else {
            return Ok(());
        };
        let created_at = DateTime::parse_from_rfc3339(&created_str)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let mut stmt = tx.prepare(
            "SELECT rating, reviewed_at FROM review_logs WHERE card_id = ?1 ORDER BY reviewed_at ASC, hlc_ts ASC",
        )?;
        let events: Vec<ReplayEvent> = stmt
            .query_map(params![card_id], |r| {
                let rating_num: i64 = r.get(0)?;
                let rev_str: String = r.get(1)?;
                Ok((rating_num, rev_str))
            })?
            .filter_map(|res| res.ok())
            .filter_map(|(r_num, rev_str)| {
                let rating = Rating::from_i64(r_num)?;
                let reviewed_at = DateTime::parse_from_rfc3339(&rev_str)
                    .ok()?
                    .with_timezone(&Utc);
                Some(ReplayEvent {
                    rating,
                    reviewed_at,
                })
            })
            .collect();

        if events.is_empty() {
            return Ok(());
        }

        let replayed = replay_reviews(created_at, &events, target_retention);
        tx.execute(
            "UPDATE cards
             SET state = ?1, stability = ?2, difficulty = ?3, due_at = ?4, last_review_at = ?5, reps = ?6, lapses = ?7, updated_hlc = CASE WHEN updated_hlc < ?8 THEN ?8 ELSE updated_hlc END
             WHERE id = ?9",
            params![
                replayed.state as i64,
                replayed.stability,
                replayed.difficulty,
                replayed.due_at.to_rfc3339(),
                replayed.last_review_at.map(|d| d.to_rfc3339()),
                replayed.reps as i64,
                replayed.lapses as i64,
                hlc_ts,
                card_id
            ],
        )?;
        Ok(())
    }

    pub fn grade_stroke(
        &self,
        character: &str,
        stroke_index: usize,
        user_points_1024: &[[f64; 2]],
    ) -> CoreResult<StrokeEvaluation> {
        let guard = self.inner.lock().unwrap();
        let ch = character
            .chars()
            .next()
            .ok_or_else(|| CoreError::Validation("Empty character.".into()))?
            .to_string();

        let Some(char_data) = Self::load_single_character(guard.lex_conn.as_ref(), &ch)? else {
            return Err(CoreError::NotFound(format!(
                "Stroke vector data for {ch} not found"
            )));
        };

        let median = char_data.medians.get(stroke_index).ok_or_else(|| {
            CoreError::Validation(format!(
                "Stroke index {stroke_index} out of bounds for {ch}"
            ))
        })?;

        Ok(evaluate_user_stroke(user_points_1024, median))
    }

    pub fn get_characters(&self, text: &str) -> CoreResult<Vec<HanziCharacter>> {
        let guard = self.inner.lock().unwrap();
        Self::load_word_characters(guard.lex_conn.as_ref(), text)
    }

    fn load_word_characters(
        lex_conn: Option<&Connection>,
        word: &str,
    ) -> CoreResult<Vec<HanziCharacter>> {
        let mut out = Vec::new();
        for ch in word.chars() {
            if ch.is_whitespace() {
                continue;
            }
            let s = ch.to_string();
            if let Some(found) = Self::load_single_character(lex_conn, &s)? {
                out.push(found);
            } else {
                out.push(HanziCharacter {
                    character: s,
                    strokes: Vec::new(),
                    medians: Vec::new(),
                    rad_strokes: Vec::new(),
                    stroke_count: 0,
                    radical: None,
                    decomposition: None,
                    etymology_hint: None,
                    etymology_hint_th: None,
                });
            }
        }
        Ok(out)
    }

    fn load_single_character(
        lex_conn: Option<&Connection>,
        ch: &str,
    ) -> CoreResult<Option<HanziCharacter>> {
        let Some(lex) = lex_conn else {
            return Ok(None);
        };
        let has_th = Self::has_column(lex, "hanzi_strokes", "etymology_hint_th").unwrap_or(false);
        let sql = if has_th {
            "SELECT strokes_json, medians_json, rad_strokes_json, stroke_count, radical, decomposition, etymology_hint, etymology_hint_th
             FROM hanzi_strokes WHERE character = ?1"
        } else {
            "SELECT strokes_json, medians_json, rad_strokes_json, stroke_count, radical, decomposition, etymology_hint, NULL
             FROM hanzi_strokes WHERE character = ?1"
        };

        let row: Option<(
            String,
            String,
            String,
            usize,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = lex
            .query_row(sql, params![ch], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? as usize,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })
            .optional()?;

        let Some((strokes_s, medians_s, rad_s, count, radical, decomp, hint, hint_th)) = row
        else {
            return Ok(None);
        };

        Ok(Some(HanziCharacter {
            character: ch.to_string(),
            strokes: serde_json::from_str(&strokes_s).unwrap_or_default(),
            medians: serde_json::from_str(&medians_s).unwrap_or_default(),
            rad_strokes: serde_json::from_str(&rad_s).unwrap_or_default(),
            stroke_count: count,
            radical,
            decomposition: decomp,
            etymology_hint: hint,
            etymology_hint_th: hint_th,
        }))
    }

    fn lookup_traditional_in_lex(lex_conn: Option<&Connection>, simp: &str) -> Option<String> {
        let lex = lex_conn?;
        lex.query_row(
            "SELECT traditional FROM dictionary WHERE simplified = ?1 ORDER BY hsk_level IS NULL ASC, id ASC LIMIT 1",
            params![simp],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    fn lookup_thai_meanings_in_lex(
        lex_conn: Option<&Connection>,
        simp: &str,
    ) -> Option<Vec<String>> {
        let lex = lex_conn?;
        if !Self::has_column(lex, "dictionary", "meanings_th_json").unwrap_or(false) {
            return None;
        }
        let s: String = lex
            .query_row(
                "SELECT meanings_th_json FROM dictionary WHERE simplified = ?1 AND meanings_th_json != '[]' ORDER BY hsk_level IS NULL ASC, id ASC LIMIT 1",
                params![simp],
                |r| r.get(0),
            )
            .optional()
            .ok()??;
        serde_json::from_str(&s).ok()
    }

    pub fn search_dictionary(&self, query: &str, limit: usize) -> CoreResult<Vec<DictEntry>> {
        let q = query.trim();
        let guard = self.inner.lock().unwrap();
        let Some(ref lex) = guard.lex_conn else {
            return Ok(Vec::new());
        };
        let lim = limit.clamp(1, 100) as i64;
        let has_th_col = Self::has_column(lex, "dictionary", "meanings_th_json").unwrap_or(false);
        let select_cols = if has_th_col {
            "id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, hsk_level"
        } else {
            "id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, '[]', hsk_level"
        };

        if q.is_empty() {
            let mut stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE hsk_level IS NOT NULL
                 ORDER BY
                    CASE WHEN {} THEN 0 ELSE 1 END ASC,
                    hsk_level ASC,
                    length(simplified) ASC,
                    id ASC
                 LIMIT ?1",
                if has_th_col {
                    "meanings_th_json != '[]'"
                } else {
                    "1=1"
                }
            ))?;
            let rows = stmt
                .query_map(params![lim], Self::row_to_dict_entry)?
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(rows);
        }

        let mut results = Vec::new();
        let mut seen = HashSet::new();

        // 1. Thai script search (\u{0E00}..=\u{0E7F}): handles unspaced Thai substrings cleanly
        if has_th_col && contains_thai(q) {
            let like_pattern = format!("%{q}%");
            let exact_json_like = format!("%\"{q}\"%");
            let mut stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE meanings_th_text LIKE ?1
                 ORDER BY
                    CASE WHEN meanings_th_json LIKE ?2 THEN 0
                         WHEN meanings_th_text LIKE (?3 || '%') THEN 1
                         ELSE 2 END ASC,
                    hsk_level IS NULL ASC,
                    hsk_level ASC,
                    length(simplified) ASC
                 LIMIT ?4"
            ))?;
            for row in stmt.query_map(
                params![like_pattern, exact_json_like, q, lim],
                Self::row_to_dict_entry,
            )? {
                let entry = row?;
                if seen.insert(entry.id) {
                    results.push(entry);
                }
            }
            return Ok(results);
        }

        // 2. CJK character search
        let has_cjk = q.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        if has_cjk {
            let like_pattern = format!("%{q}%");
            let mut stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE simplified = ?1 OR traditional = ?1 OR simplified LIKE ?2 OR traditional LIKE ?2
                 ORDER BY
                    CASE WHEN simplified = ?1 OR traditional = ?1 THEN 0
                         WHEN simplified LIKE (?1 || '%') OR traditional LIKE (?1 || '%') THEN 1
                         ELSE 2 END ASC,
                    hsk_level IS NULL ASC,
                    hsk_level ASC,
                    length(simplified) ASC
                 LIMIT ?3"
            ))?;
            for row in stmt.query_map(params![q, like_pattern, lim], Self::row_to_dict_entry)? {
                let entry = row?;
                if seen.insert(entry.id) {
                    results.push(entry);
                }
            }
            return Ok(results);
        }

        // 3. Pinyin + English FTS5 search
        let stripped_py = strip_pinyin_tones(q);
        if !stripped_py.is_empty() {
            let prefix_py = format!("{stripped_py}%");
            let mut py_stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE pinyin_compact = ?1 OR pinyin_compact LIKE ?2
                 ORDER BY
                    CASE WHEN pinyin_compact = ?1 THEN 0 ELSE 1 END ASC,
                    hsk_level IS NULL ASC,
                    hsk_level ASC,
                    length(simplified) ASC
                 LIMIT ?3"
            ))?;
            for row in py_stmt.query_map(
                params![stripped_py, prefix_py, lim],
                Self::row_to_dict_entry,
            )? {
                let entry = row?;
                if seen.insert(entry.id) {
                    results.push(entry);
                }
            }
        }

        if results.len() < (lim as usize) {
            let sanitized_fts: String = q
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == ' ' {
                        c
                    } else {
                        ' '
                    }
                })
                .collect();
            let fts_terms: Vec<String> = sanitized_fts
                .split_whitespace()
                .filter(|t| !t.is_empty())
                .map(|t| format!("\"{t}\"*"))
                .collect();

            if !fts_terms.is_empty() {
                let fts_query = fts_terms.join(" AND ");
                let remaining = (lim as usize).saturating_sub(results.len()) as i64;
                let d_cols = if has_th_col {
                    "d.id, d.simplified, d.traditional, d.pinyin_numbered, d.pinyin_marks, d.meanings_json, d.meanings_th_json, d.hsk_level"
                } else {
                    "d.id, d.simplified, d.traditional, d.pinyin_numbered, d.pinyin_marks, d.meanings_json, '[]', d.hsk_level"
                };
                if let Ok(mut fts_stmt) = lex.prepare(&format!(
                    "SELECT {d_cols}
                     FROM dictionary_fts f
                     JOIN dictionary d ON d.id = f.rowid
                     WHERE dictionary_fts MATCH ?1
                     ORDER BY d.hsk_level IS NULL ASC, d.hsk_level ASC, bm25(dictionary_fts) ASC, length(d.simplified) ASC
                     LIMIT ?2"
                )) {
                    if let Ok(iter) =
                        fts_stmt.query_map(params![fts_query, remaining + 15], Self::row_to_dict_entry)
                    {
                        for entry in iter.flatten() {
                            if seen.insert(entry.id) {
                                results.push(entry);
                                if results.len() >= (lim as usize) {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(results)
    }

    fn row_to_dict_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<DictEntry> {
        let py_num: String = r.get(3)?;
        let parsed = parse_numbered_pinyin(&py_num);
        let meanings_s: String = r.get(5)?;
        let meanings_th_s: String = r.get(6)?;
        Ok(DictEntry {
            id: r.get(0)?,
            simplified: r.get(1)?,
            traditional: r.get(2)?,
            pinyin_numbered: py_num,
            pinyin_marks: r.get(4)?,
            pinyin_tokens: parsed.tokens,
            meanings: serde_json::from_str(&meanings_s).unwrap_or_default(),
            meanings_th: serde_json::from_str(&meanings_th_s).unwrap_or_default(),
            hsk_level: r.get(7)?,
        })
    }

    pub fn inspect_character(&self, character: &str) -> CoreResult<CharacterInspection> {
        let ch = character
            .chars()
            .find(|c| !c.is_whitespace())
            .ok_or_else(|| CoreError::Validation("Empty character".into()))?
            .to_string();

        let guard = self.inner.lock().unwrap();
        let stroke_data = Self::load_single_character(guard.lex_conn.as_ref(), &ch)?;

        let mut exact_entries = Vec::new();
        let mut compound_words = Vec::new();

        if let Some(ref lex) = guard.lex_conn {
            let has_th_col =
                Self::has_column(lex, "dictionary", "meanings_th_json").unwrap_or(false);
            let select_cols = if has_th_col {
                "id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, hsk_level"
            } else {
                "id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, '[]', hsk_level"
            };

            let mut exact_stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE simplified = ?1 OR traditional = ?1
                 ORDER BY hsk_level IS NULL ASC, hsk_level ASC, id ASC
                 LIMIT 6"
            ))?;
            exact_entries = exact_stmt
                .query_map(params![ch], Self::row_to_dict_entry)?
                .collect::<Result<Vec<_>, _>>()?;

            let like = format!("%{ch}%");
            let mut comp_stmt = lex.prepare(&format!(
                "SELECT {select_cols}
                 FROM dictionary
                 WHERE (simplified LIKE ?1 OR traditional LIKE ?1)
                   AND simplified != ?2 AND traditional != ?2
                 ORDER BY
                    CASE WHEN {} THEN 0 ELSE 1 END ASC,
                    hsk_level IS NULL ASC,
                    hsk_level ASC,
                    length(simplified) ASC,
                    id ASC
                 LIMIT 12",
                if has_th_col {
                    "meanings_th_json != '[]'"
                } else {
                    "1=1"
                }
            ))?;
            compound_words = comp_stmt
                .query_map(params![like, ch], Self::row_to_dict_entry)?
                .collect::<Result<Vec<_>, _>>()?;
        }

        Ok(CharacterInspection {
            character: ch,
            stroke_data,
            exact_entries,
            compound_words,
        })
    }

    pub fn get_dashboard_stats(&self) -> CoreResult<DashboardStats> {
        let guard = self.inner.lock().unwrap();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let today_prefix = now.format("%Y-%m-%d").to_string();

        let device_id = guard.clock.node_id.clone();

        let due_today: i64 = guard.user_conn.query_row(
            "SELECT COUNT(*) FROM cards c
             JOIN notes n ON c.note_id = n.id
             JOIN decks d ON n.deck_id = d.id
             WHERE c.deleted_at IS NULL AND n.deleted_at IS NULL AND d.deleted_at IS NULL AND c.due_at <= ?1",
            params![now_str],
            |r| r.get(0),
        )?;

        let reviewed_today: i64 = guard.user_conn.query_row(
            "SELECT COUNT(*) FROM review_logs WHERE substr(reviewed_at, 1, 10) = ?1",
            params![today_prefix],
            |r| r.get(0),
        )?;

        let (total_reviews, passed_reviews, writing_reviews): (i64, i64, i64) =
            guard.user_conn.query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN rating >= 2 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN scratchpad_mode IN ('guided', 'freehand') THEN 1 ELSE 0 END), 0)
                 FROM review_logs",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;

        let retention_rate = if total_reviews > 0 {
            ((passed_reviews as f64 / total_reviews as f64) * 1000.0).round() / 10.0
        } else {
            100.0
        };

        let (total_cards, new_cards, learning_cards, young_cards, mature_cards): (
            i64,
            i64,
            i64,
            i64,
            i64,
        ) = guard.user_conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN c.state = 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN c.state IN (1, 3) THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN c.state = 2 AND c.stability < 21.0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN c.state = 2 AND c.stability >= 21.0 THEN 1 ELSE 0 END), 0)
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             JOIN decks d ON n.deck_id = d.id
             WHERE c.deleted_at IS NULL AND n.deleted_at IS NULL AND d.deleted_at IS NULL",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;

        let mut heat_stmt = guard.user_conn.prepare(
            "SELECT substr(reviewed_at, 1, 10) AS day,
                    COUNT(*) AS cnt,
                    SUM(CASE WHEN rating >= 2 THEN 1 ELSE 0 END) AS ok_cnt
             FROM review_logs
             GROUP BY day
             ORDER BY day ASC",
        )?;
        let mut by_day: HashMap<String, (usize, usize)> = HashMap::new();
        for row in heat_stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? as usize,
                r.get::<_, i64>(2)? as usize,
            ))
        })? {
            let (d, c, ok) = row?;
            by_day.insert(d, (c, ok));
        }

        let today_date: NaiveDate = now.date_naive();
        let mut heatmap = Vec::with_capacity(28);
        for offset in (0..28).rev() {
            let d = today_date - chrono::Days::new(offset);
            let key = d.format("%Y-%m-%d").to_string();
            let (count, correct_count) = by_day.get(&key).copied().unwrap_or((0, 0));
            heatmap.push(DailyCount {
                date: key,
                count,
                correct_count,
            });
        }

        let mut streak_days = 0usize;
        let mut cursor = today_date;
        loop {
            let key = cursor.format("%Y-%m-%d").to_string();
            if by_day.get(&key).map(|(c, _)| *c > 0).unwrap_or(false) {
                streak_days += 1;
                cursor = cursor - chrono::Days::new(1);
            } else if cursor == today_date {
                cursor = cursor - chrono::Days::new(1);
                let ykey = cursor.format("%Y-%m-%d").to_string();
                if by_day.get(&ykey).map(|(c, _)| *c > 0).unwrap_or(false) {
                    continue;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let mut leech_stmt = guard.user_conn.prepare(
            "SELECT
                n.id, n.simplified, n.traditional, n.pinyin_marks, n.meanings_json, n.meanings_th_json,
                MAX(c.lapses) AS max_lapses,
                COALESCE((
                    SELECT AVG(CAST(r.stroke_mistakes AS REAL))
                    FROM review_logs r
                    JOIN cards wc ON r.card_id = wc.id
                    WHERE wc.note_id = n.id AND r.stroke_mistakes IS NOT NULL
                ), 0.0) AS avg_mistakes
             FROM notes n
             JOIN cards c ON c.note_id = n.id
             WHERE n.deleted_at IS NULL AND c.deleted_at IS NULL
             GROUP BY n.id
             HAVING max_lapses > 0 OR avg_mistakes > 0.5
             ORDER BY max_lapses DESC, avg_mistakes DESC
             LIMIT 8",
        )?;
        let leeches = leech_stmt
            .query_map([], |r| {
                let meanings_s: String = r.get(4)?;
                let meanings_th_s: String = r.get(5)?;
                let meanings: Vec<String> =
                    serde_json::from_str(&meanings_s).unwrap_or_default();
                let meanings_th: Vec<String> =
                    serde_json::from_str(&meanings_th_s).unwrap_or_default();
                Ok(LeechItem {
                    note_id: r.get(0)?,
                    simplified: r.get(1)?,
                    traditional: r.get(2)?,
                    pinyin_marks: r.get(3)?,
                    meaning: meanings.first().cloned().unwrap_or_default(),
                    meaning_th: meanings_th.first().cloned(),
                    lapses: r.get::<_, i64>(6)? as u32,
                    avg_stroke_mistakes: (r.get::<_, f64>(7)? * 10.0).round() / 10.0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let oplog_count: i64 =
            guard
                .user_conn
                .query_row("SELECT COUNT(*) FROM sync_oplog", [], |r| r.get(0))?;
        let last_sync_hlc: Option<String> = guard
            .user_conn
            .query_row(
                "SELECT value FROM device_meta WHERE key = 'last_sync_hlc'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        Ok(DashboardStats {
            device_id,
            due_today: due_today as usize,
            reviewed_today: reviewed_today as usize,
            retention_rate,
            streak_days,
            total_cards: total_cards as usize,
            new_cards: new_cards as usize,
            learning_cards: learning_cards as usize,
            young_cards: young_cards as usize,
            mature_cards: mature_cards as usize,
            writing_reviews: writing_reviews as usize,
            heatmap,
            leeches,
            oplog_count: oplog_count as usize,
            last_sync_hlc,
        })
    }
}
