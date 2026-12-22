//! Fallback project listing from the legacy desktop recent-projects index.
//!
//! SciArk 2.0 moved each project into its own folder (`.sciarkproj` descriptor) and the
//! legacy desktop app now keeps only an index at `<dataDir>/recent-projects.json`. The legacy
//! application database is renamed to `sciark.legacy-<timestamp>.db` after that
//! migration, so a native core that only reads the database would show an empty list.
//!
//! This module reads the index and the referenced descriptors, **read-only**:
//!
//! - the index and the descriptors are never created, rewritten, or renamed;
//! - unreadable entries are dropped from the result, not from disk;
//! - a missing descriptor degrades to the fields stored in the index entry.
//!
//! The database stays authoritative: [`merge_with_database`] only adds projects whose
//! id (or descriptor path) is not already in the database list.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::model::{ProjectSummary, ResearchType, Stage};

/// File name of the legacy desktop recent-projects index, relative to the data directory.
pub const RECENT_FILE_NAME: &str = "recent-projects.json";
/// Upper bound for the index file; the reference app caps it at 30 short entries.
pub const MAX_INDEX_BYTES: u64 = 4 * 1024 * 1024;
/// Upper bound for a single project descriptor (hand-written JSON, normally a few KiB).
pub const MAX_DESCRIPTOR_BYTES: u64 = 16 * 1024 * 1024;

/// One row of `recent-projects.json`. Field names match `RecentEntry` in
/// `src/main/projectStore.ts`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentEntry {
    #[serde(default)]
    id: String,
    #[serde(default)]
    file_path: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    field: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    opened_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RecentFile {
    #[serde(default)]
    entries: Vec<RecentEntry>,
}

/// Project descriptor written by `writeProjectFile()` in `src/main/projectFiles.ts`.
/// Only the fields needed for the launcher are read; unknown fields are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Descriptor {
    format: String,
    saved_at: String,
    project: DescriptorProject,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct DescriptorProject {
    id: String,
    title: String,
    field: String,
    question: String,
    summary: String,
    stage: String,
    research_type: String,
    file_path: Option<String>,
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, max_bytes: u64) -> Option<T> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn index_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RECENT_FILE_NAME)
}

/// Normalized path key used for de-duplication only (never for I/O).
fn path_key(path: &str) -> Option<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut key = trimmed.replace('\\', "/");
    while key.ends_with('/') && key.len() > 1 {
        key.pop();
    }
    Some(key.to_ascii_lowercase())
}

/// Read one index entry, preferring the descriptor when it is readable and valid.
fn entry_project(entry: &RecentEntry) -> Option<ProjectSummary> {
    let descriptor_path = Path::new(entry.file_path.trim());
    let descriptor = if entry.file_path.trim().is_empty() {
        None
    } else {
        read_json::<Descriptor>(descriptor_path, MAX_DESCRIPTOR_BYTES).filter(|descriptor| {
            descriptor.format == "sciark-project"
                && !descriptor.project.id.trim().is_empty()
                && !descriptor.project.title.trim().is_empty()
        })
    };

    if let Some(descriptor) = descriptor {
        let updated_at = if descriptor.saved_at.trim().is_empty() {
            entry_timestamp(entry)
        } else {
            descriptor.saved_at.clone()
        };
        return Some(ProjectSummary {
            id: descriptor.project.id.trim().to_string(),
            title: descriptor.project.title.trim().to_string(),
            field: descriptor.project.field,
            question: descriptor.project.question,
            summary: descriptor.project.summary,
            research_type: ResearchType::from_db(&descriptor.project.research_type),
            stage: Stage::from_db(&descriptor.project.stage),
            file_path: Some(entry.file_path.trim().to_string()),
            workspace_dir: None,
            updated_at,
        });
    }

    // Degraded entry: the descriptor is gone or unreadable, but the index still names
    // the project. The launcher can show the row and offer to relocate/open the folder.
    let id = descriptor_or_entry_id(entry);
    let title = entry.title.trim();
    if id.is_empty() || title.is_empty() {
        return None;
    }
    Some(ProjectSummary {
        id,
        title: title.to_string(),
        field: entry.field.clone(),
        question: String::new(),
        summary: String::new(),
        research_type: ResearchType::Empirical,
        stage: Stage::Question,
        file_path: (!entry.file_path.trim().is_empty()).then(|| entry.file_path.trim().to_string()),
        workspace_dir: None,
        updated_at: entry_timestamp(entry),
    })
}

fn descriptor_or_entry_id(entry: &RecentEntry) -> String {
    entry.id.trim().to_lowercase()
}

fn entry_timestamp(entry: &RecentEntry) -> String {
    if !entry.updated_at.trim().is_empty() {
        entry.updated_at.clone()
    } else {
        entry.opened_at.clone()
    }
}

/// Projects recoverable from the legacy desktop recent index. Best effort: a missing,
/// unreadable, or malformed index yields an empty list, never an error.
pub fn projects_from_index(data_dir: &Path) -> Vec<ProjectSummary> {
    let Some(file) = read_json::<RecentFile>(&index_path(data_dir), MAX_INDEX_BYTES) else {
        return Vec::new();
    };

    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut projects: Vec<ProjectSummary> = Vec::new();

    for entry in &file.entries {
        let Some(project) = entry_project(entry) else {
            continue;
        };
        let id_key = project.id.to_ascii_lowercase();
        let path_key = project.file_path.as_deref().and_then(path_key);
        if !seen_ids.insert(id_key) {
            continue;
        }
        if let Some(key) = &path_key {
            if !seen_paths.insert(key.clone()) {
                continue;
            }
        }
        projects.push(project);
    }

    sort_newest_first(&mut projects);
    projects
}

/// Merge database rows (authoritative) with index-only projects. The result is ordered
/// like `listProjects()`: newest `updatedAt` first, then id (descending).
pub fn merge_with_database(
    database: Vec<ProjectSummary>,
    index: Vec<ProjectSummary>,
) -> Vec<ProjectSummary> {
    let mut ids: HashSet<String> = database
        .iter()
        .map(|project| project.id.to_ascii_lowercase())
        .collect();
    let mut paths: HashSet<String> = database
        .iter()
        .filter_map(|project| project.file_path.as_deref().and_then(path_key))
        .collect();

    let mut merged = database;
    for project in index {
        if !ids.insert(project.id.to_ascii_lowercase()) {
            continue;
        }
        if let Some(key) = project.file_path.as_deref().and_then(path_key) {
            if !paths.insert(key) {
                continue;
            }
        }
        merged.push(project);
    }
    sort_newest_first(&mut merged);
    merged
}

fn sort_newest_first(projects: &mut [ProjectSummary]) {
    projects.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| right.id.cmp(&left.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn write(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        let mut file = fs::File::create(path).expect("create");
        file.write_all(body.as_bytes()).expect("write");
    }

    fn descriptor(id: &str, title: &str, question: &str, stage: &str) -> String {
        format!(
            r##"{{"format":"sciark-project","version":1,"savedAt":"2026-03-01T10:00:00.000Z",
                 "project":{{"id":"{id}","title":"{title}","field":"CS","question":"{question}",
                 "summary":"S","stage":"{stage}","researchType":"review","skippedStages":["design","data"],
                 "color":"#244D40","createdAt":"2026-02-01T00:00:00.000Z"}},
                 "workspace":{{"folder":".","exports":"exports","attachments":"attachments"}}}}"##
        )
    }

    fn index(entries: &str) -> String {
        format!(r#"{{"version":1,"entries":[{entries}]}}"#)
    }

    #[test]
    fn descriptor_fields_beat_index_stubs() {
        let dir = temp_dir();
        let project_path = dir.path().join("projects").join("alpha.sciarkproj");
        write(
            &project_path,
            &descriptor("p1", "Alpha", "Q?", "literature"),
        );
        write(
            &index_path(dir.path()),
            &index(&format!(
                r#"{{"id":"p1","filePath":"{}","title":"stub","field":"old","updatedAt":"2026-02-01T00:00:00.000Z","openedAt":"2026-02-02T00:00:00.000Z"}}"#,
                project_path.to_string_lossy().replace('\\', "\\\\")
            )),
        );

        let projects = projects_from_index(dir.path());
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, "p1");
        assert_eq!(projects[0].title, "Alpha");
        assert_eq!(projects[0].question, "Q?");
        assert_eq!(projects[0].stage, Stage::Literature);
        assert_eq!(projects[0].research_type, ResearchType::Review);
        assert_eq!(projects[0].updated_at, "2026-03-01T10:00:00.000Z");
        assert!(projects[0].file_path.is_some());
    }

    #[test]
    fn missing_descriptor_degrades_to_stub_and_duplicates_are_dropped() {
        let dir = temp_dir();
        let missing = dir.path().join("gone.sciarkproj");
        write(
            &index_path(dir.path()),
            &index(&format!(
                r#"{{"id":"p1","filePath":"{}","title":"Gone","updatedAt":"2026-01-01T00:00:00.000Z"}},
                   {{"id":"p1","filePath":"{}","title":"Gone again","updatedAt":"2026-01-02T00:00:00.000Z"}}"#,
                missing.to_string_lossy().replace('\\', "\\\\"),
                missing.to_string_lossy().replace('\\', "\\\\")
            )),
        );

        let projects = projects_from_index(dir.path());
        assert_eq!(projects.len(), 1, "{projects:?}");
        assert_eq!(projects[0].title, "Gone");
        assert_eq!(projects[0].stage, Stage::Question);
        assert_eq!(projects[0].updated_at, "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn malformed_index_is_ignored() {
        let dir = temp_dir();
        write(&index_path(dir.path()), "{not json");
        assert!(projects_from_index(dir.path()).is_empty());
        assert!(projects_from_index(&dir.path().join("absent")).is_empty());
    }

    #[test]
    fn database_rows_win_and_path_dedupes() {
        let dir = temp_dir();
        let project_path = dir.path().join("a.sciarkproj");
        write(
            &project_path,
            &descriptor("p1", "From descriptor", "Q", "data"),
        );
        write(
            &index_path(dir.path()),
            &index(&format!(
                r#"{{"id":"p1","filePath":"{}","title":"db copy"}},
                   {{"id":"p2","filePath":"{}","title":"same path"}}"#,
                project_path.to_string_lossy().replace('\\', "\\\\"),
                project_path.to_string_lossy().replace('\\', "\\\\")
            )),
        );
        let index_projects = projects_from_index(dir.path());
        assert_eq!(index_projects.len(), 1, "path duplicate should be dropped");

        let database = vec![ProjectSummary {
            id: "p1".into(),
            title: "From database".into(),
            field: String::new(),
            question: String::new(),
            summary: String::new(),
            research_type: ResearchType::Empirical,
            stage: Stage::Question,
            file_path: None,
            workspace_dir: None,
            updated_at: "2026-05-01T00:00:00.000Z".into(),
        }];
        let merged = merge_with_database(database, index_projects);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].title, "From database");
    }
}
