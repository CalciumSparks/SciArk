//! Literature screening decisions, deterministic PRISMA counts, and script-free SVG/CSV
//! export (Phase 10.1, migration `013_screening`).

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn validate_stage(raw: &str) -> Result<String, CoreError> {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "title_abstract" | "fulltext" => Ok(s),
        _ => Err(CoreError::invalid_params(
            "stage must be title_abstract or fulltext",
        )),
    }
}

fn validate_decision(raw: &str) -> Result<String, CoreError> {
    let d = raw.trim().to_ascii_lowercase();
    match d.as_str() {
        "include" | "exclude" | "maybe" => Ok(d),
        _ => Err(CoreError::invalid_params(
            "decision must be include, exclude or maybe",
        )),
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn csv_escape(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreeningDecision {
    pub id: String,
    pub project_id: String,
    pub paper_key: String,
    pub title: String,
    pub authors: String,
    pub year: String,
    pub doi: String,
    pub source: String,
    pub stage: String,
    pub decision: String,
    pub reason: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetParams {
    pub project_id: String,
    pub paper_key: String,
    pub stage: String,
    pub decision: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GetParams {
    pub project_id: String,
    pub paper_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

fn row_to_decision(row: &rusqlite::Row<'_>) -> Result<ScreeningDecision, rusqlite::Error> {
    Ok(ScreeningDecision {
        id: row.get(0)?,
        project_id: row.get(1)?,
        paper_key: row.get(2)?,
        title: row.get(3)?,
        authors: row.get(4)?,
        year: row.get(5)?,
        doi: row.get(6)?,
        source: row.get(7)?,
        stage: row.get(8)?,
        decision: row.get(9)?,
        reason: row.get(10)?,
        notes: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

pub fn set(conn: &Connection, input: SetParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let paper_key = input.paper_key.trim();
    if paper_key.is_empty() || paper_key.chars().count() > 240 {
        return Err(CoreError::invalid_params("paperKey must be 1..=240 chars"));
    }
    let stage = validate_stage(&input.stage)?;
    let decision = validate_decision(&input.decision)?;
    let title: String = input
        .title
        .unwrap_or_default()
        .trim()
        .chars()
        .take(500)
        .collect();
    let authors: String = input
        .authors
        .unwrap_or_default()
        .trim()
        .chars()
        .take(400)
        .collect();
    let year: String = input
        .year
        .unwrap_or_default()
        .trim()
        .chars()
        .take(20)
        .collect();
    let doi: String = input
        .doi
        .unwrap_or_default()
        .trim()
        .chars()
        .take(200)
        .collect();
    let source: String = input
        .source
        .unwrap_or_default()
        .trim()
        .chars()
        .take(120)
        .collect();
    let reason: String = input
        .reason
        .unwrap_or_default()
        .trim()
        .chars()
        .take(400)
        .collect();
    let notes: String = input
        .notes
        .unwrap_or_default()
        .trim()
        .chars()
        .take(2000)
        .collect();
    let now = now_iso();

    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM screening_decisions WHERE project_id=?1 AND paper_key=?2 AND stage=?3",
            params![project_id, paper_key, stage],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot check screening decision: {err}")))?;

    let id = match existing_id {
        Some(eid) => {
            conn.execute(
                "UPDATE screening_decisions
                 SET decision=?1, reason=?2, notes=?3,
                     title=CASE WHEN ?4!='' THEN ?4 ELSE title END,
                     authors=CASE WHEN ?5!='' THEN ?5 ELSE authors END,
                     year=CASE WHEN ?6!='' THEN ?6 ELSE year END,
                     doi=CASE WHEN ?7!='' THEN ?7 ELSE doi END,
                     source=CASE WHEN ?8!='' THEN ?8 ELSE source END,
                     updated_at=?9
                 WHERE id=?10 AND project_id=?11",
                params![
                    decision, reason, notes, title, authors, year, doi, source, now, eid,
                    project_id
                ],
            )
            .map_err(|err| {
                CoreError::storage(format!("cannot update screening decision: {err}"))
            })?;
            eid
        }
        None => {
            let new_id = format!("scr-{}", Uuid::new_v4().simple());
            conn.execute(
                "INSERT INTO screening_decisions
                 (id, project_id, paper_key, title, authors, year, doi, source, stage, decision, reason, notes, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
                params![new_id, project_id, paper_key, title, authors, year, doi, source, stage, decision, reason, notes, now],
            )
            .map_err(|err| CoreError::storage(format!("cannot insert screening decision: {err}")))?;
            new_id
        }
    };

    let row = conn
        .query_row(
            "SELECT id, project_id, paper_key, title, authors, year, doi, source, stage, decision, reason, notes, created_at, updated_at
             FROM screening_decisions WHERE id=?1 AND project_id=?2",
            params![id, project_id],
            row_to_decision,
        )
        .map_err(|err| CoreError::storage(format!("cannot reload screening decision: {err}")))?;

    Ok(json!({ "decision": row }))
}

pub fn get(conn: &Connection, input: GetParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, paper_key, title, authors, year, doi, source, stage, decision, reason, notes, created_at, updated_at
             FROM screening_decisions WHERE project_id=?1 AND paper_key=?2 ORDER BY stage ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot get screening decisions: {err}")))?;
    let rows: Vec<ScreeningDecision> = stmt
        .query_map(
            params![input.project_id.trim(), input.paper_key.trim()],
            row_to_decision,
        )
        .map_err(|err| CoreError::storage(format!("cannot query screening decisions: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read screening row: {err}")))?;
    Ok(json!({ "decisions": rows }))
}

pub fn list(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, paper_key, title, authors, year, doi, source, stage, decision, reason, notes, created_at, updated_at
             FROM screening_decisions WHERE project_id=?1 ORDER BY updated_at DESC, id DESC",
        )
        .map_err(|err| CoreError::storage(format!("cannot list screening decisions: {err}")))?;
    let rows: Vec<ScreeningDecision> = stmt
        .query_map(params![input.project_id.trim()], row_to_decision)
        .map_err(|err| CoreError::storage(format!("cannot query screening decisions: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read screening row: {err}")))?;
    Ok(json!({ "decisions": rows, "count": rows.len() }))
}

pub fn prisma(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let listed = list(
        conn,
        ProjectParams {
            project_id: project_id.to_string(),
        },
    )?;
    let decisions: Vec<ScreeningDecision> =
        serde_json::from_value(listed["decisions"].clone()).unwrap_or_default();

    let ta_total = decisions
        .iter()
        .filter(|d| d.stage == "title_abstract")
        .count();
    let ta_excluded = decisions
        .iter()
        .filter(|d| d.stage == "title_abstract" && d.decision == "exclude")
        .count();
    let ft_total = decisions.iter().filter(|d| d.stage == "fulltext").count();
    let ft_excluded = decisions
        .iter()
        .filter(|d| d.stage == "fulltext" && d.decision == "exclude")
        .count();
    let ft_included = decisions
        .iter()
        .filter(|d| d.stage == "fulltext" && d.decision == "include")
        .count();

    let mut missing = Vec::new();
    let identified = if ta_total > 0 {
        Some(ta_total)
    } else {
        missing.push("缺少题录初筛记录（title_abstract）");
        None
    };
    let fulltext_assessed = if ft_total > 0 {
        Some(ft_total)
    } else {
        missing.push("缺少全文复筛记录（fulltext）");
        None
    };
    let included = if ft_total > 0 {
        Some(ft_included)
    } else {
        None
    };

    let fmt_opt = |v: Option<usize>| match v {
        Some(n) => format!("{n}"),
        None => "待补记录".to_string(),
    };
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"320\" viewBox=\"0 0 640 320\">\
<rect width=\"640\" height=\"320\" fill=\"#FAF9F5\"/>\
<rect x=\"40\" y=\"30\" width=\"240\" height=\"52\" rx=\"8\" fill=\"#DBEAF0\" stroke=\"#1B4D63\"/>\
<text x=\"160\" y=\"61\" text-anchor=\"middle\" font-size=\"13\" fill=\"#111C24\">{}</text>\
<rect x=\"40\" y=\"120\" width=\"240\" height=\"52\" rx=\"8\" fill=\"#DBEAF0\" stroke=\"#1B4D63\"/>\
<text x=\"160\" y=\"151\" text-anchor=\"middle\" font-size=\"13\" fill=\"#111C24\">{}</text>\
<rect x=\"360\" y=\"120\" width=\"240\" height=\"52\" rx=\"8\" fill=\"#F7E4DB\" stroke=\"#B8492A\"/>\
<text x=\"480\" y=\"151\" text-anchor=\"middle\" font-size=\"13\" fill=\"#8A341A\">{}</text>\
<rect x=\"40\" y=\"210\" width=\"240\" height=\"52\" rx=\"8\" fill=\"#DFEFE6\" stroke=\"#2F7350\"/>\
<text x=\"160\" y=\"241\" text-anchor=\"middle\" font-size=\"13\" fill=\"#1F5238\">{}</text>\
<rect x=\"360\" y=\"210\" width=\"240\" height=\"52\" rx=\"8\" fill=\"#F7E4DB\" stroke=\"#B8492A\"/>\
<text x=\"480\" y=\"241\" text-anchor=\"middle\" font-size=\"13\" fill=\"#8A341A\">{}</text>\
</svg>",
        xml_escape(&format!("题录筛查：{}" , fmt_opt(identified))),
        xml_escape(&format!("全文评估：{}", fmt_opt(fulltext_assessed))),
        xml_escape(&format!("初筛排除：{ta_excluded}")),
        xml_escape(&format!("最终纳入：{}", fmt_opt(included))),
        xml_escape(&format!("全文排除：{ft_excluded}")),
    );

    Ok(json!({
        "schema": "sciark-prisma@1",
        "projectId": project_id,
        "counts": {
            "identified": identified,
            "titleAbstractScreened": ta_total,
            "titleAbstractExcluded": ta_excluded,
            "fulltextAssessed": fulltext_assessed,
            "fulltextExcluded": ft_excluded,
            "included": included,
        },
        "missing": missing,
        "svg": svg,
    }))
}

pub fn export_csv(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let listed = list(conn, input)?;
    let decisions: Vec<ScreeningDecision> =
        serde_json::from_value(listed["decisions"].clone()).unwrap_or_default();
    let mut csv =
        String::from("paperKey,stage,decision,title,authors,year,doi,source,reason,notes\n");
    for d in &decisions {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&d.paper_key),
            csv_escape(&d.stage),
            csv_escape(&d.decision),
            csv_escape(&d.title),
            csv_escape(&d.authors),
            csv_escape(&d.year),
            csv_escape(&d.doi),
            csv_escape(&d.source),
            csv_escape(&d.reason),
            csv_escape(&d.notes),
        ));
    }
    Ok(json!({
        "schema": "sciark-screening-csv@1",
        "count": decisions.len(),
        "csv": csv,
    }))
}
