//! M2 `papers.import`: additive native `papers` table, dedupe, and compatibility with
//! a legacy desktop-created database (which already has a wider `papers` table).

use std::path::Path;

use rusqlite::Connection;
use serde_json::{json, Value};

use sciark_core::{Core, CorePaths};

fn core_at(dir: &Path) -> Core {
    Core::new(CorePaths::new(dir, dir.join("sciark.db")))
}

fn call(core: &Core, request: &str) -> (i32, Value) {
    let outcome = core.dispatch(request);
    (
        outcome.status,
        serde_json::from_str(&outcome.body).expect("dispatch body must be JSON"),
    )
}

fn create_project(core: &Core, title: &str) -> String {
    let value = call(
        core,
        &json!({"id": 1, "method": "projects.create", "params": {"title": title}}).to_string(),
    )
    .1;
    assert_eq!(value["ok"], true, "{value}");
    value["result"]["id"].as_str().unwrap().to_string()
}

fn import(core: &Core, project_id: &str, records: Value) -> (i32, Value) {
    call(
        core,
        &json!({
            "id": 2,
            "method": "papers.import",
            "params": { "projectId": project_id, "records": records }
        })
        .to_string(),
    )
}

fn open(dir: &Path) -> Connection {
    Connection::open(dir.join("sciark.db")).unwrap()
}

#[test]
fn import_persists_normalized_records_and_reports_counts() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);
    let project = create_project(&core, "Paper project");

    let (status, value) = import(
        &core,
        &project,
        json!([
            {
                "title": "  Hydrothermal vent ecology  ",
                "authors": [" Ada Lovelace ", ""],
                "year": 2024,
                "venue": "Deep Sea Letters",
                "doi": "10.1000/ABC",
                "abstract": "Vents host life.",
                "url": "https://example.org/paper",
                "source": "crossref"
            },
            {
                "title": "Chemosynthesis",
                "authors": [],
                "venue": "",
                "source": "openalex"
            }
        ]),
    );
    assert_eq!(status, 0, "{value}");
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(value["result"], json!({ "imported": 2, "duplicates": 0 }));

    type Row = (String, String, Option<i64>, String, Option<String>);
    let conn = open(dir);
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT title, authors_json, year, source, doi FROM papers WHERE project_id = ?1 \
             ORDER BY title",
        )
        .unwrap()
        .query_map([&project], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, "Chemosynthesis");
    assert_eq!(rows[0].1, "[]");
    assert_eq!(rows[0].3, "openalex");
    assert_eq!(rows[0].4, None);
    assert_eq!(rows[1].0, "Hydrothermal vent ecology");
    assert_eq!(rows[1].1, r#"["Ada Lovelace"]"#);
    assert_eq!(rows[1].2, Some(2024));
    assert_eq!(rows[1].4.as_deref(), Some("10.1000/abc"));
}

#[test]
fn duplicates_are_detected_by_doi_then_normalized_title() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);
    let project = create_project(&core, "Dedupe");

    let (_, value) = import(
        &core,
        &project,
        json!([{ "title": "First", "doi": "10.5555/DUP", "authors": [] }]),
    );
    assert_eq!(value["result"], json!({ "imported": 1, "duplicates": 0 }));

    // Same DOI, different case, in the same batch and against the existing row.
    let (_, value) = import(
        &core,
        &project,
        json!([
            { "title": "First again", "doi": "10.5555/dup", "authors": [] },
            { "title": "<i>ATTENTION</i> is all you need!", "authors": [], "doi": "10.1/a" }
        ]),
    );
    assert_eq!(
        value["result"],
        json!({ "imported": 1, "duplicates": 1 }),
        "{value}"
    );

    // Title-only dedupe after markup stripping and case folding.
    let (_, value) = import(
        &core,
        &project,
        json!([{ "title": "Attention Is All You Need", "authors": [] }]),
    );
    assert_eq!(
        value["result"],
        json!({ "imported": 0, "duplicates": 1 }),
        "{value}"
    );
}

#[test]
fn invalid_import_requests_are_rejected_before_writing() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);
    let project = create_project(&core, "Validation");

    let (status, value) = import(&core, &project, json!([]));
    assert_eq!(status, 0);
    assert_eq!(value["error"]["code"], "invalid_params", "{value}");

    let (_, value) = import(&core, "", json!([{ "title": "x" }]));
    assert_eq!(value["error"]["code"], "invalid_params");

    let (_, value) = import(&core, &project, json!([{ "title": "   " }]));
    assert_eq!(value["error"]["code"], "invalid_params");

    let (_, value) = import(&core, &project, json!([{ "title": "x", "year": 5000 }]));
    assert_eq!(value["error"]["code"], "invalid_params");

    let (_, value) = import(&core, &project, json!([{ "title": "x", "authors": "Ada" }]));
    assert_eq!(value["error"]["code"], "invalid_params");

    let (_, value) = import(&core, "missing-project", json!([{ "title": "x" }]));
    assert_eq!(value["error"]["code"], "not_found", "{value}");

    let too_many: Vec<Value> = (0..501)
        .map(|i| json!({ "title": format!("t{i}") }))
        .collect();
    let (_, value) = import(&core, &project, Value::Array(too_many));
    assert_eq!(value["error"]["code"], "invalid_params");
}

#[test]
fn legacy_shaped_papers_table_receives_rows_without_losing_columns() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let project = "11111111-1111-4111-8111-111111111111";

    // Build a database the way the legacy desktop app does, then hand it to the native core.
    {
        let conn = Connection::open(dir.join("sciark.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE projects (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                field TEXT NOT NULL DEFAULT '',
                question TEXT NOT NULL DEFAULT '',
                summary TEXT NOT NULL DEFAULT '',
                stage TEXT NOT NULL DEFAULT 'question',
                research_type TEXT NOT NULL DEFAULT 'empirical',
                skipped_stages TEXT NOT NULL DEFAULT '[]',
                file_path TEXT,
                color TEXT NOT NULL DEFAULT '#244D40',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                archived INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE papers (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                authors TEXT NOT NULL DEFAULT '[]',
                year INTEGER,
                venue TEXT NOT NULL DEFAULT '',
                doi TEXT,
                abstract TEXT NOT NULL DEFAULT '',
                url TEXT,
                pdf_url TEXT,
                source TEXT NOT NULL DEFAULT 'manual',
                citation_count INTEGER,
                open_access INTEGER NOT NULL DEFAULT 0,
                tags TEXT NOT NULL DEFAULT '[]',
                notes TEXT NOT NULL DEFAULT '',
                reading_status TEXT NOT NULL DEFAULT 'unread',
                starred INTEGER NOT NULL DEFAULT 0,
                metadata TEXT NOT NULL DEFAULT '{}',
                full_text TEXT NOT NULL DEFAULT '',
                added_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX idx_papers_project ON papers(project_id, added_at DESC);
            CREATE INDEX idx_papers_doi ON papers(project_id, doi);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO projects (id, title, created_at, updated_at) VALUES (?1, 'Legacy', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
            [project],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors, doi, added_at, updated_at)
             VALUES ('existing', ?1, 'Already there', '[]', '10.9999/existing', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
            [project],
        )
        .unwrap();
    }

    let core = core_at(dir);
    let (_, value) = import(
        &core,
        project,
        json!([
            { "title": "New row", "authors": ["Grace Hopper"], "doi": "10.1234/new" },
            { "title": "Already there", "authors": [], "doi": "10.9999/EXISTING" }
        ]),
    );
    assert_eq!(
        value["result"],
        json!({ "imported": 1, "duplicates": 1 }),
        "{value}"
    );

    let conn = open(dir);
    let (authors, added_at, updated_at, created_at): (String, String, String, Option<String>) = conn
        .query_row(
            "SELECT authors, added_at, updated_at, created_at FROM papers WHERE doi = '10.1234/new'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(authors, r#"["Grace Hopper"]"#);
    assert!(!added_at.is_empty());
    assert!(!updated_at.is_empty());
    // The native `created_at` column is added additively and filled for native imports.
    assert!(created_at.is_some());
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM papers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn native_papers_table_is_added_to_an_existing_database() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);
    let project = create_project(&core, "Schema");
    let (_, value) = import(&core, &project, json!([{ "title": "One" }]));
    assert_eq!(value["result"], json!({ "imported": 1, "duplicates": 0 }));

    let conn = open(dir);
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(papers)")
        .unwrap()
        .query_map([], |row| row.get(1))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for expected in [
        "id",
        "project_id",
        "title",
        "authors_json",
        "year",
        "venue",
        "doi",
        "abstract",
        "url",
        "source",
        "created_at",
    ] {
        assert!(
            columns.iter().any(|c| c == expected),
            "missing {expected}: {columns:?}"
        );
    }
}
