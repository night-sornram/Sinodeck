use crate::db::SinodeckEngine;
use crate::models::*;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use std::collections::HashSet;
use std::path::Path;

impl SinodeckEngine {
    pub fn get_oplog_since(&self, since_hlc: Option<&str>) -> CoreResult<Vec<SyncOp>> {
        let guard = self.inner.lock().unwrap();
        let mut ops = Vec::new();
        match since_hlc {
            Some(hlc) if !hlc.is_empty() => {
                let mut stmt = guard.user_conn.prepare(
                    "SELECT op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json
                     FROM sync_oplog WHERE hlc_ts > ?1 ORDER BY hlc_ts ASC",
                )?;
                for row in stmt.query_map(params![hlc], Self::row_to_op)? {
                    ops.push(row?);
                }
            }
            _ => {
                let mut stmt = guard.user_conn.prepare(
                    "SELECT op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json
                     FROM sync_oplog ORDER BY hlc_ts ASC",
                )?;
                for row in stmt.query_map([], Self::row_to_op)? {
                    ops.push(row?);
                }
            }
        }
        Ok(ops)
    }

    fn row_to_op(r: &rusqlite::Row<'_>) -> rusqlite::Result<SyncOp> {
        Ok(SyncOp {
            op_id: r.get(0)?,
            hlc_ts: r.get(1)?,
            device_id: r.get(2)?,
            entity_kind: r.get(3)?,
            entity_id: r.get(4)?,
            payload_json: r.get(5)?,
        })
    }

    pub fn export_bundle(&self) -> CoreResult<SyncBundle> {
        let guard = self.inner.lock().unwrap();
        let mut ops = Vec::new();

        let mut deck_stmt = guard.user_conn.prepare(
            "SELECT id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at FROM decks",
        )?;
        for row in deck_stmt.query_map([], |r| {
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
        })? {
            let d = row?;
            ops.push(SyncOp {
                op_id: format!("snap-deck-{}-{}", d.id, d.updated_hlc),
                hlc_ts: d.updated_hlc.clone(),
                device_id: guard.clock.node_id.clone(),
                entity_kind: "deck_upsert".to_string(),
                entity_id: d.id.clone(),
                payload_json: serde_json::to_string(&d)?,
            });
        }

        let mut note_stmt = guard.user_conn.prepare(
            "SELECT id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at, reading_th FROM notes",
        )?;
        for row in note_stmt.query_map([], |r| {
            let meanings_s: String = r.get(6)?;
            let meanings_th_s: String = r.get(7)?;
            let examples_s: String = r.get(8)?;
            let tags_s: String = r.get(9)?;
            Ok(Note {
                id: r.get(0)?,
                deck_id: r.get(1)?,
                simplified: r.get(2)?,
                traditional: r.get(3)?,
                pinyin_numbered: r.get(4)?,
                pinyin_marks: r.get(5)?,
                pinyin_tokens: Vec::new(),
                meanings: serde_json::from_str(&meanings_s).unwrap_or_default(),
                meanings_th: serde_json::from_str(&meanings_th_s).unwrap_or_default(),
                examples: serde_json::from_str(&examples_s).unwrap_or_default(),
                tags: serde_json::from_str(&tags_s).unwrap_or_default(),
                hsk_level: r.get(10)?,
                created_at: r.get(11)?,
                updated_hlc: r.get(12)?,
                deleted_at: r.get(13)?,
                reading_th: r.get(14)?,
            })
        })? {
            let n = row?;
            ops.push(SyncOp {
                op_id: format!("snap-note-{}-{}", n.id, n.updated_hlc),
                hlc_ts: n.updated_hlc.clone(),
                device_id: guard.clock.node_id.clone(),
                entity_kind: "note_upsert".to_string(),
                entity_id: n.id.clone(),
                payload_json: serde_json::to_string(&n)?,
            });
        }

        let mut card_stmt = guard.user_conn.prepare(
            "SELECT id, note_id, card_type, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_hlc, deleted_at FROM cards",
        )?;
        for row in card_stmt.query_map([], |r| {
            Ok(Card {
                id: r.get(0)?,
                note_id: r.get(1)?,
                card_type: r.get(2)?,
                state: crate::fsrs::CardState::from_i64(r.get(3)?),
                stability: r.get(4)?,
                difficulty: r.get(5)?,
                due_at: r.get(6)?,
                last_review_at: r.get(7)?,
                reps: r.get::<_, i64>(8)? as u32,
                lapses: r.get::<_, i64>(9)? as u32,
                created_at: r.get(10)?,
                updated_hlc: r.get(11)?,
                deleted_at: r.get(12)?,
            })
        })? {
            let c = row?;
            ops.push(SyncOp {
                op_id: format!("snap-card-{}-{}", c.id, c.updated_hlc),
                hlc_ts: c.updated_hlc.clone(),
                device_id: guard.clock.node_id.clone(),
                entity_kind: "card_upsert".to_string(),
                entity_id: c.id.clone(),
                payload_json: serde_json::to_string(&c)?,
            });
        }

        let mut op_stmt = guard.user_conn.prepare(
            "SELECT op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json
             FROM sync_oplog ORDER BY hlc_ts ASC",
        )?;
        for row in op_stmt.query_map([], Self::row_to_op)? {
            ops.push(row?);
        }

        let latest_hlc = ops.iter().map(|o| o.hlc_ts.clone()).max();

        Ok(SyncBundle {
            format_version: 1,
            exported_at: Utc::now().to_rfc3339(),
            source_device_id: guard.clock.node_id.clone(),
            latest_hlc,
            ops,
        })
    }

    pub fn import_bundle(&self, bundle: &SyncBundle) -> CoreResult<MergeReport> {
        self.apply_oplog(&bundle.ops)
    }

    pub fn apply_oplog(&self, incoming: &[SyncOp]) -> CoreResult<MergeReport> {
        let mut guard = self.inner.lock().unwrap();
        let EngineInnerBorrow { user_conn, clock } = EngineInnerBorrow::split(&mut guard);

        let mut report = MergeReport {
            received_ops: incoming.len(),
            ..Default::default()
        };
        let mut cards_needing_replay: HashSet<String> = HashSet::new();
        let mut max_seen_hlc: Option<String> = None;

        let tx = user_conn.transaction()?;

        let mut sorted = incoming.to_vec();
        sorted.sort_by(|a, b| a.hlc_ts.cmp(&b.hlc_ts));

        for op in sorted {
            let _ = clock.observe(&op.hlc_ts);
            if max_seen_hlc
                .as_deref()
                .map_or(true, |cur| op.hlc_ts.as_str() > cur)
            {
                max_seen_hlc = Some(op.hlc_ts.clone());
            }

            let already_have_op: bool = tx.query_row(
                "SELECT COUNT(*) > 0 FROM sync_oplog WHERE op_id = ?1",
                params![op.op_id],
                |r| r.get(0),
            )?;
            if already_have_op {
                report.skipped_ops += 1;
                continue;
            }

            let mut applied = false;
            match op.entity_kind.as_str() {
                "deck_upsert" => {
                    let deck: Deck = serde_json::from_str(&op.payload_json)?;
                    let local_hlc: Option<String> = tx
                        .query_row(
                            "SELECT updated_hlc FROM decks WHERE id = ?1",
                            params![deck.id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if local_hlc.as_deref().map_or(true, |h| op.hlc_ts.as_str() > h) {
                        tx.execute(
                            "INSERT INTO decks (id, name, name_th, description, description_th, category, target_retention, new_per_day, created_at, updated_hlc, deleted_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                             ON CONFLICT(id) DO UPDATE SET
                                name = excluded.name,
                                name_th = COALESCE(excluded.name_th, decks.name_th),
                                description = excluded.description,
                                description_th = COALESCE(excluded.description_th, decks.description_th),
                                category = excluded.category,
                                target_retention = excluded.target_retention,
                                new_per_day = excluded.new_per_day,
                                updated_hlc = excluded.updated_hlc,
                                deleted_at = excluded.deleted_at",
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
                                op.hlc_ts,
                                deck.deleted_at
                            ],
                        )?;
                        applied = true;
                    }
                }
                "note_upsert" => {
                    let note: Note = serde_json::from_str(&op.payload_json)?;
                    let local_hlc: Option<String> = tx
                        .query_row(
                            "SELECT updated_hlc FROM notes WHERE id = ?1",
                            params![note.id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if local_hlc.as_deref().map_or(true, |h| op.hlc_ts.as_str() > h) {
                        tx.execute(
                            "INSERT INTO notes (id, deck_id, simplified, traditional, pinyin_numbered, pinyin_marks, meanings_json, meanings_th_json, examples_json, tags_json, hsk_level, created_at, updated_hlc, deleted_at, reading_th)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                             ON CONFLICT(id) DO UPDATE SET
                                deck_id = excluded.deck_id,
                                simplified = excluded.simplified,
                                traditional = excluded.traditional,
                                pinyin_numbered = excluded.pinyin_numbered,
                                pinyin_marks = excluded.pinyin_marks,
                                meanings_json = excluded.meanings_json,
                                meanings_th_json = CASE WHEN excluded.meanings_th_json != '[]' THEN excluded.meanings_th_json ELSE notes.meanings_th_json END,
                                examples_json = excluded.examples_json,
                                tags_json = excluded.tags_json,
                                hsk_level = excluded.hsk_level,
                                reading_th = COALESCE(excluded.reading_th, notes.reading_th),
                                updated_hlc = excluded.updated_hlc,
                                deleted_at = excluded.deleted_at",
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
                                op.hlc_ts,
                                note.deleted_at,
                                note.reading_th
                            ],
                        )?;
                        applied = true;
                    }
                }
                "card_upsert" => {
                    let card: Card = serde_json::from_str(&op.payload_json)?;
                    let local_hlc: Option<String> = tx
                        .query_row(
                            "SELECT updated_hlc FROM cards WHERE id = ?1",
                            params![card.id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if local_hlc.as_deref().map_or(true, |h| op.hlc_ts.as_str() > h) {
                        tx.execute(
                            "INSERT INTO cards (id, note_id, card_type, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_hlc, deleted_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                             ON CONFLICT(id) DO UPDATE SET
                                deleted_at = excluded.deleted_at,
                                updated_hlc = excluded.updated_hlc",
                            params![
                                card.id,
                                card.note_id,
                                card.card_type,
                                card.state as i64,
                                card.stability,
                                card.difficulty,
                                card.due_at,
                                card.last_review_at,
                                card.reps as i64,
                                card.lapses as i64,
                                card.created_at,
                                op.hlc_ts,
                                card.deleted_at
                            ],
                        )?;
                        cards_needing_replay.insert(card.id.clone());
                        applied = true;
                    }
                }
                "review_append" => {
                    let rev: ReviewLog = serde_json::from_str(&op.payload_json)?;
                    let exists: bool = tx.query_row(
                        "SELECT COUNT(*) > 0 FROM review_logs WHERE id = ?1",
                        params![rev.id],
                        |r| r.get(0),
                    )?;
                    if !exists {
                        tx.execute(
                            "INSERT INTO review_logs (id, card_id, rating, duration_ms, stroke_mistakes, scratchpad_mode, reviewed_at, hlc_ts)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                            params![
                                rev.id,
                                rev.card_id,
                                rev.rating,
                                rev.duration_ms,
                                rev.stroke_mistakes,
                                rev.scratchpad_mode,
                                rev.reviewed_at,
                                rev.hlc_ts
                            ],
                        )?;
                        cards_needing_replay.insert(rev.card_id);
                        applied = true;
                    }
                }
                "settings_upsert" => {
                    let local_hlc: Option<String> = tx
                        .query_row(
                            "SELECT updated_hlc FROM user_settings WHERE id = 1",
                            [],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if local_hlc.as_deref().map_or(true, |h| op.hlc_ts.as_str() > h) {
                        tx.execute(
                            "INSERT INTO user_settings (id, json, updated_hlc) VALUES (1, ?1, ?2)
                             ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_hlc = excluded.updated_hlc",
                            params![op.payload_json, op.hlc_ts],
                        )?;
                        applied = true;
                    }
                }
                _ => {}
            }

            if !op.op_id.starts_with("snap-") {
                tx.execute(
                    "INSERT OR IGNORE INTO sync_oplog (op_id, hlc_ts, device_id, entity_kind, entity_id, payload_json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        op.op_id,
                        op.hlc_ts,
                        op.device_id,
                        op.entity_kind,
                        op.entity_id,
                        op.payload_json
                    ],
                )?;
            }

            if applied {
                report.applied_ops += 1;
            } else {
                report.skipped_ops += 1;
            }
        }

        let replay_hlc = max_seen_hlc.clone().unwrap_or_else(|| clock.now());
        for cid in &cards_needing_replay {
            Self::recompute_card_from_reviews(&tx, cid, &replay_hlc)?;
            report.replayed_cards += 1;
        }

        let sync_marker = clock.now();
        tx.execute(
            "INSERT INTO device_meta (key, value) VALUES ('last_sync_hlc', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![sync_marker],
        )?;
        report.latest_hlc = Some(sync_marker);

        tx.commit()?;
        Ok(report)
    }

    pub fn sync_with_folder(&self, folder: impl AsRef<Path>) -> CoreResult<MergeReport> {
        let dir = folder.as_ref();
        std::fs::create_dir_all(dir)?;

        let my_bundle = self.export_bundle()?;
        let my_filename = format!("{}.sinodeck.json", my_bundle.source_device_id);

        let mut combined_report = MergeReport::default();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !fname.ends_with(".sinodeck.json") || fname == my_filename {
                continue;
            }
            let content = std::fs::read_to_string(&path)?;
            if let Ok(peer_bundle) = serde_json::from_str::<SyncBundle>(&content) {
                let rep = self.import_bundle(&peer_bundle)?;
                combined_report.received_ops += rep.received_ops;
                combined_report.applied_ops += rep.applied_ops;
                combined_report.skipped_ops += rep.skipped_ops;
                combined_report.replayed_cards += rep.replayed_cards;
                combined_report.latest_hlc = rep.latest_hlc;
            }
        }

        let updated_bundle = self.export_bundle()?;
        combined_report.exported_ops = updated_bundle.ops.len();
        let tmp_path = dir.join(format!(".{my_filename}.tmp"));
        let final_path = dir.join(&my_filename);
        std::fs::write(&tmp_path, serde_json::to_string_pretty(&updated_bundle)?)?;
        std::fs::rename(&tmp_path, &final_path)?;

        Ok(combined_report)
    }
}

struct EngineInnerBorrow<'a> {
    user_conn: &'a mut rusqlite::Connection,
    clock: &'a mut crate::hlc::HlcClock,
}

impl<'a> EngineInnerBorrow<'a> {
    fn split(inner: &'a mut crate::db::EngineInner) -> Self {
        Self {
            user_conn: &mut inner.user_conn,
            clock: &mut inner.clock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn offline_two_device_sync_converges_commutatively_with_thai_notes() {
        let tmp = env::temp_dir().join(format!("sinodeck_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let sync_dir = tmp.join("shared_folder");

        let dev_a = SinodeckEngine::open(tmp.join("macbook.db"), None).unwrap();
        let dev_b = SinodeckEngine::open(tmp.join("android_fold.db"), None).unwrap();

        let created = dev_a
            .upsert_note(UpsertNoteInput {
                id: None,
                deck_id: "deck-hsk1".to_string(),
                simplified: "图书馆".to_string(),
                traditional: Some("圖書館".to_string()),
                pinyin: "tu2 shu1 guan3".to_string(),
                meanings: vec!["library".to_string()],
                meanings_th: vec!["ห้องสมุด".to_string()],
                reading_th: Some("ถู ชู ก่วน".to_string()),
                examples: vec![],
                tags: vec!["HSK2".to_string()],
                hsk_level: Some(2),
                include_writing_card: true,
            })
            .unwrap();
        assert_eq!(created.meanings_th, vec!["ห้องสมุด"]);

        dev_a
            .submit_review(ReviewSubmission {
                card_id: "note-hanzi-wrt".to_string(),
                rating: 3,
                duration_ms: 4200,
                stroke_mistakes: Some(0),
                scratchpad_mode: "guided".to_string(),
            })
            .unwrap();

        dev_b
            .submit_review(ReviewSubmission {
                card_id: "note-hanzi-wrt".to_string(),
                rating: 4,
                duration_ms: 3100,
                stroke_mistakes: Some(0),
                scratchpad_mode: "guided".to_string(),
            })
            .unwrap();

        dev_a.sync_with_folder(&sync_dir).unwrap();
        let rep_b = dev_b.sync_with_folder(&sync_dir).unwrap();
        assert!(rep_b.applied_ops >= 2);
        let rep_a = dev_a.sync_with_folder(&sync_dir).unwrap();
        assert!(rep_a.applied_ops >= 1);

        let notes_b = dev_b.list_notes("deck-hsk1").unwrap();
        let synced_note = notes_b.iter().find(|n| n.id == created.id).unwrap();
        assert_eq!(synced_note.meanings_th, vec!["ห้องสมุด"]);
        assert_eq!(synced_note.reading_th.as_deref(), Some("ถู ชู ก่วน"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
