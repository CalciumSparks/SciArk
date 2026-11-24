//! Paper annotations for `papers.annotations`, `papers.saveAnnotation` and
//! `papers.deleteAnnotation` (M3.3).
//!
//! Geometry is stored **normalized to the page box** (`0..1`) so the same record can be
//! drawn by the Windows, GTK and Android renderers and flattened into a PDF copy by
//! [`crate::annotated_pdf`]. Records live in the `paper_annotations` table; the table is
//! additive and created lazily by the first save, while reads of a profile that never
//! saved an annotation stay side-effect free.

use rusqlite::{params_from_iter, types::Value as SqlValue, Connection, OptionalExtension};

use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// Default highlight color, matching the contract example.
pub const DEFAULT_COLOR: &str = "#f2c14e";
/// Default opacity for `highlight`/`rect`/`note` fills.
pub const DEFAULT_OPACITY: f64 = 0.35;
/// Clamp floor of [`PaperAnnotation::opacity`].
pub const MIN_OPACITY: f64 = 0.05;
/// Clamp ceiling of [`PaperAnnotation::opacity`].
pub const MAX_OPACITY: f64 = 1.0;
/// Default normalized ink stroke width.
pub const DEFAULT_STROKE_WIDTH: f64 = 0.003;
/// Clamp floor of [`PaperAnnotation::stroke_width`].
pub const MIN_STROKE_WIDTH: f64 = 0.0005;
/// Clamp ceiling of [`PaperAnnotation::stroke_width`].
pub const MAX_STROKE_WIDTH: f64 = 0.02;
/// `note`/`quote` cap in characters.
pub const MAX_NOTE_CHARS: usize = 2000;
/// Minimum number of points of an `ink` annotation.
pub const MIN_POINTS: usize = 2;
/// Maximum number of points of an `ink` annotation.
pub const MAX_POINTS: usize = 4000;
/// Maximum length of an annotation id (UUIDs are 36).
pub const MAX_ANNOTATION_ID_CHARS: usize = 120;
/// Maximum length of a paper id (UUIDs are 36; legacy ids are short slugs).
pub const MAX_PAPER_ID_CHARS: usize = 200;
/// Maximum number of quads accepted for one annotation, so one request cannot grow the
/// row without bound.
pub const MAX_QUADS: usize = 512;

/// Tolerance for normalized geometry that was rounded by a client.
const GEOMETRY_EPSILON: f64 = 1e-6;

const CREATE_ANNOTATIONS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS paper_annotations (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    paper_id TEXT NOT NULL,\n\
    page INTEGER NOT NULL,\n\
    kind TEXT NOT NULL,\n\
    color TEXT NOT NULL,\n\
    opacity REAL NOT NULL,\n\
    rect_json TEXT,\n\
    quads_json TEXT,\n\
    points_json TEXT,\n\
    stroke_width REAL NOT NULL,\n\
    note TEXT,\n\
    quote TEXT,\n\
    created_at TEXT,\n\
    updated_at TEXT\n\
);";

/// Every column the read path needs. A table created by a future/older core with a
/// missing column is a typed storage error instead of a half-decoded record.
const ANNOTATION_COLUMNS: &[&str] = &[
    "id",
    "project_id",
    "paper_id",
    "page",
    "kind",
    "color",
    "opacity",
    "rect_json",
    "quads_json",
    "points_json",
    "stroke_width",
    "note",
    "quote",
    "created_at",
    "updated_at",
];

/// The four annotation kinds of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationKind {
    /// Multi-line text highlight; filled translucently.
    Highlight,
    /// Free-hand stroke; a polyline of [`MinPoints`](MIN_POINTS)..=[`MAX_POINTS`].
    Ink,
    /// Sticky note anchored to a rectangle; drawn as a small marker.
    Note,
    /// Plain rectangle box.
    Rect,
}

impl AnnotationKind {
    /// Every kind, in wire order.
    pub const ALL: [AnnotationKind; 4] = [Self::Highlight, Self::Ink, Self::Note, Self::Rect];

    /// Wire/database name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Highlight => "highlight",
            Self::Ink => "ink",
            Self::Note => "note",
            Self::Rect => "rect",
        }
    }

    /// Decode a wire/database value, tolerating surrounding whitespace and letter case
    /// (the value round-trips through SQLite and older clients).
    pub fn from_wire(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "highlight" => Some(Self::Highlight),
            "ink" => Some(Self::Ink),
            "note" => Some(Self::Note),
            "rect" => Some(Self::Rect),
            _ => None,
        }
    }

    /// Decode a request value into [`CoreError::invalid_params`] on an unknown kind.
    pub fn parse(value: &str) -> Result<Self, CoreError> {
        Self::from_wire(value).ok_or_else(|| {
            CoreError::invalid_params(
                "params.annotation.kind must be one of highlight, ink, note, rect",
            )
        })
    }

    /// `highlight`, `rect` and `note` are anchored to a rectangle; `ink` is not.
    pub const fn requires_rect(self) -> bool {
        !matches!(self, Self::Ink)
    }
}

/// A rectangle in page-normalized coordinates (`0..1`, origin at the top-left).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A point in page-normalized coordinates (`0..1`, origin at the top-left).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormPoint {
    pub x: f64,
    pub y: f64,
}

/// `PaperAnnotation` from the contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperAnnotation {
    pub id: String,
    pub paper_id: String,
    /// 1-based page number.
    pub page: i64,
    /// One of `highlight`, `ink`, `note`, `rect`.
    pub kind: String,
    /// `#rrggbb`, always lower case.
    pub color: String,
    pub opacity: f64,
    /// Required for `highlight`, `rect` and `note`; `null` for `ink`.
    pub rect: Option<NormRect>,
    /// At least one entry whenever `rect` is set.
    pub quads: Vec<NormRect>,
    /// Two or more points for `ink`; empty for the other kinds.
    pub points: Vec<NormPoint>,
    pub stroke_width: f64,
    pub note: String,
    pub quote: String,
    pub created_at: String,
    pub updated_at: String,
}

/// The `annotation` object accepted by `papers.saveAnnotation`.
///
/// `createdAt`/`updatedAt` are server-owned and ignored when sent; `paperId` is
/// accepted (clients echo the full record) but must match `params.paperId`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub rect: Option<NormRect>,
    #[serde(default)]
    pub quads: Option<Vec<NormRect>>,
    #[serde(default)]
    pub points: Option<Vec<NormPoint>>,
    #[serde(default)]
    pub stroke_width: Option<f64>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub quote: Option<String>,
}

/// A validated, normalized annotation ready to be stored.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedAnnotation {
    /// `None` means "generate a new UUID".
    pub id: Option<String>,
    pub page: i64,
    pub kind: AnnotationKind,
    pub color: String,
    pub opacity: f64,
    pub rect: Option<NormRect>,
    pub quads: Vec<NormRect>,
    pub points: Vec<NormPoint>,
    pub stroke_width: f64,
    pub note: String,
    pub quote: String,
}

/// `papers.annotations` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
}

/// `papers.saveAnnotation` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAnnotationParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub annotation: Option<AnnotationInput>,
}

/// `papers.deleteAnnotation` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAnnotationParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub id: String,
}

/// `papers.annotations` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationsResult {
    pub annotations: Vec<PaperAnnotation>,
}

/// `papers.saveAnnotation` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAnnotationResult {
    pub annotation: PaperAnnotation,
    pub annotations: Vec<PaperAnnotation>,
}

/// `papers.deleteAnnotation` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAnnotationResult {
    pub deleted: bool,
    pub annotations: Vec<PaperAnnotation>,
}

impl Default for PaperAnnotation {
    fn default() -> Self {
        Self {
            id: String::new(),
            paper_id: String::new(),
            page: 1,
            kind: AnnotationKind::Highlight.as_str().to_string(),
            color: DEFAULT_COLOR.to_string(),
            opacity: DEFAULT_OPACITY,
            rect: None,
            quads: Vec::new(),
            points: Vec::new(),
            stroke_width: DEFAULT_STROKE_WIDTH,
            note: String::new(),
            quote: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}

/// Validate the `{ projectId, paperId }` pair shared by the three methods.
pub fn validate_paper_params(
    project_id: &str,
    paper_id: &str,
) -> Result<(String, String), CoreError> {
    let project_id = crate::drafts::validate_project_id(project_id)?;
    let paper_id = paper_id.trim();
    if paper_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.paperId must be a non-empty string",
        ));
    }
    if paper_id.chars().count() > MAX_PAPER_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.paperId must be at most {MAX_PAPER_ID_CHARS} characters"
        )));
    }
    Ok((project_id, paper_id.to_string()))
}

/// Validate `papers.annotations`.
pub fn validate_annotations(params: AnnotationsParams) -> Result<(String, String), CoreError> {
    validate_paper_params(&params.project_id, &params.paper_id)
}

/// Validate `papers.deleteAnnotation`.
pub fn validate_delete(
    params: DeleteAnnotationParams,
) -> Result<(String, String, String), CoreError> {
    let (project_id, paper_id) = validate_paper_params(&params.project_id, &params.paper_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.id must be a non-empty string",
        ));
    }
    if id.chars().count() > MAX_ANNOTATION_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.id must be at most {MAX_ANNOTATION_ID_CHARS} characters"
        )));
    }
    Ok((project_id, paper_id, id.to_string()))
}

/// Validate and normalize `papers.saveAnnotation`.
pub fn validate_save(
    params: SaveAnnotationParams,
) -> Result<(String, String, ValidatedAnnotation), CoreError> {
    let (project_id, paper_id) = validate_paper_params(&params.project_id, &params.paper_id)?;
    let input = params
        .annotation
        .ok_or_else(|| CoreError::invalid_params("params.annotation is required"))?;

    if let Some(raw) = normalize_optional(input.paper_id.as_deref()) {
        if !raw.eq_ignore_ascii_case(&paper_id) {
            return Err(CoreError::invalid_params(
                "params.annotation.paperId must match params.paperId",
            ));
        }
    }

    let page = input.page.ok_or_else(|| {
        CoreError::invalid_params("params.annotation.page is required and is 1-based")
    })?;
    if page < 1 {
        return Err(CoreError::invalid_params(
            "params.annotation.page must be 1 or greater",
        ));
    }

    let kind = normalize_optional(input.kind.as_deref())
        .ok_or_else(|| CoreError::invalid_params("params.annotation.kind is required"))?;
    let kind = AnnotationKind::parse(&kind)?;

    let color = match normalize_optional(input.color.as_deref()) {
        Some(color) => validate_color(&color)?,
        None => DEFAULT_COLOR.to_string(),
    };

    let opacity = match input.opacity {
        Some(value) if !value.is_finite() => {
            return Err(CoreError::invalid_params(
                "params.annotation.opacity must be a finite number",
            ))
        }
        Some(value) => value.clamp(MIN_OPACITY, MAX_OPACITY),
        None => DEFAULT_OPACITY,
    };

    let stroke_width = match input.stroke_width {
        Some(value) if !value.is_finite() => {
            return Err(CoreError::invalid_params(
                "params.annotation.strokeWidth must be a finite number",
            ))
        }
        Some(value) => value.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH),
        None => DEFAULT_STROKE_WIDTH,
    };

    let rect = match input.rect {
        Some(rect) => Some(validate_rect(rect, "params.annotation.rect")?),
        None => None,
    };
    if kind.requires_rect() && rect.is_none() {
        return Err(CoreError::invalid_params(format!(
            "params.annotation.rect is required for `{}` annotations",
            kind.as_str()
        )));
    }

    let points = if kind == AnnotationKind::Ink {
        let points = input.points.unwrap_or_default();
        validate_points(&points)?;
        points
    } else {
        Vec::new()
    };

    let mut quads = Vec::new();
    if let Some(list) = input.quads {
        if list.len() > MAX_QUADS {
            return Err(CoreError::invalid_params(format!(
                "params.annotation.quads must contain at most {MAX_QUADS} rectangles"
            )));
        }
        for (index, quad) in list.iter().enumerate() {
            quads.push(validate_rect(
                *quad,
                &format!("params.annotation.quads[{index}]"),
            )?);
        }
    }
    if quads.is_empty() {
        if let Some(rect) = rect {
            quads.push(rect);
        }
    }

    let id = normalize_optional(input.id.as_deref());
    if let Some(id) = id.as_deref() {
        if id.chars().count() > MAX_ANNOTATION_ID_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.annotation.id must be at most {MAX_ANNOTATION_ID_CHARS} characters"
            )));
        }
    }

    Ok((
        project_id,
        paper_id,
        ValidatedAnnotation {
            id,
            page,
            kind,
            color,
            opacity,
            rect,
            quads,
            points,
            stroke_width,
            note: trim_capped(input.note.as_deref(), MAX_NOTE_CHARS),
            quote: trim_capped(input.quote.as_deref(), MAX_NOTE_CHARS),
        },
    ))
}

/// Create the `paper_annotations` table and its index. Idempotent.
pub fn ensure_annotations_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_ANNOTATIONS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create paper_annotations: {err}")))?;
    let columns = table_columns(conn, "paper_annotations")?;
    let missing: Vec<&str> = ANNOTATION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing paper_annotations table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_annotations_paper \
         ON paper_annotations(project_id, paper_id, page, created_at);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index paper_annotations: {err}")))?;
    Ok(())
}

/// Read one paper's annotations. A profile without the table has no annotations; the
/// read never creates the table.
pub fn list_annotations(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
) -> Result<Vec<PaperAnnotation>, CoreError> {
    let columns = table_columns(conn, "paper_annotations")?;
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let missing: Vec<&str> = ANNOTATION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing paper_annotations table is missing required column(s): {}",
            missing.join(", ")
        )));
    }

    let sql = format!(
        "SELECT COALESCE(id, ''), COALESCE(project_id, ''), COALESCE(paper_id, ''), \
         COALESCE(page, 1), COALESCE(kind, '{highlight}'), COALESCE(color, '{color}'), \
         COALESCE(opacity, {opacity}), rect_json, quads_json, points_json, \
         COALESCE(stroke_width, {stroke}), COALESCE(note, ''), COALESCE(quote, ''), \
         COALESCE(created_at, ''), COALESCE(updated_at, '') \
         FROM paper_annotations WHERE project_id = ?1 AND paper_id = ?2 \
         ORDER BY COALESCE(page, 1) ASC, COALESCE(created_at, '') ASC, id ASC",
        highlight = AnnotationKind::Highlight.as_str(),
        color = DEFAULT_COLOR,
        opacity = DEFAULT_OPACITY,
        stroke = DEFAULT_STROKE_WIDTH,
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query paper_annotations: {err}")))?;
    let rows = stmt
        .query_map(rusqlite::params![project_id, paper_id], |row| {
            Ok(RawAnnotation {
                id: row.get(0)?,
                paper_id: row.get(2)?,
                page: row.get(3)?,
                kind: row.get(4)?,
                color: row.get(5)?,
                opacity: row.get(6)?,
                rect: row.get(7)?,
                quads: row.get(8)?,
                points: row.get(9)?,
                stroke_width: row.get(10)?,
                note: row.get(11)?,
                quote: row.get(12)?,
                created_at: row.get(13)?,
                updated_at: row.get(14)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query paper_annotations: {err}")))?;
    let raw = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read annotation row: {err}")))?;
    Ok(raw
        .into_iter()
        .map(RawAnnotation::into_annotation)
        .collect())
}

/// Create or update one annotation, then return the stored record and the paper list.
///
/// The paper row must exist, so an annotation can never dangle; an existing annotation
/// id owned by another paper/project is `invalid_params` (upsert is per paper).
pub fn save_annotation(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
    annotation: ValidatedAnnotation,
) -> Result<SaveAnnotationResult, CoreError> {
    if !crate::papers::paper_exists(conn, project_id, paper_id)? {
        return Err(CoreError::not_found(format!(
            "paper not found in the native database: {paper_id}"
        )));
    }
    ensure_annotations_schema(conn)?;

    let now = now_iso8601();
    let id = annotation
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let rect_json = match annotation.rect {
        Some(rect) => Some(encode_json(&rect, "annotation rect")?),
        None => None,
    };
    let quads_json = encode_json(&annotation.quads, "annotation quads")?;
    let points_json = encode_json(&annotation.points, "annotation points")?;

    let owner: Option<(String, String)> = conn
        .query_row(
            "SELECT project_id, paper_id FROM paper_annotations WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read annotation owner: {err}")))?;

    match owner {
        Some((owner_project, owner_paper))
            if owner_project != project_id || owner_paper != paper_id =>
        {
            return Err(CoreError::invalid_params(format!(
                "annotation id is already used by another paper: {id}"
            )));
        }
        Some(_) => {
            conn.execute(
                "UPDATE paper_annotations SET page = ?2, kind = ?3, color = ?4, opacity = ?5, \
                 rect_json = ?6, quads_json = ?7, points_json = ?8, stroke_width = ?9, \
                 note = ?10, quote = ?11, updated_at = ?12, \
                 created_at = CASE WHEN COALESCE(created_at, '') = '' THEN ?12 ELSE created_at END \
                 WHERE id = ?1 AND project_id = ?13 AND paper_id = ?14",
                rusqlite::params![
                    id,
                    annotation.page,
                    annotation.kind.as_str(),
                    annotation.color,
                    annotation.opacity,
                    rect_json,
                    quads_json,
                    points_json,
                    annotation.stroke_width,
                    annotation.note,
                    annotation.quote,
                    now,
                    project_id,
                    paper_id,
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot update annotation: {err}")))?;
        }
        None => {
            conn.execute(
                "INSERT INTO paper_annotations \
                 (id, project_id, paper_id, page, kind, color, opacity, rect_json, quads_json, \
                  points_json, stroke_width, note, quote, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                params_from_iter(vec![
                    SqlValue::Text(id.clone()),
                    SqlValue::Text(project_id.to_string()),
                    SqlValue::Text(paper_id.to_string()),
                    SqlValue::Integer(annotation.page),
                    SqlValue::Text(annotation.kind.as_str().to_string()),
                    SqlValue::Text(annotation.color.clone()),
                    SqlValue::Real(annotation.opacity),
                    rect_json.map(SqlValue::Text).unwrap_or(SqlValue::Null),
                    SqlValue::Text(quads_json),
                    SqlValue::Text(points_json),
                    SqlValue::Real(annotation.stroke_width),
                    SqlValue::Text(annotation.note.clone()),
                    SqlValue::Text(annotation.quote.clone()),
                    SqlValue::Text(now.clone()),
                ]),
            )
            .map_err(|err| CoreError::storage(format!("cannot insert annotation: {err}")))?;
        }
    }

    let annotations = list_annotations(conn, project_id, paper_id)?;
    let annotation = annotations
        .iter()
        .find(|candidate| candidate.id == id)
        .cloned()
        .ok_or_else(|| {
            CoreError::internal("annotation was written but could not be read back".to_string())
        })?;
    Ok(SaveAnnotationResult {
        annotation,
        annotations,
    })
}

/// Delete one annotation. Unknown ids are idempotent (`deleted: false`), never an error.
pub fn delete_annotation(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
    id: &str,
) -> Result<DeleteAnnotationResult, CoreError> {
    let columns = table_columns(conn, "paper_annotations")?;
    if columns.is_empty() {
        return Ok(DeleteAnnotationResult::default());
    }
    let deleted = conn
        .execute(
            "DELETE FROM paper_annotations WHERE id = ?1 AND project_id = ?2 AND paper_id = ?3",
            rusqlite::params![id, project_id, paper_id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete annotation: {err}")))?
        > 0;
    Ok(DeleteAnnotationResult {
        deleted,
        annotations: list_annotations(conn, project_id, paper_id)?,
    })
}

/// Row shape as read from SQLite, before the JSON columns are decoded.
struct RawAnnotation {
    id: String,
    paper_id: String,
    page: i64,
    kind: String,
    color: String,
    opacity: f64,
    rect: Option<String>,
    quads: Option<String>,
    points: Option<String>,
    stroke_width: f64,
    note: String,
    quote: String,
    created_at: String,
    updated_at: String,
}

impl RawAnnotation {
    fn into_annotation(self) -> PaperAnnotation {
        let rect = self.rect.as_deref().and_then(parse_rect);
        let mut quads: Vec<NormRect> = self
            .quads
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Vec<NormRect>>(raw).ok())
            .map(|list| list.into_iter().filter(|quad| quad.w > 0.0).collect())
            .unwrap_or_default();
        // Malformed or missing `quads` falls back to the stored rect, mirroring the
        // write rule so clients always see a multi-line highlight shape.
        if quads.is_empty() {
            if let Some(rect) = rect {
                quads.push(rect);
            }
        }
        let points = self
            .points
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Vec<NormPoint>>(raw).ok())
            .unwrap_or_default();
        PaperAnnotation {
            id: self.id,
            paper_id: self.paper_id,
            page: self.page,
            kind: self.kind,
            color: self.color,
            opacity: self.opacity,
            rect,
            quads,
            points,
            stroke_width: self.stroke_width,
            note: self.note,
            quote: self.quote,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

fn parse_rect(raw: &str) -> Option<NormRect> {
    let rect = serde_json::from_str::<NormRect>(raw).ok()?;
    if [rect.x, rect.y, rect.w, rect.h]
        .iter()
        .all(|value| value.is_finite())
    {
        Some(rect)
    } else {
        None
    }
}

fn encode_json<T: serde::Serialize>(value: &T, what: &str) -> Result<String, CoreError> {
    serde_json::to_string(value)
        .map_err(|err| CoreError::internal(format!("cannot encode {what}: {err}")))
}

fn validate_color(value: &str) -> Result<String, CoreError> {
    let bytes = value.as_bytes();
    let valid =
        bytes.len() == 7 && bytes[0] == b'#' && value[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid {
        return Err(CoreError::invalid_params(
            "params.annotation.color must be #rrggbb",
        ));
    }
    Ok(value.to_ascii_lowercase())
}

fn validate_rect(rect: NormRect, label: &str) -> Result<NormRect, CoreError> {
    for (name, value) in [("x", rect.x), ("y", rect.y), ("w", rect.w), ("h", rect.h)] {
        if !value.is_finite() {
            return Err(CoreError::invalid_params(format!(
                "{label}.{name} must be a finite number"
            )));
        }
    }
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return Err(CoreError::invalid_params(format!(
            "{label}.w and {label}.h must be greater than 0"
        )));
    }
    if !(0.0..=1.0).contains(&rect.x) || !(0.0..=1.0).contains(&rect.y) {
        return Err(CoreError::invalid_params(format!(
            "{label}.x and {label}.y must be within 0..1"
        )));
    }
    if rect.x + rect.w > 1.0 + GEOMETRY_EPSILON || rect.y + rect.h > 1.0 + GEOMETRY_EPSILON {
        return Err(CoreError::invalid_params(format!(
            "{label} must fit inside the page box (x + w <= 1, y + h <= 1)"
        )));
    }
    Ok(rect)
}

fn validate_points(points: &[NormPoint]) -> Result<(), CoreError> {
    if points.len() < MIN_POINTS || points.len() > MAX_POINTS {
        return Err(CoreError::invalid_params(format!(
            "params.annotation.points must contain {MIN_POINTS} to {MAX_POINTS} points"
        )));
    }
    for (index, point) in points.iter().enumerate() {
        if !point.x.is_finite()
            || !point.y.is_finite()
            || !(0.0..=1.0).contains(&point.x)
            || !(0.0..=1.0).contains(&point.y)
        {
            return Err(CoreError::invalid_params(format!(
                "params.annotation.points[{index}] must be finite and within 0..1"
            )));
        }
    }
    Ok(())
}

/// Trim, drop blanks, and cap a user string at `max_chars` characters.
fn normalize_optional(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn trim_capped(value: Option<&str>, max_chars: usize) -> String {
    let Some(trimmed) = normalize_optional(value) else {
        return String::new();
    };
    if trimmed.chars().count() <= max_chars {
        trimmed
    } else {
        trimmed.chars().take(max_chars).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_parsing_is_case_and_space_tolerant() {
        assert_eq!(
            AnnotationKind::from_wire(" Highlight "),
            Some(AnnotationKind::Highlight)
        );
        assert_eq!(AnnotationKind::from_wire("squiggle"), None);
        assert_eq!(AnnotationKind::parse("INK").unwrap().as_str(), "ink");
        assert!(AnnotationKind::parse("strike").is_err());
    }

    #[test]
    fn colors_must_be_six_hex_digits() {
        assert_eq!(validate_color("#F2C14E").unwrap(), "#f2c14e");
        for bad in ["f2c14e", "#f2c14", "#gggggg", "#1234567", ""] {
            assert!(validate_color(bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn rects_stay_inside_the_page_box() {
        let ok = validate_rect(
            NormRect {
                x: 0.1,
                y: 0.1,
                w: 0.8,
                h: 0.05,
            },
            "rect",
        );
        assert!(ok.is_ok());
        let outside = validate_rect(
            NormRect {
                x: 0.9,
                y: 0.1,
                w: 0.2,
                h: 0.05,
            },
            "rect",
        );
        assert!(outside.is_err());
        let zero = validate_rect(
            NormRect {
                x: 0.1,
                y: 0.1,
                w: 0.0,
                h: 0.05,
            },
            "rect",
        );
        assert!(zero.is_err());
    }

    #[test]
    fn notes_are_trimmed_and_capped() {
        assert_eq!(trim_capped(Some("  why  "), MAX_NOTE_CHARS), "why");
        assert_eq!(trim_capped(Some("   "), MAX_NOTE_CHARS), "");
        assert_eq!(trim_capped(None, MAX_NOTE_CHARS), "");
        let long = "字".repeat(MAX_NOTE_CHARS + 5);
        assert_eq!(
            trim_capped(Some(&long), MAX_NOTE_CHARS).chars().count(),
            MAX_NOTE_CHARS
        );
    }
}
