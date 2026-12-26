//! Phase 5 (0.28.0): figure/table provenance and local color accessibility hints.
//!
//! A figure record ties a draft figure/table/chart key to its source data, evidence cards,
//! material and parameters. Contrast and pairwise color distances are deterministic
//! approximations only; they never replace a color-vision-deficiency simulation or a
//! publisher's accessibility check.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::drafts;
use crate::error::CoreError;
use crate::store::now_iso8601;

const MAX_KEY_CHARS: usize = 80;
const MAX_TITLE_CHARS: usize = 200;
const MAX_SOURCE_CHARS: usize = 2000;
const MAX_NOTES_CHARS: usize = 2000;
const MAX_PARAMS_BYTES: usize = 10_000;
const MAX_EVIDENCE_IDS: usize = 20;
const MAX_COLORS_SAVE: usize = 20;
const MAX_COLORS_CHECK: usize = 40;
const COLOR_SCHEMA: &str = "sciark-colors@1";
const CVD_BOUNDARY: &str = "对比度与色差仅为近似提示，不替代色觉障碍模拟或出版方检查。";
const PAIRWISE_NOTE: &str = "近似提示；不等同色觉障碍模拟";
const PAIRWISE_DISTINGUISHABLE_RATIO: f64 = 1.5;
pub const FIGURE_KINDS: &[&str] = &["figure", "table", "chart"];

// ---------------------------------------------------------------------------
// Color math
// ---------------------------------------------------------------------------

/// Parse `#rgb` or `#rrggbb` (case-insensitive) into 0..=255 channels.
fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let trimmed = value.trim();
    let digits = trimmed.strip_prefix('#')?;
    let expand = |ch: char| -> Option<u8> {
        let digit = ch.to_digit(16)? as u8;
        Some(digit * 17)
    };
    match digits.len() {
        3 => {
            let mut chars = digits.chars();
            let r = expand(chars.next()?)?;
            let g = expand(chars.next()?)?;
            let b = expand(chars.next()?)?;
            Some([r, g, b])
        }
        6 => {
            if !digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return None;
            }
            let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
            let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
            let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
            Some([r, g, b])
        }
        _ => None,
    }
}

fn normalize_hex(value: &str) -> Option<String> {
    parse_hex(value).map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"))
}

fn channel_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(rgb: [u8; 3]) -> f64 {
    0.2126 * channel_linear(rgb[0])
        + 0.7152 * channel_linear(rgb[1])
        + 0.0722 * channel_linear(rgb[2])
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// WCAG contrast ratio between two colors (`#rgb` or `#rrggbb`), 1.0..=21.0.
/// Returns `None` for invalid colors.
pub fn contrast_ratio(a: &str, b: &str) -> Option<f64> {
    let ca = parse_hex(a)?;
    let cb = parse_hex(b)?;
    let la = relative_luminance(ca);
    let lb = relative_luminance(cb);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    Some((lighter + 0.05) / (darker + 0.05))
}

fn parse_color_list(values: &[String], max: usize) -> Result<Vec<String>, CoreError> {
    if values.is_empty() || values.len() > max {
        return Err(CoreError::invalid_params(format!(
            "colors must contain between 1 and {max} entries"
        )));
    }
    values
        .iter()
        .map(|value| {
            normalize_hex(value).ok_or_else(|| {
                CoreError::invalid_params(format!(
                    "colors entries must be #rgb or #rrggbb hex values: {value}"
                ))
            })
        })
        .collect()
}

fn parse_background(value: Option<&str>) -> Result<String, CoreError> {
    match value {
        None => Ok("#ffffff".to_string()),
        Some(raw) if raw.trim().is_empty() => Ok("#ffffff".to_string()),
        Some(raw) => normalize_hex(raw).ok_or_else(|| {
            CoreError::invalid_params("background must be a #rgb or #rrggbb hex value")
        }),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorCheckParams {
    pub colors: Vec<String>,
    #[serde(default)]
    pub background: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorContrastItem {
    pub color: String,
    pub ratio: f64,
    /// `AA` (>= 4.5), `AA_large` (>= 3.0) or `fail`.
    pub level: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PairwiseContrast {
    pub first: String,
    pub second: String,
    pub ratio: f64,
    pub distinguishable: bool,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ColorCheckSummary {
    pub total: usize,
    pub aa: usize,
    pub aa_large: usize,
    pub fail: usize,
    pub similar_pairs: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColorCheckResult {
    pub schema: String,
    pub background: String,
    pub colors: Vec<ColorContrastItem>,
    pub pairwise: Vec<PairwiseContrast>,
    pub cvd_boundary: String,
    pub summary: ColorCheckSummary,
}

fn color_report(colors: &[String], background: &str) -> Result<ColorCheckResult, CoreError> {
    let background_rgb = parse_hex(background).ok_or_else(|| {
        CoreError::invalid_params("background must be a #rgb or #rrggbb hex value")
    })?;
    let background_luminance = relative_luminance(background_rgb);
    let mut items = Vec::with_capacity(colors.len());
    let mut aa = 0usize;
    let mut aa_large = 0usize;
    let mut fail = 0usize;
    for color in colors {
        let rgb = parse_hex(color)
            .ok_or_else(|| CoreError::invalid_params(format!("invalid color: {color}")))?;
        let luminance = relative_luminance(rgb);
        let (lighter, darker) = if luminance >= background_luminance {
            (luminance, background_luminance)
        } else {
            (background_luminance, luminance)
        };
        let raw_ratio = (lighter + 0.05) / (darker + 0.05);
        let ratio = round2(raw_ratio);
        let level = if raw_ratio >= 4.5 {
            aa += 1;
            "AA"
        } else if raw_ratio >= 3.0 {
            aa_large += 1;
            "AA_large"
        } else {
            fail += 1;
            "fail"
        };
        items.push(ColorContrastItem {
            color: color.clone(),
            ratio,
            level: level.to_string(),
        });
    }
    let mut pairwise = Vec::new();
    let mut similar_pairs = 0usize;
    for i in 0..colors.len() {
        for j in (i + 1)..colors.len() {
            let ratio = contrast_ratio(&colors[i], &colors[j]).unwrap_or(1.0);
            let distinguishable = ratio >= PAIRWISE_DISTINGUISHABLE_RATIO;
            if !distinguishable {
                similar_pairs += 1;
            }
            pairwise.push(PairwiseContrast {
                first: colors[i].clone(),
                second: colors[j].clone(),
                ratio: round2(ratio),
                distinguishable,
                note: PAIRWISE_NOTE.to_string(),
            });
        }
    }
    Ok(ColorCheckResult {
        schema: COLOR_SCHEMA.to_string(),
        background: background.to_string(),
        colors: items,
        pairwise,
        cvd_boundary: CVD_BOUNDARY.to_string(),
        summary: ColorCheckSummary {
            total: colors.len(),
            aa,
            aa_large,
            fail,
            similar_pairs,
        },
    })
}

/// `figure.colorCheck`: pure contrast report for a palette against a background.
pub fn color_check(params: ColorCheckParams) -> Result<ColorCheckResult, CoreError> {
    let colors = parse_color_list(&params.colors, MAX_COLORS_CHECK)?;
    let background = parse_background(params.background.as_deref())?;
    color_report(&colors, &background)
}

// ---------------------------------------------------------------------------
// Figure provenance CRUD
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FigureRecord {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub figure_key: String,
    pub title: String,
    pub kind: String,
    pub source_data: String,
    pub evidence_card_ids: Vec<String>,
    pub material_id: String,
    pub parameters: Value,
    pub colors: Vec<String>,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
    pub contrast: ColorCheckResult,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    pub figure_key: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub source_data: Option<String>,
    #[serde(default)]
    pub evidence_card_ids: Option<Vec<String>>,
    #[serde(default)]
    pub material_id: Option<String>,
    #[serde(default)]
    pub parameters: Option<Value>,
    #[serde(default)]
    pub colors: Option<Vec<String>>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FigureListResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub figures: Vec<FigureRecord>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FigureGetResult {
    pub figure: FigureRecord,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FigureDeleteResult {
    pub deleted: bool,
}

fn validate_figure_key(raw: &str) -> Result<String, CoreError> {
    let key = raw.trim().to_string();
    if key.is_empty() {
        return Err(CoreError::invalid_params("params.figureKey is required"));
    }
    if key.chars().count() > MAX_KEY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "figureKey must be at most {MAX_KEY_CHARS} characters"
        )));
    }
    if key.chars().any(|ch| ch.is_control()) {
        return Err(CoreError::invalid_params(
            "figureKey must not contain control characters",
        ));
    }
    Ok(key)
}

fn validate_text(
    field: &str,
    raw: Option<&str>,
    default: &str,
    max_chars: usize,
) -> Result<String, CoreError> {
    let value = raw.map(str::trim).unwrap_or(default).to_string();
    if value.chars().count() > max_chars {
        return Err(CoreError::invalid_params(format!(
            "{field} must be at most {max_chars} characters"
        )));
    }
    Ok(value)
}

fn resolve_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<String, CoreError> {
    let requested = draft_id.map(str::trim).filter(|value| !value.is_empty());
    match requested {
        Some(id) => {
            let draft = drafts::get_draft(conn, project_id, Some(id))?.ok_or_else(|| {
                CoreError::not_found(format!("draft not found in this project: {id}"))
            })?;
            Ok(draft.id)
        }
        None => Ok(drafts::get_draft(conn, project_id, None)?
            .map(|draft| draft.id)
            .unwrap_or_default()),
    }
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

fn placeholder_contrast() -> ColorCheckResult {
    ColorCheckResult {
        schema: COLOR_SCHEMA.to_string(),
        background: "#ffffff".to_string(),
        colors: Vec::new(),
        pairwise: Vec::new(),
        cvd_boundary: CVD_BOUNDARY.to_string(),
        summary: ColorCheckSummary::default(),
    }
}

fn load_figure(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<FigureRecord>, CoreError> {
    let row = conn
        .query_row(
            "SELECT id, project_id, draft_id, figure_key, title, kind, source_data, \
             evidence_card_ids_json, material_id, parameters_json, colors_json, notes, created_at, updated_at \
             FROM figure_provenance WHERE project_id=?1 AND id=?2",
            params![project_id, id],
            |row| {
                let evidence_ids_json: String = row.get(7)?;
                let parameters_json: String = row.get(9)?;
                let colors_json: String = row.get(10)?;
                let evidence_card_ids: Vec<String> =
                    serde_json::from_str(&evidence_ids_json).unwrap_or_default();
                let parameters: Value =
                    serde_json::from_str(&parameters_json).unwrap_or_else(|_| serde_json::json!({}));
                let raw_colors: Vec<String> = serde_json::from_str(&colors_json).unwrap_or_default();
                let colors: Vec<String> = raw_colors
                    .iter()
                    .filter_map(|color| normalize_hex(color))
                    .collect();
                Ok(FigureRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    draft_id: row.get(2)?,
                    figure_key: row.get(3)?,
                    title: row.get(4)?,
                    kind: row.get(5)?,
                    source_data: row.get(6)?,
                    evidence_card_ids,
                    material_id: row.get(8)?,
                    parameters,
                    colors,
                    notes: row.get(11)?,
                    created_at: row.get(12)?,
                    updated_at: row.get(13)?,
                    contrast: placeholder_contrast(),
                })
            },
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read figure provenance: {err}")))?;
    let Some(mut figure) = row else {
        return Ok(None);
    };
    figure.contrast = color_report(&figure.colors, "#ffffff")?;
    Ok(Some(figure))
}

/// `figure.save`: create or update one figure provenance record (keyed by
/// `projectId + draftId + figureKey`).
pub fn save(conn: &Connection, params: SaveParams) -> Result<FigureGetResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let figure_key = validate_figure_key(&params.figure_key)?;
    let title = validate_text(
        "title",
        params.title.as_deref(),
        &figure_key,
        MAX_TITLE_CHARS,
    )?;
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("figure")
        .to_string();
    if !FIGURE_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(
            "kind must be figure, table or chart",
        ));
    }
    let source_data = validate_text(
        "sourceData",
        params.source_data.as_deref(),
        "",
        MAX_SOURCE_CHARS,
    )?;
    let notes = validate_text("notes", params.notes.as_deref(), "", MAX_NOTES_CHARS)?;

    let mut evidence_card_ids: Vec<String> = Vec::new();
    if let Some(ids) = params.evidence_card_ids.as_deref() {
        if ids.len() > MAX_EVIDENCE_IDS {
            return Err(CoreError::invalid_params(format!(
                "evidenceCardIds may contain at most {MAX_EVIDENCE_IDS} entries"
            )));
        }
        for raw in ids {
            let id = raw.trim().to_string();
            if id.is_empty() {
                return Err(CoreError::invalid_params(
                    "evidenceCardIds entries must be non-empty strings",
                ));
            }
            if evidence_card_ids.contains(&id) {
                continue;
            }
            let exists: i64 = if table_exists(conn, "evidence_cards")? {
                conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM evidence_cards WHERE project_id=?1 AND id=?2)",
                    params![project_id, id],
                    |row| row.get(0),
                )
                .map_err(|err| CoreError::storage(format!("cannot check evidence card: {err}")))?
            } else {
                0
            };
            if exists == 0 {
                return Err(CoreError::not_found(format!(
                    "evidence card not found in this project: {id}"
                )));
            }
            evidence_card_ids.push(id);
        }
    }

    let material_id = params
        .material_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if !material_id.is_empty() {
        let exists: i64 = if table_exists(conn, "materials")? {
            conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM materials WHERE project_id=?1 AND id=?2)",
                params![project_id, material_id],
                |row| row.get(0),
            )
            .map_err(|err| CoreError::storage(format!("cannot check material: {err}")))?
        } else {
            0
        };
        if exists == 0 {
            return Err(CoreError::not_found(format!(
                "material not found in this project: {material_id}"
            )));
        }
    }

    let parameters = match params.parameters {
        None | Some(Value::Null) => serde_json::json!({}),
        Some(value @ Value::Object(_)) => value,
        Some(_) => {
            return Err(CoreError::invalid_params(
                "parameters must be a JSON object",
            ))
        }
    };
    let parameters_json = parameters.to_string();
    if parameters_json.len() > MAX_PARAMS_BYTES {
        return Err(CoreError::invalid_params(format!(
            "parameters must serialize to at most {MAX_PARAMS_BYTES} bytes"
        )));
    }

    let colors: Vec<String> = match params.colors.as_deref() {
        None => Vec::new(),
        Some(values) => {
            if values.len() > MAX_COLORS_SAVE {
                return Err(CoreError::invalid_params(format!(
                    "colors may contain at most {MAX_COLORS_SAVE} entries"
                )));
            }
            parse_color_list(values, MAX_COLORS_SAVE)?
        }
    };
    let evidence_ids_json = serde_json::to_string(&evidence_card_ids)
        .map_err(|err| CoreError::internal(format!("cannot encode evidenceCardIds: {err}")))?;
    let colors_json = serde_json::to_string(&colors)
        .map_err(|err| CoreError::internal(format!("cannot encode colors: {err}")))?;

    let now = now_iso8601();
    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM figure_provenance WHERE project_id=?1 AND draft_id=?2 AND figure_key=?3",
            params![project_id, draft_id, figure_key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot query figure provenance: {err}")))?;
    let id = match existing_id {
        Some(id) => {
            conn.execute(
                "UPDATE figure_provenance SET title=?4, kind=?5, source_data=?6, evidence_card_ids_json=?7, \
                 material_id=?8, parameters_json=?9, colors_json=?10, notes=?11, updated_at=?12 \
                 WHERE project_id=?1 AND id=?2 AND draft_id=?3",
                params![
                    project_id,
                    id,
                    draft_id,
                    title,
                    kind,
                    source_data,
                    evidence_ids_json,
                    material_id,
                    parameters_json,
                    colors_json,
                    notes,
                    now
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot update figure provenance: {err}")))?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO figure_provenance(id, project_id, draft_id, figure_key, title, kind, source_data, \
                 evidence_card_ids_json, material_id, parameters_json, colors_json, notes, created_at, updated_at) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?13)",
                params![
                    id,
                    project_id,
                    draft_id,
                    figure_key,
                    title,
                    kind,
                    source_data,
                    evidence_ids_json,
                    material_id,
                    parameters_json,
                    colors_json,
                    notes,
                    now
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot insert figure provenance: {err}")))?;
            id
        }
    };
    let figure = load_figure(conn, &project_id, &id)?.ok_or_else(|| {
        CoreError::internal("figure provenance disappeared after save".to_string())
    })?;
    Ok(FigureGetResult { figure })
}

/// `figure.list`: project figures for one draft (newest draft for `projectId` when
/// `draftId` is omitted), ordered by `figureKey` ascending.
pub fn list(conn: &Connection, params: ListParams) -> Result<FigureListResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let mut figures = Vec::new();
    if !draft_id.is_empty() {
        let mut stmt = conn
            .prepare(
                "SELECT id, project_id, draft_id, figure_key, title, kind, source_data, \
                 evidence_card_ids_json, material_id, parameters_json, colors_json, notes, created_at, updated_at \
                 FROM figure_provenance WHERE project_id=?1 AND draft_id=?2 ORDER BY figure_key ASC",
            )
            .map_err(|err| CoreError::storage(format!("cannot query figure provenance: {err}")))?;
        let rows = stmt
            .query_map(params![project_id, draft_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                ))
            })
            .map_err(|err| CoreError::storage(format!("cannot query figure provenance: {err}")))?;
        for row in rows {
            let (
                id,
                project_id,
                draft_id,
                figure_key,
                title,
                kind,
                source_data,
                evidence_ids_json,
                material_id,
                parameters_json,
                colors_json,
                notes,
                created_at,
                updated_at,
            ) = row.map_err(|err| CoreError::storage(format!("cannot read figure row: {err}")))?;
            let evidence_card_ids: Vec<String> =
                serde_json::from_str(&evidence_ids_json).unwrap_or_default();
            let parameters: Value =
                serde_json::from_str(&parameters_json).unwrap_or_else(|_| serde_json::json!({}));
            let colors: Vec<String> = serde_json::from_str::<Vec<String>>(&colors_json)
                .unwrap_or_default()
                .iter()
                .filter_map(|color| normalize_hex(color))
                .collect();
            let contrast = color_report(&colors, "#ffffff")?;
            figures.push(FigureRecord {
                id,
                project_id,
                draft_id,
                figure_key,
                title,
                kind,
                source_data,
                evidence_card_ids,
                material_id,
                parameters,
                colors,
                notes,
                created_at,
                updated_at,
                contrast,
            });
        }
    }
    Ok(FigureListResult {
        schema: crate::review::FIGURE_SCHEMA.to_string(),
        project_id,
        draft_id,
        figures,
    })
}

/// `figure.get`: one figure provenance record by id.
pub fn get(conn: &Connection, params: IdParams) -> Result<FigureGetResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let figure = load_figure(conn, &project_id, id)?
        .ok_or_else(|| CoreError::not_found(format!("figure not found in this project: {id}")))?;
    Ok(FigureGetResult { figure })
}

/// `figure.delete`: remove one figure provenance record.
pub fn delete(conn: &Connection, params: IdParams) -> Result<FigureDeleteResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let changed = conn
        .execute(
            "DELETE FROM figure_provenance WHERE project_id=?1 AND id=?2",
            params![project_id, id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete figure provenance: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found(format!(
            "figure not found in this project: {id}"
        )));
    }
    Ok(FigureDeleteResult { deleted: true })
}

// ---------------------------------------------------------------------------
// Phase 9.3: reproducible figure pack metadata and revision items
// (migration `012_figure_revisions`; scripts are stored only, never executed)
// ---------------------------------------------------------------------------
use chrono::Utc;
use serde_json::json;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevisionAddParams {
    pub project_id: String,
    pub figure_id: String,
    pub item: String,
    #[serde(default)]
    pub anchor: Option<String>,
    #[serde(default)]
    pub script: Option<String>,
    #[serde(default)]
    pub environment: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevisionListParams {
    pub project_id: String,
    pub figure_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevisionResolveParams {
    pub project_id: String,
    pub figure_id: String,
    pub revision_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportPackParams {
    pub project_id: String,
    pub figure_id: String,
}

pub fn revision_add(conn: &Connection, input: RevisionAddParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let figure_id = input.figure_id.trim();
    let fig = load_figure(conn, project_id, figure_id)?
        .ok_or_else(|| CoreError::not_found("figure not found in this project"))?;
    let item = validate_text("item", Some(&input.item), "", 1000)?;
    if item.is_empty() {
        return Err(CoreError::invalid_params("item is required"));
    }
    let anchor = validate_text("anchor", input.anchor.as_deref(), "", 300)?;
    let now = Utc::now().to_rfc3339();

    if input.script.is_some() || input.environment.is_some() {
        let script = validate_text("script", input.script.as_deref(), "", 20_000)?;
        let env = validate_text("environment", input.environment.as_deref(), "", 2_000)?;
        conn.execute(
            "INSERT INTO figure_pack_meta (figure_id, project_id, script, environment, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(figure_id) DO UPDATE SET script=excluded.script, environment=excluded.environment, updated_at=excluded.updated_at",
            params![fig.id, project_id, script, env, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot save figure pack meta: {err}")))?;
    }

    let max_ver: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM figure_revisions WHERE project_id=?1 AND figure_id=?2",
            params![project_id, figure_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let version = max_ver + 1;
    let rev_id = format!("frv-{}", uuid::Uuid::new_v4().simple());
    conn.execute(
        "INSERT INTO figure_revisions (id, project_id, figure_id, version, item, anchor, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'open', ?7, ?7)",
        params![rev_id, project_id, figure_id, version, item, anchor, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert figure revision: {err}")))?;

    Ok(json!({
        "revision": {
            "id": rev_id,
            "projectId": project_id,
            "figureId": figure_id,
            "version": version,
            "item": item,
            "anchor": anchor,
            "status": "open",
            "createdAt": now,
            "updatedAt": now,
        }
    }))
}

pub fn revision_list(conn: &Connection, input: RevisionListParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let figure_id = input.figure_id.trim();
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, figure_id, version, item, anchor, status, created_at, updated_at
             FROM figure_revisions WHERE project_id=?1 AND figure_id=?2
             ORDER BY version DESC, id DESC",
        )
        .map_err(|err| CoreError::storage(format!("cannot list figure revisions: {err}")))?;
    let revisions: Vec<Value> = stmt
        .query_map(params![project_id, figure_id], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "projectId": row.get::<_, String>(1)?,
                "figureId": row.get::<_, String>(2)?,
                "version": row.get::<_, i64>(3)?,
                "item": row.get::<_, String>(4)?,
                "anchor": row.get::<_, String>(5)?,
                "status": row.get::<_, String>(6)?,
                "createdAt": row.get::<_, String>(7)?,
                "updatedAt": row.get::<_, String>(8)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot query figure revisions: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot decode figure revision: {err}")))?;
    Ok(json!({ "revisions": revisions, "count": revisions.len() }))
}

pub fn revision_resolve(
    conn: &Connection,
    input: RevisionResolveParams,
) -> Result<Value, CoreError> {
    let status = input.status.trim().to_ascii_lowercase();
    if !matches!(status.as_str(), "open" | "done" | "dismissed") {
        return Err(CoreError::invalid_params(
            "status must be open, done or dismissed",
        ));
    }
    let now = Utc::now().to_rfc3339();
    let changed = conn
        .execute(
            "UPDATE figure_revisions SET status=?1, updated_at=?2 WHERE project_id=?3 AND figure_id=?4 AND id=?5",
            params![
                status,
                now,
                input.project_id.trim(),
                input.figure_id.trim(),
                input.revision_id.trim()
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot resolve figure revision: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found("figure revision not found"));
    }
    Ok(json!({ "updated": true, "id": input.revision_id.trim(), "status": status }))
}

pub fn export_pack(conn: &Connection, input: ExportPackParams) -> Result<Value, CoreError> {
    use sha2::{Digest, Sha256};
    let project_id = input.project_id.trim();
    let figure_id = input.figure_id.trim();
    let fig = load_figure(conn, project_id, figure_id)?
        .ok_or_else(|| CoreError::not_found("figure not found in this project"))?;
    let (script, environment): (String, String) = conn
        .query_row(
            "SELECT script, environment FROM figure_pack_meta WHERE project_id=?1 AND figure_id=?2",
            params![project_id, figure_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap_or_default();
    let revs = revision_list(
        conn,
        RevisionListParams {
            project_id: project_id.to_string(),
            figure_id: figure_id.to_string(),
        },
    )?;
    let pack = json!({
        "schema": "sciark-figure-pack@1",
        "executable": false,
        "figure": fig,
        "script": script,
        "environment": environment,
        "revisions": revs["revisions"],
    });
    let canonical = serde_json::to_string(&pack).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    let sha256: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(json!({
        "schema": "sciark-figure-pack@1",
        "sha256": sha256,
        "bytes": canonical.len(),
        "pack": pack,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_ratio_known_values_and_hex_forms() {
        let black_white = contrast_ratio("#000000", "#ffffff").unwrap();
        assert!((black_white - 21.0).abs() < 1e-9);
        assert_eq!(contrast_ratio("#000", "#fff"), Some(black_white));
        // #777777 on white is ~4.48 (below AA 4.5); #767676 is ~4.54 (AA).
        let grey = contrast_ratio("#777777", "#ffffff").unwrap();
        assert!((grey - 4.48).abs() < 0.01, "{grey}");
        assert!(contrast_ratio("#767676", "#ffffff").unwrap() >= 4.5);
        assert!(contrast_ratio("not-a-color", "#ffffff").is_none());
        assert!(contrast_ratio("#12345", "#ffffff").is_none());
    }

    #[test]
    fn color_check_levels_pairwise_and_limits() {
        let report = color_check(ColorCheckParams {
            colors: vec![
                "#000000".to_string(),
                "#767676".to_string(),
                "#cccccc".to_string(),
                "#cccccc".to_string(),
            ],
            background: None,
        })
        .unwrap();
        assert_eq!(report.background, "#ffffff");
        assert_eq!(report.colors[0].level, "AA");
        assert_eq!(report.colors[1].level, "AA");
        assert_eq!(report.colors[2].level, "fail");
        assert_eq!(report.summary.aa, 2);
        assert_eq!(report.summary.fail, 2);
        assert_eq!(report.pairwise.len(), 6);
        assert_eq!(report.summary.similar_pairs, 1);
        assert!(!report.pairwise.last().unwrap().distinguishable);

        let too_many: Vec<String> = vec!["#000000".to_string(); 41];
        assert!(color_check(ColorCheckParams {
            colors: too_many,
            background: None
        })
        .is_err());
        assert!(color_check(ColorCheckParams {
            colors: vec!["nope".to_string()],
            background: None
        })
        .is_err());
        assert!(color_check(ColorCheckParams {
            colors: vec!["#000000".to_string()],
            background: Some("#12".to_string())
        })
        .is_err());
    }
}
