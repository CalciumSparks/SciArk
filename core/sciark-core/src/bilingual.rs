//! Bilingual paragraph ledger: per-paragraph translations stored next to the source draft.
//!
//! The core never translates text itself. It stores translations aligned to a
//! `(draftId, sectionKey, blockIndex, lang)` anchor with the source hash captured when the
//! translation was saved, and deterministically compares current source text with the
//! translation (numbers, citations, URLs, epistemic hedges and glossary terms).

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::ai;
use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::review;
use crate::store::now_iso8601;

/// Schema tag reported by list/compare responses.
pub const BILINGUAL_SCHEMA: &str = "sciark-bilingual@1";
/// Maximum translation text length (characters).
pub const MAX_TRANSLATION_CHARS: usize = 20_000;
/// Maximum number of issues reported per paragraph.
pub const MAX_ISSUES: usize = 40;

const CREATE_BILINGUAL: &str = "\
CREATE TABLE IF NOT EXISTS bilingual_paragraphs (\n\
    id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    draft_id TEXT NOT NULL,\n\
    section_key TEXT NOT NULL,\n\
    block_index INTEGER NOT NULL,\n\
    lang TEXT NOT NULL,\n\
    text TEXT NOT NULL,\n\
    text_hash TEXT NOT NULL,\n\
    source_hash TEXT NOT NULL,\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    UNIQUE(draft_id, section_key, block_index, lang)\n\
);\n\
CREATE INDEX IF NOT EXISTS idx_bilingual_paragraphs_draft\n\
    ON bilingual_paragraphs(project_id, draft_id);\n";

/// One stored translation pair as exposed by the wire contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilingualPair {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub section_title: String,
    pub block_index: i64,
    pub lang: String,
    pub text: String,
    pub text_hash: String,
    pub source_text: String,
    pub source_hash: String,
    pub current_source_hash: String,
    pub source_changed: bool,
    pub updated_at: String,
}

/// One issue found while comparing source and translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilingualIssue {
    pub kind: String,
    pub detail: String,
    pub source: Option<String>,
    pub target: Option<String>,
}

/// One paragraph comparison row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilingualComparison {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub section_title: String,
    pub block_index: i64,
    pub lang: String,
    pub source_lang: String,
    pub source_text: String,
    pub translated_text: String,
    pub source_hash: String,
    pub current_source_hash: String,
    pub source_changed: bool,
    pub status: String,
    pub issues: Vec<BilingualIssue>,
}

/// Summary of `bilingual.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSummary {
    pub pairs: i64,
    pub source_changed: i64,
}

/// Summary of `bilingual.compare`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareSummary {
    pub paragraphs: i64,
    pub translated: i64,
    pub missing: i64,
    pub aligned: i64,
    pub needs_review: i64,
}

/// Params of `bilingual.save`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub section_key: String,
    #[serde(default)]
    pub block_index: i64,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub text: String,
}

/// Params of `bilingual.list` and `bilingual.compare`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
}

/// Params of `bilingual.delete`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub id: String,
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn ensure_bilingual_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_BILINGUAL)
        .map_err(|err| CoreError::storage(format!("cannot create bilingual schema: {err}")))
}

/// Validate and normalize a language tag (for example `en`, `zh`, `zh-cn`, `pt-br`).
fn validate_lang(raw: &str, required: bool) -> Result<Option<String>, CoreError> {
    let lang = raw.trim().to_ascii_lowercase();
    if lang.is_empty() {
        if required {
            return Err(CoreError::invalid_params(
                "lang must be 2..=10 ASCII letters or dashes",
            ));
        }
        return Ok(None);
    }
    let length = lang.chars().count();
    if !(2..=10).contains(&length) || !lang.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '-')
    {
        return Err(CoreError::invalid_params(
            "lang must be 2..=10 ASCII letters or dashes",
        ));
    }
    Ok(Some(lang))
}

fn validate_project(project_id: &str) -> Result<String, CoreError> {
    let project_id = drafts::validate_project_id(project_id)?;
    if project_id.chars().count() > drafts::MAX_DRAFT_ID_CHARS {
        return Err(CoreError::invalid_params("projectId is too long"));
    }
    Ok(project_id)
}

fn resolve_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<DraftDocument, CoreError> {
    let draft_id = draft_id.map(str::trim).filter(|value| !value.is_empty());
    if let Some(id) = draft_id {
        if id.chars().count() > drafts::MAX_DRAFT_ID_CHARS {
            return Err(CoreError::invalid_params("draftId is too long"));
        }
    }
    drafts::get_draft(conn, project_id, draft_id)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn detect_source_lang(text: &str) -> &'static str {
    if has_cjk(text) {
        "zh"
    } else {
        "en"
    }
}

struct StoredRow {
    id: String,
    text: String,
    source_hash: String,
}

fn load_row(
    conn: &Connection,
    draft_id: &str,
    section_key: &str,
    block_index: i64,
    lang: &str,
) -> Result<Option<StoredRow>, CoreError> {
    conn.query_row(
        "SELECT id, text, source_hash FROM bilingual_paragraphs \
         WHERE draft_id = ?1 AND section_key = ?2 AND block_index = ?3 AND lang = ?4",
        params![draft_id, section_key, block_index, lang],
        |row| {
            Ok(StoredRow {
                id: row.get(0)?,
                text: row.get(1)?,
                source_hash: row.get(2)?,
            })
        },
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read bilingual paragraph: {err}")))
}

fn pair_from_row(
    row: &Row<'_>,
    blocks: &[String],
    section_title: &str,
) -> rusqlite::Result<BilingualPair> {
    let section_key: String = row.get(3)?;
    let block_index: i64 = row.get(4)?;
    let source_hash: String = row.get(8)?;
    let source_text = blocks
        .get(block_index as usize)
        .cloned()
        .unwrap_or_default();
    let current_source_hash = sha256_hex(&source_text);
    Ok(BilingualPair {
        id: row.get(0)?,
        project_id: row.get(1)?,
        draft_id: row.get(2)?,
        section_key,
        section_title: section_title.to_string(),
        block_index,
        lang: row.get(5)?,
        text: row.get(6)?,
        text_hash: row.get(7)?,
        source_text,
        source_changed: source_hash != current_source_hash,
        source_hash,
        current_source_hash,
        updated_at: row.get(9)?,
    })
}

fn publish_pair(
    conn: &Connection,
    project_id: &str,
    draft: &DraftDocument,
    section_key: &str,
    block_index: i64,
    lang: &str,
) -> Result<BilingualPair, CoreError> {
    let section = draft
        .sections
        .iter()
        .find(|section| section.key == section_key)
        .ok_or_else(|| CoreError::not_found("section not found in this draft"))?;
    let blocks = review::split_blocks(&section.content);
    conn.query_row(
        "SELECT id, project_id, draft_id, section_key, block_index, lang, text, text_hash, \
         source_hash, updated_at FROM bilingual_paragraphs \
         WHERE project_id = ?1 AND draft_id = ?2 AND section_key = ?3 AND block_index = ?4 \
         AND lang = ?5",
        params![project_id, draft.id, section_key, block_index, lang],
        |row| pair_from_row(row, &blocks, &section.title),
    )
    .map_err(|err| CoreError::storage(format!("cannot read bilingual paragraph: {err}")))
}

/// `bilingual.save`: create or replace the translation of one paragraph.
pub fn save(conn: &Connection, params: SaveParams) -> Result<Value, CoreError> {
    ensure_bilingual_schema(conn)?;
    let project_id = validate_project(&params.project_id)?;
    let lang = validate_lang(&params.lang, true)?
        .ok_or_else(|| CoreError::invalid_params("lang is required"))?;
    let text = params.text.trim().to_string();
    if text.is_empty() {
        return Err(CoreError::invalid_params("text is empty"));
    }
    if text.chars().count() > MAX_TRANSLATION_CHARS {
        return Err(CoreError::invalid_params(format!(
            "text must be at most {MAX_TRANSLATION_CHARS} characters"
        )));
    }
    let section_key = params.section_key.trim().to_string();
    if section_key.is_empty() || section_key.chars().count() > drafts::MAX_SECTION_KEY_CHARS {
        return Err(CoreError::invalid_params(
            "sectionKey must be 1..=120 characters",
        ));
    }
    if params.block_index < 0 {
        return Err(CoreError::invalid_params(
            "blockIndex is outside this section",
        ));
    }
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let section = draft
        .sections
        .iter()
        .find(|section| section.key == section_key)
        .ok_or_else(|| CoreError::not_found("section not found in this draft"))?;
    let blocks = review::split_blocks(&section.content);
    let block = blocks
        .get(params.block_index as usize)
        .ok_or_else(|| CoreError::invalid_params("blockIndex is outside this section"))?;
    if block.trim().is_empty() {
        return Err(CoreError::invalid_params("source paragraph is empty"));
    }
    let source_hash = sha256_hex(block);
    let text_hash = sha256_hex(&text);
    let now = now_iso8601();
    let existing: Option<(String, String)> = conn
        .query_row(
            "SELECT id, created_at FROM bilingual_paragraphs WHERE draft_id = ?1 \
             AND section_key = ?2 AND block_index = ?3 AND lang = ?4",
            params![draft.id, section_key, params.block_index, lang],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read bilingual paragraph: {err}")))?;
    let (id, created_at) = match existing {
        Some((id, created_at)) => (id, created_at),
        None => (uuid::Uuid::new_v4().to_string(), now.clone()),
    };
    conn.execute(
        "INSERT INTO bilingual_paragraphs (id, project_id, draft_id, section_key, block_index, \
         lang, text, text_hash, source_hash, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
         ON CONFLICT(draft_id, section_key, block_index, lang) DO UPDATE SET \
         text = excluded.text, text_hash = excluded.text_hash, source_hash = excluded.source_hash, \
         updated_at = excluded.updated_at",
        params![
            id,
            project_id,
            draft.id,
            section_key,
            params.block_index,
            lang,
            text,
            text_hash,
            source_hash,
            created_at,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot save bilingual paragraph: {err}")))?;
    let pair = publish_pair(
        conn,
        &project_id,
        &draft,
        &section_key,
        params.block_index,
        &lang,
    )?;
    Ok(json!({ "pair": pair }))
}

type PairRow = (
    String,
    String,
    String,
    String,
    i64,
    String,
    String,
    String,
    String,
    String,
);

fn section_order(draft: &DraftDocument) -> Vec<&drafts::DraftSection> {
    draft.sections.iter().collect()
}

/// `bilingual.list`: stored pairs ordered by section order, block index, language.
pub fn list(conn: &Connection, params: ListParams) -> Result<Value, CoreError> {
    ensure_bilingual_schema(conn)?;
    let project_id = validate_project(&params.project_id)?;
    let lang = validate_lang(params.lang.as_deref().unwrap_or(""), false)?;
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, draft_id, section_key, block_index, lang, text, text_hash, \
             source_hash, updated_at FROM bilingual_paragraphs \
             WHERE project_id = ?1 AND draft_id = ?2 \
             ORDER BY section_key, block_index, lang",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare bilingual list: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft.id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, String>(9)?,
            ))
        })
        .map_err(|err| CoreError::storage(format!("cannot query bilingual list: {err}")))?;
    let raw: Vec<PairRow> = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|err| CoreError::storage(format!("cannot read bilingual row: {err}")))?;
    let sections = section_order(&draft);
    let mut pairs: Vec<BilingualPair> = Vec::new();
    for section in sections {
        let blocks = review::split_blocks(&section.content);
        let mut section_rows: Vec<&PairRow> =
            raw.iter().filter(|row| row.3 == section.key).collect();
        section_rows.sort_by(|left, right| left.4.cmp(&right.4).then_with(|| left.5.cmp(&right.5)));
        for row in section_rows {
            if let Some(filter) = lang.as_deref() {
                if row.5 != filter {
                    continue;
                }
            }
            let source_text = blocks.get(row.4 as usize).cloned().unwrap_or_default();
            let current_source_hash = sha256_hex(&source_text);
            pairs.push(BilingualPair {
                id: row.0.clone(),
                project_id: row.1.clone(),
                draft_id: row.2.clone(),
                section_key: row.3.clone(),
                section_title: section.title.clone(),
                block_index: row.4,
                lang: row.5.clone(),
                text: row.6.clone(),
                text_hash: row.7.clone(),
                source_text,
                source_hash: row.8.clone(),
                current_source_hash,
                source_changed: row.8
                    != sha256_hex(blocks.get(row.4 as usize).map(String::as_str).unwrap_or("")),
                updated_at: row.9.clone(),
            });
        }
    }
    let summary = ListSummary {
        pairs: pairs.len() as i64,
        source_changed: pairs.iter().filter(|pair| pair.source_changed).count() as i64,
    };
    Ok(json!({
        "schema": BILINGUAL_SCHEMA,
        "projectId": project_id,
        "draftId": draft.id,
        "pairs": pairs,
        "summary": summary
    }))
}

/// `bilingual.delete`: remove one stored translation.
pub fn delete(conn: &Connection, params: DeleteParams) -> Result<Value, CoreError> {
    ensure_bilingual_schema(conn)?;
    let project_id = validate_project(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("id is required"));
    }
    let changed = conn
        .execute(
            "DELETE FROM bilingual_paragraphs WHERE id = ?1 AND project_id = ?2",
            params![id, project_id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete bilingual paragraph: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found("bilingual paragraph not found"));
    }
    Ok(json!({ "deleted": true }))
}

fn push_issue(
    issues: &mut Vec<BilingualIssue>,
    kind: &str,
    detail: String,
    source: Option<String>,
    target: Option<String>,
) {
    if issues.len() >= MAX_ISSUES {
        return;
    }
    if issues
        .iter()
        .any(|existing| existing.kind == kind && existing.detail == detail)
    {
        return;
    }
    issues.push(BilingualIssue {
        kind: kind.to_string(),
        detail,
        source,
        target,
    });
}

fn load_glossary_terms(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, Vec<String>)>, CoreError> {
    let exists: i64 = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='glossary_terms')",
            [],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot inspect glossary table: {err}")))?;
    if exists == 0 {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            "SELECT term, aliases_json FROM glossary_terms WHERE project_id = ?1 ORDER BY term",
        )
        .map_err(|err| CoreError::storage(format!("cannot read glossary terms: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let term: String = row.get(0)?;
            let aliases_json: String = row.get(1)?;
            Ok((term, aliases_json))
        })
        .map_err(|err| CoreError::storage(format!("cannot query glossary terms: {err}")))?;
    let mut out = Vec::new();
    for row in rows {
        let (term, aliases_json) =
            row.map_err(|err| CoreError::storage(format!("cannot read glossary term: {err}")))?;
        let aliases: Vec<String> = serde_json::from_str(&aliases_json).unwrap_or_default();
        out.push((term, aliases));
    }
    Ok(out)
}

/// `bilingual.compare`: deterministic source/translation alignment report. Read-only.
pub fn compare(conn: &Connection, params: ListParams) -> Result<Value, CoreError> {
    ensure_bilingual_schema(conn)?;
    let project_id = validate_project(&params.project_id)?;
    let requested_lang = validate_lang(params.lang.as_deref().unwrap_or(""), false)?;
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let langs: Vec<String> = match requested_lang {
        Some(lang) => vec![lang],
        None => {
            let mut stmt = conn
                .prepare(
                    "SELECT DISTINCT lang FROM bilingual_paragraphs \
                     WHERE project_id = ?1 AND draft_id = ?2 ORDER BY lang",
                )
                .map_err(|err| CoreError::storage(format!("cannot read bilingual langs: {err}")))?;
            let found: BTreeSet<String> = stmt
                .query_map(params![project_id, draft.id], |row| row.get::<_, String>(0))
                .map_err(|err| CoreError::storage(format!("cannot query bilingual langs: {err}")))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()
                .map_err(|err| CoreError::storage(format!("cannot read bilingual lang: {err}")))?;
            if found.is_empty() {
                vec!["en".to_string()]
            } else {
                found.into_iter().collect()
            }
        }
    };
    let glossary = load_glossary_terms(conn, &project_id)?;
    let mut comparisons: Vec<BilingualComparison> = Vec::new();
    let mut summary = CompareSummary::default();
    for section in &draft.sections {
        let blocks = review::split_blocks(&section.content);
        for (index, block) in blocks.iter().enumerate() {
            if block.trim().is_empty() {
                continue;
            }
            let block_index = index as i64;
            let source_hash = sha256_hex(block);
            let source_lang = detect_source_lang(block);
            for lang in &langs {
                let row = load_row(conn, &draft.id, &section.key, block_index, lang)?;
                let Some(row) = row else {
                    comparisons.push(BilingualComparison {
                        id: String::new(),
                        project_id: project_id.clone(),
                        draft_id: draft.id.clone(),
                        section_key: section.key.clone(),
                        section_title: section.title.clone(),
                        block_index,
                        lang: lang.clone(),
                        source_lang: source_lang.to_string(),
                        source_text: block.clone(),
                        translated_text: String::new(),
                        source_hash: source_hash.clone(),
                        current_source_hash: source_hash.clone(),
                        source_changed: false,
                        status: "missing".to_string(),
                        issues: vec![BilingualIssue {
                            kind: "missing_translation".to_string(),
                            detail: format!("该段落尚未提供 {lang} 译文。"),
                            source: None,
                            target: None,
                        }],
                    });
                    summary.missing += 1;
                    summary.paragraphs += 1;
                    continue;
                };
                let translated = row.text.clone();
                let source_changed = row.source_hash != source_hash;
                let mut issues: Vec<BilingualIssue> = Vec::new();
                if source_changed {
                    push_issue(
                        &mut issues,
                        "source_changed",
                        "源段落在上次保存译文后已修改，译文需要复核。".to_string(),
                        None,
                        None,
                    );
                }
                if !translated.trim().is_empty() {
                    let source_numbers = ai::extract_numbers(block);
                    let target_numbers = ai::extract_numbers(&translated);
                    for number in source_numbers.difference(&target_numbers) {
                        push_issue(
                            &mut issues,
                            "number",
                            format!("原文数字 {number} 未出现在译文中。"),
                            Some(number.clone()),
                            None,
                        );
                    }
                    for number in target_numbers.difference(&source_numbers) {
                        push_issue(
                            &mut issues,
                            "number",
                            format!("译文出现原文没有的数字 {number}。"),
                            None,
                            Some(number.clone()),
                        );
                    }
                    let source_citations = ai::extract_citations(block);
                    let target_citations = ai::extract_citations(&translated);
                    for citation in source_citations.difference(&target_citations) {
                        push_issue(
                            &mut issues,
                            "citation",
                            format!("原文引用 {citation} 未出现在译文中。"),
                            Some(citation.clone()),
                            None,
                        );
                    }
                    for citation in target_citations.difference(&source_citations) {
                        push_issue(
                            &mut issues,
                            "citation",
                            format!("译文出现原文没有的引用 {citation}。"),
                            None,
                            Some(citation.clone()),
                        );
                    }
                    let source_urls = ai::extract_urls(block);
                    let target_urls = ai::extract_urls(&translated);
                    for url in source_urls.difference(&target_urls) {
                        push_issue(
                            &mut issues,
                            "url",
                            format!("原文链接 {url} 未出现在译文中。"),
                            Some(url.clone()),
                            None,
                        );
                    }
                    for url in target_urls.difference(&source_urls) {
                        push_issue(
                            &mut issues,
                            "url",
                            format!("译文出现原文没有的链接 {url}。"),
                            None,
                            Some(url.clone()),
                        );
                    }
                    let source_hedges = ai::hedge_classes_present(block);
                    let target_hedges = ai::hedge_classes_present(&translated);
                    for class in source_hedges.difference(&target_hedges) {
                        let label = ai::hedge_class_label(class);
                        push_issue(
                            &mut issues,
                            class,
                            format!("原文含{label}表达，译文缺少对应语气，请人工确认。"),
                            Some(label.to_string()),
                            None,
                        );
                    }
                    for class in target_hedges.difference(&source_hedges) {
                        let label = ai::hedge_class_label(class);
                        push_issue(
                            &mut issues,
                            class,
                            format!("译文新增了{label}表达，请人工确认是否与原文一致。"),
                            None,
                            Some(label.to_string()),
                        );
                    }
                    let source_lower = block.to_lowercase();
                    let translated_lower = translated.to_lowercase();
                    for (term, aliases) in &glossary {
                        let mut variants: Vec<String> = vec![term.clone()];
                        variants.extend(
                            aliases
                                .iter()
                                .filter(|alias| !alias.trim().is_empty())
                                .cloned(),
                        );
                        let source_has = variants
                            .iter()
                            .any(|variant| source_lower.contains(&variant.to_lowercase()));
                        if !source_has {
                            continue;
                        }
                        let translated_has = variants
                            .iter()
                            .any(|variant| translated_lower.contains(&variant.to_lowercase()));
                        if !translated_has {
                            push_issue(
                                &mut issues,
                                "term",
                                format!("术语「{term}」在原文中出现，译文未使用约定术语。"),
                                Some(term.clone()),
                                None,
                            );
                        }
                    }
                }
                let status = if issues.is_empty() {
                    summary.aligned += 1;
                    "aligned"
                } else {
                    summary.needs_review += 1;
                    "needs_review"
                };
                summary.paragraphs += 1;
                summary.translated += 1;
                comparisons.push(BilingualComparison {
                    id: row.id,
                    project_id: project_id.clone(),
                    draft_id: draft.id.clone(),
                    section_key: section.key.clone(),
                    section_title: section.title.clone(),
                    block_index,
                    lang: lang.clone(),
                    source_lang: source_lang.to_string(),
                    source_text: block.clone(),
                    translated_text: translated,
                    source_hash: row.source_hash,
                    current_source_hash: source_hash.clone(),
                    source_changed,
                    status: status.to_string(),
                    issues,
                });
            }
        }
    }
    Ok(json!({
        "schema": BILINGUAL_SCHEMA,
        "projectId": project_id,
        "draftId": draft.id,
        "pairs": comparisons,
        "summary": summary
    }))
}
