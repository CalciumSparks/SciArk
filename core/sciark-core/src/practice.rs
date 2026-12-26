//! Practice SRS decks and block-level note edit suggestions (Phase 11, migration `014_practice`).
//!
//! Card generation and scheduling are completely deterministic and offline:
//! - `again` (1): interval = 1 day, lapses += 1, ease = max(1.3, ease - 0.2)
//! - `hard`  (2): interval = max(2, round(interval * 1.2)), ease = max(1.3, ease - 0.1)
//! - `good`  (3): interval = max(1, round(interval * 2.5)), ease unchanged
//! - `easy`  (4): interval = max(3, round(interval * 3.5)), ease = min(3.2, ease + 0.15)
//!
//! Intervals are capped at 180 days.

use crate::error::{CoreError, ErrorCode};
use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MAX_CARDS_PER_GENERATE: usize = 200;
const MAX_INTERVAL_DAYS: i64 = 180;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn split_blocks(body: &str) -> Vec<String> {
    body.split("\n\n").map(|s| s.to_string()).collect()
}

pub fn schedule_next(
    interval_days: i64,
    ease: f64,
    lapses: i64,
    rating: &str,
) -> Result<(i64, f64, i64), CoreError> {
    let base = interval_days.max(1) as f64;
    match rating {
        "again" | "1" => Ok((1, (ease - 0.2).max(1.3), lapses + 1)),
        "hard" | "2" => {
            let next = (base * 1.2).round() as i64;
            Ok((
                next.clamp(2, MAX_INTERVAL_DAYS),
                (ease - 0.1).max(1.3),
                lapses,
            ))
        }
        "good" | "3" => {
            let next = (base * 2.5).round() as i64;
            Ok((
                next.clamp(1, MAX_INTERVAL_DAYS),
                ease.clamp(1.3, 3.2),
                lapses,
            ))
        }
        "easy" | "4" => {
            let next = (base * 3.5).round() as i64;
            Ok((
                next.clamp(3, MAX_INTERVAL_DAYS),
                (ease + 0.15).min(3.2),
                lapses,
            ))
        }
        _ => Err(CoreError::invalid_params(
            "rating must be again, hard, good, easy (or 1..4)",
        )),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeCard {
    pub id: String,
    pub project_id: String,
    pub source_type: String,
    pub source_id: String,
    pub front: String,
    pub back: String,
    pub due_at: String,
    pub interval_days: i64,
    pub ease: f64,
    pub lapses: i64,
    pub source_stale: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerateParams {
    pub project_id: String,
    #[serde(default)]
    pub sources: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DueParams {
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttemptParams {
    pub project_id: String,
    pub card_id: String,
    pub rating: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuggestNoteEditParams {
    pub project_id: String,
    pub note_id: String,
    pub block_index: usize,
    #[serde(default)]
    pub instruction: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyNoteSuggestionParams {
    pub project_id: String,
    pub suggestion_id: String,
}

fn upsert_card(
    conn: &Connection,
    project_id: &str,
    source_type: &str,
    source_id: &str,
    front: &str,
    back: &str,
    now: &str,
) -> Result<bool, CoreError> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM practice_cards WHERE project_id=?1 AND source_type=?2 AND source_id=?3",
            params![project_id, source_type, source_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("query practice card: {err}")))?;
    if existing.is_some() {
        return Ok(false);
    }
    let id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO practice_cards (id, project_id, source_type, source_id, front, back, due_at, interval_days, ease, lapses, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 2.5, 0, ?7, ?7)",
        params![id, project_id, source_type, source_id, front, back, now],
    )
    .map_err(|err| CoreError::storage(format!("insert practice card: {err}")))?;
    Ok(true)
}

pub fn generate_deck(conn: &Connection, input: GenerateParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let allow_all = input.sources.as_ref().map(|s| s.is_empty()).unwrap_or(true);
    let wanted = |kind: &str| -> bool {
        allow_all
            || input
                .sources
                .as_ref()
                .map(|list| list.iter().any(|item| item.eq_ignore_ascii_case(kind)))
                .unwrap_or(false)
    };

    let now = now_iso();
    let mut created = 0usize;
    let mut skipped = 0usize;
    let mut total_seen = 0usize;

    if wanted("term") && total_seen < MAX_CARDS_PER_GENERATE {
        let mut stmt = conn
            .prepare(
                "SELECT id, term, definition FROM glossary_terms WHERE project_id=?1 ORDER BY term",
            )
            .map_err(|err| CoreError::storage(format!("read glossary_terms: {err}")))?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("map glossary_terms: {err}")))?;
        for row in rows.flatten() {
            if total_seen >= MAX_CARDS_PER_GENERATE {
                break;
            }
            total_seen += 1;
            let front = format!("术语释义：{}", row.1);
            let back = row.2;
            if upsert_card(conn, project_id, "term", &row.0, &front, &back, &now)? {
                created += 1;
            } else {
                skipped += 1;
            }
        }
    }

    if wanted("evidence") && total_seen < MAX_CARDS_PER_GENERATE {
        let mut stmt = conn
            .prepare("SELECT id, quote, note FROM evidence_cards WHERE project_id=?1 ORDER BY created_at DESC")
            .map_err(|err| CoreError::storage(format!("read evidence_cards: {err}")))?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("map evidence_cards: {err}")))?;
        for row in rows.flatten() {
            if total_seen >= MAX_CARDS_PER_GENERATE {
                break;
            }
            total_seen += 1;
            let excerpt: String = row.1.chars().take(80).collect();
            let front = format!("证据来源回忆：{excerpt}");
            let back = if row.2.trim().is_empty() {
                row.1
            } else {
                format!("{}\n备注：{}", row.1, row.2)
            };
            if upsert_card(conn, project_id, "evidence", &row.0, &front, &back, &now)? {
                created += 1;
            } else {
                skipped += 1;
            }
        }
    }

    if wanted("claim") && total_seen < MAX_CARDS_PER_GENERATE {
        let mut stmt = conn
            .prepare("SELECT id, claim_text, relation FROM claim_links WHERE project_id=?1 ORDER BY created_at DESC")
            .map_err(|err| CoreError::storage(format!("read claim_links: {err}")))?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("map claims: {err}")))?;
        for row in rows.flatten() {
            if total_seen >= MAX_CARDS_PER_GENERATE {
                break;
            }
            total_seen += 1;
            let front = format!("断言核验：{}", row.1);
            let back = format!("当前关系：{}（请在证据矩阵中核对原锚点）", row.2);
            if upsert_card(conn, project_id, "claim", &row.0, &front, &back, &now)? {
                created += 1;
            } else {
                skipped += 1;
            }
        }
    }

    Ok(json!({
        "schema": "sciark-practice-generate@1",
        "projectId": project_id,
        "created": created,
        "skipped": skipped,
        "cap": MAX_CARDS_PER_GENERATE,
    }))
}

fn is_source_stale(conn: &Connection, source_type: &str, source_id: &str) -> bool {
    if source_type != "evidence" {
        return false;
    }
    conn.query_row(
        "SELECT status FROM evidence_cards WHERE id=?1",
        params![source_id],
        |r| r.get::<_, String>(0),
    )
    .map(|status| status == "stale")
    .unwrap_or(true)
}

pub fn list_due(conn: &Connection, input: DueParams) -> Result<Value, CoreError> {
    let limit = input.limit.unwrap_or(50).clamp(1, 200);
    let now = now_iso();
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, source_type, source_id, front, back, due_at, interval_days, ease, lapses, created_at, updated_at
             FROM practice_cards
             WHERE project_id=?1 AND due_at <= ?2
             ORDER BY due_at ASC, id ASC
             LIMIT ?3",
        )
        .map_err(|err| CoreError::storage(format!("query due practice cards: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim(), now, limit as i64], |r| {
            let source_type: String = r.get(2)?;
            let source_id: String = r.get(3)?;
            Ok(PracticeCard {
                id: r.get(0)?,
                project_id: r.get(1)?,
                source_type,
                source_id,
                front: r.get(4)?,
                back: r.get(5)?,
                due_at: r.get(6)?,
                interval_days: r.get(7)?,
                ease: r.get(8)?,
                lapses: r.get(9)?,
                source_stale: false,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("map due cards: {err}")))?;

    let mut cards = Vec::new();
    for card in rows {
        let mut c = card.map_err(|err| CoreError::storage(format!("read due card: {err}")))?;
        c.source_stale = is_source_stale(conn, &c.source_type, &c.source_id);
        cards.push(c);
    }

    Ok(json!({
        "schema": "sciark-practice-due@1",
        "projectId": input.project_id.trim(),
        "cards": cards,
    }))
}

pub fn record_attempt(conn: &Connection, input: AttemptParams) -> Result<Value, CoreError> {
    let rating_str = match &input.rating {
        Value::String(s) => s.trim().to_ascii_lowercase(),
        Value::Number(n) => n.to_string(),
        _ => {
            return Err(CoreError::invalid_params(
                "rating must be again, hard, good, easy (or 1..4)",
            ))
        }
    };
    let canonical_rating = match rating_str.as_str() {
        "again" | "1" => "again",
        "hard" | "2" => "hard",
        "good" | "3" => "good",
        "easy" | "4" => "easy",
        _ => {
            return Err(CoreError::invalid_params(
                "rating must be again, hard, good, easy (or 1..4)",
            ))
        }
    };

    let (interval_days, ease, lapses): (i64, f64, i64) = conn
        .query_row(
            "SELECT interval_days, ease, lapses FROM practice_cards WHERE id=?1 AND project_id=?2",
            params![input.card_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| CoreError::not_found("practice card not found"))?;

    let (next_interval, next_ease, next_lapses) =
        schedule_next(interval_days, ease, lapses, canonical_rating)?;
    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let due_at = (now_dt + Duration::days(next_interval)).to_rfc3339();

    conn.execute(
        "UPDATE practice_cards SET interval_days=?1, ease=?2, lapses=?3, due_at=?4, updated_at=?5 WHERE id=?6 AND project_id=?7",
        params![
            next_interval,
            next_ease,
            next_lapses,
            due_at,
            now,
            input.card_id.trim(),
            input.project_id.trim()
        ],
    )
    .map_err(|err| CoreError::storage(format!("update practice card: {err}")))?;

    let attempt_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO practice_attempts (id, project_id, card_id, mode, rating, score, feedback, created_at)
         VALUES (?1, ?2, ?3, 'self_assess', ?4, NULL, '', ?5)",
        params![
            attempt_id,
            input.project_id.trim(),
            input.card_id.trim(),
            canonical_rating,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("insert practice attempt: {err}")))?;

    Ok(json!({
        "attemptId": attempt_id,
        "cardId": input.card_id.trim(),
        "rating": canonical_rating,
        "intervalDays": next_interval,
        "ease": next_ease,
        "lapses": next_lapses,
        "dueAt": due_at,
    }))
}

pub fn stats(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let now = now_iso();
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM practice_cards WHERE project_id=?1",
            params![project_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let due: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM practice_cards WHERE project_id=?1 AND due_at <= ?2",
            params![project_id, now],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let mastered: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM practice_cards WHERE project_id=?1 AND interval_days >= 7",
            params![project_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let attempts: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM practice_attempts WHERE project_id=?1",
            params![project_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let mastery_pct = if total == 0 {
        0.0
    } else {
        ((mastered as f64) / (total as f64) * 1000.0).round() / 10.0
    };

    Ok(json!({
        "schema": "sciark-practice-stats@1",
        "projectId": project_id,
        "total": total,
        "due": due,
        "mastered": mastered,
        "attempts": attempts,
        "masteryPercent": mastery_pct,
    }))
}

pub fn suggest_note_edit(
    conn: &Connection,
    input: SuggestNoteEditParams,
) -> Result<Value, CoreError> {
    let body: String = conn
        .query_row(
            "SELECT body FROM notes WHERE id=?1 AND project_id=?2",
            params![input.note_id.trim(), input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("note not found"))?;
    let blocks = split_blocks(&body);
    let original = blocks
        .get(input.block_index)
        .ok_or_else(|| CoreError::invalid_params("blockIndex out of range"))?;
    let original_hash = sha256_hex(original);
    let instruction = input
        .instruction
        .unwrap_or_else(|| "精简表述并补齐逻辑衔接".to_string());
    let cleaned = original.split_whitespace().collect::<Vec<_>>().join(" ");
    let suggested = if instruction.contains("要点") || instruction.contains("列表") {
        format!(
            "- {}",
            cleaned.replace('。', "。\n- ").trim_end_matches("\n- ")
        )
    } else {
        format!("{cleaned}（建议核对来源锚点）")
    };

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO note_block_suggestions (id, project_id, note_id, block_index, original_text, original_hash, suggested_text, instruction, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9, ?9)",
        params![
            id,
            input.project_id.trim(),
            input.note_id.trim(),
            input.block_index as i64,
            original,
            original_hash,
            suggested,
            instruction,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("insert note suggestion: {err}")))?;

    Ok(json!({
        "id": id,
        "noteId": input.note_id.trim(),
        "blockIndex": input.block_index,
        "originalHash": original_hash,
        "originalText": original,
        "suggestedText": suggested,
        "instruction": instruction,
        "status": "pending",
    }))
}

pub fn apply_note_suggestion(
    conn: &Connection,
    input: ApplyNoteSuggestionParams,
) -> Result<Value, CoreError> {
    let (note_id, block_index, original_hash, suggested_text, status): (
        String,
        i64,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT note_id, block_index, original_hash, suggested_text, status
             FROM note_block_suggestions WHERE id=?1 AND project_id=?2",
            params![input.suggestion_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .map_err(|_| CoreError::not_found("note suggestion not found"))?;
    if status != "pending" {
        return Err(CoreError::invalid_params(format!(
            "suggestion is already {status}"
        )));
    }
    let body: String = conn
        .query_row(
            "SELECT body FROM notes WHERE id=?1 AND project_id=?2",
            params![note_id, input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("note not found"))?;
    let mut blocks = split_blocks(&body);
    let idx = block_index as usize;
    let current = blocks
        .get(idx)
        .ok_or_else(|| CoreError::new(ErrorCode::Conflict, "target block no longer exists"))?;
    let now = now_iso();
    if sha256_hex(current) != original_hash {
        conn.execute(
            "UPDATE note_block_suggestions SET status='stale', updated_at=?1 WHERE id=?2",
            params![now, input.suggestion_id.trim()],
        )
        .ok();
        return Err(CoreError::new(
            ErrorCode::Conflict,
            "target block changed; suggestion marked stale",
        ));
    }
    let previous = current.clone();
    blocks[idx] = suggested_text.clone();
    let new_body = blocks.join("\n\n");
    conn.execute(
        "UPDATE notes SET body=?1, updated_at=?2 WHERE id=?3 AND project_id=?4",
        params![new_body, now, note_id, input.project_id.trim()],
    )
    .map_err(|err| CoreError::storage(format!("update note body: {err}")))?;
    conn.execute(
        "UPDATE note_block_suggestions SET status='applied', updated_at=?1 WHERE id=?2",
        params![now, input.suggestion_id.trim()],
    )
    .map_err(|err| CoreError::storage(format!("mark note suggestion applied: {err}")))?;

    Ok(json!({
        "applied": true,
        "suggestionId": input.suggestion_id.trim(),
        "noteId": note_id,
        "blockIndex": idx,
        "previousText": previous,
        "newText": suggested_text,
    }))
}
