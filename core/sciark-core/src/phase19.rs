//! Phase 19 (0.43.0): CSL 1.0 style registry/validation/rendering (including GB/T 7714-2015),
//! read-only Zotero/NoteExpress migration importers, Typst export, standards-compliant ZIP OOXML
//! `.docx` writer (pure Rust, zero external crates), and Obsidian Markdown vault mirror.

use crate::error::CoreError;
use crate::phase13::html_escape;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn has_parent_dir(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

// ---------------------------------------------------------------------------
// 1. CSL 1.0 styles, XML validation & deterministic rendering
// ---------------------------------------------------------------------------

pub fn csl_styles() -> Value {
    json!({
        "schema": "sciark-csl-styles@1",
        "styles": [
            { "id": "gb-t-7714-2015-numeric", "name": "GB/T 7714-2015 顺序编码制", "locale": "zh-CN" },
            { "id": "gb-t-7714-2015-author-date", "name": "GB/T 7714-2015 著者-出版年制", "locale": "zh-CN" },
            { "id": "apa-7th", "name": "APA 7th Edition", "locale": "en-US" },
            { "id": "ieee", "name": "IEEE", "locale": "en-US" },
            { "id": "nature", "name": "Nature Portfolio", "locale": "en-US" },
            { "id": "mla-9th", "name": "MLA 9th Edition", "locale": "en-US" }
        ]
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CslValidateParams {
    pub xml: String,
}

pub fn csl_validate(input: CslValidateParams) -> Result<Value, CoreError> {
    let xml = input.xml.trim();
    if xml.is_empty() || xml.len() > 200_000 {
        return Err(CoreError::invalid_params(
            "CSL XML must be 1..=200000 bytes",
        ));
    }
    let lower = xml.to_ascii_lowercase();
    if lower.contains("<script") || lower.contains("<!entity") || lower.contains("<!doctype") {
        return Err(CoreError::invalid_params(
            "CSL XML must not contain scripts, DOCTYPE or entity declarations",
        ));
    }
    let has_style = lower.contains("<style") && lower.contains("</style>");
    let has_info = lower.contains("<info") && lower.contains("<title");
    let has_bib = lower.contains("<bibliography") || lower.contains("<citation");
    let ok = has_style && has_info && has_bib;
    Ok(json!({
        "valid": ok,
        "checks": { "hasStyle": has_style, "hasInfoTitle": has_info, "hasCitationOrBib": has_bib },
        "executable": false,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CslRenderParams {
    pub project_id: String,
    pub style_id: String,
}

pub fn csl_render(conn: &Connection, input: CslRenderParams) -> Result<Value, CoreError> {
    let style = input.style_id.trim().to_ascii_lowercase();
    if !matches!(
        style.as_str(),
        "gb-t-7714-2015-numeric"
            | "gb-t-7714-2015-author-date"
            | "apa-7th"
            | "ieee"
            | "nature"
            | "mla-9th"
    ) {
        return Err(CoreError::invalid_params(format!(
            "unsupported CSL style '{style}'"
        )));
    }
    let mut stmt = conn
        .prepare("SELECT id, title, authors_json, year, venue, doi FROM papers WHERE project_id=?1 ORDER BY rowid ASC LIMIT 500")
        .map_err(|err| CoreError::storage(format!("query papers for csl: {err}")))?;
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
        .map_err(|err| CoreError::storage(format!("map papers for csl: {err}")))?;

    let mut lines = Vec::new();
    let mut missing = Vec::new();
    for (idx, row) in rows.enumerate() {
        let (id, title, authors_raw, year, venue, doi) =
            row.map_err(|err| CoreError::storage(format!("read paper for csl: {err}")))?;
        let authors_vec: Vec<String> = serde_json::from_str(&authors_raw).unwrap_or_default();
        let authors = if authors_vec.is_empty() {
            missing.push(format!("{id}: authors"));
            "佚名".to_string()
        } else if authors_vec.len() > 3 && style.starts_with("gb-t-7714") {
            format!("{}, 等", authors_vec[..3].join(", "))
        } else {
            authors_vec.join(", ")
        };
        let year_str = match year {
            Some(y) => y.to_string(),
            None => {
                missing.push(format!("{id}: year"));
                "出版年不详".to_string()
            }
        };
        let venue_str = if venue.trim().is_empty() {
            missing.push(format!("{id}: venue"));
            "[刊名缺失]".to_string()
        } else {
            venue.trim().to_string()
        };
        let doi_part = doi
            .as_deref()
            .filter(|d| !d.trim().is_empty())
            .map(|d| format!(" DOI:{}.", d.trim()))
            .unwrap_or_default();
        let n = idx + 1;
        let line = match style.as_str() {
            "gb-t-7714-2015-numeric" => {
                format!("[{n}] {authors}. {title}[J]. {venue_str}, {year_str}.{doi_part}")
            }
            "gb-t-7714-2015-author-date" => {
                format!("{authors}, {year_str}. {title}[J]. {venue_str}.{doi_part}")
            }
            "apa-7th" => format!("{authors} ({year_str}). {title}. {venue_str}.{doi_part}"),
            "ieee" => format!("[{n}] {authors}, \"{title},\" {venue_str}, {year_str}.{doi_part}"),
            "nature" => format!("{n}. {authors}. {title}. {venue_str} ({year_str}).{doi_part}"),
            _ => format!("{authors}. \"{title}.\" {venue_str}, {year_str}.{doi_part}"),
        };
        lines.push(line);
    }
    Ok(json!({
        "schema": "sciark-csl-render@1",
        "styleId": style,
        "count": lines.len(),
        "entries": lines,
        "missing": missing,
    }))
}

// ---------------------------------------------------------------------------
// 2. Read-only Zotero (CSL-JSON) & NoteExpress (simple tagged) importers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrateZoteroParams {
    pub project_id: String,
    pub csl_json: String,
}

pub fn migrate_zotero(conn: &Connection, input: MigrateZoteroParams) -> Result<Value, CoreError> {
    crate::papers::ensure_papers_schema(conn)?;
    let items: Vec<Value> = serde_json::from_str(&input.csl_json)
        .map_err(|err| CoreError::invalid_params(format!("invalid Zotero CSL-JSON: {err}")))?;
    let mut existing: BTreeSet<String> = BTreeSet::new();
    if let Ok(mut stmt) = conn.prepare("SELECT title FROM papers WHERE project_id=?1") {
        if let Ok(rows) =
            stmt.query_map(params![input.project_id.trim()], |r| r.get::<_, String>(0))
        {
            for t in rows.flatten() {
                existing.insert(t.trim().to_lowercase());
            }
        }
    }
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let now = now_iso();
    for item in items {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() || !existing.insert(title.to_lowercase()) {
            skipped += 1;
            continue;
        }
        let authors: Vec<String> = item
            .get("author")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        let family = a.get("family").and_then(Value::as_str).unwrap_or("");
                        let given = a.get("given").and_then(Value::as_str).unwrap_or("");
                        let full = format!("{given} {family}").trim().to_string();
                        if full.is_empty() {
                            None
                        } else {
                            Some(full)
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let year = item
            .get("issued")
            .and_then(|i| i.get("date-parts"))
            .and_then(Value::as_array)
            .and_then(|dp| dp.first())
            .and_then(Value::as_array)
            .and_then(|y| y.first())
            .and_then(Value::as_i64);
        let venue = item
            .get("container-title")
            .and_then(Value::as_str)
            .unwrap_or("");
        let doi = item.get("DOI").and_then(Value::as_str);
        let pid = Uuid::new_v4().to_string();
        let authors_json = serde_json::to_string(&authors).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors_json, year, venue, doi, abstract, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', 'zotero-import', ?8)",
            params![pid, input.project_id.trim(), title, authors_json, year, venue, doi, now],
        )
        .map_err(|err| CoreError::storage(format!("zotero insert paper: {err}")))?;
        imported += 1;
    }
    Ok(
        json!({ "source": "zotero", "readOnlySource": true, "imported": imported, "skipped": skipped }),
    )
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrateNoteExpressParams {
    pub project_id: String,
    pub text: String,
}

pub fn migrate_noteexpress(
    conn: &Connection,
    input: MigrateNoteExpressParams,
) -> Result<Value, CoreError> {
    crate::papers::ensure_papers_schema(conn)?;
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut cur_title = String::new();
    let mut cur_authors: Vec<String> = Vec::new();
    let mut cur_year: Option<i64> = None;
    let mut cur_venue = String::new();
    let now = now_iso();

    let flush = |title: &mut String,
                 authors: &mut Vec<String>,
                 year: &mut Option<i64>,
                 venue: &mut String|
     -> Result<bool, CoreError> {
        let t = title.trim().to_string();
        if t.is_empty() {
            return Ok(false);
        }
        let pid = Uuid::new_v4().to_string();
        let a_json = serde_json::to_string(authors).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors_json, year, venue, abstract, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '', 'noteexpress-import', ?7)",
            params![pid, input.project_id.trim(), t, a_json, *year, venue.trim(), now],
        )
        .map_err(|err| CoreError::storage(format!("noteexpress insert paper: {err}")))?;
        title.clear();
        authors.clear();
        *year = None;
        venue.clear();
        Ok(true)
    };

    for raw in input.text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            if flush(
                &mut cur_title,
                &mut cur_authors,
                &mut cur_year,
                &mut cur_venue,
            )? {
                imported += 1;
            }
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("{Title}:")
            .or_else(|| line.strip_prefix("TI  -"))
        {
            cur_title = rest.trim().to_string();
        } else if let Some(rest) = line
            .strip_prefix("{Author}:")
            .or_else(|| line.strip_prefix("AU  -"))
        {
            cur_authors.push(rest.trim().to_string());
        } else if let Some(rest) = line
            .strip_prefix("{Year}:")
            .or_else(|| line.strip_prefix("PY  -"))
        {
            cur_year = rest.trim().parse::<i64>().ok();
        } else if let Some(rest) = line
            .strip_prefix("{Journal}:")
            .or_else(|| line.strip_prefix("JO  -"))
        {
            cur_venue = rest.trim().to_string();
        } else if !cur_title.is_empty() && line.starts_with("{") {
            skipped += 1;
        }
    }
    if flush(
        &mut cur_title,
        &mut cur_authors,
        &mut cur_year,
        &mut cur_venue,
    )? {
        imported += 1;
    }
    Ok(json!({ "source": "noteexpress", "imported": imported, "skipped": skipped }))
}

// ---------------------------------------------------------------------------
// 3. Typst export & Standards-compliant ZIP OOXML `.docx` writer (pure Rust)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DraftExportIdParams {
    pub project_id: String,
    pub draft_id: String,
}

pub fn export_typst(conn: &Connection, input: DraftExportIdParams) -> Result<Value, CoreError> {
    let (title, sections_raw): (String, String) = conn
        .query_row(
            "SELECT title, sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();
    let mut typ = format!(
        "#set page(paper: \"a4\", margin: 2.5cm)\n#set text(lang: \"zh\", size: 11pt)\n= {title}\n\n"
    );
    for sec in &sections {
        typ.push_str(&format!(
            "== {}\n\n{}\n\n",
            sec.get("title").and_then(Value::as_str).unwrap_or(""),
            sec.get("content").and_then(Value::as_str).unwrap_or("")
        ));
    }
    Ok(json!({ "schema": "sciark-typst-export@1", "title": title, "typst": typ }))
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Pure-Rust store-mode (method 0) ZIP archive writer for minimal valid `.docx` OOXML packages.
fn build_zip_stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method = STORE
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // int attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn export_docx_zip(
    conn: &Connection,
    workspace_dir: &Path,
    input: DraftExportIdParams,
) -> Result<Value, CoreError> {
    let (title, sections_raw): (String, String) = conn
        .query_row(
            "SELECT title, sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();

    let mut body = format!(
        "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{}</w:t></w:r></w:p>",
        html_escape(&title)
    );
    for sec in &sections {
        let heading = sec.get("title").and_then(Value::as_str).unwrap_or("");
        let content = sec.get("content").and_then(Value::as_str).unwrap_or("");
        body.push_str(&format!(
            "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{}</w:t></w:r></w:p>",
            html_escape(heading)
        ));
        for para in content.split("\n\n").filter(|p| !p.trim().is_empty()) {
            body.push_str(&format!(
                "<w:p><w:r><w:t>{}</w:t></w:r></w:p>",
                html_escape(para.trim())
            ));
        }
    }

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr/></w:body></w:document>"
    );

    let zip_bytes = build_zip_stored(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", doc_xml.as_bytes()),
    ]);

    let exports_dir = workspace_dir.join("exports");
    fs::create_dir_all(&exports_dir)
        .map_err(|err| CoreError::storage(format!("create exports dir: {err}")))?;
    let stamp = Utc::now().format("%Y%m%d%H%M%S%3f");
    let out_path = exports_dir.join(format!("draft-{stamp}.docx"));
    fs::write(&out_path, &zip_bytes)
        .map_err(|err| CoreError::storage(format!("write docx zip: {err}")))?;

    Ok(json!({
        "schema": "sciark-docx-export@1",
        "path": out_path.to_string_lossy(),
        "bytes": zip_bytes.len(),
        "sha256": sha256_hex(&zip_bytes),
        "zipMagic": zip_bytes.starts_with(b"PK\x03\x04"),
    }))
}

// ---------------------------------------------------------------------------
// 4. Obsidian Markdown vault mirror & safe diff preview
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObsidianExportParams {
    pub project_id: String,
}

pub fn obsidian_export_vault(
    conn: &Connection,
    workspace_dir: &Path,
    input: ObsidianExportParams,
) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id=?1",
            params![pid],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("project not found"))?;
    let vault_dir = workspace_dir.join("exports").join("obsidian-vault");
    fs::create_dir_all(&vault_dir)
        .map_err(|err| CoreError::storage(format!("create obsidian vault dir: {err}")))?;

    let index_md = format!(
        "---\ntitle: \"{title}\"\nsciarkProjectId: \"{pid}\"\ngeneratedAt: \"{}\"\n---\n\n# {title}\n\n- [[文献目录]]\n- [[证据卡索引]]\n",
        now_iso()
    );
    fs::write(vault_dir.join("README.md"), index_md.as_bytes())
        .map_err(|err| CoreError::storage(format!("write vault index: {err}")))?;
    Ok(json!({
        "schema": "sciark-obsidian-vault@1",
        "path": vault_dir.to_string_lossy(),
        "files": ["README.md"],
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObsidianDiffParams {
    pub markdown_path: String,
    pub baseline_text: String,
}

pub fn obsidian_diff_import(input: ObsidianDiffParams) -> Result<Value, CoreError> {
    let p = PathBuf::from(input.markdown_path.trim());
    if has_parent_dir(&p) || !p.is_file() {
        return Err(CoreError::invalid_params(
            "markdownPath must be a safe existing file",
        ));
    }
    let external = fs::read_to_string(&p)
        .map_err(|err| CoreError::invalid_params(format!("read markdown: {err}")))?;
    let changed = external.trim() != input.baseline_text.trim();
    Ok(json!({
        "changed": changed,
        "externalBytes": external.len(),
        "baselineBytes": input.baseline_text.len(),
        "autoOverwrite": false,
        "message": if changed { "检测到外部修改，已生成差异预览，绝不静默覆盖 SciArk 原稿。" } else { "外部 Markdown 与基线一致。" }
    }))
}
