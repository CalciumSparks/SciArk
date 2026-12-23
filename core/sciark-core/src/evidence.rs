//! Evidence ledger and hybrid retrieval over project sources.
//!
//! Core owns deterministic chunking, lexical BM25, vector scoring over client-supplied
//! embeddings, evidence-card quote validation and claim anchors. It never calls a model:
//! clients compute vectors or reranker scores and pass only data through these RPCs.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::drafts;
use crate::error::CoreError;
use crate::store::now_iso8601;

pub const MAX_PASSAGE_CHARS: usize = 1400;
pub const MAX_QUOTE_CHARS: usize = 4000;
pub const MAX_NOTE_CHARS: usize = 4000;
pub const MAX_CLAIM_CHARS: usize = 4000;
pub const MAX_MODEL_ID_CHARS: usize = 120;
pub const MAX_VECTOR_DIM: usize = 2048;
const RRF_K: f64 = 60.0;

pub(crate) fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, CoreError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .map_err(|err| CoreError::storage(format!("cannot inspect sqlite schema: {err}")))
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, CoreError> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|err| CoreError::storage(format!("cannot inspect table {table}: {err}")))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| CoreError::storage(format!("cannot inspect table {table}: {err}")))?;
    for name in rows {
        if name.map_err(|err| CoreError::storage(format!("cannot read table info: {err}")))?
            == column
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string()
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3040}'..='\u{309F}'
            | '\u{30A0}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{20000}'..='\u{2FA1F}'
    )
}

fn flush_latin(tokens: &mut Vec<String>, latin: &mut String) {
    if !latin.is_empty() {
        if latin.chars().count() > 1 || latin.chars().all(|ch| ch.is_ascii_digit()) {
            tokens.push(std::mem::take(latin));
        } else {
            latin.clear();
        }
    }
}

fn flush_cjk(tokens: &mut Vec<String>, run: &mut Vec<char>) {
    if run.len() == 1 {
        tokens.push(run[0].to_string());
    } else if run.len() >= 2 {
        for pair in run.windows(2) {
            tokens.push(pair.iter().collect());
        }
    }
    run.clear();
}

/// Lexical tokens: lowercase Latin/digit words and overlapping CJK bigrams.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut latin = String::new();
    let mut run: Vec<char> = Vec::new();
    for ch in text.chars() {
        if is_cjk(ch) {
            flush_latin(&mut tokens, &mut latin);
            run.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut tokens, &mut run);
            latin.extend(ch.to_lowercase());
        } else {
            flush_latin(&mut tokens, &mut latin);
            flush_cjk(&mut tokens, &mut run);
        }
    }
    flush_latin(&mut tokens, &mut latin);
    flush_cjk(&mut tokens, &mut run);
    tokens
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Passage {
    pub id: String,
    pub project_id: String,
    pub source_type: String,
    pub source_id: String,
    pub paper_id: String,
    pub ordinal: i64,
    pub locator: Value,
    pub text: String,
    pub text_hash: String,
}

#[derive(Debug, Clone)]
struct Chunk {
    text: String,
    locator: Value,
    hash: String,
}

fn split_long_block(block: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for ch in block.chars() {
        current.push(ch);
        let boundary = matches!(ch, '。' | '！' | '？' | '.' | '!' | '?' | '；' | ';');
        let length = current.chars().count();
        if (boundary && length >= 400) || length >= MAX_PASSAGE_CHARS {
            pieces.push(std::mem::take(&mut current));
        }
    }
    if !current.trim().is_empty() {
        pieces.push(current);
    }
    pieces
}

fn chunk_blocks(text: &str) -> Vec<String> {
    let normalized = clean_text(text);
    if normalized.is_empty() {
        return Vec::new();
    }
    let mut blocks = Vec::new();
    for paragraph in normalized.split("\n\n") {
        let paragraph = paragraph.trim();
        if paragraph.is_empty() {
            continue;
        }
        if paragraph.chars().count() > MAX_PASSAGE_CHARS {
            blocks.extend(
                split_long_block(paragraph)
                    .into_iter()
                    .map(|piece| piece.trim().to_string())
                    .filter(|piece| !piece.is_empty()),
            );
        } else {
            blocks.push(paragraph.to_string());
        }
    }
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    for block in blocks {
        if current.is_empty() {
            current = block;
        } else if current.chars().count() + 2 + block.chars().count() <= MAX_PASSAGE_CHARS {
            current.push_str("\n\n");
            current.push_str(&block);
        } else {
            chunks.push(std::mem::take(&mut current));
            current = block;
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn source_chunks(text: &str, section: &str) -> Vec<Chunk> {
    chunk_blocks(text)
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            let hash = sha256_hex(&text);
            Chunk {
                locator: json!({ "section": section, "part": index }),
                text,
                hash,
            }
        })
        .collect()
}

/// Deterministic chunks for one material text, shared by `sync_passages` and the
/// ingest snapshots so diff/evidence hashes agree. Returns `(page, text, hash)`.
///
/// Text containing form-feed page separators is chunked per page (1-based page
/// numbers); otherwise the whole text is chunked and `page` is `None`.
pub(crate) fn material_chunks(text: &str) -> Vec<(Option<i64>, String, String)> {
    let mut out = Vec::new();
    if text.contains('\u{000C}') {
        for (page_index, page_text) in text.split('\u{000C}').enumerate() {
            if page_text.trim().is_empty() {
                continue;
            }
            for chunk in chunk_blocks(page_text) {
                let hash = sha256_hex(&chunk);
                out.push((Some(page_index as i64 + 1), chunk, hash));
            }
        }
    } else {
        for chunk in chunk_blocks(text) {
            let hash = sha256_hex(&chunk);
            out.push((None, chunk, hash));
        }
    }
    out
}

fn material_chunk_list(text: &str) -> Vec<Chunk> {
    let has_pages = text.contains('\u{000C}');
    let mut chunks = Vec::new();
    if has_pages {
        let mut part_by_page: HashMap<i64, i64> = HashMap::new();
        for (page, text, hash) in material_chunks(text) {
            let page = page.unwrap_or(1);
            let part = part_by_page.entry(page).or_insert(0);
            let locator = json!({ "source": "material", "page": page, "part": *part });
            *part += 1;
            chunks.push(Chunk {
                locator,
                text,
                hash,
            });
        }
    } else {
        for (index, (_, text, hash)) in material_chunks(text).into_iter().enumerate() {
            chunks.push(Chunk {
                locator: json!({ "source": "material", "part": index }),
                text,
                hash,
            });
        }
    }
    chunks
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub sources: usize,
    pub passages: usize,
    pub created: usize,
    pub updated: usize,
    pub deleted: usize,
}

fn mark_evidence_stale_for_passage(tx: &Connection, passage_id: &str) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE evidence_cards SET status='stale', updated_at=?2 WHERE passage_id=?1 AND status='active'",
        params![passage_id, now_iso8601()],
    )
    .map_err(|err| CoreError::storage(format!("cannot mark evidence stale: {err}")))?;
    Ok(())
}

fn delete_passage(tx: &Connection, passage_id: &str) -> Result<(), CoreError> {
    mark_evidence_stale_for_passage(tx, passage_id)?;
    tx.execute(
        "DELETE FROM passage_vectors WHERE passage_id=?1",
        [passage_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete passage vectors: {err}")))?;
    tx.execute("DELETE FROM passages WHERE id=?1", [passage_id])
        .map_err(|err| CoreError::storage(format!("cannot delete passage: {err}")))?;
    Ok(())
}

/// Rebuild deterministic passages from papers.abstract and fulltext_records.text.
/// Unchanged passages keep their ids so evidence/vectors survive; changed or removed
/// sources mark dependent evidence stale.
pub fn sync_passages(conn: &Connection, project_id: &str) -> Result<SyncResult, CoreError> {
    let mut sources: Vec<(String, String, String, String)> = Vec::new();
    if table_exists(conn, "papers")? && column_exists(conn, "papers", "abstract")? {
        let has_abstract = column_exists(conn, "papers", "abstract")?;
        if has_abstract {
            let sql = "SELECT id, COALESCE(title,''), COALESCE(abstract,'') FROM papers WHERE project_id=?1";
            let mut stmt = conn.prepare(sql).map_err(|err| {
                CoreError::storage(format!("cannot read papers for index: {err}"))
            })?;
            let rows = stmt
                .query_map([project_id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|err| {
                    CoreError::storage(format!("cannot read papers for index: {err}"))
                })?;
            for row in rows {
                let (id, _title, abstract_text) = row.map_err(|err| {
                    CoreError::storage(format!("cannot read paper for index: {err}"))
                })?;
                if !abstract_text.trim().is_empty() {
                    sources.push(("abstract".to_string(), id.clone(), id, abstract_text));
                }
            }
        }
    }
    if table_exists(conn, "fulltext_records")? && column_exists(conn, "fulltext_records", "text")? {
        let mut stmt = conn
            .prepare("SELECT paper_id, text FROM fulltext_records WHERE project_id=?1 AND length(COALESCE(text,''))>0")
            .map_err(|err| CoreError::storage(format!("cannot read fulltext for index: {err}")))?;
        let rows = stmt
            .query_map([project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|err| CoreError::storage(format!("cannot read fulltext for index: {err}")))?;
        for row in rows {
            let (paper_id, text) = row.map_err(|err| {
                CoreError::storage(format!("cannot read fulltext for index: {err}"))
            })?;
            if !text.trim().is_empty() {
                sources.push(("fulltext".to_string(), paper_id.clone(), paper_id, text));
            }
        }
    }
    let mut material_sources: Vec<(String, String, String)> = Vec::new();
    if table_exists(conn, "materials")? && table_exists(conn, "material_texts")? {
        let mut stmt = conn
            .prepare(
                "SELECT m.id, COALESCE(m.paper_id, ''), COALESCE(t.text, '')
                 FROM materials m JOIN material_texts t ON t.material_id = m.id
                 WHERE m.project_id=?1 AND m.status='parsed'
                   AND m.kind IN ('pdf','docx','md','txt') AND length(COALESCE(t.text,''))>0
                 ORDER BY m.id ASC",
            )
            .map_err(|err| CoreError::storage(format!("cannot read materials for index: {err}")))?;
        let rows = stmt
            .query_map([project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("cannot read materials for index: {err}")))?;
        for row in rows {
            let (material_id, paper_id, text) = row.map_err(|err| {
                CoreError::storage(format!("cannot read material for index: {err}"))
            })?;
            if !text.trim().is_empty() {
                material_sources.push((material_id, paper_id, text));
            }
        }
    }

    let mut desired: Vec<(String, String, String, i64, Value, String, String)> = Vec::new();
    let mut active_sources: HashSet<(String, String)> = HashSet::new();
    for (source_type, source_id, paper_id, text) in &sources {
        active_sources.insert((source_type.clone(), source_id.clone()));
        let chunks = source_chunks(text, source_type);
        for (ordinal, chunk) in chunks.into_iter().enumerate() {
            desired.push((
                source_type.clone(),
                source_id.clone(),
                paper_id.clone(),
                ordinal as i64,
                chunk.locator,
                chunk.text,
                chunk.hash,
            ));
        }
    }
    for (material_id, paper_id, text) in &material_sources {
        active_sources.insert(("material".to_string(), material_id.clone()));
        for (ordinal, chunk) in material_chunk_list(text).into_iter().enumerate() {
            desired.push((
                "material".to_string(),
                material_id.clone(),
                paper_id.clone(),
                ordinal as i64,
                chunk.locator,
                chunk.text,
                chunk.hash,
            ));
        }
    }

    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin index sync: {err}")))?;
    let existing: Vec<(String, String, String, i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, source_type, source_id, ordinal, text_hash FROM passages WHERE project_id=?1")
            .map_err(|err| CoreError::storage(format!("cannot read passages: {err}")))?;
        let rows = stmt
            .query_map([project_id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("cannot read passages: {err}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read passage row: {err}")))?
    };
    let existing_map: HashMap<(String, String, i64), (String, String)> = existing
        .iter()
        .map(|(id, source_type, source_id, ordinal, hash)| {
            (
                (source_type.clone(), source_id.clone(), *ordinal),
                (id.clone(), hash.clone()),
            )
        })
        .collect();
    let active_keys: HashSet<(String, String, i64)> = desired
        .iter()
        .map(|(source_type, source_id, _, ordinal, _, _, _)| {
            (source_type.clone(), source_id.clone(), *ordinal)
        })
        .collect();
    let now = now_iso8601();
    let mut created = 0usize;
    let mut updated = 0usize;
    let mut deleted = 0usize;

    // Delete passages whose source disappeared or whose ordinal is now extra.
    let existing_ids: Vec<(String, String, String, i64)> = existing
        .iter()
        .map(|(id, source_type, source_id, ordinal, _)| {
            (id.clone(), source_type.clone(), source_id.clone(), *ordinal)
        })
        .collect();
    for (id, source_type, source_id, ordinal) in existing_ids {
        let source_gone = !active_sources.contains(&(source_type.clone(), source_id.clone()));
        let key_gone = !active_keys.contains(&(source_type, source_id, ordinal));
        if source_gone || key_gone {
            delete_passage(&tx, &id)?;
            deleted += 1;
        }
    }

    for (source_type, source_id, paper_id, ordinal, locator, text, hash) in desired {
        let key = (source_type.clone(), source_id.clone(), ordinal);
        let locator_json = locator.to_string();
        match existing_map.get(&key) {
            Some((id, old_hash)) if old_hash == &hash => {
                let _ = id;
            }
            Some((id, _)) => {
                mark_evidence_stale_for_passage(&tx, id)?;
                tx.execute("DELETE FROM passage_vectors WHERE passage_id=?1", [id])
                    .map_err(|err| {
                        CoreError::storage(format!("cannot invalidate vector: {err}"))
                    })?;
                tx.execute(
                    "UPDATE passages SET paper_id=?2, locator_json=?3, text=?4, text_hash=?5, updated_at=?6 WHERE id=?1",
                    params![id, paper_id, locator_json, text, hash, now],
                )
                .map_err(|err| CoreError::storage(format!("cannot update passage: {err}")))?;
                updated += 1;
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO passages(id, project_id, source_type, source_id, paper_id, ordinal, locator_json, text, text_hash, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                    params![id, project_id, source_type, source_id, paper_id, ordinal, locator_json, text, hash, now],
                )
                .map_err(|err| CoreError::storage(format!("cannot insert passage: {err}")))?;
                created += 1;
            }
        }
    }
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit index sync: {err}")))?;
    let passages: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM passages WHERE project_id=?1",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot count passages: {err}")))?;
    Ok(SyncResult {
        sources: active_sources.len(),
        passages: passages as usize,
        created,
        updated,
        deleted,
    })
}

fn load_passages(conn: &Connection, project_id: &str) -> Result<Vec<Passage>, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, source_type, source_id, paper_id, ordinal, locator_json, text, text_hash
             FROM passages WHERE project_id=?1 ORDER BY paper_id, source_type, source_id, ordinal, id",
        )
        .map_err(|err| CoreError::storage(format!("cannot read passages: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let locator_json: String = row.get(6)?;
            Ok(Passage {
                id: row.get(0)?,
                project_id: row.get(1)?,
                source_type: row.get(2)?,
                source_id: row.get(3)?,
                paper_id: row.get(4)?,
                ordinal: row.get(5)?,
                locator: serde_json::from_str(&locator_json).unwrap_or_else(|_| json!({})),
                text: row.get(7)?,
                text_hash: row.get(8)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot read passages: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read passage row: {err}")))
}

fn bm25_scores(passages: &[Passage], query: &str) -> HashMap<String, f64> {
    let query_tokens: Vec<String> = {
        let mut unique = Vec::new();
        let mut seen = HashSet::new();
        for token in tokenize(query) {
            if seen.insert(token.clone()) {
                unique.push(token);
            }
        }
        unique
    };
    let mut scores = HashMap::new();
    if query_tokens.is_empty() || passages.is_empty() {
        return scores;
    }
    let docs: Vec<(String, HashMap<String, usize>, usize)> = passages
        .iter()
        .map(|passage| {
            let tokens = tokenize(&passage.text);
            let len = tokens.len();
            let mut tf = HashMap::new();
            for token in tokens {
                *tf.entry(token).or_insert(0usize) += 1;
            }
            (passage.id.clone(), tf, len)
        })
        .collect();
    let n = docs.len() as f64;
    let avgdl = (docs.iter().map(|(_, _, len)| *len as f64).sum::<f64>() / n).max(1.0);
    let k1 = 1.2;
    let b = 0.75;
    let mut df: HashMap<&str, usize> = HashMap::new();
    for token in &query_tokens {
        let count = docs
            .iter()
            .filter(|(_, tf, _)| tf.contains_key(token))
            .count();
        df.insert(token.as_str(), count);
    }
    for (id, tf, len) in &docs {
        let mut score = 0.0;
        for token in &query_tokens {
            let Some(freq) = tf.get(token).copied() else {
                continue;
            };
            let token_df = *df.get(token.as_str()).unwrap_or(&0) as f64;
            // BM25+ style positive IDF: the plain Robertson term becomes negative when a
            // term appears in most documents of a tiny project (e.g. one paper).
            let idf = (1.0 + (n - token_df + 0.5) / (token_df + 0.5)).ln();
            let freq = freq as f64;
            let norm = k1 * (1.0 - b + b * (*len as f64 / avgdl));
            score += idf * (freq * (k1 + 1.0)) / (freq + norm);
        }
        if score > 0.0 {
            scores.insert(id.clone(), score);
        }
    }
    scores
}

fn quantize_vector(values: &[f32]) -> Result<Vec<u8>, String> {
    if values.is_empty() || values.len() > MAX_VECTOR_DIM {
        return Err(format!("vector length must be 1..={MAX_VECTOR_DIM}"));
    }
    let mut max_abs = 0.0f32;
    for value in values {
        if !value.is_finite() {
            return Err("vector values must be finite numbers".to_string());
        }
        max_abs = max_abs.max(value.abs());
    }
    let scale = if max_abs == 0.0 { 0.0 } else { max_abs / 127.0 };
    let mut bytes = Vec::with_capacity(4 + values.len());
    bytes.extend_from_slice(&scale.to_le_bytes());
    for value in values {
        let q = if scale == 0.0 {
            0
        } else {
            (value / scale).round().clamp(-127.0, 127.0) as i8
        };
        bytes.push(q as u8);
    }
    Ok(bytes)
}

fn cosine_with_quantized(query: &[f32], data: &[u8], dim: usize) -> Option<f64> {
    if query.len() != dim || data.len() != 4 + dim {
        return None;
    }
    let scale = f32::from_le_bytes([data[0], data[1], data[2], data[3]]) as f64;
    let mut dot = 0.0f64;
    let mut q_norm = 0.0f64;
    let mut v_norm = 0.0f64;
    for (index, q) in query.iter().enumerate() {
        let q = *q as f64;
        let v = (data[4 + index] as i8) as f64 * scale;
        dot += q * v;
        q_norm += q * q;
        v_norm += v * v;
    }
    let denom = q_norm.sqrt() * v_norm.sqrt();
    if denom == 0.0 {
        Some(0.0)
    } else {
        Some(dot / denom)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingVectorsParams {
    pub project_id: String,
    pub model_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

pub fn pending_vectors(
    conn: &Connection,
    params: PendingVectorsParams,
) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let model_id = validate_model_id(&params.model_id)?;
    let limit = params.limit.unwrap_or(32).clamp(1, 128);
    sync_passages(conn, &project_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.text, p.text_hash, p.paper_id, p.source_type, p.source_id, p.locator_json
             FROM passages p LEFT JOIN passage_vectors v ON v.passage_id=p.id AND v.model_id=?2
             WHERE p.project_id=?1 AND (v.passage_id IS NULL OR v.text_hash != p.text_hash)
             ORDER BY p.paper_id, p.source_type, p.source_id, p.ordinal LIMIT ?3",
        )
        .map_err(|err| CoreError::storage(format!("cannot query pending vectors: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, model_id, limit], |row| {
            let locator: String = row.get(6)?;
            Ok(json!({
                "passageId": row.get::<_, String>(0)?,
                "text": row.get::<_, String>(1)?,
                "textHash": row.get::<_, String>(2)?,
                "paperId": row.get::<_, String>(3)?,
                "sourceType": row.get::<_, String>(4)?,
                "sourceId": row.get::<_, String>(5)?,
                "locator": serde_json::from_str::<Value>(&locator).unwrap_or_else(|_| json!({})),
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot query pending vectors: {err}")))?;
    let pending: Vec<Value> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read pending vector row: {err}")))?;
    Ok(json!({ "modelId": model_id, "pending": pending }))
}

fn validate_model_id(value: &str) -> Result<String, CoreError> {
    let model_id = value.trim();
    if model_id.is_empty() || model_id.chars().count() > MAX_MODEL_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "modelId must be 1..={MAX_MODEL_ID_CHARS} characters"
        )));
    }
    Ok(model_id.to_string())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VectorItem {
    pub passage_id: String,
    pub text_hash: String,
    pub vector: Vec<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PutVectorsParams {
    pub project_id: String,
    pub model_id: String,
    pub items: Vec<VectorItem>,
}

pub fn put_vectors(conn: &Connection, params: PutVectorsParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let model_id = validate_model_id(&params.model_id)?;
    if params.items.is_empty() || params.items.len() > 256 {
        return Err(CoreError::invalid_params(
            "items must contain 1..=256 vectors",
        ));
    }
    let mut prepared = Vec::with_capacity(params.items.len());
    for (index, item) in params.items.iter().enumerate() {
        let passage_id = item.passage_id.trim();
        if passage_id.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "items[{index}].passageId is required"
            )));
        }
        let dim = item.vector.len();
        let data = quantize_vector(&item.vector)
            .map_err(|message| CoreError::invalid_params(format!("items[{index}].{message}")))?;
        prepared.push((
            passage_id.to_string(),
            item.text_hash.trim().to_string(),
            dim,
            data,
        ));
    }
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin vector write: {err}")))?;
    let now = now_iso8601();
    let mut written = 0usize;
    for (passage_id, text_hash, dim, data) in prepared {
        let current: Option<(String, String)> = tx
            .query_row(
                "SELECT project_id, text_hash FROM passages WHERE id=?1",
                [&passage_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot read passage for vector: {err}")))?;
        let Some((owner, current_hash)) = current else {
            return Err(CoreError::not_found(format!(
                "passage not found: {passage_id}"
            )));
        };
        if owner != project_id {
            return Err(CoreError::not_found(format!(
                "passage not found in this project: {passage_id}"
            )));
        }
        if current_hash != text_hash {
            return Err(CoreError::new(
                crate::error::ErrorCode::Conflict,
                format!("passage changed before its vector was stored: {passage_id}"),
            ));
        }
        tx.execute(
            "INSERT INTO passage_vectors(passage_id, model_id, dim, data, text_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(passage_id, model_id) DO UPDATE SET dim=excluded.dim, data=excluded.data,
                 text_hash=excluded.text_hash, created_at=excluded.created_at",
            params![passage_id, model_id, dim as i64, data, text_hash, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot write vector: {err}")))?;
        written += 1;
    }
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit vector write: {err}")))?;
    Ok(json!({ "modelId": model_id, "written": written }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusParams {
    pub project_id: String,
}

pub fn index_status(conn: &Connection, params: StatusParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    sync_passages(conn, &project_id)?;
    let passages: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM passages WHERE project_id=?1",
            [&project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot count passages: {err}")))?;
    let vectors: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM passage_vectors v JOIN passages p ON p.id=v.passage_id WHERE p.project_id=?1",
            [&project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot count vectors: {err}")))?;
    let mut stmt = conn
        .prepare(
            "SELECT v.model_id, v.dim, COUNT(*) FROM passage_vectors v JOIN passages p ON p.id=v.passage_id
             WHERE p.project_id=?1 GROUP BY v.model_id, v.dim ORDER BY v.model_id",
        )
        .map_err(|err| CoreError::storage(format!("cannot group vectors: {err}")))?;
    let models: Vec<Value> = stmt
        .query_map([&project_id], |row| {
            Ok(json!({
                "modelId": row.get::<_, String>(0)?,
                "dim": row.get::<_, i64>(1)?,
                "count": row.get::<_, i64>(2)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot group vectors: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read vector model: {err}")))?;
    Ok(json!({ "passages": passages, "vectors": vectors, "models": models }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchParams {
    pub project_id: String,
    pub query: String,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub query_vector: Option<Vec<f32>>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
}

pub fn search(conn: &Connection, params: SearchParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let query = params.query.trim();
    if query.is_empty() || query.chars().count() > 2000 {
        return Err(CoreError::invalid_params(
            "query must be 1..=2000 characters",
        ));
    }
    let limit = params.limit.unwrap_or(10).clamp(1, 50) as usize;
    sync_passages(conn, &project_id)?;
    let passages: Vec<Passage> = load_passages(conn, &project_id)?
        .into_iter()
        .filter(|passage| {
            params
                .paper_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|paper| passage.paper_id == paper)
                .unwrap_or(true)
                && params
                    .source_type
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(|kind| passage.source_type == kind)
                    .unwrap_or(true)
        })
        .collect();
    let by_id: HashMap<String, Passage> = passages
        .iter()
        .cloned()
        .map(|passage| (passage.id.clone(), passage))
        .collect();
    let lexical = bm25_scores(&passages, query);
    let mut lexical_sorted: Vec<(String, f64)> = lexical
        .iter()
        .map(|(id, score)| (id.clone(), *score))
        .collect();
    lexical_sorted.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    let lexical_rank: HashMap<String, usize> = lexical_sorted
        .iter()
        .take(60)
        .enumerate()
        .map(|(index, (id, _))| (id.clone(), index + 1))
        .collect();

    let mut vector_scores: HashMap<String, f64> = HashMap::new();
    if let Some(query_vector) = params.query_vector.as_ref() {
        let model_id = validate_model_id(params.model_id.as_deref().unwrap_or(""))?;
        if query_vector.is_empty() || query_vector.len() > MAX_VECTOR_DIM {
            return Err(CoreError::invalid_params(format!(
                "queryVector length must be 1..={MAX_VECTOR_DIM}"
            )));
        }
        if query_vector.iter().any(|value| !value.is_finite()) {
            return Err(CoreError::invalid_params(
                "queryVector values must be finite numbers",
            ));
        }
        let mut stmt = conn
            .prepare(
                "SELECT v.passage_id, v.dim, v.data FROM passage_vectors v JOIN passages p ON p.id=v.passage_id
                 WHERE p.project_id=?1 AND v.model_id=?2",
            )
            .map_err(|err| CoreError::storage(format!("cannot read vectors: {err}")))?;
        let rows = stmt
            .query_map(params![project_id, model_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("cannot read vectors: {err}")))?;
        for row in rows {
            let (passage_id, dim, data) =
                row.map_err(|err| CoreError::storage(format!("cannot read vector row: {err}")))?;
            if !by_id.contains_key(&passage_id) {
                continue;
            }
            if let Some(score) = cosine_with_quantized(query_vector, &data, dim as usize) {
                vector_scores.insert(passage_id, score);
            }
        }
    }
    let mut vector_sorted: Vec<(String, f64)> = vector_scores
        .iter()
        .map(|(id, score)| (id.clone(), *score))
        .collect();
    vector_sorted.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    let vector_rank: HashMap<String, usize> = vector_sorted
        .iter()
        .take(60)
        .enumerate()
        .map(|(index, (id, _))| (id.clone(), index + 1))
        .collect();

    let mut ids: HashSet<String> = lexical_rank.keys().cloned().collect();
    ids.extend(vector_rank.keys().cloned());
    let mut hits: Vec<Value> = Vec::new();
    let mut ranked: Vec<(String, f64)> = ids
        .into_iter()
        .map(|id| {
            let mut fused = 0.0;
            if let Some(rank) = lexical_rank.get(&id) {
                fused += 1.0 / (RRF_K + *rank as f64);
            }
            if let Some(rank) = vector_rank.get(&id) {
                fused += 1.0 / (RRF_K + *rank as f64);
            }
            (id, fused)
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    for (id, fused) in ranked.into_iter().take(limit) {
        let Some(passage) = by_id.get(&id) else {
            continue;
        };
        let mut matched = Vec::new();
        if lexical_rank.contains_key(&id) {
            matched.push("lexical");
        }
        if vector_rank.contains_key(&id) {
            matched.push("vector");
        }
        hits.push(json!({
            "passageId": passage.id,
            "paperId": passage.paper_id,
            "sourceType": passage.source_type,
            "sourceId": passage.source_id,
            "ordinal": passage.ordinal,
            "locator": passage.locator,
            "text": passage.text,
            "textHash": passage.text_hash,
            "matchedBy": matched,
            "scores": {
                "lexical": lexical.get(&id).copied().unwrap_or(0.0),
                "vector": vector_scores.get(&id).copied().unwrap_or(0.0),
                "fused": fused,
            }
        }));
    }
    Ok(json!({
        "hits": hits,
        "totalPassages": passages.len(),
        "lexicalCandidates": lexical_sorted.len().min(60),
        "vectorCandidates": vector_sorted.len().min(60),
        "fusion": "rrf",
    }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceCard {
    pub id: String,
    pub project_id: String,
    pub paper_id: String,
    pub passage_id: String,
    pub quote: String,
    pub quote_hash: String,
    pub note: String,
    pub tags: Vec<String>,
    pub status: String,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub locator: Option<Value>,
    pub created_at: String,
    pub updated_at: String,
    /// Additive 0.25: bibliographic context resolved from `papers`.
    pub paper_title: String,
    pub paper_authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper_year: Option<i64>,
    pub citation_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    pub linked_note_ids: Vec<String>,
}

/// Fill the additive 0.25 fields on a card. Tolerant of databases that lack
/// `papers`/`notes`/`note_links` tables or columns: defaults are returned instead.
fn enrich_card(conn: &Connection, card: &mut EvidenceCard) -> Result<(), CoreError> {
    card.paper_title = String::new();
    card.paper_authors = Vec::new();
    card.paper_year = None;
    card.citation_key = String::new();
    card.page = card
        .locator
        .as_ref()
        .and_then(|locator| locator.get("page"))
        .and_then(Value::as_i64);
    card.linked_note_ids = Vec::new();
    if !card.paper_id.is_empty()
        && table_exists(conn, "papers")?
        && column_exists(conn, "papers", "title")?
    {
        let has_authors_json = column_exists(conn, "papers", "authors_json")?;
        let has_authors = column_exists(conn, "papers", "authors")?;
        let authors_expr = match (has_authors_json, has_authors) {
            (true, true) => {
                "COALESCE(NULLIF(NULLIF(authors_json, ''), '[]'), NULLIF(authors, ''), '[]')"
            }
            (true, false) => "COALESCE(authors_json, '[]')",
            (false, true) => "COALESCE(authors, '[]')",
            (false, false) => "'[]'",
        };
        let year_expr = if column_exists(conn, "papers", "year")? {
            "year"
        } else {
            "NULL"
        };
        let sql = format!(
            "SELECT COALESCE(title, ''), {authors_expr}, {year_expr} FROM papers WHERE id=?1 AND project_id=?2"
        );
        let row: Option<(String, String, Option<i64>)> = conn
            .query_row(&sql, params![card.paper_id, card.project_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot read card paper: {err}")))?;
        if let Some((title, raw_authors, year)) = row {
            let authors: Vec<String> = serde_json::from_str::<Vec<String>>(&raw_authors)
                .unwrap_or_default()
                .into_iter()
                .filter(|author| !author.trim().is_empty())
                .collect();
            let record = crate::bibtex::PaperRecord {
                id: card.paper_id.clone(),
                title: title.clone(),
                authors: authors.clone(),
                year,
                venue: String::new(),
                doi: None,
                url: None,
                abstract_text: String::new(),
                metadata: Value::Null,
            };
            card.citation_key = crate::bibtex::citation_base(&record);
            card.paper_title = title;
            card.paper_authors = authors;
            card.paper_year = year;
        }
    }
    if table_exists(conn, "note_links")? && table_exists(conn, "notes")? {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT l.note_id FROM note_links l JOIN notes n ON n.id=l.note_id
                 WHERE l.project_id=?1 AND l.target_type='evidence' AND l.target_id=?2
                   AND n.project_id=?1 ORDER BY l.note_id ASC",
            )
            .map_err(|err| CoreError::storage(format!("cannot read note links: {err}")))?;
        let rows = stmt
            .query_map(params![card.project_id, card.id], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|err| CoreError::storage(format!("cannot read note links: {err}")))?;
        card.linked_note_ids = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read note link row: {err}")))?;
    }
    Ok(())
}

fn enrich_cards(conn: &Connection, cards: &mut [EvidenceCard]) -> Result<(), CoreError> {
    for card in cards.iter_mut() {
        enrich_card(conn, card)?;
    }
    Ok(())
}

fn normalize_tags(tags: Option<Vec<String>>) -> Result<Vec<String>, CoreError> {
    let mut result = Vec::new();
    if let Some(tags) = tags {
        if tags.len() > 20 {
            return Err(CoreError::invalid_params(
                "tags may contain at most 20 entries",
            ));
        }
        for tag in tags {
            let tag = tag.trim().to_string();
            if tag.is_empty() {
                continue;
            }
            if tag.chars().count() > 60 {
                return Err(CoreError::invalid_params(
                    "each tag must be at most 60 characters",
                ));
            }
            result.push(tag);
        }
    }
    Ok(result)
}

fn card_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<EvidenceCard> {
    let tags_json: String = row.get(7)?;
    let locator_json: Option<String> = row.get(11)?;
    Ok(EvidenceCard {
        id: row.get(0)?,
        project_id: row.get(1)?,
        paper_id: row.get(2)?,
        passage_id: row.get(3)?,
        quote: row.get(4)?,
        quote_hash: row.get(5)?,
        note: row.get(6)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        status: row.get(8)?,
        source_type: row.get(9)?,
        source_id: row.get(10)?,
        locator: locator_json.and_then(|text| serde_json::from_str(&text).ok()),
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        paper_title: String::new(),
        paper_authors: Vec::new(),
        paper_year: None,
        citation_key: String::new(),
        page: None,
        linked_note_ids: Vec::new(),
    })
}

const SELECT_CARD: &str = "SELECT e.id, e.project_id, e.paper_id, e.passage_id, e.quote, e.quote_hash, e.note, e.tags_json, e.status, p.source_type, p.source_id, p.locator_json, e.created_at, e.updated_at FROM evidence_cards e LEFT JOIN passages p ON p.id=e.passage_id";

fn load_card(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<EvidenceCard>, CoreError> {
    let mut card = conn
        .query_row(
            &format!("{SELECT_CARD} WHERE e.project_id=?1 AND e.id=?2"),
            params![project_id, id],
            card_from_row,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read evidence card: {err}")))?;
    if let Some(card) = card.as_mut() {
        enrich_card(conn, card)?;
    }
    Ok(card)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEvidenceParams {
    pub project_id: String,
    pub passage_id: String,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

pub fn create_evidence(
    conn: &Connection,
    params: CreateEvidenceParams,
) -> Result<EvidenceCard, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let passage_id = params.passage_id.trim();
    if passage_id.is_empty() {
        return Err(CoreError::invalid_params("passageId is required"));
    }
    let passage: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT project_id, paper_id, text, text_hash FROM passages WHERE id=?1",
            [passage_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read passage: {err}")))?;
    let Some((owner, paper_id, passage_text, passage_hash)) = passage else {
        return Err(CoreError::not_found("passage not found"));
    };
    if owner != project_id {
        return Err(CoreError::not_found("passage not found in this project"));
    }
    let _ = passage_hash;
    let quote = clean_text(params.quote.as_deref().unwrap_or(""));
    let quote = if quote.is_empty() {
        passage_text.trim().to_string()
    } else {
        quote
    };
    if quote.is_empty() || quote.chars().count() > MAX_QUOTE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "quote must be 1..={MAX_QUOTE_CHARS} characters"
        )));
    }
    if !passage_text.contains(&quote) {
        return Err(CoreError::invalid_params(
            "quote must be an exact substring of the selected passage",
        ));
    }
    let note = params.note.unwrap_or_default().trim().to_string();
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "note must be at most {MAX_NOTE_CHARS} characters"
        )));
    }
    let tags = normalize_tags(params.tags)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    let tags_json = serde_json::to_string(&tags)
        .map_err(|err| CoreError::internal(format!("cannot encode tags: {err}")))?;
    conn.execute(
        "INSERT INTO evidence_cards(id, project_id, paper_id, passage_id, quote, quote_hash, note, tags_json, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'active', ?9, ?9)",
        params![id, project_id, paper_id, passage_id, quote, sha256_hex(&quote), note, tags_json, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert evidence card: {err}")))?;
    load_card(conn, &project_id, &id)?
        .ok_or_else(|| CoreError::internal("evidence card disappeared after insert".to_string()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListEvidenceParams {
    pub project_id: String,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

pub fn list_evidence(conn: &Connection, params: ListEvidenceParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let paper_id = params
        .paper_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let status = params
        .status
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let limit = params.limit.unwrap_or(100).clamp(1, 200);
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_CARD} WHERE e.project_id=?1 AND (?2 IS NULL OR e.paper_id=?2) AND (?3 IS NULL OR e.status=?3)
             ORDER BY e.created_at DESC, e.id DESC LIMIT ?4"
        ))
        .map_err(|err| CoreError::storage(format!("cannot query evidence: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, paper_id, status, limit], card_from_row)
        .map_err(|err| CoreError::storage(format!("cannot query evidence: {err}")))?;
    let mut cards: Vec<EvidenceCard> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read evidence row: {err}")))?;
    enrich_cards(conn, &mut cards)?;
    Ok(json!({ "cards": cards }))
}

/// Every evidence card in a project, newest first. Used by the deterministic review pass
/// (`review.run`), which needs the untruncated ledger rather than a paginated view.
pub fn cards_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<EvidenceCard>, CoreError> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_CARD} WHERE e.project_id=?1 ORDER BY e.created_at DESC, e.id DESC"
        ))
        .map_err(|err| CoreError::storage(format!("cannot query evidence: {err}")))?;
    let rows = stmt
        .query_map(params![project_id], card_from_row)
        .map_err(|err| CoreError::storage(format!("cannot query evidence: {err}")))?;
    let mut cards: Vec<EvidenceCard> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read evidence row: {err}")))?;
    enrich_cards(conn, &mut cards)?;
    Ok(cards)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEvidenceParams {
    pub project_id: String,
    pub id: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

pub fn update_evidence(
    conn: &Connection,
    params: UpdateEvidenceParams,
) -> Result<EvidenceCard, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let Some(card) = load_card(conn, &project_id, params.id.trim())? else {
        return Err(CoreError::not_found("evidence card not found"));
    };
    let note = params.note.unwrap_or(card.note).trim().to_string();
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "note must be at most {MAX_NOTE_CHARS} characters"
        )));
    }
    let tags = normalize_tags(params.tags.or(Some(card.tags)))?;
    let tags_json = serde_json::to_string(&tags)
        .map_err(|err| CoreError::internal(format!("cannot encode tags: {err}")))?;
    conn.execute(
        "UPDATE evidence_cards SET note=?3, tags_json=?4, updated_at=?5 WHERE project_id=?1 AND id=?2",
        params![project_id, card.id, note, tags_json, now_iso8601()],
    )
    .map_err(|err| CoreError::storage(format!("cannot update evidence card: {err}")))?;
    load_card(conn, &project_id, &card.id)?
        .ok_or_else(|| CoreError::internal("evidence card disappeared after update".to_string()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteEvidenceParams {
    pub project_id: String,
    pub id: String,
}

pub fn delete_evidence(
    conn: &Connection,
    params: DeleteEvidenceParams,
) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let changed = conn
        .execute(
            "DELETE FROM evidence_cards WHERE project_id=?1 AND id=?2",
            params![project_id, params.id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete evidence card: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found("evidence card not found"));
    }
    Ok(json!({ "deleted": true }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdParams {
    pub project_id: String,
    pub id: String,
}

pub fn revalidate_evidence(conn: &Connection, params: IdParams) -> Result<EvidenceCard, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let Some(card) = load_card(conn, &project_id, params.id.trim())? else {
        return Err(CoreError::not_found("evidence card not found"));
    };
    let passage_text: Option<String> = conn
        .query_row(
            "SELECT text FROM passages WHERE id=?1",
            [&card.passage_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read evidence passage: {err}")))?;
    let active = passage_text
        .as_deref()
        .map(|text| text.contains(&card.quote))
        .unwrap_or(false);
    let status = if active { "active" } else { "stale" };
    conn.execute(
        "UPDATE evidence_cards SET status=?2, updated_at=?3 WHERE project_id=?1 AND id=?4",
        params![project_id, status, now_iso8601(), card.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot revalidate evidence card: {err}")))?;
    load_card(conn, &project_id, &card.id)?.ok_or_else(|| {
        CoreError::internal("evidence card disappeared after revalidation".to_string())
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimLink {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub block_index: i64,
    pub claim_text: String,
    pub claim_hash: String,
    pub passage_id: String,
    pub evidence_card_id: Option<String>,
    pub relation: String,
    pub score: f64,
    pub model_id: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

fn claim_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClaimLink> {
    Ok(ClaimLink {
        id: row.get(0)?,
        project_id: row.get(1)?,
        draft_id: row.get(2)?,
        section_key: row.get(3)?,
        block_index: row.get(4)?,
        claim_text: row.get(5)?,
        claim_hash: row.get(6)?,
        passage_id: row.get(7)?,
        evidence_card_id: row.get(8)?,
        relation: row.get(9)?,
        score: row.get(10)?,
        model_id: row.get(11)?,
        status: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

const SELECT_CLAIM: &str = "SELECT id, project_id, draft_id, section_key, block_index, claim_text, claim_hash, passage_id, evidence_card_id, relation, score, model_id, status, created_at, updated_at FROM claim_links";

fn load_claim(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<ClaimLink>, CoreError> {
    conn.query_row(
        &format!("{SELECT_CLAIM} WHERE project_id=?1 AND id=?2"),
        params![project_id, id],
        claim_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read claim link: {err}")))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateClaimParams {
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub block_index: i64,
    pub claim_text: String,
    pub passage_id: String,
    #[serde(default)]
    pub evidence_card_id: Option<String>,
    #[serde(default)]
    pub relation: Option<String>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub model_id: Option<String>,
}

fn find_block<'a>(
    draft: &'a drafts::DraftDocument,
    section_key: &str,
    block_index: i64,
) -> Result<&'a str, CoreError> {
    let section = draft
        .sections
        .iter()
        .find(|section| section.key == section_key)
        .ok_or_else(|| CoreError::not_found("section not found in this draft"))?;
    let blocks: Vec<&str> = section.content.split("\n\n").map(str::trim).collect();
    if block_index < 0 || block_index as usize >= blocks.len() {
        return Err(CoreError::invalid_params(
            "blockIndex is outside this section",
        ));
    }
    Ok(blocks[block_index as usize])
}

pub fn create_claim(conn: &Connection, params: CreateClaimParams) -> Result<ClaimLink, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = params.draft_id.trim();
    if draft_id.is_empty() {
        return Err(CoreError::invalid_params("draftId is required"));
    }
    let claim_text = params.claim_text.trim().to_string();
    if claim_text.is_empty() || claim_text.chars().count() > MAX_CLAIM_CHARS {
        return Err(CoreError::invalid_params(format!(
            "claimText must be 1..={MAX_CLAIM_CHARS} characters"
        )));
    }
    let relation = params.relation.as_deref().unwrap_or("mention").trim();
    if !["support", "contradict", "mention"].contains(&relation) {
        return Err(CoreError::invalid_params(
            "relation must be support, contradict or mention",
        ));
    }
    let score = params.score.unwrap_or(0.0);
    if !score.is_finite() || !(0.0..=1.0).contains(&score) {
        return Err(CoreError::invalid_params("score must be between 0 and 1"));
    }
    let model_id = params.model_id.unwrap_or_default().trim().to_string();
    if model_id.chars().count() > MAX_MODEL_ID_CHARS {
        return Err(CoreError::invalid_params("modelId is too long"));
    }
    let draft = drafts::get_draft(conn, &project_id, Some(draft_id))?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let section_key = params.section_key.trim().to_string();
    let block = find_block(&draft, &section_key, params.block_index)?;
    if !block.contains(&claim_text) {
        return Err(CoreError::invalid_params(
            "claimText must anchor to text in the selected block",
        ));
    }
    let passage_id = params.passage_id.trim();
    let passage_exists: i64 = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM passages WHERE id=?1 AND project_id=?2)",
            params![passage_id, project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot read claim passage: {err}")))?;
    if passage_exists == 0 {
        return Err(CoreError::not_found("passage not found in this project"));
    }
    let evidence_card_id = params
        .evidence_card_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if let Some(card_id) = evidence_card_id {
        let card = load_card(conn, &project_id, card_id)?
            .ok_or_else(|| CoreError::not_found("evidence card not found in this project"))?;
        if card.passage_id != passage_id {
            return Err(CoreError::invalid_params(
                "evidenceCardId does not belong to passageId",
            ));
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    conn.execute(
        "INSERT INTO claim_links(id, project_id, draft_id, section_key, block_index, claim_text, claim_hash, passage_id, evidence_card_id, relation, score, model_id, status, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,'proposed',?13,?13)",
        params![id, project_id, draft.id, section_key, params.block_index, claim_text, sha256_hex(&claim_text), passage_id, evidence_card_id, relation, score, model_id, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert claim link: {err}")))?;
    load_claim(conn, &project_id, &id)?
        .ok_or_else(|| CoreError::internal("claim link disappeared after insert".to_string()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListClaimsParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

pub fn list_claims(conn: &Connection, params: ListClaimsParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let status = params
        .status
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let limit = params.limit.unwrap_or(200).clamp(1, 500);
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_CLAIM} WHERE project_id=?1 AND (?2 IS NULL OR draft_id=?2) AND (?3 IS NULL OR status=?3)
             ORDER BY created_at DESC, id DESC LIMIT ?4"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list claims: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft_id, status, limit], claim_from_row)
        .map_err(|err| CoreError::storage(format!("cannot list claims: {err}")))?;
    let claims: Vec<ClaimLink> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read claim row: {err}")))?;
    Ok(json!({ "claims": claims }))
}

/// Every claim link anchored to one draft, oldest first. Used by `review.run` so the review
/// reflects all proposals, rejections and stale anchors, not only a limited page.
pub fn claims_for_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<Vec<ClaimLink>, CoreError> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_CLAIM} WHERE project_id=?1 AND draft_id=?2 ORDER BY created_at ASC, id ASC"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list claims: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft_id], claim_from_row)
        .map_err(|err| CoreError::storage(format!("cannot list claims: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read claim row: {err}")))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecideClaimParams {
    pub project_id: String,
    pub id: String,
    pub decision: String,
}

pub fn decide_claim(conn: &Connection, params: DecideClaimParams) -> Result<ClaimLink, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let decision = params.decision.trim();
    if decision != "accept" && decision != "reject" {
        return Err(CoreError::invalid_params(
            "decision must be accept or reject",
        ));
    }
    let Some(mut link) = load_claim(conn, &project_id, params.id.trim())? else {
        return Err(CoreError::not_found("claim link not found in this project"));
    };
    if link.status != "proposed" {
        return Err(CoreError::invalid_params(format!(
            "claim link is already {}",
            link.status
        )));
    }
    let now = now_iso8601();
    if decision == "reject" {
        conn.execute(
            "UPDATE claim_links SET status='rejected', updated_at=?3 WHERE project_id=?1 AND id=?2",
            params![project_id, link.id, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot reject claim link: {err}")))?;
        link.status = "rejected".to_string();
        link.updated_at = now;
        return Ok(link);
    }
    let draft = drafts::get_draft(conn, &project_id, Some(&link.draft_id))?
        .ok_or_else(|| CoreError::not_found("draft not found for this claim link"))?;
    let block = find_block(&draft, &link.section_key, link.block_index)?;
    let claim = link.claim_text.trim();
    let stale =
        !block.contains(claim) || block.trim() != block || sha256_hex(claim) != link.claim_hash;
    let status = if stale { "stale" } else { "accepted" };
    conn.execute(
        "UPDATE claim_links SET status=?3, updated_at=?4 WHERE project_id=?1 AND id=?2",
        params![project_id, link.id, status, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot update claim link: {err}")))?;
    link.status = status.to_string();
    link.updated_at = now;
    Ok(link)
}

/// `evidence.summary` params.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryParams {
    pub project_id: String,
}

/// Project-level evidence ledger counters (0.25).
pub fn summary(conn: &Connection, params: SummaryParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let cards = cards_for_project(conn, &project_id)?;
    let total = cards.len() as i64;
    let mut active = 0i64;
    let mut stale = 0i64;
    let mut by_status: HashMap<String, i64> = HashMap::new();
    let mut by_source: HashMap<String, i64> = HashMap::new();
    let mut by_paper: HashMap<String, (String, i64, i64, i64)> = HashMap::new();
    for card in &cards {
        match card.status.as_str() {
            "active" => active += 1,
            "stale" => stale += 1,
            _ => {}
        }
        *by_status.entry(card.status.clone()).or_insert(0) += 1;
        let source_type = card
            .source_type
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        *by_source.entry(source_type).or_insert(0) += 1;
        let entry = by_paper
            .entry(card.paper_id.clone())
            .or_insert((String::new(), 0, 0, 0));
        if entry.0.is_empty() {
            entry.0 = card.paper_title.clone();
        }
        entry.1 += 1;
        if card.status == "active" {
            entry.2 += 1;
        }
        if card.status == "stale" {
            entry.3 += 1;
        }
    }
    let mut statuses: Vec<String> = by_status.keys().cloned().collect();
    statuses.sort();
    let by_status_json: Vec<Value> = statuses
        .into_iter()
        .map(|status| {
            let count = by_status.get(&status).copied().unwrap_or(0);
            json!({ "status": status, "count": count })
        })
        .collect();
    let mut source_types: Vec<String> = by_source.keys().cloned().collect();
    source_types.sort();
    let by_source_json: Vec<Value> = source_types
        .into_iter()
        .map(|source_type| {
            let count = by_source.get(&source_type).copied().unwrap_or(0);
            json!({ "sourceType": source_type, "count": count })
        })
        .collect();
    let mut paper_ids: Vec<String> = by_paper.keys().cloned().collect();
    paper_ids.sort();
    let by_paper_json: Vec<Value> = paper_ids
        .into_iter()
        .map(|paper_id| {
            let (title, paper_total, paper_active, paper_stale) =
                by_paper.get(&paper_id).cloned().unwrap_or_default();
            json!({
                "paperId": paper_id,
                "paperTitle": title,
                "total": paper_total,
                "active": paper_active,
                "stale": paper_stale,
            })
        })
        .collect();
    Ok(json!({
        "schema": "sciark-evidence@1",
        "total": total,
        "active": active,
        "stale": stale,
        "byStatus": by_status_json,
        "bySourceType": by_source_json,
        "byPaper": by_paper_json,
    }))
}

/// `evidence.revalidateAll`: re-check every card in the project against its passage.
pub fn revalidate_all(conn: &Connection, params: SummaryParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let cards = cards_for_project(conn, &project_id)?;
    let now = now_iso8601();
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin evidence revalidation: {err}")))?;
    let mut items = Vec::with_capacity(cards.len());
    let mut active = 0i64;
    let mut stale = 0i64;
    for card in &cards {
        let passage_text: Option<String> = tx
            .query_row(
                "SELECT text FROM passages WHERE id=?1",
                [&card.passage_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot read evidence passage: {err}")))?;
        let passage_exists = passage_text.is_some();
        let quote_found = passage_text
            .as_deref()
            .map(|text| text.contains(&card.quote))
            .unwrap_or(false);
        let after_status = if quote_found { "active" } else { "stale" };
        let reason = if quote_found {
            "quote_still_matches"
        } else if passage_exists {
            "quote_not_found"
        } else {
            "passage_missing"
        };
        tx.execute(
            "UPDATE evidence_cards SET status=?2, updated_at=?3 WHERE project_id=?1 AND id=?4",
            params![project_id, after_status, now, card.id],
        )
        .map_err(|err| CoreError::storage(format!("cannot revalidate evidence card: {err}")))?;
        if after_status == "active" {
            active += 1;
        } else {
            stale += 1;
        }
        items.push(json!({
            "id": card.id,
            "paperId": card.paper_id,
            "beforeStatus": card.status,
            "afterStatus": after_status,
            "reason": reason,
        }));
    }
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit evidence revalidation: {err}")))?;
    Ok(json!({
        "revalidated": items.len() as i64,
        "active": active,
        "stale": stale,
        "items": items,
    }))
}

/// `evidence.diff`: explain whether a card's quote still appears in its passage.
pub fn diff(conn: &Connection, params: IdParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let Some(card) = load_card(conn, &project_id, params.id.trim())? else {
        return Err(CoreError::not_found("evidence card not found"));
    };
    let passage: Option<(String, String)> = conn
        .query_row(
            "SELECT text, text_hash FROM passages WHERE id=?1 AND project_id=?2",
            params![card.passage_id, project_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read evidence passage: {err}")))?;
    let (passage_exists, quote_found, current_passage_hash, current_snippet) = match passage {
        Some((text, hash)) => {
            let found = text.contains(&card.quote);
            let snippet: String = text.chars().take(200).collect();
            (true, found, Some(hash), Some(snippet))
        }
        None => (false, false, None, None),
    };
    let (reason, message) = if !passage_exists {
        (
            "passage_missing",
            "the passage this quote was anchored to no longer exists; re-extract or re-link the card",
        )
    } else if quote_found {
        if card.status == "active" {
            (
                "exact_match",
                "quote still appears verbatim in the current passage",
            )
        } else {
            (
                "exact_match",
                "quote matches the current passage again; the card is marked stale and can be revalidated",
            )
        }
    } else if card.status == "active" {
        (
            "quote_mismatch",
            "card is marked active but the quote no longer appears in the current passage; revalidate or re-extract",
        )
    } else {
        (
            "passage_changed",
            "quote no longer appears in the current passage; re-extract or revalidate",
        )
    };
    let mut explanation = json!({
        "status": card.status,
        "reason": reason,
        "quoteFound": quote_found,
        "passageExists": passage_exists,
        "beforeQuoteHash": card.quote_hash,
        "message": message,
    });
    if let (Some(object), Some(hash)) = (explanation.as_object_mut(), current_passage_hash) {
        object.insert("currentPassageHash".to_string(), json!(hash));
    }
    if let (Some(object), Some(snippet)) = (explanation.as_object_mut(), current_snippet) {
        object.insert("currentSnippet".to_string(), json!(snippet));
    }
    Ok(json!({ "card": card, "explanation": explanation }))
}
