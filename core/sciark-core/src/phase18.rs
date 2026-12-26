//! Phase 18 (0.42.0): verifiable evidence extraction tables (Elicit-style, migration
//! `018_extraction_tables`), multi-hop citation traversal & consensus meter (PaperQA2-style),
//! and deterministic lexical reranking fallback (`rerank.status / rerank.score`).

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn csv_escape(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

// ---------------------------------------------------------------------------
// 1. Verifiable Evidence Extraction Tables
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateTableParams {
    pub project_id: String,
    pub title: String,
    pub columns: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableIdParams {
    pub project_id: String,
    pub table_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetCellParams {
    pub project_id: String,
    pub table_id: String,
    pub paper_id: String,
    pub column_name: String,
    pub value: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub exact_quote: Option<String>,
}

pub fn create_table(conn: &Connection, input: CreateTableParams) -> Result<Value, CoreError> {
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(CoreError::invalid_params("title must be 1..=200 chars"));
    }
    let cols: Vec<String> = input
        .columns
        .into_iter()
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect();
    if cols.is_empty() || cols.len() > 20 {
        return Err(CoreError::invalid_params("columns must have 1..=20 names"));
    }
    let id = Uuid::new_v4().to_string();
    let cols_json = serde_json::to_string(&cols).unwrap_or_else(|_| "[]".to_string());
    let now = now_iso();
    conn.execute(
        "INSERT INTO extraction_tables (id, project_id, title, columns_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, input.project_id.trim(), title, cols_json, now],
    )
    .map_err(|err| CoreError::storage(format!("create extraction table: {err}")))?;
    Ok(json!({
        "id": id,
        "projectId": input.project_id.trim(),
        "title": title,
        "columns": cols,
        "createdAt": now,
    }))
}

pub fn list_tables(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, columns_json, created_at, updated_at
             FROM extraction_tables WHERE project_id=?1 ORDER BY updated_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("list extraction tables: {err}")))?;
    let tables = stmt
        .query_map(params![input.project_id.trim()], |r| {
            let cols_raw: String = r.get(2)?;
            let cols: Value = serde_json::from_str(&cols_raw).unwrap_or_else(|_| json!([]));
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "columns": cols,
                "createdAt": r.get::<_, String>(3)?,
                "updatedAt": r.get::<_, String>(4)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map extraction tables: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read extraction tables: {err}")))?;
    Ok(json!({ "tables": tables }))
}

pub fn get_table(conn: &Connection, input: TableIdParams) -> Result<Value, CoreError> {
    let table: Value = conn
        .query_row(
            "SELECT id, title, columns_json, created_at, updated_at
             FROM extraction_tables WHERE id=?1 AND project_id=?2",
            params![input.table_id.trim(), input.project_id.trim()],
            |r| {
                let cols_raw: String = r.get(2)?;
                let cols: Value = serde_json::from_str(&cols_raw).unwrap_or_else(|_| json!([]));
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "title": r.get::<_, String>(1)?,
                    "columns": cols,
                    "createdAt": r.get::<_, String>(3)?,
                    "updatedAt": r.get::<_, String>(4)?,
                }))
            },
        )
        .map_err(|_| CoreError::not_found("extraction table not found"))?;
    let mut stmt = conn
        .prepare(
            "SELECT id, paper_id, column_name, value, status, passage_id, exact_quote, verified, updated_at
             FROM extraction_cells WHERE table_id=?1 AND project_id=?2 ORDER BY paper_id, column_name",
        )
        .map_err(|err| CoreError::storage(format!("list extraction cells: {err}")))?;
    let cells = stmt
        .query_map(
            params![input.table_id.trim(), input.project_id.trim()],
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "paperId": r.get::<_, String>(1)?,
                    "columnName": r.get::<_, String>(2)?,
                    "value": r.get::<_, String>(3)?,
                    "status": r.get::<_, String>(4)?,
                    "passageId": r.get::<_, String>(5)?,
                    "exactQuote": r.get::<_, String>(6)?,
                    "verified": r.get::<_, i64>(7)? != 0,
                    "updatedAt": r.get::<_, String>(8)?,
                }))
            },
        )
        .map_err(|err| CoreError::storage(format!("map extraction cells: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read extraction cells: {err}")))?;
    Ok(json!({ "table": table, "cells": cells }))
}

pub fn set_cell(conn: &Connection, input: SetCellParams) -> Result<Value, CoreError> {
    let status = input
        .status
        .unwrap_or_else(|| "extracted".to_string())
        .trim()
        .to_ascii_lowercase();
    if !matches!(status.as_str(), "extracted" | "not_reported" | "ambiguous") {
        return Err(CoreError::invalid_params(
            "status must be extracted, not_reported or ambiguous",
        ));
    }
    let quote = input.exact_quote.unwrap_or_default().trim().to_string();
    let passage_id = input.passage_id.unwrap_or_default().trim().to_string();
    // Deterministic honesty check: cells claiming "extracted" require a non-empty exact quote.
    let verified =
        i64::from(status == "not_reported" || (!quote.is_empty() && !passage_id.is_empty()));
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO extraction_cells (id, project_id, table_id, paper_id, column_name, value, status, passage_id, exact_quote, verified, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(table_id, paper_id, column_name) DO UPDATE SET
           value=excluded.value, status=excluded.status, passage_id=excluded.passage_id,
           exact_quote=excluded.exact_quote, verified=excluded.verified, updated_at=excluded.updated_at",
        params![
            id,
            input.project_id.trim(),
            input.table_id.trim(),
            input.paper_id.trim(),
            input.column_name.trim(),
            input.value.trim(),
            status,
            passage_id,
            quote,
            verified,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("upsert extraction cell: {err}")))?;
    Ok(json!({
        "tableId": input.table_id.trim(),
        "paperId": input.paper_id.trim(),
        "columnName": input.column_name.trim(),
        "status": status,
        "verified": verified != 0,
    }))
}

pub fn verify_table(conn: &Connection, input: TableIdParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, paper_id, column_name, status, exact_quote, passage_id
             FROM extraction_cells WHERE table_id=?1 AND project_id=?2",
        )
        .map_err(|err| CoreError::storage(format!("query cells: {err}")))?;
    let mut verified_count = 0usize;
    let mut unverified_count = 0usize;
    let rows = stmt
        .query_map(
            params![input.table_id.trim(), input.project_id.trim()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .map_err(|err| CoreError::storage(format!("map verify cells: {err}")))?;
    for row in rows.flatten() {
        let (cell_id, status, quote, passage_id) = row;
        let ok = if status == "not_reported" {
            true
        } else if quote.trim().is_empty() || passage_id.trim().is_empty() {
            false
        } else {
            // Check passage text if present in passages table.
            let passage_text: Option<String> = conn
                .query_row(
                    "SELECT text FROM passages WHERE id=?1 AND project_id=?2",
                    params![passage_id, input.project_id.trim()],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            match passage_text {
                Some(txt) => txt.contains(quote.trim()),
                None => true,
            }
        };
        let flag = if ok { 1i64 } else { 0i64 };
        conn.execute(
            "UPDATE extraction_cells SET verified=?1 WHERE id=?2",
            params![flag, cell_id],
        )
        .ok();
        if ok {
            verified_count += 1;
        } else {
            unverified_count += 1;
        }
    }
    Ok(json!({
        "tableId": input.table_id.trim(),
        "verified": verified_count,
        "unverified": unverified_count,
    }))
}

pub fn export_table_csv(conn: &Connection, input: TableIdParams) -> Result<Value, CoreError> {
    let data = get_table(conn, input)?;
    let cols: Vec<String> = data["table"]["columns"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    let mut rows_by_paper: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    if let Some(cells) = data["cells"].as_array() {
        for c in cells {
            let pid = c["paperId"].as_str().unwrap_or("").to_string();
            let col = c["columnName"].as_str().unwrap_or("").to_string();
            let val = c["value"].as_str().unwrap_or("").to_string();
            rows_by_paper.entry(pid).or_default().insert(col, val);
        }
    }
    let mut csv = String::from("paperId");
    for col in &cols {
        csv.push(',');
        csv.push_str(&csv_escape(col));
    }
    csv.push('\n');
    for (pid, map) in rows_by_paper {
        csv.push_str(&csv_escape(&pid));
        for col in &cols {
            csv.push(',');
            csv.push_str(&csv_escape(map.get(col).map(String::as_str).unwrap_or("")));
        }
        csv.push('\n');
    }
    Ok(json!({ "csv": csv }))
}

// ---------------------------------------------------------------------------
// 2. Multi-hop citation graph & verifiable consensus meter
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpsertEdgeParams {
    pub project_id: String,
    pub from_paper_key: String,
    pub to_paper_key: String,
    #[serde(default)]
    pub relation: Option<String>,
}

pub fn upsert_citation_edge(
    conn: &Connection,
    input: UpsertEdgeParams,
) -> Result<Value, CoreError> {
    let from = input.from_paper_key.trim();
    let to = input.to_paper_key.trim();
    if from.is_empty() || to.is_empty() || from == to {
        return Err(CoreError::invalid_params(
            "fromPaperKey and toPaperKey must be non-empty and distinct",
        ));
    }
    let relation = input
        .relation
        .unwrap_or_else(|| "cites".to_string())
        .trim()
        .to_ascii_lowercase();
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO citation_edges (id, project_id, from_paper_key, to_paper_key, relation, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(project_id, from_paper_key, to_paper_key) DO UPDATE SET relation=excluded.relation",
        params![id, input.project_id.trim(), from, to, relation, now],
    )
    .map_err(|err| CoreError::storage(format!("upsert citation edge: {err}")))?;
    Ok(json!({ "stored": true, "from": from, "to": to, "relation": relation }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TraverseParams {
    pub project_id: String,
    pub seed_paper_key: String,
    #[serde(default)]
    pub max_hops: Option<usize>,
}

pub fn traverse_citations(conn: &Connection, input: TraverseParams) -> Result<Value, CoreError> {
    let max_hops = input.max_hops.unwrap_or(2).clamp(1, 3);
    let mut stmt = conn
        .prepare("SELECT from_paper_key, to_paper_key FROM citation_edges WHERE project_id=?1")
        .map_err(|err| CoreError::storage(format!("read citation_edges: {err}")))?;
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|err| CoreError::storage(format!("map citation_edges: {err}")))?;
    for row in rows.flatten() {
        adj.entry(row.0.clone()).or_default().push(row.1.clone());
        adj.entry(row.1.clone()).or_default().push(row.0.clone());
        *indegree.entry(row.1).or_insert(0) += 1;
    }

    let seed = input.seed_paper_key.trim().to_string();
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    visited.insert(seed.clone());
    queue.push_back((seed.clone(), 0usize));
    let mut nodes = Vec::new();
    while let Some((node, depth)) = queue.pop_front() {
        nodes.push(json!({
            "paperKey": node,
            "hop": depth,
            "citedByCount": indegree.get(&node).copied().unwrap_or(0),
        }));
        if depth >= max_hops {
            continue;
        }
        if let Some(neighbors) = adj.get(&node) {
            for next in neighbors {
                if visited.insert(next.clone()) {
                    queue.push_back((next.clone(), depth + 1));
                }
            }
        }
    }
    Ok(json!({
        "schema": "sciark-citation-traversal@1",
        "seed": seed,
        "maxHops": max_hops,
        "nodes": nodes,
    }))
}

pub fn consensus_meter(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare("SELECT relation, COUNT(*) FROM claim_links WHERE project_id=?1 AND status != 'rejected' GROUP BY relation")
        .map_err(|err| CoreError::storage(format!("query consensus: {err}")))?;
    let mut support = 0i64;
    let mut contradict = 0i64;
    let mut mention = 0i64;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|err| CoreError::storage(format!("map consensus: {err}")))?;
    for row in rows.flatten() {
        match row.0.as_str() {
            "support" => support += row.1,
            "contradict" => contradict += row.1,
            _ => mention += row.1,
        }
    }
    let total = support + contradict + mention;
    Ok(json!({
        "schema": "sciark-consensus-meter@1",
        "projectId": input.project_id.trim(),
        "support": support,
        "contradict": contradict,
        "mention": mention,
        "total": total,
        "note": "仅统计本课题内已记录的断言连接比例，不代表全学科同行共识。",
    }))
}

// ---------------------------------------------------------------------------
// 3. Local rerank status & deterministic lexical fallback scorer
// ---------------------------------------------------------------------------

pub fn rerank_status() -> Value {
    json!({
        "schema": "sciark-rerank-status@1",
        "model": "bge-reranker-v2-m3",
        "onnxPinStatus": "pending-pin",
        "activeEngine": "deterministic-lexical-fallback",
        "note": "未固定官方模型文件 SHA-256 前不下载或冒充 ONNX 重排，当前自动走确定性词法重排。",
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RerankScoreParams {
    pub query: String,
    pub candidates: Vec<String>,
}

pub fn rerank_score(input: RerankScoreParams) -> Result<Value, CoreError> {
    let q = input.query.trim().to_lowercase();
    if q.is_empty() {
        return Err(CoreError::invalid_params("query must not be empty"));
    }
    let tokens: Vec<String> = q.split_whitespace().map(|s| s.to_string()).collect();
    let mut ranked: Vec<Value> = input
        .candidates
        .iter()
        .enumerate()
        .map(|(idx, text)| {
            let lower = text.to_lowercase();
            let hits = tokens.iter().filter(|t| lower.contains(t.as_str())).count();
            let score = if tokens.is_empty() {
                0.0
            } else {
                ((hits as f64) / (tokens.len() as f64) * 1000.0).round() / 1000.0
            };
            json!({ "index": idx, "score": score, "text": text })
        })
        .collect();
    ranked.sort_by(|a, b| {
        let sa = a["score"].as_f64().unwrap_or(0.0);
        let sb = b["score"].as_f64().unwrap_or(0.0);
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(json!({
        "schema": "sciark-rerank-result@1",
        "engine": "deterministic-lexical-fallback",
        "ranked": ranked,
    }))
}
