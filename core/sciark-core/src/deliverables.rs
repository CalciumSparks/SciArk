//! Local deliverable preview/export (Phase 10.2) and deterministic 10-item LaTeX lint (Phase 10.3).
//!
//! Exports write only inside `<workspaceDir>/exports/<kind>-<timestamp>/` with a SHA-256 manifest,
//! never overwrite existing directories, and always include the AI/data truthfulness disclosure
//! checklist.

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn list_templates() -> Value {
    json!({
        "schema": "sciark-deliverables@1",
        "templates": [
            { "kind": "research-report", "title": "研究报告骨架", "formats": ["markdown", "json", "html"] },
            { "kind": "policy-brief", "title": "政策简报骨架", "formats": ["markdown", "json"] },
            { "kind": "systematic-review", "title": "系统综述包", "formats": ["markdown", "json", "csv"] },
            { "kind": "response-letter", "title": "审稿回复信骨架", "formats": ["markdown", "json"] },
            { "kind": "evidence-table", "title": "证据表", "formats": ["csv", "markdown", "json"] },
            { "kind": "submission-pack", "title": "论文投稿包", "formats": ["markdown", "json"] }
        ]
    })
}

const VALID_KINDS: [&str; 6] = [
    "research-report",
    "policy-brief",
    "systematic-review",
    "response-letter",
    "evidence-table",
    "submission-pack",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildParams {
    pub project_id: String,
    pub kind: String,
    #[serde(default)]
    pub simulated_data: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportParams {
    pub project_id: String,
    pub kind: String,
    #[serde(default)]
    pub simulated_data: bool,
}

pub fn build(conn: &Connection, input: BuildParams) -> Result<Value, CoreError> {
    let kind = input.kind.trim().to_ascii_lowercase();
    if !VALID_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "unknown deliverable kind '{kind}'"
        )));
    }
    let project_id = input.project_id.trim();
    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id=?1",
            params![project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::not_found(format!("project not found: {err}")))?;
    let evidence_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM evidence_cards WHERE project_id=?1",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let papers_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM papers WHERE project_id=?1",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let drafts_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM drafts WHERE project_id=?1",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let mut missing = Vec::new();
    if papers_count == 0 {
        missing.push("课题文献库为空");
    }
    if evidence_count == 0 {
        missing.push("尚未摘录证据卡");
    }
    if drafts_count == 0 {
        missing.push("尚未保存结构化文稿");
    }

    let disclosure = vec![
        json!({ "id": "ai-usage", "label": "AI 参与与辅助工具披露", "status": "needs_author_confirmation" }),
        json!({
            "id": "data-source",
            "label": if input.simulated_data { "数据真实性声明：当前标记包含模拟/合成数据，须在正文与图表中写明" } else { "数据来源与原始性声明" },
            "status": "needs_author_confirmation"
        }),
        json!({ "id": "author-info", "label": "作者姓名、单位、资金与利益冲突占位", "status": "needs_author_confirmation" }),
        json!({ "id": "peer-review-boundary", "label": "本地复核不替代同行评审或出版方检查", "status": "verified" }),
    ];

    let markdown = format!(
        "# {title} — {kind}\n\n- 课题文献：{papers_count} 篇\n- 证据卡：{evidence_count} 条\n- 结构化文稿：{drafts_count} 篇\n\n## 诚信与数据真实性声明（需作者确认）\n\n- [ ] AI 辅助使用披露\n- [ ] {}\n- [ ] 作者姓名 / 单位 / 利益冲突占位\n",
        if input.simulated_data {
            "包含模拟/合成数据声明（已标记）"
        } else {
            "真实数据来源核对"
        }
    );

    Ok(json!({
        "schema": "sciark-deliverable-preview@1",
        "projectId": project_id,
        "kind": kind,
        "simulatedData": input.simulated_data,
        "counts": {
            "papers": papers_count,
            "evidence": evidence_count,
            "drafts": drafts_count,
        },
        "missing": missing,
        "disclosure": disclosure,
        "markdown": markdown,
    }))
}

pub fn export_to_workspace(
    conn: &Connection,
    workspace_dir: &Path,
    input: ExportParams,
) -> Result<Value, CoreError> {
    let preview = build(
        conn,
        BuildParams {
            project_id: input.project_id,
            kind: input.kind.clone(),
            simulated_data: input.simulated_data,
        },
    )?;

    let exports_root = workspace_dir.join("exports");
    fs::create_dir_all(&exports_root)
        .map_err(|err| CoreError::storage(format!("cannot create exports directory: {err}")))?;

    let stamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let base_name = format!("{}-{stamp}", input.kind.trim().to_ascii_lowercase());
    let mut target_dir = exports_root.join(&base_name);
    let mut seq = 1u32;
    while target_dir.exists() {
        target_dir = exports_root.join(format!("{base_name}-{seq}"));
        seq += 1;
    }
    fs::create_dir_all(&target_dir)
        .map_err(|err| CoreError::storage(format!("cannot create export bundle dir: {err}")))?;

    let md_bytes = preview["markdown"]
        .as_str()
        .unwrap_or("")
        .as_bytes()
        .to_vec();
    let json_bytes = serde_json::to_vec_pretty(&preview).unwrap_or_default();

    fs::write(target_dir.join("README.md"), &md_bytes)
        .map_err(|err| CoreError::storage(format!("cannot write README.md: {err}")))?;
    fs::write(target_dir.join("bundle.json"), &json_bytes)
        .map_err(|err| CoreError::storage(format!("cannot write bundle.json: {err}")))?;

    let files = json!([
        { "name": "README.md", "bytes": md_bytes.len(), "sha256": sha256_hex(&md_bytes) },
        { "name": "bundle.json", "bytes": json_bytes.len(), "sha256": sha256_hex(&json_bytes) },
    ]);
    let manifest = json!({
        "schema": "sciark-export-manifest@1",
        "kind": input.kind,
        "simulatedData": input.simulated_data,
        "createdAt": Utc::now().to_rfc3339(),
        "files": files,
        "missing": preview["missing"],
    });
    fs::write(
        target_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|err| CoreError::storage(format!("cannot write manifest.json: {err}")))?;

    Ok(json!({
        "path": target_dir.to_string_lossy().to_string(),
        "files": files,
        "missing": preview["missing"],
        "disclosure": preview["disclosure"],
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LintParams {
    pub source: String,
    #[serde(default)]
    pub bib_keys: Vec<String>,
}

/// Deterministic 10-item LaTeX format & reference lint (no TeX binary required).
pub fn latex_lint(input: LintParams) -> Result<Value, CoreError> {
    let src = &input.source;
    let mut findings: Vec<Value> = Vec::new();
    let bib_set: HashSet<&str> = input.bib_keys.iter().map(|s| s.trim()).collect();

    let mut labels: HashMap<String, usize> = HashMap::new();
    let mut refs: HashSet<String> = HashSet::new();
    let mut cites: HashSet<String> = HashSet::new();
    let mut long_lines = 0usize;
    let mut cjk_lines = 0usize;
    let mut graphics = Vec::new();

    for (idx, line) in src.lines().enumerate() {
        let line_no = idx + 1;
        if line.chars().count() > 140 {
            long_lines += 1;
        }
        if line.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
            cjk_lines += 1;
        }
        for cmd in extract_braced(line, "\\label{") {
            *labels.entry(cmd.clone()).or_insert(0) += 1;
            if labels[&cmd] == 2 {
                findings.push(json!({ "rule": "duplicate_label", "severity": "error", "line": line_no, "detail": cmd }));
            }
        }
        for cmd in extract_braced(line, "\\ref{") {
            refs.insert(cmd);
        }
        for cmd in extract_braced(line, "\\cite{") {
            for k in cmd.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                cites.insert(k.to_string());
            }
        }
        for cmd in extract_braced(line, "\\includegraphics{") {
            graphics.push((line_no, cmd));
        }
    }

    // 1. undefined \cite
    for key in &cites {
        if !bib_set.is_empty() && !bib_set.contains(key.as_str()) {
            findings.push(json!({ "rule": "undefined_cite", "severity": "warning", "line": 0, "detail": key }));
        }
    }
    // 2. undefined \ref
    for r in &refs {
        if !labels.contains_key(r) {
            findings.push(
                json!({ "rule": "undefined_ref", "severity": "error", "line": 0, "detail": r }),
            );
        }
    }
    // 3. unreferenced labels (figures/tables)
    for l in labels.keys() {
        if (l.starts_with("fig:") || l.starts_with("tab:")) && !refs.contains(l) {
            findings.push(json!({ "rule": "unreferenced_float", "severity": "warning", "line": 0, "detail": l }));
        }
    }
    // 4. missing abstract
    if !src.contains("\\begin{abstract}") {
        findings.push(json!({ "rule": "missing_abstract", "severity": "info", "line": 0, "detail": "未见 abstract 环境" }));
    }
    // 5. missing keywords
    if !src.to_ascii_lowercase().contains("keyword") && !src.contains("关键词") {
        findings.push(json!({ "rule": "missing_keywords", "severity": "info", "line": 0, "detail": "未见关键词字段" }));
    }
    // 6. empty bibliography
    if !cites.is_empty() && bib_set.is_empty() {
        findings.push(json!({ "rule": "empty_bibliography", "severity": "warning", "line": 0, "detail": "存在 \\cite 但未提供 BibTeX 键" }));
    }
    // 7. CJK/Unicode mix note
    if cjk_lines > 0 && !src.contains("ctex") && !src.contains("xeCJK") {
        findings.push(json!({ "rule": "cjk_package_hint", "severity": "warning", "line": 0, "detail": format!("含 {cjk_lines} 行中文但未声明 ctex/xeCJK") }));
    }
    // 8. long line warning
    if long_lines > 0 {
        findings.push(json!({ "rule": "long_lines", "severity": "info", "line": 0, "detail": format!("{long_lines} 行超过 140 字符") }));
    }
    // 9. empty section check
    if src.contains("\\section{") && src.contains("\\section{}\n") {
        findings.push(json!({ "rule": "empty_section", "severity": "warning", "line": 0, "detail": "存在空 \\section{}" }));
    }
    // 10. includegraphics path hint
    for (line_no, path) in graphics {
        findings.push(json!({ "rule": "image_path_hint", "severity": "info", "line": line_no, "detail": format!("请确认图片文件存在：{path}") }));
    }

    Ok(json!({
        "schema": "sciark-latex-lint@1",
        "checkedRules": 10,
        "findings": findings,
        "count": findings.len(),
        "labels": labels.len(),
        "refs": refs.len(),
        "cites": cites.len(),
    }))
}

fn extract_braced(line: &str, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find(prefix) {
        let after = &rest[pos + prefix.len()..];
        if let Some(end) = after.find('}') {
            out.push(after[..end].trim().to_string());
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    out
}
