//! Phase 14 (0.38.0): multi-style reference rendering, cross-section batch suggestions,
//! multi-format draft export (Markdown/HTML/LaTeX/DOCX OOXML), cover/rebuttal letter skeletons,
//! and figure library evaluation.

use crate::error::{CoreError, ErrorCode};
use crate::phase13::html_escape;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_text(text: &str) -> String {
    sha256_hex(text.as_bytes())
}

// ---------------------------------------------------------------------------
// 1. Multi-style references (numeric-brackets, author-date-apa, gb-t-7714, ieee, mla-9)
// ---------------------------------------------------------------------------

pub fn list_styles() -> Value {
    json!({
        "schema": "sciark-reference-styles@1",
        "styles": [
            { "id": "numeric-brackets", "name": "顺序编码 [1]", "example": "[1] Zhang A. Title. Venue, 2024." },
            { "id": "author-date-apa", "name": "APA 7 (作者-年)", "example": "Zhang, A. (2024). Title. Venue." },
            { "id": "gb-t-7714", "name": "GB/T 7714 顺序编码", "example": "[1] Zhang A. Title[J]. Venue, 2024." },
            { "id": "ieee", "name": "IEEE", "example": "[1] A. Zhang, \"Title,\" Venue, 2024." },
            { "id": "mla-9", "name": "MLA 9", "example": "Zhang, A. \"Title.\" Venue, 2024." }
        ]
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderRefsParams {
    pub project_id: String,
    pub style: String,
    #[serde(default)]
    pub format: Option<String>,
}

pub fn render_references(conn: &Connection, input: RenderRefsParams) -> Result<Value, CoreError> {
    let style = input.style.trim().to_ascii_lowercase();
    if !matches!(
        style.as_str(),
        "numeric-brackets" | "author-date-apa" | "gb-t-7714" | "ieee" | "mla-9"
    ) {
        return Err(CoreError::invalid_params(format!(
            "unsupported citation style '{style}'"
        )));
    }
    let format = input
        .format
        .unwrap_or_else(|| "text".to_string())
        .trim()
        .to_ascii_lowercase();

    let mut stmt = conn
        .prepare(
            "SELECT id, title, authors_json, year, venue, doi FROM papers WHERE project_id=?1 ORDER BY rowid ASC LIMIT 500",
        )
        .map_err(|err| CoreError::storage(format!("query papers: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(|err| CoreError::storage(format!("map papers: {err}")))?;

    let mut entries = Vec::new();
    let mut missing = Vec::new();
    for (idx, row) in rows.enumerate() {
        let (id, title, authors_raw, year, venue, doi) =
            row.map_err(|err| CoreError::storage(format!("read paper: {err}")))?;
        let authors_list: Vec<String> = serde_json::from_str(&authors_raw).unwrap_or_default();
        let authors = if authors_list.is_empty() {
            missing.push(format!("{id}: authors"));
            "Anon.".to_string()
        } else if authors_list.len() > 6 {
            format!("{}, et al.", authors_list[..6].join(", "))
        } else {
            authors_list.join(", ")
        };
        let year_str = match year {
            Some(y) => y.to_string(),
            None => {
                missing.push(format!("{id}: year"));
                "n.d.".to_string()
            }
        };
        let venue_clean = if venue.trim().is_empty() {
            missing.push(format!("{id}: venue"));
            "[venue missing]".to_string()
        } else {
            venue.trim().to_string()
        };
        let doi_suffix = doi
            .as_deref()
            .filter(|d| !d.trim().is_empty())
            .map(|d| format!(" doi:{}", d.trim()))
            .unwrap_or_default();
        let n = idx + 1;
        let rendered = match style.as_str() {
            "author-date-apa" => {
                format!("{authors} ({year_str}). {title}. {venue_clean}.{doi_suffix}")
            }
            "gb-t-7714" => {
                format!("[{n}] {authors}. {title}[J]. {venue_clean}, {year_str}.{doi_suffix}")
            }
            "ieee" => {
                format!("[{n}] {authors}, \"{title},\" {venue_clean}, {year_str}.{doi_suffix}")
            }
            "mla-9" => format!("{authors}. \"{title}.\" {venue_clean}, {year_str}.{doi_suffix}"),
            _ => format!("[{n}] {authors}. {title}. {venue_clean}, {year_str}.{doi_suffix}"),
        };
        entries.push(json!({ "index": n, "paperId": id, "text": rendered }));
    }

    let output = if format == "latex" {
        let mut s = String::from("\\begin{thebibliography}{99}\n");
        for e in &entries {
            let id = e["paperId"].as_str().unwrap_or("ref");
            let text = e["text"].as_str().unwrap_or("");
            s.push_str(&format!("\\bibitem{{{id}}} {text}\n"));
        }
        s.push_str("\\end{thebibliography}");
        s
    } else {
        entries
            .iter()
            .filter_map(|e| e["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };

    Ok(json!({
        "schema": "sciark-reference-render@1",
        "style": style,
        "format": format,
        "entries": entries,
        "output": output,
        "missing": missing,
    }))
}

// ---------------------------------------------------------------------------
// 2. Cross-section suggestScope & atomic batchApply
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuggestScopeParams {
    pub project_id: String,
    pub draft_id: String,
    #[serde(default)]
    pub section_keys: Option<Vec<String>>,
}

pub fn suggest_scope(conn: &Connection, input: SuggestScopeParams) -> Result<Value, CoreError> {
    let sections_raw: String = conn
        .query_row(
            "SELECT sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();
    let allowed: Option<HashSet<String>> = input
        .section_keys
        .filter(|list| !list.is_empty())
        .map(|list| list.into_iter().collect());

    let stock_words = [
        "具有重要意义",
        "随着社会的发展",
        "显而易见",
        "绝对",
        "百分之百",
    ];
    let mut suggestions = Vec::new();
    for sec in &sections {
        let key = sec.get("key").and_then(Value::as_str).unwrap_or("");
        if let Some(filter) = &allowed {
            if !filter.contains(key) {
                continue;
            }
        }
        let content = sec.get("content").and_then(Value::as_str).unwrap_or("");
        for (idx, para) in content.split("\n\n").enumerate() {
            let trimmed = para.trim();
            if trimmed.is_empty() {
                continue;
            }
            for w in stock_words {
                if trimmed.contains(w) {
                    suggestions.push(json!({
                        "sectionKey": key,
                        "blockIndex": idx,
                        "kind": "style_warning",
                        "matched": w,
                        "originalHash": sha256_text(trimmed),
                        "message": format!("检测到模板化或绝对化措辞「{w}」，建议改为可核查表述"),
                    }));
                }
            }
            if trimmed.chars().count() > 800 {
                suggestions.push(json!({
                    "sectionKey": key,
                    "blockIndex": idx,
                    "kind": "long_paragraph",
                    "originalHash": sha256_text(trimmed),
                    "message": "段落超过 800 字符，建议按论点拆分",
                }));
            }
        }
    }
    Ok(json!({
        "schema": "sciark-suggest-scope@1",
        "draftId": input.draft_id.trim(),
        "count": suggestions.len(),
        "suggestions": suggestions,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchItem {
    pub section_key: String,
    pub block_index: usize,
    pub expected_hash: String,
    pub new_text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchApplyParams {
    pub project_id: String,
    pub draft_id: String,
    pub items: Vec<BatchItem>,
}

pub fn batch_apply(conn: &Connection, input: BatchApplyParams) -> Result<Value, CoreError> {
    if input.items.is_empty() {
        return Err(CoreError::invalid_params("items must not be empty"));
    }
    let sections_raw: String = conn
        .query_row(
            "SELECT sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let mut sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();

    // First pass: validate every anchor hash atomically (all-or-nothing).
    let mut stale = Vec::new();
    for (idx, item) in input.items.iter().enumerate() {
        let found = sections
            .iter()
            .find(|s| s.get("key").and_then(Value::as_str) == Some(item.section_key.as_str()));
        let ok = found
            .and_then(|s| s.get("content").and_then(Value::as_str))
            .and_then(|c| c.split("\n\n").nth(item.block_index))
            .map(|p| sha256_text(p.trim()) == item.expected_hash.trim())
            .unwrap_or(false);
        if !ok {
            stale.push(json!({
                "index": idx,
                "sectionKey": item.section_key,
                "blockIndex": item.block_index,
                "reason": "stale_or_missing_anchor",
            }));
        }
    }
    if !stale.is_empty() {
        return Err(CoreError::new(
            ErrorCode::Conflict,
            format!(
                "batchApply aborted: {} anchor(s) stale or missing",
                stale.len()
            ),
        )
        .with_data(json!({ "stale": stale })));
    }

    // Second pass: apply all updates in memory then persist once.
    for item in &input.items {
        if let Some(sec) = sections
            .iter_mut()
            .find(|s| s.get("key").and_then(Value::as_str) == Some(item.section_key.as_str()))
        {
            let mut paras: Vec<String> = sec
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .split("\n\n")
                .map(|p| p.to_string())
                .collect();
            if item.block_index < paras.len() {
                paras[item.block_index] = item.new_text.clone();
                if let Some(obj) = sec.as_object_mut() {
                    obj.insert("content".to_string(), Value::String(paras.join("\n\n")));
                }
            }
        }
    }
    let updated_json = serde_json::to_string(&sections)
        .map_err(|err| CoreError::internal(format!("serialize sections: {err}")))?;
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE drafts SET sections=?1, updated_at=?2 WHERE id=?3 AND project_id=?4",
        params![
            updated_json,
            now,
            input.draft_id.trim(),
            input.project_id.trim()
        ],
    )
    .map_err(|err| CoreError::storage(format!("update draft sections: {err}")))?;
    Ok(json!({ "applied": input.items.len(), "draftId": input.draft_id.trim(), "updatedAt": now }))
}

// ---------------------------------------------------------------------------
// 3. Multi-format draft export (markdown / html / latex / docx OOXML xml)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportDraftParams {
    pub project_id: String,
    pub draft_id: String,
    pub format: String,
}

pub fn export_draft(
    conn: &Connection,
    workspace_dir: &Path,
    input: ExportDraftParams,
) -> Result<Value, CoreError> {
    let format = input.format.trim().to_ascii_lowercase();
    if !matches!(format.as_str(), "markdown" | "html" | "latex" | "docx") {
        return Err(CoreError::invalid_params(
            "format must be markdown, html, latex or docx",
        ));
    }
    let (title, sections_raw): (String, String) = conn
        .query_row(
            "SELECT title, sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();

    let (ext, content) = match format.as_str() {
        "markdown" => {
            let mut s = format!("# {title}\n\n");
            for sec in &sections {
                s.push_str(&format!(
                    "## {}\n\n{}\n\n",
                    sec.get("title").and_then(Value::as_str).unwrap_or(""),
                    sec.get("content").and_then(Value::as_str).unwrap_or("")
                ));
            }
            ("md", s)
        }
        "html" => {
            let mut s = format!(
                "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1>",
                html_escape(&title),
                html_escape(&title)
            );
            for sec in &sections {
                s.push_str(&format!(
                    "<h2>{}</h2><p>{}</p>",
                    html_escape(sec.get("title").and_then(Value::as_str).unwrap_or("")),
                    html_escape(sec.get("content").and_then(Value::as_str).unwrap_or(""))
                ));
            }
            s.push_str("</body></html>");
            ("html", s)
        }
        "latex" => {
            let mut s = format!("\\documentclass{{article}}\n\\title{{{title}}}\n\\begin{{document}}\n\\maketitle\n");
            for sec in &sections {
                s.push_str(&format!(
                    "\\section{{{}}}\n{}\n\n",
                    sec.get("title").and_then(Value::as_str).unwrap_or(""),
                    sec.get("content").and_then(Value::as_str).unwrap_or("")
                ));
            }
            s.push_str("\\end{document}\n");
            ("tex", s)
        }
        _ => {
            // Minimal deterministic WordprocessingML XML payload (ready for OOXML packaging).
            let mut s = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>",
            );
            s.push_str(&format!(
                "<w:p><w:r><w:t>{}</w:t></w:r></w:p>",
                html_escape(&title)
            ));
            for sec in &sections {
                s.push_str(&format!(
                    "<w:p><w:r><w:t>{}</w:t></w:r></w:p><w:p><w:r><w:t>{}</w:t></w:r></w:p>",
                    html_escape(sec.get("title").and_then(Value::as_str).unwrap_or("")),
                    html_escape(sec.get("content").and_then(Value::as_str).unwrap_or(""))
                ));
            }
            s.push_str("</w:body></w:document>");
            ("docx.xml", s)
        }
    };

    let exports_dir = workspace_dir.join("exports");
    fs::create_dir_all(&exports_dir)
        .map_err(|err| CoreError::storage(format!("create exports dir: {err}")))?;
    let stamp = Utc::now().format("%Y%m%d%H%M%S%3f");
    let file_path = exports_dir.join(format!("draft-{stamp}.{ext}"));
    let bytes = content.as_bytes();
    fs::write(&file_path, bytes)
        .map_err(|err| CoreError::storage(format!("write draft export: {err}")))?;

    Ok(json!({
        "format": format,
        "path": file_path.to_string_lossy(),
        "bytes": bytes.len(),
        "sha256": sha256_hex(bytes),
    }))
}

// ---------------------------------------------------------------------------
// 4. Cover / Rebuttal letter skeleton (never fabricates claims or author data)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LetterParams {
    pub project_id: String,
    pub kind: String,
    #[serde(default)]
    pub journal: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

pub fn letter_draft(conn: &Connection, input: LetterParams) -> Result<Value, CoreError> {
    let kind = input.kind.trim().to_ascii_lowercase();
    if !matches!(kind.as_str(), "cover" | "rebuttal") {
        return Err(CoreError::invalid_params("kind must be cover or rebuttal"));
    }
    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id=?1",
            params![input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("project not found"))?;
    let journal = input
        .journal
        .unwrap_or_else(|| "[期刊名称占位]".to_string());
    let notes = input.notes.unwrap_or_default();
    let skeleton = if kind == "cover" {
        format!(
            "尊敬的 {journal} 编辑部：\n\n谨提交课题《{title}》稿件（[请作者补充稿件编号与贡献摘要]）。\n\n作者确认项：\n- [待填写] 全体作者署名与单位\n- [待填写] 数据可用性与代码仓库说明\n- [待填写] 利益冲突与资金资助声明\n- [待填写] AI 辅助工具使用披露\n\n备注：{notes}"
        )
    } else {
        format!(
            "致审稿人与编辑：\n\n感谢对《{title}》提出的宝贵意见。以下为逐条回复骨架：\n\n1. [审稿意见 1 原文占位]\n   - 回复：[请作者补充修订说明与页码/段落锚点]\n2. [审稿意见 2 原文占位]\n   - 回复：[请作者补充修订说明与页码/段落锚点]\n\n备注：{notes}"
        )
    };
    Ok(json!({
        "schema": "sciark-letter-draft@1",
        "kind": kind,
        "journal": journal,
        "text": skeleton,
        "authorConfirmationRequired": true,
    }))
}

// ---------------------------------------------------------------------------
// 5. Figure library & deterministic evaluation
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FigureLibraryParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FigureEvalParams {
    pub project_id: String,
    pub figure_id: String,
}

pub fn figure_library(conn: &Connection, input: FigureLibraryParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let mut stmt = conn
        .prepare(
            "SELECT id, figure_key, title, kind, source_data, evidence_card_ids_json
             FROM figure_provenance WHERE project_id=?1 ORDER BY figure_key ASC",
        )
        .map_err(|err| CoreError::storage(format!("query figure_provenance: {err}")))?;
    let figures = stmt
        .query_map(params![pid], |r| {
            let id: String = r.get(0)?;
            let ev_raw: String = r.get(5)?;
            let ev_count = serde_json::from_str::<Vec<Value>>(&ev_raw)
                .map(|v| v.len())
                .unwrap_or(0);
            let source_data: String = r.get(4)?;
            Ok((
                id,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                !source_data.trim().is_empty(),
                ev_count,
            ))
        })
        .map_err(|err| CoreError::storage(format!("map figures: {err}")))?;
    let mut out = Vec::new();
    for row in figures {
        let (id, key, title, kind, has_source, ev_count) =
            row.map_err(|err| CoreError::storage(format!("read figure: {err}")))?;
        let open_revisions: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM figure_revisions WHERE project_id=?1 AND figure_id=?2 AND status='open'",
                params![pid, id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        out.push(json!({
            "id": id,
            "figureKey": key,
            "title": title,
            "kind": kind,
            "hasSourceData": has_source,
            "evidenceCount": ev_count,
            "openRevisions": open_revisions,
        }));
    }
    Ok(json!({ "schema": "sciark-figure-library@1", "figures": out }))
}

pub fn figure_evaluate(conn: &Connection, input: FigureEvalParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let fid = input.figure_id.trim();
    let (source_data, ev_raw): (String, String) = conn
        .query_row(
            "SELECT source_data, evidence_card_ids_json FROM figure_provenance WHERE id=?1 AND project_id=?2",
            params![fid, pid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CoreError::not_found("figure not found"))?;
    let ev_count = serde_json::from_str::<Vec<Value>>(&ev_raw)
        .map(|v| v.len())
        .unwrap_or(0);
    let open_revisions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM figure_revisions WHERE project_id=?1 AND figure_id=?2 AND status='open'",
            params![pid, fid],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut checks = Vec::new();
    checks.push(json!({
        "id": "source_data",
        "ok": !source_data.trim().is_empty(),
        "note": if source_data.trim().is_empty() { "缺少来源数据说明" } else { "已记录来源数据" }
    }));
    checks.push(json!({
        "id": "evidence_links",
        "ok": ev_count > 0,
        "note": if ev_count == 0 { "未关联证据卡" } else { "已关联证据卡" }
    }));
    checks.push(json!({
        "id": "open_revisions",
        "ok": open_revisions == 0,
        "note": if open_revisions > 0 { "尚有未关闭修订项" } else { "无未关闭修订项" }
    }));

    Ok(json!({ "schema": "sciark-figure-eval@1", "figureId": fid, "checks": checks }))
}
