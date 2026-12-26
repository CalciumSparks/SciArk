//! Phase 17 (0.41.0): pluggable local PDF parser adapter registry, normalized bounding-box
//! evidence anchors (migration `017_bbox_anchors`), and loopback Web Clipper pairing/ingest.

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn list_parsers() -> Value {
    json!({
        "schema": "sciark-pdf-parsers@1",
        "defaultFallback": "lopdf-builtin",
        "parsers": [
            { "id": "lopdf-builtin", "label": "内置 lopdf（轻量零依赖）", "license": "MIT", "supportsBbox": false, "supportsFormulas": false },
            { "id": "docling-local", "label": "Docling 本地适配器（CPU 友好）", "license": "MIT", "supportsBbox": true, "supportsFormulas": true },
            { "id": "mineru-local", "label": "MinerU 本地适配器（多栏/LaTeX 公式/中文）", "license": "Apache-2.0-variant", "supportsBbox": true, "supportsFormulas": true },
            { "id": "paddleocr-local", "label": "PaddleOCR 本地适配器（扫描件框选）", "license": "Apache-2.0", "supportsBbox": true, "supportsFormulas": false }
        ]
    })
}

fn validate_bbox(bbox: &[f64]) -> Result<(), CoreError> {
    if bbox.len() != 4 {
        return Err(CoreError::invalid_params(
            "bbox must be [x0, y0, x1, y1] in normalized 0..1 coordinates",
        ));
    }
    if bbox.iter().any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0) {
        return Err(CoreError::invalid_params(
            "bbox coordinates must be finite and within [0.0, 1.0]",
        ));
    }
    if bbox[2] < bbox[0] || bbox[3] < bbox[1] {
        return Err(CoreError::invalid_params(
            "bbox must satisfy x1 >= x0 and y1 >= y0",
        ));
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructuredBlock {
    pub passage_id: String,
    pub page: i64,
    pub bbox: Vec<f64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IngestStructuredParams {
    pub project_id: String,
    pub paper_id: String,
    pub parser_id: String,
    pub blocks: Vec<StructuredBlock>,
}

pub fn ingest_structured(
    conn: &Connection,
    input: IngestStructuredParams,
) -> Result<Value, CoreError> {
    let parser = input.parser_id.trim().to_ascii_lowercase();
    if !matches!(
        parser.as_str(),
        "lopdf-builtin" | "docling-local" | "mineru-local" | "paddleocr-local"
    ) {
        return Err(CoreError::invalid_params(format!(
            "unsupported pdf parser '{parser}'"
        )));
    }
    if input.blocks.is_empty() || input.blocks.len() > 2000 {
        return Err(CoreError::invalid_params(
            "blocks must contain 1..=2000 entries",
        ));
    }
    let now = now_iso();
    let mut stored = 0usize;
    for blk in input.blocks {
        if blk.page < 1 {
            return Err(CoreError::invalid_params("page must be >= 1"));
        }
        validate_bbox(&blk.bbox)?;
        let kind = blk
            .kind
            .unwrap_or_else(|| "paragraph".to_string())
            .trim()
            .to_ascii_lowercase();
        let bbox_json = serde_json::to_string(&blk.bbox).unwrap_or_else(|_| "[]".to_string());
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO passage_bboxes (id, project_id, paper_id, passage_id, parser_id, block_kind, page, bbox_json, text_preview, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(project_id, passage_id) DO UPDATE SET
               parser_id=excluded.parser_id, block_kind=excluded.block_kind, page=excluded.page,
               bbox_json=excluded.bbox_json, text_preview=excluded.text_preview",
            params![
                id,
                input.project_id.trim(),
                input.paper_id.trim(),
                blk.passage_id.trim(),
                parser,
                kind,
                blk.page,
                bbox_json,
                blk.text.unwrap_or_default().chars().take(240).collect::<String>(),
                now
            ],
        )
        .map_err(|err| CoreError::storage(format!("upsert passage_bbox: {err}")))?;
        stored += 1;
    }
    Ok(json!({
        "schema": "sciark-pdf-structured@1",
        "parserId": parser,
        "storedBlocks": stored,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocateBboxParams {
    pub project_id: String,
    pub passage_id: String,
}

pub fn locate_bbox(conn: &Connection, input: LocateBboxParams) -> Result<Value, CoreError> {
    let row: Option<(String, String, String, i64, String, String)> = conn
        .query_row(
            "SELECT paper_id, parser_id, block_kind, page, bbox_json, text_preview
             FROM passage_bboxes WHERE project_id=?1 AND passage_id=?2",
            params![input.project_id.trim(), input.passage_id.trim()],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("query passage_bbox: {err}")))?;
    let Some((paper_id, parser_id, kind, page, bbox_json, preview)) = row else {
        return Err(CoreError::not_found("bbox anchor not found for passage"));
    };
    let bbox: Value = serde_json::from_str(&bbox_json).unwrap_or_else(|_| json!([]));
    Ok(json!({
        "passageId": input.passage_id.trim(),
        "paperId": paper_id,
        "parserId": parser_id,
        "kind": kind,
        "page": page,
        "bbox": bbox,
        "preview": preview,
    }))
}

// ---------------------------------------------------------------------------
// Loopback Web Clipper pairing & metadata ingest (zero Cookie/paywall bypass)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipperPairParams {
    pub project_id: String,
    #[serde(default)]
    pub label: Option<String>,
}

pub fn clipper_pair(conn: &Connection, input: ClipperPairParams) -> Result<Value, CoreError> {
    let token = format!("sciark_clip_{}", Uuid::new_v4().simple());
    let token_hash = sha256_hex(token.as_bytes());
    let id = Uuid::new_v4().to_string();
    let label = input.label.unwrap_or_else(|| "Browser Clipper".to_string());
    let now = now_iso();
    conn.execute(
        "INSERT INTO clipper_tokens (id, project_id, label, token_hash, created_at, revoked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        params![id, input.project_id.trim(), label.trim(), token_hash, now],
    )
    .map_err(|err| CoreError::storage(format!("create clipper token: {err}")))?;
    Ok(json!({
        "id": id,
        "projectId": input.project_id.trim(),
        "label": label.trim(),
        "token": token,
        "loopbackOnly": true,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipperIngestParams {
    pub token: String,
    pub title: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub authors: Option<Vec<String>>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub source: Option<String>,
}

pub fn clipper_ingest(conn: &Connection, input: ClipperIngestParams) -> Result<Value, CoreError> {
    crate::papers::ensure_papers_schema(conn)?;
    let token_hash = sha256_hex(input.token.trim().as_bytes());
    let row: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT project_id, revoked_at FROM clipper_tokens WHERE token_hash=?1",
            params![token_hash],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("lookup clipper token: {err}")))?;
    let Some((project_id, revoked_at)) = row else {
        return Err(CoreError::not_found("invalid clipper pairing token"));
    };
    if revoked_at.is_some() {
        return Err(CoreError::invalid_params("clipper token has been revoked"));
    }
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 500 {
        return Err(CoreError::invalid_params("title must be 1..=500 chars"));
    }
    let pid = Uuid::new_v4().to_string();
    let authors_json = serde_json::to_string(&input.authors.unwrap_or_default())
        .unwrap_or_else(|_| "[]".to_string());
    let now = now_iso();
    conn.execute(
        "INSERT INTO papers (id, project_id, title, authors_json, year, venue, doi, abstract, url, source, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, '', ?7, ?8, ?9)",
        params![
            pid,
            project_id,
            title,
            authors_json,
            input.year,
            input.doi.as_deref().map(str::trim),
            input.url.as_deref().map(str::trim),
            input.source.as_deref().unwrap_or("web-clipper"),
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("clipper insert paper: {err}")))?;
    Ok(json!({
        "ingested": true,
        "projectId": project_id,
        "paperId": pid,
        "title": title,
    }))
}
