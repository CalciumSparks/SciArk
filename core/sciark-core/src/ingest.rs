//! Phase 2 knowledge archive: document materials, extraction and snapshots.
//!
//! Materials are read-only copies of user documents (PDF, DOCX, Markdown, plain text)
//! or bibliography imports (BibTeX, RIS) stored per project. Extraction is deterministic
//! and honest: scanned PDFs and empty documents are reported as `needs_manual` instead
//! of faking recognised text, and OCR is explicitly unavailable in this version.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::error::CoreError;
use crate::evidence;
use crate::literature::normalize_doi;
use crate::papers::{self, ImportPdfParams, ImportRisParams, PaperRecord};
use crate::paths::display_path;
use crate::store::now_iso8601;

/// Schema tag for material capabilities and records.
pub const INGEST_SCHEMA: &str = "sciark-ingest@1";
/// Parser version recorded on materials and snapshots.
pub const PARSER_VERSION: &str = "sciark-ingest@1";
/// Maximum accepted material / attachment file size (50 MiB).
pub const MAX_MATERIAL_BYTES: usize = 50 * 1024 * 1024;
/// Maximum accepted extracted text length in characters (2,000,000).
pub const MAX_MATERIAL_TEXT_CHARS: usize = 2_000_000;
/// Maximum note body length in characters.
pub const MAX_NOTE_BODY_CHARS: usize = 200_000;
/// Passage chunk size used for snapshots/diffs.
pub const PASSAGE_CHARS: usize = 1400;

const MATERIAL_KINDS: &[&str] = &["pdf", "docx", "md", "txt", "bibtex", "ris"];
const MAX_ERROR_MESSAGE_CHARS: usize = 400;
const MAX_TITLE_CHARS: usize = 400;
const MAX_SOURCE_CHARS: usize = 80;
const MAX_AUTHORS: usize = 100;
const MAX_AUTHOR_CHARS: usize = 200;
const SNIPPET_CHARS: usize = 160;
const PREVIEW_CHARS: usize = 400;
const MAX_DOCX_XML_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Normalize CRLF/CR line endings and trim surrounding whitespace.
pub(crate) fn normalize_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string()
}

/// Truncate to at most `max` characters (never splitting a UTF-8 code point).
pub(crate) fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max).collect()
    }
}

fn clamp_error_message(text: &str) -> String {
    truncate_chars(text, MAX_ERROR_MESSAGE_CHARS)
}

/// MIME type by known file extension. Unknown extensions return `""`.
pub(crate) fn mime_for_extension(ext: &str) -> &'static str {
    match ext
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "md" | "markdown" => "text/markdown",
        "txt" => "text/plain",
        "bib" | "bibtex" => "application/x-bibtex",
        "ris" => "application/x-research-info-systems",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "csv" => "text/csv",
        _ => "",
    }
}

fn mime_for_kind(kind: &str) -> &'static str {
    match kind {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "md" => "text/markdown",
        "txt" => "text/plain",
        "bibtex" => "application/x-bibtex",
        "ris" => "application/x-research-info-systems",
        _ => "",
    }
}

fn extension_for_kind(kind: &str) -> &'static str {
    match kind {
        "pdf" => "pdf",
        "docx" => "docx",
        "md" => "md",
        "txt" => "txt",
        "bibtex" => "bib",
        "ris" => "ris",
        _ => "bin",
    }
}

fn path_file_name(path: &Path) -> Option<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

fn path_file_stem(path: &Path) -> Option<String> {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty())
        .map(str::to_string)
}

/// Resolve one paper by normalized DOI/title or create it, returning `(paperId, created)`.
///
/// Existing rows are reused untouched (title, authors, abstract are never overwritten).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_or_create_paper(
    conn: &Connection,
    project_id: &str,
    title: &str,
    authors: &[String],
    year: Option<i64>,
    doi: Option<&str>,
    source: &str,
    abstract_text: &str,
) -> Result<(String, bool), CoreError> {
    papers::ensure_papers_schema(conn)?;
    let title = title.trim();
    let title = if title.is_empty() {
        "未命名材料"
    } else {
        title
    };
    let doi = doi.and_then(normalize_doi);
    if let Some((paper_id, _)) =
        papers::find_duplicate_paper(conn, project_id, doi.as_deref(), title)?
    {
        return Ok((paper_id, false));
    }
    let record = papers::normalize_record(&PaperRecord {
        title: title.to_string(),
        authors: authors.to_vec(),
        year,
        venue: String::new(),
        doi,
        abstract_text: abstract_text.trim().to_string(),
        url: None,
        source: Some(source.to_string()),
    });
    let paper_id = papers::insert_import_paper(conn, project_id, &record)?;
    Ok((paper_id, true))
}

/// Validate `projectId` for material RPCs.
pub(crate) fn validate_project_id(project_id: &str) -> Result<String, CoreError> {
    crate::drafts::validate_project_id(project_id)
}

fn canonical_prefix_matches(path: &Path, root: &Path) -> bool {
    let (Ok(path), Ok(root)) = (path.canonicalize(), root.canonicalize()) else {
        return false;
    };
    path.starts_with(root)
}

/// Remove a stored file only when it lives under the project's own materials directory
/// or the shared attachments directory. User source paths are never touched.
pub(crate) fn remove_owned_file(stored_path: &str, project_dir: &Path, data_dir: &Path) -> bool {
    let stored_path = stored_path.trim();
    if stored_path.is_empty() {
        return false;
    }
    let path = PathBuf::from(stored_path);
    let path = if path.is_absolute() {
        path
    } else {
        match papers::absolute_data_dir(data_dir) {
            Ok(base) => base.join(path),
            Err(_) => return false,
        }
    };
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(_) => return false,
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return false;
    }
    let in_project = canonical_prefix_matches(&path, &project_dir.join("materials"));
    let attachments = papers::absolute_data_dir(data_dir)
        .map(|base| base.join("attachments"))
        .unwrap_or_else(|_| PathBuf::from("attachments"));
    let in_attachments = canonical_prefix_matches(&path, &attachments);
    if in_project || in_attachments {
        fs::remove_file(&path).is_ok()
    } else {
        false
    }
}

// ---------------------------------------------------------------------------
// Materials
// ---------------------------------------------------------------------------

/// Material wire shape (`MaterialSummary`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialSummary {
    pub id: String,
    pub project_id: String,
    pub paper_id: String,
    pub kind: String,
    pub file_name: String,
    pub mime: String,
    pub source: String,
    pub stored_path: String,
    pub sha256: String,
    pub bytes: i64,
    pub parser_version: String,
    pub status: String,
    pub error_code: String,
    pub error_message: String,
    pub page_count: i64,
    pub char_count: i64,
    pub ingested_at: String,
    pub updated_at: String,
}

const MATERIAL_COLUMNS: &str =
    "id, project_id, paper_id, kind, file_name, mime, source, stored_path, \
     sha256, bytes, parser_version, status, error_code, error_message, page_count, char_count, \
     ingested_at, updated_at";

fn material_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MaterialSummary> {
    Ok(MaterialSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        paper_id: row.get(2)?,
        kind: row.get(3)?,
        file_name: row.get(4)?,
        mime: row.get(5)?,
        source: row.get(6)?,
        stored_path: row.get(7)?,
        sha256: row.get(8)?,
        bytes: row.get(9)?,
        parser_version: row.get(10)?,
        status: row.get(11)?,
        error_code: row.get(12)?,
        error_message: row.get(13)?,
        page_count: row.get(14)?,
        char_count: row.get(15)?,
        ingested_at: row.get(16)?,
        updated_at: row.get(17)?,
    })
}

fn load_material(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<MaterialSummary>, CoreError> {
    conn.query_row(
        &format!("SELECT {MATERIAL_COLUMNS} FROM materials WHERE project_id=?1 AND id=?2"),
        params![project_id, id],
        material_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read material: {err}")))
}

fn require_material(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<MaterialSummary, CoreError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    load_material(conn, project_id, id)?
        .ok_or_else(|| CoreError::not_found(format!("material not found in this project: {id}")))
}

/// `materials.capabilities` — static, no database access.
pub fn capabilities() -> Value {
    json!({
        "schema": INGEST_SCHEMA,
        "parserVersion": PARSER_VERSION,
        "formats": [
            { "id": "pdf", "label": "PDF", "input": "sourcePath", "extractsText": true },
            { "id": "docx", "label": "DOCX", "input": "sourcePath", "extractsText": true },
            { "id": "md", "label": "Markdown", "input": "sourcePathOrText", "extractsText": true },
            { "id": "txt", "label": "纯文本", "input": "sourcePathOrText", "extractsText": true },
            { "id": "bibtex", "label": "BibTeX", "input": "sourcePathOrText", "extractsText": false },
            { "id": "ris", "label": "RIS", "input": "sourcePathOrText", "extractsText": false }
        ],
        "ocr": {
            "available": false,
            "note": "当前版本不内置 OCR：扫描版 PDF 不会伪造识别成功；可先人工复制文字或安装外部 OCR 后导入 TXT。"
        },
        "limits": {
            "maxBytes": MAX_MATERIAL_BYTES,
            "maxTextChars": MAX_MATERIAL_TEXT_CHARS
        },
        "passageChars": PASSAGE_CHARS
    })
}

/// `materials.import` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMaterialParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub ocr: bool,
}

/// `materials.list` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMaterialsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `materials.get` / `materials.read` / `materials.delete` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialIdParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub id: String,
}

/// `materials.snapshots` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub material_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `materials.snapshot` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub material_id: String,
}

/// `materials.diff` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub material_id: String,
    #[serde(default)]
    pub from_snapshot_id: Option<String>,
    #[serde(default)]
    pub to_snapshot_id: Option<String>,
}

/// One passage fingerprint stored in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPassage {
    pub ordinal: i64,
    pub text_hash: String,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub snippet: String,
}

/// Snapshot metadata exposed on the wire.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialSnapshotMeta {
    pub id: String,
    pub project_id: String,
    pub material_id: String,
    pub captured_at: String,
    pub source: String,
    pub sha256: String,
    pub parser_version: String,
    pub content_hash: String,
    pub passage_count: i64,
}

fn build_snapshot_passages(text: &str) -> Vec<SnapshotPassage> {
    evidence::material_chunks(text)
        .into_iter()
        .enumerate()
        .map(|(index, (page, chunk, hash))| SnapshotPassage {
            ordinal: index as i64,
            text_hash: hash,
            page,
            snippet: truncate_chars(&chunk, SNIPPET_CHARS),
        })
        .collect()
}

fn insert_snapshot(
    conn: &Connection,
    project_id: &str,
    material: &MaterialSummary,
    text: &str,
    source: &str,
) -> Result<MaterialSnapshotMeta, CoreError> {
    let normalized = normalize_text(text);
    let content_hash = sha256_bytes(normalized.as_bytes());
    let passages = build_snapshot_passages(&normalized);
    let passages_json = serde_json::to_string(&passages)
        .map_err(|err| CoreError::internal(format!("cannot encode snapshot passages: {err}")))?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    conn.execute(
        "INSERT INTO material_snapshots(id, project_id, material_id, captured_at, source, sha256, \
         parser_version, content_hash, passage_count, passages_json) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            project_id,
            material.id,
            now,
            source,
            material.sha256,
            PARSER_VERSION,
            content_hash,
            passages.len() as i64,
            passages_json,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert material snapshot: {err}")))?;
    Ok(MaterialSnapshotMeta {
        id,
        project_id: project_id.to_string(),
        material_id: material.id.clone(),
        captured_at: now,
        source: source.to_string(),
        sha256: material.sha256.clone(),
        parser_version: PARSER_VERSION.to_string(),
        content_hash,
        passage_count: passages.len() as i64,
    })
}

const SNAPSHOT_META_COLUMNS: &str =
    "id, project_id, material_id, captured_at, source, sha256, parser_version, content_hash, passage_count";

fn snapshot_meta_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MaterialSnapshotMeta> {
    Ok(MaterialSnapshotMeta {
        id: row.get(0)?,
        project_id: row.get(1)?,
        material_id: row.get(2)?,
        captured_at: row.get(3)?,
        source: row.get(4)?,
        sha256: row.get(5)?,
        parser_version: row.get(6)?,
        content_hash: row.get(7)?,
        passage_count: row.get(8)?,
    })
}

fn material_text(
    conn: &Connection,
    project_id: &str,
    material_id: &str,
) -> Result<String, CoreError> {
    let text: Option<String> = conn
        .query_row(
            "SELECT text FROM material_texts WHERE project_id=?1 AND material_id=?2",
            params![project_id, material_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read material text: {err}")))?;
    Ok(text.unwrap_or_default())
}

pub(crate) struct ResolvedInput {
    pub kind: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub doi: Option<String>,
    pub source: String,
    pub file_name: String,
    pub source_path: Option<PathBuf>,
    pub raw_bytes: Vec<u8>,
    pub sha256: String,
    pub text: String,
}

fn validate_authors(authors: &[String]) -> Result<Vec<String>, CoreError> {
    if authors.len() > MAX_AUTHORS {
        return Err(CoreError::invalid_params(format!(
            "params.authors may contain at most {MAX_AUTHORS} entries"
        )));
    }
    let mut out = Vec::new();
    for (index, author) in authors.iter().enumerate() {
        let author = author.trim();
        if author.is_empty() {
            continue;
        }
        if author.chars().count() > MAX_AUTHOR_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.authors[{index}] must be at most {MAX_AUTHOR_CHARS} characters"
            )));
        }
        out.push(author.to_string());
    }
    Ok(out)
}

fn read_source_file(
    raw_path: &str,
    required_extension: Option<&str>,
) -> Result<(PathBuf, Vec<u8>), CoreError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(CoreError::invalid_params(
            "params.sourcePath must be a non-empty string",
        ));
    }
    let path = PathBuf::from(trimmed);
    if let Some(extension) = required_extension {
        let matches = path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case(extension));
        if !matches {
            return Err(CoreError::invalid_params(format!(
                "params.sourcePath must point to a .{extension} file"
            )));
        }
    }
    let metadata = fs::metadata(&path).map_err(|err| {
        CoreError::invalid_params(format!("params.sourcePath must be a readable file: {err}"))
    })?;
    if !metadata.is_file() {
        return Err(CoreError::invalid_params(
            "params.sourcePath must point to a regular file",
        ));
    }
    let size = metadata.len();
    if size > MAX_MATERIAL_BYTES as u64 {
        return Err(CoreError::invalid_params(format!(
            "params.sourcePath exceeds the {} MiB limit",
            MAX_MATERIAL_BYTES / (1024 * 1024)
        )));
    }
    let bytes = fs::read(&path).map_err(|err| {
        CoreError::invalid_params(format!("params.sourcePath must be a readable file: {err}"))
    })?;
    if bytes.len() > MAX_MATERIAL_BYTES {
        return Err(CoreError::invalid_params(format!(
            "params.sourcePath exceeds the {} MiB limit",
            MAX_MATERIAL_BYTES / (1024 * 1024)
        )));
    }
    Ok((path, bytes))
}

/// Validate the common import fields and resolve the raw input bytes/text.
fn resolve_input(params: &ImportMaterialParams) -> Result<ResolvedInput, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let _ = project_id;
    let kind = params.format.trim().to_ascii_lowercase();
    if !MATERIAL_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(
            "params.format must be one of pdf, docx, md, txt, bibtex, ris",
        ));
    }
    let authors = validate_authors(&params.authors)?;
    if let Some(year) = params.year {
        if !(0..=3000).contains(&year) {
            return Err(CoreError::invalid_params(
                "params.year must be between 0 and 3000",
            ));
        }
    }
    let source_path_raw = params
        .source_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let provided_file_name = params
        .file_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let provided_title = params
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(title) = provided_title {
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.title must be at most {MAX_TITLE_CHARS} characters"
            )));
        }
    }
    let source = params
        .source
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&kind)
        .to_string();
    if source.chars().count() > MAX_SOURCE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.source must be at most {MAX_SOURCE_CHARS} characters"
        )));
    }

    let (source_path, raw_bytes, text, fallback_file_stem) = if kind == "pdf" || kind == "docx" {
        let required = if kind == "pdf" { "pdf" } else { "docx" };
        let raw_path = source_path_raw.ok_or_else(|| {
            CoreError::invalid_params(format!(
                "params.sourcePath is required for {kind} materials"
            ))
        })?;
        if kind == "pdf" {
            // Reuse the paper PDF validator for extension/size/regular-file checks.
            let validated = papers::validate_import_pdf(ImportPdfParams {
                project_id: validate_project_id(&params.project_id)?,
                source_path: raw_path.to_string(),
                title: params.title.clone(),
                authors: params.authors.clone(),
                year: params.year,
                doi: params.doi.clone(),
            })?;
            let bytes = fs::read(&validated.source_path).map_err(|err| {
                CoreError::invalid_params(format!(
                    "params.sourcePath must be a readable PDF file: {err}"
                ))
            })?;
            let stem = validated
                .source_path
                .file_stem()
                .and_then(|value| value.to_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            (Some(validated.source_path), bytes, String::new(), stem)
        } else {
            let (path, bytes) = read_source_file(raw_path, Some(required))?;
            if bytes.is_empty() {
                return Err(CoreError::invalid_params(format!(
                    "params.sourcePath must point to a non-empty .{required} file"
                )));
            }
            let stem = path_file_stem(&path);
            (Some(path), bytes, String::new(), stem)
        }
    } else {
        // Text formats: md, txt, bibtex, ris.
        let mut file_info: Option<(PathBuf, Vec<u8>)> = None;
        if let Some(raw_path) = source_path_raw {
            file_info = Some(read_source_file(raw_path, None)?);
        }
        if let Some(text) = params.text.as_deref() {
            if text.trim().is_empty() {
                return Err(CoreError::invalid_params(
                    "params.text must not be empty when provided",
                ));
            }
            if text.chars().count() > MAX_MATERIAL_TEXT_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.text must be at most {MAX_MATERIAL_TEXT_CHARS} characters"
                )));
            }
            if text.len() > MAX_MATERIAL_BYTES {
                return Err(CoreError::invalid_params(
                    "params.text exceeds the 50 MiB limit",
                ));
            }
            let (path, raw_bytes) = match file_info {
                Some((path, bytes)) => (Some(path), bytes),
                None => (None, text.as_bytes().to_vec()),
            };
            let stem = path
                .as_ref()
                .and_then(|path| path_file_stem(path))
                .or_else(|| {
                    provided_file_name
                        .and_then(|name| Path::new(name).file_stem())
                        .and_then(|stem| stem.to_str())
                        .map(str::trim)
                        .filter(|stem| !stem.is_empty())
                        .map(str::to_string)
                });
            (path, raw_bytes, text.to_string(), stem)
        } else if let Some((path, bytes)) = file_info {
            let decoded = String::from_utf8(bytes.clone()).map_err(|_| {
                CoreError::invalid_params("params.sourcePath must contain valid UTF-8 text")
            })?;
            if decoded.chars().count() > MAX_MATERIAL_TEXT_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.sourcePath text must be at most {MAX_MATERIAL_TEXT_CHARS} characters"
                )));
            }
            let stem = path_file_stem(&path);
            (Some(path), bytes, decoded, stem)
        } else {
            return Err(CoreError::invalid_params(
                "params.text or params.sourcePath is required for text materials",
            ));
        }
    };

    let default_file_name = match kind.as_str() {
        "bibtex" => "references.bib".to_string(),
        "ris" => "references.ris".to_string(),
        _ => {
            if let Some(stem) = fallback_file_stem.as_ref() {
                format!("{stem}.{}", extension_for_kind(&kind))
            } else {
                format!("material.{}", extension_for_kind(&kind))
            }
        }
    };
    let file_name = provided_file_name
        .map(str::to_string)
        .or_else(|| source_path.as_ref().and_then(|path| path_file_name(path)))
        .unwrap_or(default_file_name);
    let title = provided_title
        .map(str::to_string)
        .or(fallback_file_stem)
        .unwrap_or_else(|| "未命名材料".to_string());
    let doi = params.doi.clone();
    let sha256 = sha256_bytes(&raw_bytes);
    Ok(ResolvedInput {
        kind,
        title,
        authors,
        year: params.year,
        doi,
        source,
        file_name,
        source_path,
        raw_bytes,
        sha256,
        text,
    })
}

fn short_preview(text: &str) -> String {
    truncate_chars(text, PREVIEW_CHARS)
}

fn write_material_copy(
    project_dir: &Path,
    material_id: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<String, CoreError> {
    let directory = project_dir.join("materials");
    fs::create_dir_all(&directory)
        .map_err(|err| CoreError::storage(format!("cannot create materials directory: {err}")))?;
    let destination = directory.join(format!("{material_id}.{extension}"));
    let temporary = directory.join(format!("{material_id}.{extension}.tmp"));
    let result = (|| {
        fs::write(&temporary, bytes)
            .map_err(|err| CoreError::storage(format!("cannot write material copy: {err}")))?;
        fs::rename(&temporary, &destination)
            .map_err(|err| CoreError::storage(format!("cannot store material copy: {err}")))?;
        Ok(display_path(&destination))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn insert_material_row(conn: &Connection, material: &MaterialSummary) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO materials(id, project_id, paper_id, kind, file_name, mime, source, stored_path, \
         sha256, bytes, parser_version, status, error_code, error_message, page_count, char_count, \
         ingested_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17)",
        params![
            material.id,
            material.project_id,
            material.paper_id,
            material.kind,
            material.file_name,
            material.mime,
            material.source,
            material.stored_path,
            material.sha256,
            material.bytes,
            material.parser_version,
            material.status,
            material.error_code,
            material.error_message,
            material.page_count,
            material.char_count,
            material.ingested_at,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert material: {err}")))?;
    Ok(())
}

fn insert_material_text(
    conn: &Connection,
    project_id: &str,
    material_id: &str,
    text: &str,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO material_texts(material_id, project_id, text) VALUES (?1, ?2, ?3) \
         ON CONFLICT(material_id) DO UPDATE SET project_id=excluded.project_id, text=excluded.text",
        params![material_id, project_id, text],
    )
    .map_err(|err| CoreError::storage(format!("cannot store material text: {err}")))?;
    Ok(())
}

struct PdfExtraction {
    page_count: i64,
    text: String,
}

fn extract_pdf_text(path: &Path) -> Result<PdfExtraction, String> {
    let document = lopdf::Document::load(path).map_err(|err| format!("cannot load PDF: {err}"))?;
    let pages = document.get_pages();
    let page_count = pages.len() as i64;
    let mut texts = Vec::new();
    for page_number in pages.keys() {
        let extracted = document
            .extract_text(&[*page_number])
            .map_err(|err| format!("cannot extract page {page_number}: {err}"))?;
        let page_text = normalize_text(&extracted);
        if !page_text.is_empty() {
            texts.push(page_text);
        }
    }
    Ok(PdfExtraction {
        page_count,
        text: texts.join("\n\u{000C}\n"),
    })
}

struct DocxExtraction {
    text: String,
    page_count: i64,
}

#[derive(Debug, Clone)]
struct ZipEntry {
    name: String,
    method: u16,
    compressed_size: usize,
    local_offset: usize,
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let min = bytes.len().saturating_sub(22 + 65535);
    let mut index = bytes.len() - 22;
    loop {
        if &bytes[index..index + 4] == b"PK\x05\x06" {
            return Some(index);
        }
        if index == min {
            return None;
        }
        index -= 1;
    }
}

fn zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let eocd = find_eocd(bytes)
        .ok_or_else(|| "not a ZIP archive (missing end of central directory)".to_string())?;
    let entry_count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;
    let mut entries = Vec::with_capacity(entry_count.min(4096));
    let mut offset = cd_offset;
    for _ in 0..entry_count {
        if offset + 46 > bytes.len() || &bytes[offset..offset + 4] != b"PK\x01\x02" {
            return Err("corrupt ZIP central directory".to_string());
        }
        let method = u16::from_le_bytes([bytes[offset + 10], bytes[offset + 11]]);
        let compressed_size = u32::from_le_bytes([
            bytes[offset + 20],
            bytes[offset + 21],
            bytes[offset + 22],
            bytes[offset + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[offset + 30], bytes[offset + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[offset + 32], bytes[offset + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            bytes[offset + 42],
            bytes[offset + 43],
            bytes[offset + 44],
            bytes[offset + 45],
        ]) as usize;
        let name_end = offset + 46 + name_len;
        if name_end > bytes.len() {
            return Err("corrupt ZIP entry name".to_string());
        }
        let name = String::from_utf8_lossy(&bytes[offset + 46..name_end]).into_owned();
        entries.push(ZipEntry {
            name,
            method,
            compressed_size,
            local_offset,
        });
        offset = name_end + extra_len + comment_len;
    }
    Ok(entries)
}

fn read_zip_entry(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, String> {
    let offset = entry.local_offset;
    if offset + 30 > bytes.len() || &bytes[offset..offset + 4] != b"PK\x03\x04" {
        return Err("corrupt ZIP local header".to_string());
    }
    let name_len = u16::from_le_bytes([bytes[offset + 26], bytes[offset + 27]]) as usize;
    let extra_len = u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
    let data_start = offset + 30 + name_len + extra_len;
    let data_end = data_start
        .checked_add(entry.compressed_size)
        .ok_or_else(|| "ZIP entry size overflow".to_string())?;
    if data_end > bytes.len() {
        return Err("truncated ZIP entry data".to_string());
    }
    let compressed = &bytes[data_start..data_end];
    match entry.method {
        0 => Ok(compressed.to_vec()),
        8 => {
            let mut decoder = flate2::read::DeflateDecoder::new(compressed);
            let mut out = Vec::new();
            let mut limited = (&mut decoder).take(MAX_DOCX_XML_BYTES + 1);
            limited
                .read_to_end(&mut out)
                .map_err(|err| format!("cannot inflate DOCX entry: {err}"))?;
            if out.len() as u64 > MAX_DOCX_XML_BYTES {
                return Err("DOCX document.xml exceeds the decompressed size limit".to_string());
            }
            Ok(out)
        }
        other => Err(format!("unsupported ZIP compression method {other}")),
    }
}

fn unescape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[1..end];
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        match replacement {
            Some(ch) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn tag_name(tag: &str) -> (&str, bool) {
    let trimmed = tag.trim();
    let self_closing = trimmed.ends_with('/');
    let body = trimmed.trim_end_matches('/').trim();
    let body = body.strip_prefix('/').unwrap_or(body).trim_start();
    let name = body.split_whitespace().next().unwrap_or("");
    (name, self_closing)
}

/// Extract plain text from a WordprocessingML `document.xml` payload.
fn extract_docx_xml_text(xml: &str) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut capturing = false;
    let mut cursor = 0usize;
    while let Some(relative) = xml[cursor..].find('<') {
        let tag_start = cursor + relative;
        if capturing {
            current.push_str(&unescape_xml(&xml[cursor..tag_start]));
        }
        let Some(relative_end) = xml[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + relative_end;
        let raw_tag = &xml[tag_start + 1..tag_end];
        let trimmed = raw_tag.trim();
        let (name, self_closing) = tag_name(trimmed);
        let closing = trimmed.starts_with('/');
        match (closing, name) {
            (false, "w:t") => {
                if !self_closing {
                    capturing = true;
                }
            }
            (true, "w:t") => capturing = false,
            (false, "w:tab") if self_closing => current.push('\t'),
            (false, "w:br") | (false, "w:cr") => {
                current.push('\n');
            }
            (true, "w:p") => {
                let paragraph = current.replace("\r\n", "\n").replace('\r', "\n");
                let paragraph = paragraph.trim();
                if !paragraph.is_empty() {
                    paragraphs.push(paragraph.to_string());
                }
                current.clear();
            }
            (false, "w:p") if self_closing => {}
            _ => {}
        }
        cursor = tag_end + 1;
    }
    paragraphs.join("\n\n")
}

fn extract_docx_text(bytes: &[u8]) -> Result<DocxExtraction, String> {
    let entries = zip_entries(bytes)?;
    let entry = entries
        .iter()
        .find(|entry| entry.name == "word/document.xml")
        .ok_or_else(|| "DOCX archive does not contain word/document.xml".to_string())?;
    let xml_bytes = read_zip_entry(bytes, entry)?;
    let xml = String::from_utf8(xml_bytes)
        .map_err(|_| "word/document.xml is not valid UTF-8".to_string())?;
    let text = normalize_text(&extract_docx_xml_text(&xml));
    Ok(DocxExtraction {
        text,
        page_count: 0,
    })
}

/// Minimal BibTeX parser for `materials.import` with format `bibtex`.
#[derive(Debug, Clone, Default)]
struct RawBibEntry {
    fields: HashMap<String, String>,
}

fn unescape_bibtex(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.peek().copied() {
                if matches!(next, '{' | '}' | '&' | '%' | '_' | '#' | '$') {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_bib_value(raw: &str) -> String {
    unescape_bibtex(raw)
        .replace(['{', '}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_bib_authors(raw: &str) -> Vec<String> {
    let cleaned = raw.replace(['{', '}'], "");
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    let mut authors = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for token in tokens {
        if token.eq_ignore_ascii_case("and") {
            if !current.is_empty() {
                authors.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(token);
        }
    }
    if !current.is_empty() {
        authors.push(current.join(" "));
    }
    authors
        .into_iter()
        .map(|author| author.trim().trim_matches(',').trim().to_string())
        .filter(|author| !author.is_empty())
        .collect()
}

fn parse_bibtex_entries(text: &str) -> Vec<RawBibEntry> {
    let bytes = text.as_bytes();
    let mut entries = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'@' {
            index += 1;
            continue;
        }
        let mut cursor = index + 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_alphabetic() {
            cursor += 1;
        }
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || (bytes[cursor] != b'{' && bytes[cursor] != b'(') {
            index += 1;
            continue;
        }
        let open = bytes[cursor];
        let close = if open == b'{' { b'}' } else { b')' };
        let body_start = cursor + 1;
        let mut depth = 1usize;
        let mut position = body_start;
        let mut in_quote = false;
        while position < bytes.len() && depth > 0 {
            let byte = bytes[position];
            if byte == b'\\' {
                position += 2;
                continue;
            }
            if byte == b'"' && open == b'{' {
                in_quote = !in_quote;
            } else if !in_quote {
                if byte == open {
                    depth += 1;
                } else if byte == close {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            position += 1;
        }
        if depth != 0 {
            break;
        }
        let body = &text[body_start..position];
        entries.push(parse_bibtex_body(body));
        index = position + 1;
    }
    entries
}

fn parse_bibtex_body(body: &str) -> RawBibEntry {
    let bytes = body.as_bytes();
    let mut index = 0usize;
    // Skip citation key up to the first comma at brace depth 0.
    let mut depth = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                index += 1;
                break;
            }
            _ => {}
        }
        index += 1;
    }
    let mut fields = HashMap::new();
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b',') {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && bytes[index] != b'='
            && bytes[index] != b','
            && !bytes[index].is_ascii_whitespace()
        {
            index += 1;
        }
        let name = body[name_start..index].trim().to_ascii_lowercase();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            while index < bytes.len() && bytes[index] != b',' {
                index += 1;
            }
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let value: String = match bytes[index] {
            b'{' => {
                index += 1;
                let start = index;
                let mut brace_depth = 1usize;
                while index < bytes.len() && brace_depth > 0 {
                    match bytes[index] {
                        b'\\' => index += 2,
                        b'{' => {
                            brace_depth += 1;
                            index += 1;
                        }
                        b'}' => {
                            brace_depth -= 1;
                            if brace_depth == 0 {
                                break;
                            }
                            index += 1;
                        }
                        _ => index += 1,
                    }
                }
                let value = body[start..index.min(body.len())].to_string();
                if index < bytes.len() {
                    index += 1;
                }
                value
            }
            b'"' => {
                index += 1;
                let start = index;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == b'"' {
                        break;
                    }
                    index += 1;
                }
                let value = body[start..index.min(body.len())].to_string();
                if index < bytes.len() {
                    index += 1;
                }
                value
            }
            _ => {
                let start = index;
                while index < bytes.len()
                    && bytes[index] != b','
                    && !bytes[index].is_ascii_whitespace()
                {
                    index += 1;
                }
                body[start..index].to_string()
            }
        };
        if !name.is_empty() {
            fields.entry(name).or_insert(value);
        }
        while index < bytes.len() && bytes[index] != b',' {
            index += 1;
        }
    }
    RawBibEntry { fields }
}

fn bib_year(raw: &str) -> Option<i64> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).take(4).collect();
    if digits.len() != 4 {
        return None;
    }
    digits
        .parse::<i64>()
        .ok()
        .filter(|year| (0..=3000).contains(year))
}

fn bibtex_records(text: &str, source: &str) -> Vec<PaperRecord> {
    let mut records = Vec::new();
    for entry in parse_bibtex_entries(text) {
        let get = |key: &str| entry.fields.get(key).map(|value| clean_bib_value(value));
        let title = get("title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let authors = entry
            .fields
            .get("author")
            .or_else(|| entry.fields.get("editor"))
            .map(|raw| split_bib_authors(raw))
            .unwrap_or_default();
        let year = entry.fields.get("year").and_then(|raw| bib_year(raw));
        let doi = entry.fields.get("doi").and_then(|raw| normalize_doi(raw));
        let url = get("url").filter(|value| !value.is_empty());
        let abstract_text = get("abstract").unwrap_or_default();
        let venue = get("journal")
            .or_else(|| get("booktitle"))
            .unwrap_or_default();
        let record = PaperRecord {
            title,
            authors,
            year,
            venue,
            doi,
            abstract_text,
            url,
            source: Some(source.to_string()),
        };
        records.push(papers::normalize_record(&record));
    }
    records
}

/// `materials.import` result shape.
fn import_result(
    material: MaterialSummary,
    text: &str,
    snapshot: Option<MaterialSnapshotMeta>,
    passage_count: usize,
    imported: usize,
    duplicates: usize,
    created_paper: bool,
) -> Value {
    let chars = text.chars().count();
    json!({
        "material": material,
        "text": { "chars": chars, "preview": short_preview(text) },
        "snapshot": snapshot,
        "passageCount": passage_count,
        "imported": imported,
        "duplicates": duplicates,
        "paperId": material.paper_id,
        "createdPaper": created_paper,
    })
}

/// Import one material into a project.
pub fn import_material(
    conn: &Connection,
    data_dir: &Path,
    project_dir: &Path,
    params: ImportMaterialParams,
) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let input = resolve_input(&params)?;
    let material_id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    let kind = input.kind.clone();
    let mime = mime_for_kind(&kind);
    let mut material = MaterialSummary {
        id: material_id.clone(),
        project_id: project_id.clone(),
        paper_id: String::new(),
        kind: kind.clone(),
        file_name: input.file_name.clone(),
        mime: mime.to_string(),
        source: input.source.clone(),
        stored_path: String::new(),
        sha256: input.sha256.clone(),
        bytes: input.raw_bytes.len() as i64,
        parser_version: PARSER_VERSION.to_string(),
        status: "parsed".to_string(),
        error_code: String::new(),
        error_message: String::new(),
        page_count: 0,
        char_count: 0,
        ingested_at: now.clone(),
        updated_at: now.clone(),
    };

    if params.ocr {
        material.status = "failed".to_string();
        material.error_code = "ocr_unavailable".to_string();
        material.error_message = clamp_error_message(
            "OCR is not available in this version; scanned pages are not transcribed. Install an external OCR tool and import the resulting TXT file instead.",
        );
        insert_material_row(conn, &material)?;
        insert_material_text(conn, &project_id, &material_id, "")?;
        return Ok(import_result(material, "", None, 0, 0, 0, false));
    }

    if kind == "pdf" {
        return import_pdf_material(conn, data_dir, project_dir, project_id, material, input);
    }

    if kind == "docx" {
        return import_docx_material(conn, project_dir, project_id, material, input);
    }

    if kind == "md" || kind == "txt" {
        return import_text_material(conn, project_dir, project_id, material, input);
    }

    // Bibliography imports: bibtex / ris.
    import_bibliography_material(conn, project_dir, project_id, material, input)
}

fn import_pdf_material(
    conn: &Connection,
    data_dir: &Path,
    _project_dir: &Path,
    project_id: String,
    mut material: MaterialSummary,
    input: ResolvedInput,
) -> Result<Value, CoreError> {
    let source_path = input
        .source_path
        .as_ref()
        .ok_or_else(|| CoreError::internal("validated PDF input is missing its source path"))?;
    let validated = papers::validate_import_pdf(ImportPdfParams {
        project_id: project_id.clone(),
        source_path: source_path.to_string_lossy().into_owned(),
        title: Some(input.title.clone()),
        authors: input.authors.clone(),
        year: input.year,
        doi: input.doi.clone(),
    })?;
    let pdf_result = papers::import_pdf(conn, data_dir, &validated)?;
    material.paper_id = pdf_result.paper_id.clone();
    material.bytes = pdf_result.pdf_size;
    let created_paper = !pdf_result.duplicate;
    if let Ok(path) = papers::paper_pdf_path(conn, data_dir, &project_id, &pdf_result.paper_id) {
        material.stored_path = display_path(&path);
    }

    let extraction = extract_pdf_text(source_path);
    let mut text = String::new();
    let mut snapshot = None;
    let mut passage_count = 0usize;
    match extraction {
        Err(message) => {
            material.status = "failed".to_string();
            material.error_code = "pdf_parse_failed".to_string();
            material.error_message =
                clamp_error_message(&format!("PDF text extraction failed: {}", message.trim()));
            insert_material_text(conn, &project_id, &material.id, "")?;
        }
        Ok(extracted) => {
            material.page_count = extracted.page_count;
            text = normalize_text(&extracted.text);
            material.char_count = text.chars().count() as i64;
            if text.chars().filter(|ch| !ch.is_whitespace()).count() < 20 {
                material.status = "needs_manual".to_string();
                material.error_code = "no_extractable_text".to_string();
                material.error_message = clamp_error_message(
                    "This PDF appears to be scanned or has no extractable text; OCR is not available in this version. Copy the text manually or import an OCR-produced TXT file.",
                );
                insert_material_text(conn, &project_id, &material.id, &text)?;
            } else {
                insert_material_text(conn, &project_id, &material.id, &text)?;
                let meta = insert_snapshot(conn, &project_id, &material, &text, "import")?;
                passage_count = meta.passage_count as usize;
                snapshot = Some(meta);
            }
        }
    }
    insert_material_row(conn, &material)?;
    if material.status == "parsed" {
        evidence::sync_passages(conn, &project_id)?;
    }
    Ok(import_result(
        material,
        &text,
        snapshot,
        passage_count,
        usize::from(created_paper),
        usize::from(!created_paper),
        created_paper,
    ))
}

fn import_docx_material(
    conn: &Connection,
    project_dir: &Path,
    project_id: String,
    mut material: MaterialSummary,
    input: ResolvedInput,
) -> Result<Value, CoreError> {
    material.stored_path = write_material_copy(
        project_dir,
        &material.id,
        extension_for_kind("docx"),
        &input.raw_bytes,
    )?;
    let (paper_id, created_paper) = resolve_or_create_paper(
        conn,
        &project_id,
        &input.title,
        &input.authors,
        input.year,
        input.doi.as_deref(),
        &input.source,
        "",
    )?;
    material.paper_id = paper_id;
    let extraction = extract_docx_text(&input.raw_bytes);
    let mut text = String::new();
    let mut snapshot = None;
    let mut passage_count = 0usize;
    match extraction {
        Err(message) => {
            material.status = "failed".to_string();
            material.error_code = "docx_parse_failed".to_string();
            material.error_message =
                clamp_error_message(&format!("DOCX extraction failed: {}", message.trim()));
            insert_material_text(conn, &project_id, &material.id, "")?;
        }
        Ok(extracted) => {
            material.page_count = extracted.page_count;
            text = normalize_text(&extracted.text);
            material.char_count = text.chars().count() as i64;
            if text.is_empty() {
                material.status = "needs_manual".to_string();
                material.error_code = "empty_document".to_string();
                material.error_message = clamp_error_message(
                    "This DOCX document contains no extractable paragraph text; it may be image-only or empty.",
                );
                insert_material_text(conn, &project_id, &material.id, &text)?;
            } else {
                insert_material_text(conn, &project_id, &material.id, &text)?;
                let meta = insert_snapshot(conn, &project_id, &material, &text, "import")?;
                passage_count = meta.passage_count as usize;
                snapshot = Some(meta);
            }
        }
    }
    insert_material_row(conn, &material)?;
    if material.status == "parsed" {
        evidence::sync_passages(conn, &project_id)?;
    }
    Ok(import_result(
        material,
        &text,
        snapshot,
        passage_count,
        usize::from(created_paper),
        usize::from(!created_paper),
        created_paper,
    ))
}

fn import_text_material(
    conn: &Connection,
    project_dir: &Path,
    project_id: String,
    mut material: MaterialSummary,
    input: ResolvedInput,
) -> Result<Value, CoreError> {
    if input.source_path.is_some() {
        material.stored_path = write_material_copy(
            project_dir,
            &material.id,
            extension_for_kind(&material.kind),
            &input.raw_bytes,
        )?;
    }
    let (paper_id, created_paper) = resolve_or_create_paper(
        conn,
        &project_id,
        &input.title,
        &input.authors,
        input.year,
        input.doi.as_deref(),
        &input.source,
        "",
    )?;
    material.paper_id = paper_id;
    let text = normalize_text(&input.text);
    material.char_count = text.chars().count() as i64;
    let mut snapshot = None;
    let mut passage_count = 0usize;
    if text.is_empty() {
        material.status = "needs_manual".to_string();
        material.error_code = "empty_document".to_string();
        material.error_message =
            clamp_error_message("This document contains only whitespace and no extractable text.");
        insert_material_text(conn, &project_id, &material.id, "")?;
    } else {
        insert_material_text(conn, &project_id, &material.id, &text)?;
        let meta = insert_snapshot(conn, &project_id, &material, &text, "import")?;
        passage_count = meta.passage_count as usize;
        snapshot = Some(meta);
    }
    insert_material_row(conn, &material)?;
    if material.status == "parsed" {
        evidence::sync_passages(conn, &project_id)?;
    }
    Ok(import_result(
        material,
        &text,
        snapshot,
        passage_count,
        usize::from(created_paper),
        usize::from(!created_paper),
        created_paper,
    ))
}

fn import_bibliography_material(
    conn: &Connection,
    project_dir: &Path,
    project_id: String,
    mut material: MaterialSummary,
    input: ResolvedInput,
) -> Result<Value, CoreError> {
    let (imported, duplicates, text) = if input.kind == "ris" {
        let validated = papers::validate_import_ris(ImportRisParams {
            project_id: project_id.clone(),
            ris: input.text.clone(),
            source: Some(input.source.clone()),
            tags: Vec::new(),
        })
        .map_err(|err| {
            if err.code() == crate::error::ErrorCode::InvalidParams
                && err.message().contains("does not contain an importable")
            {
                CoreError::invalid_params("no BibTeX/RIS records were found in the input")
            } else {
                err
            }
        })?;
        let result = papers::import_ris(conn, &project_id, &validated.records)?;
        (
            result.imported,
            result.duplicates,
            normalize_text(&input.text),
        )
    } else {
        let records = bibtex_records(&input.text, &input.source);
        if records.is_empty() {
            return Err(CoreError::invalid_params(
                "no BibTeX/RIS records were found in the input",
            ));
        }
        let result = papers::import_papers(conn, &project_id, &records)?;
        (
            result.imported,
            result.duplicates,
            normalize_text(&input.text),
        )
    };
    if input.source_path.is_some() {
        material.stored_path = write_material_copy(
            project_dir,
            &material.id,
            extension_for_kind(&material.kind),
            &input.raw_bytes,
        )?;
    }
    material.status = "parsed".to_string();
    material.page_count = 0;
    material.char_count = text.chars().count() as i64;
    insert_material_text(conn, &project_id, &material.id, &text)?;
    insert_material_row(conn, &material)?;
    let created_paper = imported > 0;
    Ok(import_result(
        material,
        &text,
        None,
        0,
        imported,
        duplicates,
        created_paper,
    ))
}

/// `materials.list`.
pub fn list_materials(conn: &Connection, params: ListMaterialsParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let paper_id = params
        .paper_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {MATERIAL_COLUMNS} FROM materials WHERE project_id=?1 \
             AND (?2 IS NULL OR kind=?2) AND (?3 IS NULL OR paper_id=?3) \
             ORDER BY ingested_at DESC, id DESC LIMIT ?4"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list materials: {err}")))?;
    let rows = stmt
        .query_map(
            params![project_id, kind, paper_id, limit],
            material_from_row,
        )
        .map_err(|err| CoreError::storage(format!("cannot list materials: {err}")))?;
    let materials = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read material row: {err}")))?;
    Ok(json!({ "materials": materials }))
}

/// `materials.get`.
pub fn get_material(conn: &Connection, params: MaterialIdParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material = require_material(conn, &project_id, &params.id)?;
    Ok(json!({ "material": material }))
}

/// `materials.read`.
pub fn read_material(conn: &Connection, params: MaterialIdParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material = require_material(conn, &project_id, &params.id)?;
    let text = material_text(conn, &project_id, &material.id)?;
    Ok(json!({ "material": material, "text": text }))
}

/// `materials.delete`.
pub fn delete_material(
    conn: &Connection,
    data_dir: &Path,
    project_dir: &Path,
    params: MaterialIdParams,
) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material = require_material(conn, &project_id, &params.id)?;
    conn.execute(
        "DELETE FROM note_links WHERE project_id=?1 AND target_type='material' AND target_id=?2",
        params![project_id, material.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete note links: {err}")))?;
    conn.execute(
        "DELETE FROM material_snapshots WHERE project_id=?1 AND material_id=?2",
        params![project_id, material.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete material snapshots: {err}")))?;
    conn.execute(
        "DELETE FROM material_texts WHERE project_id=?1 AND material_id=?2",
        params![project_id, material.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete material text: {err}")))?;
    conn.execute(
        "DELETE FROM materials WHERE project_id=?1 AND id=?2",
        params![project_id, material.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete material: {err}")))?;
    remove_owned_file(&material.stored_path, project_dir, data_dir);
    evidence::sync_passages(conn, &project_id)?;
    Ok(json!({ "deleted": true }))
}

/// `materials.snapshots`.
pub fn list_snapshots(conn: &Connection, params: SnapshotsParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material_id = params
        .material_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SNAPSHOT_META_COLUMNS} FROM material_snapshots WHERE project_id=?1 \
             AND (?2 IS NULL OR material_id=?2) ORDER BY captured_at DESC, rowid DESC LIMIT ?3"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list material snapshots: {err}")))?;
    let rows = stmt
        .query_map(
            params![project_id, material_id, limit],
            snapshot_meta_from_row,
        )
        .map_err(|err| CoreError::storage(format!("cannot list material snapshots: {err}")))?;
    let snapshots = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read snapshot row: {err}")))?;
    Ok(json!({ "snapshots": snapshots }))
}

/// `materials.snapshot`: capture the current stored material text as a new snapshot.
pub fn capture_snapshot(conn: &Connection, params: SnapshotParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material_id = params.material_id.trim();
    if material_id.is_empty() {
        return Err(CoreError::invalid_params("params.materialId is required"));
    }
    let material = load_material(conn, &project_id, material_id)?.ok_or_else(|| {
        CoreError::not_found(format!("material not found in this project: {material_id}"))
    })?;
    let text = material_text(conn, &project_id, &material.id)?;
    if text.trim().is_empty() {
        return Err(CoreError::invalid_params("material has no text"));
    }
    let snapshot = insert_snapshot(conn, &project_id, &material, &text, "manual")?;
    Ok(json!({ "snapshot": snapshot }))
}

fn snapshot_passages(
    conn: &Connection,
    project_id: &str,
    material_id: &str,
    snapshot_id: &str,
) -> Result<Vec<SnapshotPassage>, CoreError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT passages_json FROM material_snapshots WHERE project_id=?1 AND material_id=?2 AND id=?3",
            params![project_id, material_id, snapshot_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read snapshot: {err}")))?;
    let Some(raw) = raw else {
        return Err(CoreError::not_found(format!(
            "snapshot not found for this material: {snapshot_id}"
        )));
    };
    serde_json::from_str::<Vec<SnapshotPassage>>(&raw)
        .map_err(|err| CoreError::storage(format!("cannot decode snapshot passages: {err}")))
}

fn load_snapshot_meta(
    conn: &Connection,
    project_id: &str,
    material_id: &str,
    snapshot_id: &str,
) -> Result<MaterialSnapshotMeta, CoreError> {
    conn.query_row(
        &format!(
            "SELECT {SNAPSHOT_META_COLUMNS} FROM material_snapshots \
             WHERE project_id=?1 AND material_id=?2 AND id=?3"
        ),
        params![project_id, material_id, snapshot_id],
        snapshot_meta_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read snapshot: {err}")))?
    .ok_or_else(|| {
        CoreError::not_found(format!(
            "snapshot not found for this material: {snapshot_id}"
        ))
    })
}

/// `materials.diff`: compare passages of two snapshots by ordinal and hash.
pub fn diff_snapshots(conn: &Connection, params: DiffParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let material_id = params.material_id.trim();
    if material_id.is_empty() {
        return Err(CoreError::invalid_params("params.materialId is required"));
    }
    if load_material(conn, &project_id, material_id)?.is_none() {
        return Err(CoreError::not_found(format!(
            "material not found in this project: {material_id}"
        )));
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SNAPSHOT_META_COLUMNS} FROM material_snapshots \
             WHERE project_id=?1 AND material_id=?2 ORDER BY captured_at DESC, rowid DESC"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list material snapshots: {err}")))?;
    let ordered: Vec<MaterialSnapshotMeta> = stmt
        .query_map(params![project_id, material_id], snapshot_meta_from_row)
        .map_err(|err| CoreError::storage(format!("cannot list material snapshots: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read snapshot row: {err}")))?;
    if ordered.is_empty() {
        return Err(CoreError::not_found("material has no snapshots"));
    }
    let to_explicit = params
        .to_snapshot_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let from_explicit = params
        .from_snapshot_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let to_meta = match to_explicit {
        Some(id) => load_snapshot_meta(conn, &project_id, material_id, id)?,
        None => ordered[0].clone(),
    };
    let to_index = ordered
        .iter()
        .position(|meta| meta.id == to_meta.id)
        .unwrap_or(0);
    let from_meta = match from_explicit {
        Some(id) => Some(load_snapshot_meta(conn, &project_id, material_id, id)?),
        None => {
            if to_explicit.is_some() {
                ordered.get(to_index + 1).cloned()
            } else {
                ordered.get(1).cloned()
            }
        }
    };
    let to_passages = snapshot_passages(conn, &project_id, material_id, &to_meta.id)?;
    let from_passages = match from_meta.as_ref() {
        Some(meta) => snapshot_passages(conn, &project_id, material_id, &meta.id)?,
        None => Vec::new(),
    };
    let from_map: HashMap<i64, &SnapshotPassage> = from_passages
        .iter()
        .map(|passage| (passage.ordinal, passage))
        .collect();
    let to_map: HashMap<i64, &SnapshotPassage> = to_passages
        .iter()
        .map(|passage| (passage.ordinal, passage))
        .collect();
    let mut ordinals: Vec<i64> = from_map.keys().chain(to_map.keys()).copied().collect();
    ordinals.sort_unstable();
    ordinals.dedup();
    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut removed = Vec::new();
    let mut unchanged = 0usize;
    for ordinal in ordinals {
        match (from_map.get(&ordinal), to_map.get(&ordinal)) {
            (None, Some(after)) => added.push(json!({
                "ordinal": ordinal,
                "textHash": after.text_hash,
                "snippet": after.snippet,
            })),
            (Some(before), None) => removed.push(json!({
                "ordinal": ordinal,
                "textHash": before.text_hash,
                "snippet": before.snippet,
            })),
            (Some(before), Some(after)) => {
                if before.text_hash == after.text_hash {
                    unchanged += 1;
                } else {
                    modified.push(json!({
                        "ordinal": ordinal,
                        "beforeHash": before.text_hash,
                        "afterHash": after.text_hash,
                        "snippet": after.snippet,
                    }));
                }
            }
            (None, None) => {}
        }
    }
    let summary = format!(
        "新增 {} · 修改 {} · 删除 {} · 未变 {}",
        added.len(),
        modified.len(),
        removed.len(),
        unchanged
    );
    Ok(json!({
        "materialId": material_id,
        "from": from_meta,
        "to": to_meta,
        "added": added,
        "modified": modified,
        "removed": removed,
        "unchanged": unchanged,
        "summary": summary,
    }))
}
