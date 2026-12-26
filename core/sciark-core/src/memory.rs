//! Three-layer auditable project memory (Phase 7.2, migration `009_memory`).
//!
//! - **L1 (`LIVE`)**: deterministic snapshot derived solely from local project tables via
//!   `memory.refresh` (no model call, idempotent by `(project_id, surface)` + SHA-256 fingerprint).
//! - **L2 (`CURATED`)**: user-confirmed summary entries referencing real entities (`sourceRefs`).
//! - **L3 (`SYNTHESIS`)**: cross-surface synthesis or explicit user preferences (`surface="preferences"`).
//!
//! No hidden vector memory is created and nothing leaves the device automatically.

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MAX_TITLE_CHARS: usize = 200;
const MAX_CONTENT_CHARS: usize = 4_000;
const MAX_SOURCE_REFS: usize = 32;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn validate_layer(layer: &str) -> Result<String, CoreError> {
    let normalized = layer.trim().to_ascii_uppercase();
    match normalized.as_str() {
        "L1" | "L2" | "L3" => Ok(normalized),
        _ => Err(CoreError::invalid_params(
            "layer must be one of L1, L2 or L3",
        )),
    }
}

fn validate_surface(surface: &str) -> Result<String, CoreError> {
    let normalized = surface.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.chars().count() > 64 {
        return Err(CoreError::invalid_params(
            "surface must be 1..=64 characters",
        ));
    }
    if !normalized
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(CoreError::invalid_params(
            "surface may only contain ASCII letters, digits, '_' or '-'",
        ));
    }
    Ok(normalized)
}

fn normalize_source_refs(raw: &[String]) -> Result<Vec<String>, CoreError> {
    if raw.len() > MAX_SOURCE_REFS {
        return Err(CoreError::invalid_params(format!(
            "sourceRefs must contain at most {MAX_SOURCE_REFS} items"
        )));
    }
    let mut out = Vec::new();
    for item in raw {
        let trimmed = item.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing: &String| existing == trimmed) {
            if trimmed.chars().count() > 160 {
                return Err(CoreError::invalid_params(
                    "each sourceRef must be at most 160 characters",
                ));
            }
            out.push(trimmed.to_string());
        }
    }
    Ok(out)
}

fn count_rows(conn: &Connection, sql: &str, project_id: &str) -> i64 {
    conn.query_row(sql, params![project_id], |row| row.get::<_, i64>(0))
        .unwrap_or(0)
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> Result<MemoryEntry, rusqlite::Error> {
    let refs_json: String = row.get(6)?;
    let source_refs: Vec<String> = serde_json::from_str(&refs_json).unwrap_or_default();
    Ok(MemoryEntry {
        id: row.get(0)?,
        project_id: row.get(1)?,
        layer: row.get(2)?,
        surface: row.get(3)?,
        title: row.get(4)?,
        content: row.get(5)?,
        source_refs,
        fingerprint: row.get(7)?,
        pinned: row.get::<_, i64>(8)? != 0,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntry {
    pub id: String,
    pub project_id: String,
    pub layer: String,
    pub surface: String,
    pub title: String,
    pub content: String,
    pub source_refs: Vec<String>,
    pub fingerprint: String,
    pub pinned: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListParams {
    pub project_id: String,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(default)]
    pub surface: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateParams {
    pub project_id: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(default)]
    pub surface: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
    #[serde(default)]
    pub source_refs: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportParams {
    pub project_id: String,
    #[serde(default)]
    pub format: Option<String>,
}

pub fn list(conn: &Connection, params: ListParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }
    let layer_filter = match params.layer {
        Some(raw) if !raw.trim().is_empty() => Some(validate_layer(&raw)?),
        _ => None,
    };
    let surface_filter = match params.surface {
        Some(raw) if !raw.trim().is_empty() => Some(validate_surface(&raw)?),
        _ => None,
    };

    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, layer, surface, title, content, source_refs_json,
                    fingerprint, pinned, created_at, updated_at
             FROM memory_entries
             WHERE project_id = ?1
               AND (?2 IS NULL OR layer = ?2)
               AND (?3 IS NULL OR surface = ?3)
             ORDER BY pinned DESC, layer ASC, surface ASC, updated_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("cannot list memory entries: {err}")))?;
    let rows = stmt
        .query_map(
            params![project_id, layer_filter, surface_filter],
            row_to_entry,
        )
        .map_err(|err| CoreError::storage(format!("cannot query memory entries: {err}")))?;
    let entries: Vec<MemoryEntry> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read memory row: {err}")))?;

    Ok(json!({
        "projectId": project_id,
        "entries": entries,
        "count": entries.len(),
    }))
}

/// Deterministically refresh L1 (`LIVE`) mirror rows from local project tables.
/// Repeating refresh with unchanged project state produces `changed: 0` and no duplicates.
pub fn refresh(conn: &Connection, params: ProjectParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }

    let (title, question, stage): (String, String, String) = conn
        .query_row(
            "SELECT title, question, stage FROM projects WHERE id = ?1",
            params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|err| CoreError::not_found(format!("project not found: {err}")))?;

    let papers = count_rows(
        conn,
        "SELECT COUNT(*) FROM papers WHERE project_id = ?1",
        project_id,
    );
    let evidence_total = count_rows(
        conn,
        "SELECT COUNT(*) FROM evidence_cards WHERE project_id = ?1",
        project_id,
    );
    let evidence_stale = count_rows(
        conn,
        "SELECT COUNT(*) FROM evidence_cards WHERE project_id = ?1 AND status != 'active'",
        project_id,
    );
    let claims_total = count_rows(
        conn,
        "SELECT COUNT(*) FROM claim_links WHERE project_id = ?1",
        project_id,
    );
    let claims_pending = count_rows(
        conn,
        "SELECT COUNT(*) FROM claim_links WHERE project_id = ?1 AND status = 'proposed'",
        project_id,
    );
    let drafts = count_rows(
        conn,
        "SELECT COUNT(*) FROM drafts WHERE project_id = ?1",
        project_id,
    );
    let glossary = count_rows(
        conn,
        "SELECT COUNT(*) FROM glossary_terms WHERE project_id = ?1",
        project_id,
    );
    let notes = count_rows(
        conn,
        "SELECT COUNT(*) FROM notes WHERE project_id = ?1",
        project_id,
    );
    let review_decisions = count_rows(
        conn,
        "SELECT COUNT(*) FROM review_decisions WHERE project_id = ?1",
        project_id,
    );
    let review_reports = count_rows(
        conn,
        "SELECT COUNT(*) FROM review_reports WHERE project_id = ?1",
        project_id,
    );

    let snapshots: Vec<(&str, &str, String, Vec<String>)> = vec![
        (
            "project",
            "课题概况与研究问题",
            format!("课题：{title}\n阶段：{stage}\n研究问题：{question}"),
            vec![format!("project:{project_id}")],
        ),
        (
            "library",
            "文献与笔记读数",
            format!("课题文献：{papers} 篇；资料库笔记：{notes} 条；术语表：{glossary} 条。"),
            vec![format!("papers:{papers}"), format!("notes:{notes}"), format!("glossary:{glossary}")],
        ),
        (
            "evidence",
            "证据与断言镜像",
            format!("证据卡：{evidence_total} 条（待复核/过期：{evidence_stale} 条）；断言连接：{claims_total} 条（待确认：{claims_pending} 条）。"),
            vec![format!("evidence:{evidence_total}"), format!("claims:{claims_total}")],
        ),
        (
            "writing",
            "成稿与复核状态",
            format!("结构化文稿：{drafts} 篇；复核处置：{review_decisions} 条；已保存复核报告：{review_reports} 份。"),
            vec![format!("drafts:{drafts}"), format!("review_reports:{review_reports}")],
        ),
    ];

    let now = now_iso();
    let mut changed = 0usize;

    for (surface, entry_title, content, refs) in snapshots {
        let refs_json = serde_json::to_string(&refs).unwrap_or_else(|_| "[]".to_string());
        let fp = sha256_hex(&format!("L1|{surface}|{entry_title}|{content}|{refs_json}"));
        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT id, fingerprint FROM memory_entries
                 WHERE project_id = ?1 AND layer = 'L1' AND surface = ?2",
                params![project_id, surface],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot check L1 memory: {err}")))?;

        match existing {
            Some((_, old_fp)) if old_fp == fp => {}
            Some((id, _)) => {
                conn.execute(
                    "UPDATE memory_entries
                     SET title = ?1, content = ?2, source_refs_json = ?3, fingerprint = ?4, updated_at = ?5
                     WHERE id = ?6 AND project_id = ?7",
                    params![entry_title, content, refs_json, fp, now, id, project_id],
                )
                .map_err(|err| CoreError::storage(format!("cannot update L1 memory: {err}")))?;
                changed += 1;
            }
            None => {
                let id = format!("mem-{}", Uuid::new_v4().simple());
                conn.execute(
                    "INSERT INTO memory_entries (id, project_id, layer, surface, title, content, source_refs_json, fingerprint, pinned, created_at, updated_at)
                     VALUES (?1, ?2, 'L1', ?3, ?4, ?5, ?6, ?7, 0, ?8, ?8)",
                    params![id, project_id, surface, entry_title, content, refs_json, fp, now],
                )
                .map_err(|err| CoreError::storage(format!("cannot insert L1 memory: {err}")))?;
                changed += 1;
            }
        }
    }

    let listed = list(
        conn,
        ListParams {
            project_id: project_id.to_string(),
            layer: None,
            surface: None,
        },
    )?;

    Ok(json!({
        "projectId": project_id,
        "refreshed": 4,
        "changed": changed,
        "entries": listed["entries"],
    }))
}

/// Update an existing memory entry or explicitly create an L2 (`CURATED`) / L3 (`SYNTHESIS`) entry.
/// L1 entries are read-only except for toggling `pinned`.
pub fn update(conn: &Connection, params: UpdateParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }

    if let Some(id_raw) = params
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let existing: MemoryEntry = conn
            .query_row(
                "SELECT id, project_id, layer, surface, title, content, source_refs_json,
                        fingerprint, pinned, created_at, updated_at
                 FROM memory_entries WHERE id = ?1 AND project_id = ?2",
                params![id_raw, project_id],
                row_to_entry,
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot read memory entry: {err}")))?
            .ok_or_else(|| CoreError::not_found("memory entry not found"))?;

        if existing.layer == "L1"
            && (params.title.is_some() || params.content.is_some() || params.source_refs.is_some())
        {
            return Err(CoreError::invalid_params(
                "L1 live mirror entries are read-only; only pinned may be updated",
            ));
        }

        let new_title = match params.title {
            Some(ref t) => {
                let trimmed = t.trim();
                if trimmed.is_empty() || trimmed.chars().count() > MAX_TITLE_CHARS {
                    return Err(CoreError::invalid_params(format!(
                        "title must be 1..={MAX_TITLE_CHARS} characters"
                    )));
                }
                trimmed.to_string()
            }
            None => existing.title.clone(),
        };
        let new_content = match params.content {
            Some(ref c) => {
                let trimmed = c.trim();
                if trimmed.is_empty() || trimmed.chars().count() > MAX_CONTENT_CHARS {
                    return Err(CoreError::invalid_params(format!(
                        "content must be 1..={MAX_CONTENT_CHARS} characters"
                    )));
                }
                trimmed.to_string()
            }
            None => existing.content.clone(),
        };
        let new_refs = match params.source_refs {
            Some(ref refs) => normalize_source_refs(refs)?,
            None => existing.source_refs.clone(),
        };
        let new_pinned = params.pinned.unwrap_or(existing.pinned);
        let refs_json = serde_json::to_string(&new_refs).unwrap_or_else(|_| "[]".to_string());
        let fp = sha256_hex(&format!(
            "{}|{}|{}|{}|{}",
            existing.layer, existing.surface, new_title, new_content, refs_json
        ));
        let now = now_iso();

        conn.execute(
            "UPDATE memory_entries
             SET title = ?1, content = ?2, source_refs_json = ?3, fingerprint = ?4, pinned = ?5, updated_at = ?6
             WHERE id = ?7 AND project_id = ?8",
            params![
                new_title,
                new_content,
                refs_json,
                fp,
                if new_pinned { 1 } else { 0 },
                now,
                id_raw,
                project_id
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot update memory entry: {err}")))?;

        let updated = MemoryEntry {
            id: existing.id,
            project_id: existing.project_id,
            layer: existing.layer,
            surface: existing.surface,
            title: new_title,
            content: new_content,
            source_refs: new_refs,
            fingerprint: fp,
            pinned: new_pinned,
            created_at: existing.created_at,
            updated_at: now,
        };
        return Ok(json!({ "entry": updated }));
    }

    // Create path: only L2 or L3 allowed explicitly.
    let layer = validate_layer(params.layer.as_deref().unwrap_or("L2"))?;
    if layer == "L1" {
        return Err(CoreError::invalid_params(
            "L1 entries are generated exclusively by memory.refresh",
        ));
    }
    let surface = validate_surface(params.surface.as_deref().unwrap_or("general"))?;
    let title = params
        .title
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "title must be 1..={MAX_TITLE_CHARS} characters"
        )));
    }
    let content = params
        .content
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if content.is_empty() || content.chars().count() > MAX_CONTENT_CHARS {
        return Err(CoreError::invalid_params(format!(
            "content must be 1..={MAX_CONTENT_CHARS} characters"
        )));
    }
    let refs = normalize_source_refs(&params.source_refs.unwrap_or_default())?;
    let pinned = params.pinned.unwrap_or(false);
    let refs_json = serde_json::to_string(&refs).unwrap_or_else(|_| "[]".to_string());
    let fp = sha256_hex(&format!("{layer}|{surface}|{title}|{content}|{refs_json}"));
    let id = format!("mem-{}", Uuid::new_v4().simple());
    let now = now_iso();

    conn.execute(
        "INSERT INTO memory_entries (id, project_id, layer, surface, title, content, source_refs_json, fingerprint, pinned, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            project_id,
            layer,
            surface,
            title,
            content,
            refs_json,
            fp,
            if pinned { 1 } else { 0 },
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot create memory entry: {err}")))?;

    for target in &refs {
        let link_id = format!("mlk-{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO memory_links (id, project_id, from_memory_id, to_memory_id, relation, target_type, target_id, created_at)
             VALUES (?1, ?2, ?3, '', 'references', 'source', ?4, ?5)",
            params![link_id, project_id, id, target, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot insert memory link: {err}")))?;
    }

    let created = MemoryEntry {
        id,
        project_id: project_id.to_string(),
        layer,
        surface,
        title,
        content,
        source_refs: refs,
        fingerprint: fp,
        pinned,
        created_at: now.clone(),
        updated_at: now,
    };
    Ok(json!({ "entry": created }))
}

pub fn delete(conn: &Connection, params: DeleteParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    let id = params.id.trim();
    if project_id.is_empty() || id.is_empty() {
        return Err(CoreError::invalid_params("projectId and id are required"));
    }
    conn.execute(
        "DELETE FROM memory_links WHERE project_id = ?1 AND (from_memory_id = ?2 OR to_memory_id = ?2)",
        params![project_id, id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete memory links: {err}")))?;
    let affected = conn
        .execute(
            "DELETE FROM memory_entries WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete memory entry: {err}")))?;
    if affected == 0 {
        return Err(CoreError::not_found("memory entry not found"));
    }
    Ok(json!({ "deleted": true, "id": id }))
}

/// Return a deterministic graph view of all memory entries and their layer/source edges.
pub fn graph(conn: &Connection, params: ProjectParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, layer, surface, title, content, source_refs_json,
                    fingerprint, pinned, created_at, updated_at
             FROM memory_entries WHERE project_id = ?1
             ORDER BY layer ASC, surface ASC, id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot query memory graph: {err}")))?;
    let entries: Vec<MemoryEntry> = stmt
        .query_map(params![project_id], row_to_entry)
        .map_err(|err| CoreError::storage(format!("cannot read memory graph: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot decode memory graph row: {err}")))?;

    let mut nodes: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "layer": entry.layer,
                "surface": entry.surface,
                "title": entry.title,
                "pinned": entry.pinned,
            })
        })
        .collect();

    let mut edges: Vec<Value> = Vec::new();
    let mut seen_refs: Vec<String> = Vec::new();

    for entry in &entries {
        if entry.layer == "L2" {
            for target in &entries {
                if target.layer == "L1" && target.surface == entry.surface {
                    edges.push(json!({
                        "from": entry.id,
                        "to": target.id,
                        "relation": "summarizes",
                    }));
                }
            }
        } else if entry.layer == "L3" {
            for target in &entries {
                if target.layer == "L2" {
                    edges.push(json!({
                        "from": entry.id,
                        "to": target.id,
                        "relation": "synthesizes",
                    }));
                }
            }
        }
        for r in &entry.source_refs {
            let ref_node_id = format!("ref:{r}");
            if !seen_refs.iter().any(|existing| existing == &ref_node_id) {
                seen_refs.push(ref_node_id.clone());
                nodes.push(json!({
                    "id": ref_node_id,
                    "layer": "SOURCE",
                    "surface": "source",
                    "title": r,
                    "pinned": false,
                }));
            }
            edges.push(json!({
                "from": entry.id,
                "to": format!("ref:{r}"),
                "relation": "references",
            }));
        }
    }

    Ok(json!({
        "schema": "sciark-memory-graph@1",
        "projectId": project_id,
        "nodes": nodes,
        "edges": edges,
    }))
}

pub fn export(conn: &Connection, params: ExportParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.trim();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }
    let format = params
        .format
        .as_deref()
        .unwrap_or("json")
        .trim()
        .to_ascii_lowercase();
    let listed = list(
        conn,
        ListParams {
            project_id: project_id.to_string(),
            layer: None,
            surface: None,
        },
    )?;

    match format.as_str() {
        "json" => Ok(json!({
            "schema": "sciark-memory-export@1",
            "format": "json",
            "projectId": project_id,
            "entries": listed["entries"],
        })),
        "markdown" | "md" => {
            let entries: Vec<MemoryEntry> =
                serde_json::from_value(listed["entries"].clone()).unwrap_or_default();
            let mut out = format!("# 项目记忆导出\n\n课题 ID：`{project_id}`\n\n");
            for layer in ["L1", "L2", "L3"] {
                let subset: Vec<&MemoryEntry> =
                    entries.iter().filter(|e| e.layer == layer).collect();
                if subset.is_empty() {
                    continue;
                }
                let heading = match layer {
                    "L1" => "## L1 · 实时镜像（LIVE）",
                    "L2" => "## L2 · 审阅摘要（CURATED）",
                    _ => "## L3 · 跨表面综合与偏好（SYNTHESIS）",
                };
                out.push_str(heading);
                out.push_str("\n\n");
                for entry in subset {
                    let pin = if entry.pinned { " [已固定]" } else { "" };
                    out.push_str(&format!(
                        "### {}（{}）{}\n\n{}\n",
                        entry.title, entry.surface, pin, entry.content
                    ));
                    if !entry.source_refs.is_empty() {
                        out.push_str(&format!("\n来源引用：{}\n", entry.source_refs.join(", ")));
                    }
                    out.push('\n');
                }
            }
            Ok(json!({
                "schema": "sciark-memory-export@1",
                "format": "markdown",
                "projectId": project_id,
                "markdown": out,
            }))
        }
        _ => Err(CoreError::invalid_params(
            "format must be one of json or markdown",
        )),
    }
}
