//! LG-1 long-form planning skeleton: a durable blueprint (volumes, chapters, contracts,
//! evidence budgets) plus append-only chapter digests and a progress/resume view.
//!
//! The core stores the plan as JSON plus a separate digest ledger. It never generates prose,
//! never cites a paper and never moves files: every number here is a plan or a client-supplied
//! checkpoint. Missing fields stay missing.

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::drafts;
use crate::error::CoreError;
use crate::store::now_iso8601;

/// Wire schema of `longform.get`.
pub const LONGFORM_SCHEMA: &str = "sciark-longform@1";

/// Maximum number of volumes in one blueprint.
pub const MAX_VOLUMES: usize = 12;
/// Maximum number of chapters in one blueprint.
pub const MAX_CHAPTERS: usize = 200;
/// Maximum title length of a blueprint or chapter.
pub const MAX_TITLE_CHARS: usize = 200;
/// Maximum purpose length of a chapter contract.
pub const MAX_PURPOSE_CHARS: usize = 500;
/// Maximum note length of a chapter.
pub const MAX_NOTE_CHARS: usize = 500;
/// Maximum digest summary length.
pub const MAX_SUMMARY_CHARS: usize = 2_000;
/// Maximum reference count in a digest.
pub const MAX_COUNT: i64 = 2_000_000;
/// Minimum target words of one chapter.
pub const MIN_TARGET_WORDS: i64 = 100;
/// Maximum target words of one chapter.
pub const MAX_TARGET_WORDS: i64 = 200_000;
/// Upper bound for a target derived from a section's current word count.
const MAX_DERIVED_TARGET_WORDS: i64 = 20_000;
/// Default target when `build` has no draft sections and no explicit `targetWords`.
const DEFAULT_PLACEHOLDER_TARGET_WORDS: i64 = 3_000;
/// Default digest list size.
pub const DEFAULT_DIGEST_LIMIT: usize = 20;
/// Maximum digest list size.
pub const MAX_DIGEST_LIMIT: usize = 100;

/// Chapter lifecycle. A digest does not move a chapter by itself.
pub const CHAPTER_STATUSES: [&str; 3] = ["planned", "drafting", "done"];

const CREATE_LONGFORM: &str = "
CREATE TABLE IF NOT EXISTS longform_blueprints (
    project_id TEXT PRIMARY KEY,
    payload    TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS longform_digests (
    id         TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    chapter_id TEXT NOT NULL,
    summary    TEXT NOT NULL,
    citations  INTEGER NOT NULL,
    words      INTEGER NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_longform_digests_chapter
    ON longform_digests(project_id, chapter_id, created_at DESC);
";

/// Evidence budget for one chapter: how many papers, citations and figures the plan allows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceBudget {
    #[serde(default)]
    pub papers: i64,
    #[serde(default)]
    pub citations: i64,
    #[serde(default)]
    pub figures: i64,
}

/// One chapter contract. `sectionKey` links it to a draft section; it may be empty for a plan
/// that is not yet tied to a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: String,
    pub order: i64,
    pub volume_id: String,
    pub title: String,
    #[serde(default)]
    pub section_key: String,
    pub target_words: i64,
    pub status: String,
    pub contract: EvidenceBudget,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub words: i64,
}

/// One volume (part) of the plan. v1 keeps a single "main" volume for built plans but accepts
/// hand-written multi-volume blueprints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub id: String,
    pub title: String,
    pub target_words: i64,
}

/// The stored blueprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blueprint {
    pub schema: String,
    pub project_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_id: Option<String>,
    pub volumes: Vec<Volume>,
    pub chapters: Vec<Chapter>,
    pub generated_at: String,
    pub updated_at: String,
}

/// `longform.get` params and result.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectParams {
    #[serde(default)]
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlueprintResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blueprint: Option<Blueprint>,
}

/// `longform.build` params. Everything is optional; the newest draft is used when `draftId` is
/// omitted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    /// Explicit target for chapters derived from draft sections (validated against the
    /// chapter target bounds 100..=200,000). When omitted, a derived target is
    /// `wordCount * 2` clamped to 100..=20,000 and the placeholder uses 3,000.
    #[serde(default)]
    pub target_words: Option<i64>,
}

/// `longform.save` params: the client sends a full blueprint (after editing titles, order or
/// budgets).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub volumes: Vec<VolumeInput>,
    #[serde(default)]
    pub chapters: Vec<ChapterInput>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInput {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub target_words: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterInput {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub order: i64,
    #[serde(default)]
    pub volume_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub section_key: String,
    #[serde(default)]
    pub target_words: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub contract: EvidenceBudget,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub words: i64,
}

/// `longform.chapter` params: a partial update of one chapter.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub chapter_id: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub target_words: Option<i64>,
    #[serde(default)]
    pub purpose: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub evidence: Option<EvidenceBudget>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterResult {
    pub chapter: Chapter,
    pub updated_at: String,
}

/// One digest row: a checkpoint written when a chapter reaches a milestone.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Digest {
    pub id: String,
    pub project_id: String,
    pub chapter_id: String,
    pub summary: String,
    pub citations: i64,
    pub words: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub chapter_id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub citations: Option<i64>,
    #[serde(default)]
    pub words: Option<i64>,
    /// When true the chapter is marked `done`; otherwise only its word count moves.
    #[serde(default)]
    pub mark_done: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestResult {
    pub digest: Digest,
    pub chapter: Chapter,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub chapter_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestsResult {
    pub digests: Vec<Digest>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextChapter {
    pub id: String,
    pub title: String,
    pub volume_id: String,
    pub status: String,
    pub target_words: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub schema: String,
    pub built: bool,
    pub chapters: i64,
    pub planned: i64,
    pub drafting: i64,
    pub done: i64,
    pub words: i64,
    pub target_words: i64,
    pub percent: i64,
    pub evidence: EvidenceBudget,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_chapter: Option<NextChapter>,
    pub updated_at: String,
}

struct Loaded {
    blueprint: Blueprint,
    created_at: String,
}

fn ensure_longform_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_LONGFORM)
        .map_err(|err| CoreError::storage(format!("cannot create longform schema: {err}")))
}

/// Take SQLite's write lock before reading, so read-modify-write updates to the stored
/// blueprint cannot be lost to a concurrent chapter, digest, save or rebuild call.
fn begin_write(conn: &Connection) -> Result<Transaction<'_>, CoreError> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
        .map_err(|err| CoreError::storage(format!("cannot start longform transaction: {err}")))
}

fn chapter_has_digests(
    conn: &Connection,
    project_id: &str,
    chapter_id: &str,
) -> Result<bool, CoreError> {
    let exists: i64 = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM longform_digests WHERE project_id = ?1 AND chapter_id = ?2)",
            params![project_id, chapter_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot check chapter digests: {err}")))?;
    Ok(exists != 0)
}

fn load_blueprint(conn: &Connection, project_id: &str) -> Result<Option<Loaded>, CoreError> {
    let row = conn
        .query_row(
            "SELECT payload, created_at FROM longform_blueprints WHERE project_id = ?1",
            params![project_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read longform blueprint: {err}")))?;
    let Some((payload, created_at)) = row else {
        return Ok(None);
    };
    let blueprint: Blueprint = serde_json::from_str(&payload).map_err(|err| {
        CoreError::storage(format!("stored longform blueprint is unreadable: {err}"))
    })?;
    Ok(Some(Loaded {
        blueprint,
        created_at,
    }))
}

fn persist(conn: &Connection, blueprint: &Blueprint, created_at: &str) -> Result<(), CoreError> {
    let payload = serde_json::to_string(blueprint)
        .map_err(|err| CoreError::storage(format!("cannot encode longform blueprint: {err}")))?;
    conn.execute(
        "INSERT INTO longform_blueprints(project_id, payload, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(project_id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
        params![
            blueprint.project_id,
            payload,
            created_at,
            blueprint.updated_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot write longform blueprint: {err}")))?;
    Ok(())
}

fn clean_title(value: &str) -> Result<String, CoreError> {
    let title = value.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::invalid_params(
            "title must be 1..=200 characters",
        ));
    }
    Ok(title.to_string())
}

fn clean_id(value: &str, field: &str) -> Result<String, CoreError> {
    let id = value.trim();
    if id.is_empty() || id.chars().count() > 80 {
        return Err(CoreError::invalid_params(format!(
            "{field} must be 1..=80 characters"
        )));
    }
    Ok(id.to_string())
}

fn clean_status(value: &str) -> Result<String, CoreError> {
    let status = value.trim();
    if !CHAPTER_STATUSES.contains(&status) {
        return Err(CoreError::invalid_params(
            "status must be planned, drafting or done",
        ));
    }
    Ok(status.to_string())
}

fn check_target(value: i64) -> Result<i64, CoreError> {
    if !(MIN_TARGET_WORDS..=MAX_TARGET_WORDS).contains(&value) {
        return Err(CoreError::invalid_params(
            "targetWords must be between 100 and 200000",
        ));
    }
    Ok(value)
}

fn check_count(value: i64, field: &str) -> Result<i64, CoreError> {
    if !(0..=MAX_COUNT).contains(&value) {
        return Err(CoreError::invalid_params(format!(
            "{field} must be between 0 and {MAX_COUNT}"
        )));
    }
    Ok(value)
}

fn check_truncated(value: &str, max: usize, _field: &str) -> String {
    if value.chars().count() > max {
        value
            .chars()
            .take(max)
            .collect::<String>()
            .trim()
            .to_string()
    } else {
        value.trim().to_string()
    }
}

fn blank_budget() -> EvidenceBudget {
    EvidenceBudget {
        papers: 0,
        citations: 0,
        figures: 0,
    }
}

/// `longform.get`: returns the stored blueprint or null.
pub fn get(conn: &Connection, params: ProjectParams) -> Result<BlueprintResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    ensure_longform_schema(conn)?;
    Ok(BlueprintResult {
        blueprint: load_blueprint(conn, &project_id)?.map(|loaded| loaded.blueprint),
    })
}

/// `longform.build`: deterministic plan from the newest draft's sections. One volume, one
/// chapter per section, a default target of twice the section length clamped to 100..=20,000
/// (an explicit `targetWords` overrides it), and a default evidence budget of 5 papers /
/// 3 citations / 1 figure. Without draft sections it creates one `正文` placeholder chapter
/// targeting 3,000 words unless `targetWords` is supplied. It never invents a section.
///
/// Rebuilding is non-destructive: existing chapters are matched one-to-one to draft sections
/// by `sectionKey` and keep their id, status, purpose, note, contract and words. Targets are
/// derived again for the current sections: an explicit `targetWords` overrides the default
/// formula. New sections get planned chapters. An unmatched existing chapter is retained at
/// the end only when it has progress (status is not `planned`) or at least one digest, so
/// finished work and every digest keep their chapter; untouched planned chapters for removed
/// sections are dropped from the current plan. Digest rows are never deleted.
pub fn build(conn: &Connection, params: BuildParams) -> Result<BlueprintResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    ensure_longform_schema(conn)?;
    let explicit_target = params.target_words.map(check_target).transpose()?;
    let tx = begin_write(conn)?;
    let drafts = drafts::list_drafts(&tx, &project_id)?.drafts;
    let chosen = match params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => Some(id.to_string()),
        None => drafts.first().map(|draft| draft.id.clone()),
    };
    let mut title = params
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let previous = load_blueprint(&tx, &project_id)?;
    let existing = previous
        .as_ref()
        .map(|loaded| loaded.blueprint.chapters.clone())
        .unwrap_or_default();
    let mut used = vec![false; existing.len()];
    let default_contract = || EvidenceBudget {
        papers: 5,
        citations: 3,
        figures: 1,
    };
    let mut chapters = Vec::new();
    if let Some(draft_id) = chosen.as_deref() {
        let draft = drafts::get_draft(&tx, &project_id, Some(draft_id))?
            .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
        if title.is_none() {
            title = Some(format!("{} · 长文蓝图", draft.title));
        }
        for (index, section) in draft.sections.iter().enumerate() {
            let order = index as i64 + 1;
            let section_title = if section.title.trim().is_empty() {
                format!("第 {} 章", index + 1)
            } else {
                section.title.trim().to_string()
            };
            let matched = existing.iter().enumerate().find_map(|(position, chapter)| {
                (!used[position] && chapter.section_key == section.key).then_some(position)
            });
            let derived_target =
                (section.word_count * 2).clamp(MIN_TARGET_WORDS, MAX_DERIVED_TARGET_WORDS);
            let target = explicit_target.unwrap_or(derived_target);
            let chapter = if let Some(position) = matched {
                used[position] = true;
                let mut chapter = existing[position].clone();
                chapter.order = order;
                chapter.volume_id = "main".to_string();
                chapter.title = section_title;
                chapter.section_key = section.key.clone();
                chapter.target_words = target;
                chapter
            } else {
                Chapter {
                    id: uuid::Uuid::new_v4().to_string(),
                    order,
                    volume_id: "main".to_string(),
                    title: section_title,
                    section_key: section.key.clone(),
                    target_words: target,
                    status: "planned".to_string(),
                    contract: default_contract(),
                    purpose: String::new(),
                    note: String::new(),
                    words: section.word_count,
                }
            };
            chapters.push(chapter);
        }
    }
    if chapters.is_empty() {
        let matched = existing.iter().enumerate().find_map(|(position, chapter)| {
            (!used[position] && chapter.section_key.is_empty()).then_some(position)
        });
        let target = explicit_target.unwrap_or(DEFAULT_PLACEHOLDER_TARGET_WORDS);
        let chapter = if let Some(position) = matched {
            used[position] = true;
            let mut chapter = existing[position].clone();
            chapter.order = 1;
            chapter.volume_id = "main".to_string();
            chapter.section_key = String::new();
            if chapter.title.trim().is_empty() {
                chapter.title = "正文".to_string();
            }
            chapter.target_words = target;
            chapter
        } else {
            Chapter {
                id: uuid::Uuid::new_v4().to_string(),
                order: 1,
                volume_id: "main".to_string(),
                title: "正文".to_string(),
                section_key: String::new(),
                target_words: target,
                status: "planned".to_string(),
                contract: default_contract(),
                purpose: String::new(),
                note: String::new(),
                words: 0,
            }
        };
        chapters.push(chapter);
    }
    let mut kept = Vec::new();
    for (position, chapter) in existing.into_iter().enumerate() {
        if used[position] {
            continue;
        }
        if chapter.status != "planned" || chapter_has_digests(&tx, &project_id, &chapter.id)? {
            kept.push(chapter);
        }
    }
    kept.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then_with(|| left.id.cmp(&right.id))
    });
    for mut chapter in kept {
        chapter.order = chapters.len() as i64 + 1;
        chapter.volume_id = "main".to_string();
        chapters.push(chapter);
    }
    if chapters.len() > MAX_CHAPTERS {
        return Err(CoreError::invalid_params(format!(
            "rebuilt plan would contain more than {MAX_CHAPTERS} chapters"
        )));
    }
    let now = now_iso8601();
    let target_words = chapters.iter().map(|chapter| chapter.target_words).sum();
    let blueprint = Blueprint {
        schema: LONGFORM_SCHEMA.to_string(),
        project_id: project_id.clone(),
        title: title.unwrap_or_else(|| "长文蓝图".to_string()),
        draft_id: chosen,
        volumes: vec![Volume {
            id: "main".to_string(),
            title: "正文".to_string(),
            target_words,
        }],
        chapters,
        generated_at: now.clone(),
        updated_at: now.clone(),
    };
    persist(&tx, &blueprint, &now)?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit longform build: {err}")))?;
    Ok(BlueprintResult {
        blueprint: Some(blueprint),
    })
}

/// `longform.save`: full replacement after validation. IDs must be unique; volume references must
/// resolve; statuses and budgets are checked.
pub fn save(conn: &Connection, params: SaveParams) -> Result<BlueprintResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    ensure_longform_schema(conn)?;
    let title = clean_title(params.title.as_deref().unwrap_or("长文蓝图"))?;
    if params.volumes.is_empty() || params.volumes.len() > MAX_VOLUMES {
        return Err(CoreError::invalid_params(
            "volumes must contain 1..=12 entries",
        ));
    }
    let mut volumes = Vec::new();
    for volume in &params.volumes {
        let id = clean_id(&volume.id, "volume.id")?;
        if volumes.iter().any(|existing: &Volume| existing.id == id) {
            return Err(CoreError::invalid_params("volume ids must be unique"));
        }
        let target = check_count(volume.target_words, "volume.targetWords")?;
        volumes.push(Volume {
            id,
            title: if volume.title.trim().is_empty() {
                "正文".to_string()
            } else {
                check_truncated(&volume.title, MAX_TITLE_CHARS, "volume.title")
            },
            target_words: target,
        });
    }
    if params.chapters.is_empty() || params.chapters.len() > MAX_CHAPTERS {
        return Err(CoreError::invalid_params(
            "chapters must contain 1..=200 entries",
        ));
    }
    let mut chapters = Vec::new();
    for item in &params.chapters {
        let id = clean_id(&item.id, "chapter.id")?;
        if chapters.iter().any(|existing: &Chapter| existing.id == id) {
            return Err(CoreError::invalid_params("chapter ids must be unique"));
        }
        if item.order < 0 {
            return Err(CoreError::invalid_params(
                "chapter.order must be non-negative",
            ));
        }
        if chapters
            .iter()
            .any(|existing: &Chapter| existing.order == item.order)
        {
            return Err(CoreError::invalid_params(
                "chapter.order values must be unique",
            ));
        }
        let volume_id = clean_id(&item.volume_id, "chapter.volumeId")?;
        if !volumes.iter().any(|volume| volume.id == volume_id) {
            return Err(CoreError::invalid_params(
                "chapter.volumeId must reference a volume",
            ));
        }
        chapters.push(Chapter {
            id,
            order: item.order,
            volume_id,
            title: clean_title(&item.title)?,
            section_key: check_truncated(&item.section_key, 120, "sectionKey"),
            target_words: check_target(item.target_words)?,
            status: clean_status(&item.status)?,
            contract: EvidenceBudget {
                papers: check_count(item.contract.papers, "contract.papers")?,
                citations: check_count(item.contract.citations, "contract.citations")?,
                figures: check_count(item.contract.figures, "contract.figures")?,
            },
            purpose: check_truncated(&item.purpose, MAX_PURPOSE_CHARS, "purpose"),
            note: check_truncated(&item.note, MAX_NOTE_CHARS, "note"),
            words: check_count(item.words, "words")?,
        });
    }
    let tx = begin_write(conn)?;
    let previous = load_blueprint(&tx, &project_id)?;
    let now = now_iso8601();
    let blueprint = Blueprint {
        schema: LONGFORM_SCHEMA.to_string(),
        project_id,
        title,
        draft_id: params
            .draft_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        volumes,
        chapters,
        generated_at: previous
            .as_ref()
            .map(|loaded| loaded.blueprint.generated_at.clone())
            .unwrap_or_else(|| now.clone()),
        updated_at: now.clone(),
    };
    let created_at = previous
        .as_ref()
        .map(|loaded| loaded.created_at.clone())
        .unwrap_or_else(|| now.clone());
    persist(&tx, &blueprint, &created_at)?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit longform save: {err}")))?;
    Ok(BlueprintResult {
        blueprint: Some(blueprint),
    })
}

/// `longform.chapter`: partial update of one chapter (status, word target, purpose, note, budget).
pub fn chapter(conn: &Connection, params: ChapterParams) -> Result<ChapterResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let chapter_id = clean_id(&params.chapter_id, "chapterId")?;
    ensure_longform_schema(conn)?;
    let tx = begin_write(conn)?;
    let Some(mut loaded) = load_blueprint(&tx, &project_id)? else {
        return Err(CoreError::not_found(
            "longform blueprint has not been built",
        ));
    };
    let Some(chapter) = loaded
        .blueprint
        .chapters
        .iter_mut()
        .find(|chapter| chapter.id == chapter_id)
    else {
        return Err(CoreError::not_found("chapter not found in this blueprint"));
    };
    if let Some(status) = params.status.as_deref() {
        chapter.status = clean_status(status)?;
    }
    if let Some(target) = params.target_words {
        chapter.target_words = check_target(target)?;
    }
    if let Some(purpose) = params.purpose.as_deref() {
        chapter.purpose = check_truncated(purpose, MAX_PURPOSE_CHARS, "purpose");
    }
    if let Some(note) = params.note.as_deref() {
        chapter.note = check_truncated(note, MAX_NOTE_CHARS, "note");
    }
    if let Some(evidence) = params.evidence.as_ref() {
        chapter.contract = EvidenceBudget {
            papers: check_count(evidence.papers, "evidence.papers")?,
            citations: check_count(evidence.citations, "evidence.citations")?,
            figures: check_count(evidence.figures, "evidence.figures")?,
        };
    }
    let updated_at = now_iso8601();
    loaded.blueprint.updated_at = updated_at.clone();
    let result = chapter.clone();
    persist(&tx, &loaded.blueprint, &loaded.created_at)?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit chapter update: {err}")))?;
    Ok(ChapterResult {
        chapter: result,
        updated_at,
    })
}

/// `longform.digest`: append a checkpoint. It updates the chapter's word count and can mark the
/// chapter done; it never rewrites prose. The appended digest and the blueprint update commit
/// together, so a failed blueprint write cannot leave an orphan checkpoint behind.
pub fn digest(conn: &Connection, params: DigestParams) -> Result<DigestResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let chapter_id = clean_id(&params.chapter_id, "chapterId")?;
    let summary = params.summary.trim();
    if summary.is_empty() || summary.chars().count() > MAX_SUMMARY_CHARS {
        return Err(CoreError::invalid_params(
            "summary must be 1..=2000 characters",
        ));
    }
    let citations = check_count(params.citations.unwrap_or(0), "citations")?;
    let words = check_count(params.words.unwrap_or(0), "words")?;
    ensure_longform_schema(conn)?;
    let tx = begin_write(conn)?;
    let Some(mut loaded) = load_blueprint(&tx, &project_id)? else {
        return Err(CoreError::not_found(
            "longform blueprint has not been built",
        ));
    };
    let Some(chapter) = loaded
        .blueprint
        .chapters
        .iter_mut()
        .find(|chapter| chapter.id == chapter_id)
    else {
        return Err(CoreError::not_found("chapter not found in this blueprint"));
    };
    if words > 0 {
        chapter.words = chapter.words.max(words);
    }
    if params.mark_done {
        chapter.status = "done".to_string();
    }
    let updated_at = now_iso8601();
    loaded.blueprint.updated_at = updated_at.clone();
    let digest = Digest {
        id: uuid::Uuid::new_v4().to_string(),
        project_id: project_id.clone(),
        chapter_id: chapter.id.clone(),
        summary: summary.to_string(),
        citations,
        words,
        created_at: updated_at.clone(),
    };
    tx.execute(
        "INSERT INTO longform_digests(id, project_id, chapter_id, summary, citations, words, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            digest.id,
            digest.project_id,
            digest.chapter_id,
            digest.summary,
            digest.citations,
            digest.words,
            digest.created_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot write longform digest: {err}")))?;
    let chapter = chapter.clone();
    persist(&tx, &loaded.blueprint, &loaded.created_at)?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit longform digest: {err}")))?;
    Ok(DigestResult {
        digest,
        chapter,
        updated_at,
    })
}

/// `longform.digests`: newest-first checkpoint list, optionally filtered by chapter.
pub fn digests(conn: &Connection, params: DigestsParams) -> Result<DigestsResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let limit = params.limit.unwrap_or(DEFAULT_DIGEST_LIMIT as i64);
    if !(1..=MAX_DIGEST_LIMIT as i64).contains(&limit) {
        return Err(CoreError::invalid_params("limit must be between 1 and 100"));
    }
    ensure_longform_schema(conn)?;
    let chapter = params
        .chapter_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, chapter_id, summary, citations, words, created_at
             FROM longform_digests
             WHERE project_id = ?1 AND (?2 IS NULL OR chapter_id = ?2)
             ORDER BY created_at DESC, rowid DESC
             LIMIT ?3",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare digest list: {err}")))?;
    let rows = statement
        .query_map(params![project_id, chapter, limit], |row| {
            Ok(Digest {
                id: row.get(0)?,
                project_id: row.get(1)?,
                chapter_id: row.get(2)?,
                summary: row.get(3)?,
                citations: row.get(4)?,
                words: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot list digests: {err}")))?;
    let mut digests = Vec::new();
    for row in rows {
        digests.push(row.map_err(|err| CoreError::storage(format!("cannot read digest: {err}")))?);
    }
    Ok(DigestsResult { digests })
}

/// `longform.progress`: totals, percent of target, evidence budget and the first unfinished
/// chapter (the resume pointer) in ascending `order` with `id` as tie-break. Totals come from
/// every chapter stored in the persisted blueprint. An unbuilt plan returns `built:false` and
/// zeroes.
pub fn progress(conn: &Connection, params: ProjectParams) -> Result<Progress, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    ensure_longform_schema(conn)?;
    let Some(loaded) = load_blueprint(conn, &project_id)? else {
        return Ok(Progress {
            schema: LONGFORM_SCHEMA.to_string(),
            built: false,
            chapters: 0,
            planned: 0,
            drafting: 0,
            done: 0,
            words: 0,
            target_words: 0,
            percent: 0,
            evidence: blank_budget(),
            next_chapter: None,
            updated_at: String::new(),
        });
    };
    let blueprint = loaded.blueprint;
    let mut planned = 0;
    let mut drafting = 0;
    let mut done = 0;
    let mut words = 0;
    let mut target_words = 0;
    let mut evidence = blank_budget();
    let mut next = None;
    let mut ordered: Vec<&Chapter> = blueprint.chapters.iter().collect();
    ordered.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then_with(|| left.id.cmp(&right.id))
    });
    for chapter in ordered {
        match chapter.status.as_str() {
            "done" => done += 1,
            "drafting" => drafting += 1,
            _ => planned += 1,
        }
        words += chapter.words;
        target_words += chapter.target_words;
        evidence.papers += chapter.contract.papers;
        evidence.citations += chapter.contract.citations;
        evidence.figures += chapter.contract.figures;
        if next.is_none() && chapter.status != "done" {
            next = Some(NextChapter {
                id: chapter.id.clone(),
                title: chapter.title.clone(),
                volume_id: chapter.volume_id.clone(),
                status: chapter.status.clone(),
                target_words: chapter.target_words,
            });
        }
    }
    let percent = if target_words > 0 {
        ((words as f64 / target_words as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as i64
    } else {
        0
    };
    Ok(Progress {
        schema: LONGFORM_SCHEMA.to_string(),
        built: true,
        chapters: blueprint.chapters.len() as i64,
        planned,
        drafting,
        done,
        words,
        target_words,
        percent,
        evidence,
        next_chapter: next,
        updated_at: blueprint.updated_at,
    })
}

/// One warning raised by `longform.audit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditWarning {
    pub kind: String,
    pub message: String,
}

/// Per-chapter audit row.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterAudit {
    pub chapter_id: String,
    pub title: String,
    pub order: i64,
    pub section_key: String,
    pub status: String,
    pub words: i64,
    pub actual_words: i64,
    pub target_words: i64,
    pub percent: i64,
    pub contract: EvidenceBudget,
    pub actual: EvidenceBudget,
    pub warnings: Vec<AuditWarning>,
}

/// Totals of `longform.audit`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditSummary {
    pub chapters: i64,
    pub done: i64,
    pub planned: i64,
    pub drafting: i64,
    pub words: i64,
    pub target_words: i64,
    pub percent: i64,
}

/// Result of `longform.audit`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditResult {
    pub schema: String,
    pub project_id: String,
    pub built: bool,
    pub chapters: Vec<ChapterAudit>,
    pub warnings: Vec<String>,
    pub complete_blocked: bool,
    pub summary: AuditSummary,
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .unwrap_or(false)
}

fn linked_evidence_count(
    conn: &Connection,
    draft_id: &str,
    section_key: &str,
) -> Result<i64, CoreError> {
    if !table_exists(conn, "claim_links") {
        return Ok(0);
    }
    conn.query_row(
        "SELECT COUNT(DISTINCT COALESCE(NULLIF(evidence_card_id, ''), passage_id)) \
         FROM claim_links WHERE draft_id = ?1 AND section_key = ?2",
        params![draft_id, section_key],
        |row| row.get(0),
    )
    .map_err(|err| CoreError::storage(format!("cannot count linked evidence: {err}")))
}

/// Count citation markers: `[P<digits>]` plus `\cite{...}` occurrences.
fn count_citation_markers(text: &str) -> i64 {
    let mut count = 0i64;
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b'P' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && j < bytes.len() && bytes[j] == b']' {
                count += 1;
                i = j + 1;
                continue;
            }
        }
        if text[i..].starts_with("\\cite{") {
            count += 1;
            i += "\\cite{".len();
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        i += ch.len_utf8();
    }
    count
}

/// Count figure/table references without double counting overlapping indices.
fn count_figure_markers(text: &str) -> i64 {
    let mut indices: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let chars: Vec<char> = text.chars().collect();
    let is_ascii_word_boundary = |index: usize, len: usize| -> bool {
        let before = if index == 0 {
            true
        } else {
            !chars[index - 1].is_ascii_alphanumeric()
        };
        let after = index + len >= chars.len() || !chars[index + len].is_ascii_alphanumeric();
        before && after
    };
    for i in 0..chars.len() {
        // 图 / 表 followed by optional spaces and optional colon and digits.
        if chars[i] == '图' || chars[i] == '表' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() && (chars[j] == ':' || chars[j] == '：') {
                j += 1;
            }
            if j < chars.len() && chars[j].is_ascii_digit() {
                indices.insert(i);
            }
        }
    }
    let lower: String = text.to_lowercase();
    let word_patterns = ["figure", "fig.", "fig", "table"];
    for pattern in word_patterns {
        let mut search_start = 0usize;
        while let Some(relative) = lower[search_start..].find(pattern) {
            let start = search_start + relative;
            // Map byte index to char index.
            let char_index = lower[..start].chars().count();
            let len = pattern.chars().count();
            // Word boundary only for ASCII-letter patterns.
            let before_ok = start == 0 || !lower.as_bytes()[start - 1].is_ascii_alphanumeric();
            let after_byte = start + pattern.len();
            let after_ok =
                after_byte >= lower.len() || !lower.as_bytes()[after_byte].is_ascii_alphanumeric();
            if before_ok
                && after_ok
                && (char_index < chars.len() && chars[char_index].is_ascii_alphabetic())
            {
                let _ = is_ascii_word_boundary;
                let mut j = char_index + len;
                while j < chars.len() && chars[j] == ' ' {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    indices.insert(char_index);
                }
            }
            search_start = start + pattern.len().max(1);
        }
    }
    indices.len() as i64
}

/// `longform.audit`: compare the plan with the draft and linked evidence. Read-only.
pub fn audit(conn: &Connection, params: ProjectParams) -> Result<AuditResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    ensure_longform_schema(conn)?;
    let Some(loaded) = load_blueprint(conn, &project_id)? else {
        return Ok(AuditResult {
            schema: LONGFORM_SCHEMA.to_string(),
            project_id,
            built: false,
            chapters: Vec::new(),
            warnings: vec!["尚未生成长文蓝图：不能视为完成。".to_string()],
            complete_blocked: true,
            summary: AuditSummary::default(),
        });
    };
    let blueprint = loaded.blueprint;
    let draft = match blueprint.draft_id.as_deref() {
        Some(draft_id) => match drafts::get_draft(conn, &project_id, Some(draft_id))? {
            Some(draft) => Some(draft),
            None => drafts::get_draft(conn, &project_id, None)?,
        },
        None => drafts::get_draft(conn, &project_id, None)?,
    };
    let mut ordered: Vec<&Chapter> = blueprint.chapters.iter().collect();
    ordered.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut chapters = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut summary = AuditSummary::default();
    let mut complete_blocked = false;
    for chapter in ordered {
        let section = draft.as_ref().and_then(|draft| {
            draft
                .sections
                .iter()
                .find(|section| section.key == chapter.section_key)
        });
        let actual_words = match section {
            Some(section) if !chapter.section_key.is_empty() => section.word_count,
            _ => chapter.words,
        };
        let percent = if chapter.target_words > 0 {
            ((actual_words as f64 / chapter.target_words as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as i64
        } else {
            0
        };
        let (papers, citations, figures) = match (draft.as_ref(), section) {
            (Some(draft), Some(section)) => (
                linked_evidence_count(conn, &draft.id, &chapter.section_key)?,
                count_citation_markers(&section.content),
                count_figure_markers(&section.content),
            ),
            _ => (0, 0, 0),
        };
        let actual = EvidenceBudget {
            papers,
            citations,
            figures,
        };
        let mut chapter_warnings = Vec::new();
        if chapter.status != "done" {
            chapter_warnings.push(AuditWarning {
                kind: "chapter_not_done".to_string(),
                message: format!(
                    "章节「{}」当前状态为 {}，尚未标记为完成。",
                    chapter.title, chapter.status
                ),
            });
        }
        if actual_words < chapter.target_words {
            chapter_warnings.push(AuditWarning {
                kind: "words_under".to_string(),
                message: format!(
                    "章节「{}」当前 {} 字，低于目标 {} 字。",
                    chapter.title, actual_words, chapter.target_words
                ),
            });
        } else if actual_words > chapter.target_words * 3 / 2 {
            chapter_warnings.push(AuditWarning {
                kind: "words_over".to_string(),
                message: format!(
                    "章节「{}」当前 {} 字，超过目标的 120%（{} 字）。",
                    chapter.title, actual_words, chapter.target_words
                ),
            });
        }
        if chapter.contract.papers > 0 && actual.papers < chapter.contract.papers {
            chapter_warnings.push(AuditWarning {
                kind: "papers_under".to_string(),
                message: format!(
                    "章节「{}」证据预算 {} 篇，已连接 {} 篇。",
                    chapter.title, chapter.contract.papers, actual.papers
                ),
            });
        }
        if chapter.contract.citations > 0 && actual.citations < chapter.contract.citations {
            chapter_warnings.push(AuditWarning {
                kind: "citations_under".to_string(),
                message: format!(
                    "章节「{}」引用预算 {} 处，正文识别到 {} 处。",
                    chapter.title, chapter.contract.citations, actual.citations
                ),
            });
        }
        if chapter.contract.figures > 0 && actual.figures < chapter.contract.figures {
            chapter_warnings.push(AuditWarning {
                kind: "figures_under".to_string(),
                message: format!(
                    "章节「{}」图表预算 {} 个，正文识别到 {} 个。",
                    chapter.title, chapter.contract.figures, actual.figures
                ),
            });
        }
        for warning in &chapter_warnings {
            warnings.push(warning.message.clone());
        }
        match chapter.status.as_str() {
            "done" => summary.done += 1,
            "drafting" => summary.drafting += 1,
            _ => summary.planned += 1,
        }
        if chapter.status != "done" {
            complete_blocked = true;
        }
        summary.chapters += 1;
        summary.words += chapter.words;
        summary.target_words += chapter.target_words;
        chapters.push(ChapterAudit {
            chapter_id: chapter.id.clone(),
            title: chapter.title.clone(),
            order: chapter.order,
            section_key: chapter.section_key.clone(),
            status: chapter.status.clone(),
            words: chapter.words,
            actual_words,
            target_words: chapter.target_words,
            percent,
            contract: chapter.contract.clone(),
            actual,
            warnings: chapter_warnings,
        });
    }
    summary.percent = if summary.target_words > 0 {
        ((summary.words as f64 / summary.target_words as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as i64
    } else {
        0
    };
    Ok(AuditResult {
        schema: LONGFORM_SCHEMA.to_string(),
        project_id,
        built: true,
        chapters,
        warnings,
        complete_blocked,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Connection {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch(
            "CREATE TABLE projects (id TEXT PRIMARY KEY); INSERT INTO projects(id) VALUES ('p1');",
        )
        .expect("projects");
        conn
    }

    #[test]
    fn target_and_count_bounds_are_enforced() {
        assert!(check_target(99).is_err());
        assert!(check_target(100).is_ok());
        assert!(check_count(-1, "x").is_err());
        assert!(check_count(MAX_COUNT, "x").is_ok());
    }

    #[test]
    fn status_vocabulary_is_closed() {
        assert!(clean_status("done").is_ok());
        assert!(clean_status("finished").is_err());
    }

    #[test]
    fn long_titles_are_rejected_but_notes_are_truncated() {
        assert!(clean_title(&"x".repeat(201)).is_err());
        assert_eq!(check_truncated(&"中".repeat(3), 2, "note"), "中中");
    }

    #[test]
    fn schemas_are_additive_and_idempotent() {
        let conn = memory();
        ensure_longform_schema(&conn).expect("first");
        ensure_longform_schema(&conn).expect("second");
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name LIKE 'longform_%'",
                [],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(count, 2);
    }
}
