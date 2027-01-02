//! M3.2 contract: templates, draft versions/snapshots and paper bibliographies.
//!
//! The fixtures deliberately install the legacy desktop `papers` and `draft_versions`
//! schemas verbatim where the test is about migration tolerance, and minimal or
//! native shapes where the test is about the additive fallback.

mod common;

use common::TestCore;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::thread;
use std::time::Duration;

/// Exact legacy desktop `draft_versions` schema (`src/main/db.ts`). It has no `title`.
const LEGACY_DRAFT_VERSIONS_SCHEMA: &str = "\
CREATE TABLE draft_versions (
    id TEXT PRIMARY KEY,
    draft_id TEXT NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    sections TEXT NOT NULL DEFAULT '[]',
    latex_source TEXT,
    template_id TEXT,
    template_name TEXT,
    template_plan TEXT,
    longform TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX idx_draft_versions_draft ON draft_versions(draft_id, created_at DESC);";

/// Exact legacy desktop `papers` schema (`src/main/db.ts`).
const LEGACY_PAPERS_SCHEMA: &str = "\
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
);";

/// A minimal native-shaped `papers` table: only id/project_id/title are required.
const NATIVE_PAPERS_SCHEMA: &str = "\
CREATE TABLE papers (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    authors_json TEXT,
    year INTEGER,
    venue TEXT,
    doi TEXT,
    url TEXT,
    abstract TEXT,
    metadata TEXT
);";

fn create_project(tc: &TestCore, title: &str) -> String {
    let result = tc.ok("projects.create", json!({ "title": title }));
    result["id"].as_str().expect("project id").to_string()
}

fn save(tc: &TestCore, project_id: &str, draft: Value) -> Value {
    tc.ok(
        "drafts.save",
        json!({ "projectId": project_id, "draft": draft }),
    )
}

fn save_test_draft(tc: &TestCore, project_id: &str, title: &str) -> Value {
    save(
        tc,
        project_id,
        json!({
            "title": title,
            "sections": [
                {
                    "key": "intro",
                    "title": "引言",
                    "content": "数字转型改变了创新生态。"
                },
                {
                    "key": "body",
                    "title": "Body",
                    "content": "Hello, AI 驱动的世界！"
                }
            ],
            "latexSource": "\\documentclass{article}\\begin{document}old\\end{document}",
            "templateId": "article-en"
        }),
    )
}

fn versions(tc: &TestCore, project_id: &str, draft_id: &str) -> Value {
    tc.ok(
        "drafts.versions",
        json!({ "projectId": project_id, "draftId": draft_id }),
    )
}

fn snapshot(tc: &TestCore, project_id: &str, draft_id: &str, label: Option<&str>) -> Value {
    let mut params = json!({ "projectId": project_id, "draftId": draft_id });
    if let Some(label) = label {
        params["label"] = json!(label);
    }
    tc.ok("drafts.snapshot", params)
}

fn restore(tc: &TestCore, project_id: &str, draft_id: &str, version_id: &str) -> Value {
    tc.ok(
        "drafts.restore",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "versionId": version_id
        }),
    )
}

fn bibtex(tc: &TestCore, project_id: &str, ids: Value) -> Value {
    tc.ok(
        "papers.bibtex",
        json!({ "projectId": project_id, "ids": ids }),
    )
}

fn install(tc: &TestCore, schema: &str) {
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute_batch(schema).expect("install fixture schema");
}

#[test]
fn templates_are_static_complete_and_side_effect_free() {
    let tc = TestCore::new();
    let result = tc.ok("drafts.templates", json!({}));
    let templates = result["templates"].as_array().expect("templates array");
    assert_eq!(templates.len(), 4);
    let ids: Vec<&str> = templates
        .iter()
        .map(|template| template["id"].as_str().expect("template id"))
        .collect();
    assert_eq!(ids, ["article-en", "ctexart-zh", "report", "ieee"]);

    for template in templates {
        assert!(!template["name"].as_str().unwrap_or("").is_empty());
        assert!(!template["description"].as_str().unwrap_or("").is_empty());
        let language = template["language"].as_str().expect("language");
        assert!(language == "en" || language == "zh");
        let source = template["latexSource"].as_str().expect("latexSource");
        assert!(source.contains("\\documentclass"));
        assert!(source.contains("\\begin{document}"));
        assert!(source.contains("\\end{document}"));
        assert!(!template["sectionTitles"]
            .as_array()
            .expect("sectionTitles")
            .is_empty());
    }
    assert!(templates[1]["sectionTitles"]
        .as_array()
        .expect("sections")
        .iter()
        .any(|title| title.as_str() == Some("摘要")));
    assert!(
        !tc.db_path().exists(),
        "drafts.templates must not create a database"
    );
}

#[test]
fn snapshot_list_and_restore_round_trip_full_draft_state() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Versioned draft");
    let draft = save_test_draft(&tc, &project_id, "First title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();
    let created_at = draft["createdAt"].as_str().expect("createdAt").to_string();
    assert_eq!(draft["sections"][0]["wordCount"], 11);
    assert_eq!(draft["sections"][1]["wordCount"], 7);

    assert_eq!(
        versions(&tc, &project_id, &draft_id),
        json!({ "versions": [] })
    );

    let saved = snapshot(&tc, &project_id, &draft_id, Some("before edits"));
    let version = &saved["version"];
    assert_eq!(version["draftId"], draft_id);
    assert_eq!(version["label"], "before edits");
    assert_eq!(version["title"], "First title");
    assert_eq!(version["wordCount"], 18);
    assert!(!version["createdAt"].as_str().unwrap_or("").is_empty());
    let version_id = version["id"].as_str().expect("version id").to_string();

    let listed = versions(&tc, &project_id, &draft_id);
    assert_eq!(listed["versions"].as_array().expect("versions").len(), 1);
    assert_eq!(listed["versions"][0]["id"], version_id);
    assert_eq!(listed["versions"][0]["wordCount"], 18);

    thread::sleep(Duration::from_millis(5));
    let changed = save(
        &tc,
        &project_id,
        json!({
            "id": draft_id,
            "title": "Second title",
            "sections": [{
                "key": "only",
                "title": "New",
                "content": "新的内容"
            }],
            "latexSource": "\\documentclass{article}\\begin{document}new\\end{document}",
            "templateId": "ctexart-zh"
        }),
    );
    assert_eq!(changed["title"], "Second title");
    assert_eq!(changed["sections"][0]["wordCount"], 4);

    thread::sleep(Duration::from_millis(5));
    let second = snapshot(&tc, &project_id, &draft_id, Some("second state"));
    let second_version_id = second["version"]["id"]
        .as_str()
        .expect("second version id")
        .to_string();
    assert_eq!(second["version"]["wordCount"], 4);

    let listed = versions(&tc, &project_id, &draft_id);
    let listed = listed["versions"].as_array().expect("versions");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0]["id"], second_version_id);
    assert_eq!(listed[1]["id"], version_id);
    assert_eq!(listed[0]["label"], "second state");
    assert_eq!(listed[1]["label"], "before edits");

    thread::sleep(Duration::from_millis(5));
    let restored = restore(&tc, &project_id, &draft_id, &version_id);
    let restored_draft = &restored["draft"];
    assert_eq!(restored_draft["id"], draft_id);
    assert_eq!(restored_draft["projectId"], project_id);
    assert_eq!(restored_draft["title"], "First title");
    assert_eq!(
        restored_draft["latexSource"],
        "\\documentclass{article}\\begin{document}old\\end{document}"
    );
    assert_eq!(restored_draft["templateId"], "article-en");
    assert_eq!(
        restored_draft["sections"]
            .as_array()
            .expect("sections")
            .len(),
        2
    );
    assert_eq!(
        restored_draft["sections"][0]["content"],
        "数字转型改变了创新生态。"
    );
    assert_eq!(restored_draft["sections"][0]["wordCount"], 11);
    assert_eq!(
        restored_draft["sections"][1]["content"],
        "Hello, AI 驱动的世界！"
    );
    assert_eq!(restored_draft["createdAt"], created_at);
    assert_ne!(restored_draft["updatedAt"], created_at);

    let fetched = tc.ok(
        "drafts.get",
        json!({ "projectId": project_id, "draftId": draft_id }),
    );
    assert_eq!(fetched, restored_draft.clone());

    // Restoring does not delete or truncate history, and does not create an implicit
    // backup (clients own that policy).
    let listed = versions(&tc, &project_id, &draft_id);
    assert_eq!(listed["versions"].as_array().expect("versions").len(), 2);
}

#[test]
fn snapshot_defaults_blank_labels_and_rejects_invalid_requests() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Labels");
    let draft = save_test_draft(&tc, &project_id, "Title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();

    let saved = snapshot(&tc, &project_id, &draft_id, Some("   "));
    assert_eq!(saved["version"]["label"], "未命名快照");
    assert_eq!(saved["version"]["title"], "Title");

    let too_long = "x".repeat(121);
    assert_eq!(
        tc.err(
            "drafts.snapshot",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "label": too_long
            })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "drafts.snapshot",
            json!({ "projectId": project_id, "draftId": "   " })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "drafts.versions",
            json!({ "projectId": project_id, "draftId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.restore",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "versionId": "missing"
            })
        ),
        "not_found"
    );
}

#[test]
fn versions_are_scoped_to_the_requested_project_and_draft() {
    let tc = TestCore::new();
    let first_project = create_project(&tc, "First project");
    let second_project = create_project(&tc, "Second project");
    let draft = save_test_draft(&tc, &first_project, "First draft");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();
    let version_id = snapshot(&tc, &first_project, &draft_id, Some("v1"))["version"]["id"]
        .as_str()
        .expect("version id")
        .to_string();

    assert_eq!(
        tc.err(
            "drafts.versions",
            json!({ "projectId": second_project, "draftId": draft_id })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.snapshot",
            json!({ "projectId": second_project, "draftId": draft_id })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.restore",
            json!({
                "projectId": second_project,
                "draftId": draft_id,
                "versionId": version_id
            })
        ),
        "not_found"
    );
}

#[test]
fn legacy_draft_versions_table_is_extended_and_extra_columns_are_preserved() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "legacy desktop history");
    let draft = save_test_draft(&tc, &project_id, "Native title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();

    install(&tc, LEGACY_DRAFT_VERSIONS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute(
        "INSERT INTO draft_versions \
         (id, draft_id, label, sections, latex_source, template_id, template_name, \
          template_plan, longform, created_at) \
         VALUES (?1, ?2, 'legacy', ?3, ?4, 'article-en', 'Old Name', 'old plan', \
                 'old longform', '2020-01-01T00:00:00.000Z')",
        params![
            "legacy-version",
            draft_id,
            r#"[{"key":"intro","title":"Legacy","content":"legacy text","wordCount":999}]"#,
            "\\documentclass{article}\\begin{document}legacy\\end{document}"
        ],
    )
    .expect("insert legacy version");

    let listed = versions(&tc, &project_id, &draft_id);
    let listed = listed["versions"].as_array().expect("versions");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["id"], "legacy-version");
    assert_eq!(listed[0]["title"], "Native title");
    assert_eq!(listed[0]["wordCount"], 2);

    let saved = snapshot(&tc, &project_id, &draft_id, Some("native"));
    assert_eq!(saved["version"]["title"], "Native title");
    assert_eq!(saved["version"]["wordCount"], 18);

    let columns: Vec<String> = {
        let mut stmt = conn.prepare("PRAGMA table_info(draft_versions)").unwrap();
        stmt.query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert!(columns.iter().any(|column| column == "title"));

    let (name, plan, longform): (String, String, String) = conn
        .query_row(
            "SELECT template_name, template_plan, longform FROM draft_versions \
             WHERE id = 'legacy-version'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("legacy extra columns");
    assert_eq!(name, "Old Name");
    assert_eq!(plan, "old plan");
    assert_eq!(longform, "old longform");

    let listed = versions(&tc, &project_id, &draft_id);
    assert_eq!(listed["versions"].as_array().expect("versions").len(), 2);

    let restored = restore(&tc, &project_id, &draft_id, "legacy-version");
    assert_eq!(restored["draft"]["sections"][0]["content"], "legacy text");
    assert_eq!(restored["draft"]["sections"][0]["wordCount"], 2);
    assert_eq!(
        restored["draft"]["latexSource"],
        "\\documentclass{article}\\begin{document}legacy\\end{document}"
    );
    assert_eq!(restored["draft"]["templateId"], "article-en");
    assert_eq!(restored["draft"]["title"], "Native title");
}

#[test]
fn minimal_legacy_draft_versions_table_gains_columns_without_dropping_rows() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Minimal history");
    let draft = save_test_draft(&tc, &project_id, "Draft title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();

    install(
        &tc,
        "CREATE TABLE draft_versions (id TEXT PRIMARY KEY, draft_id TEXT, label TEXT);",
    );
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute(
        "INSERT INTO draft_versions (id, draft_id, label) VALUES ('old', ?1, 'old label')",
        [&draft_id],
    )
    .expect("insert old version");

    let listed = versions(&tc, &project_id, &draft_id);
    assert_eq!(listed["versions"][0]["id"], "old");
    assert_eq!(listed["versions"][0]["title"], "Draft title");
    assert_eq!(listed["versions"][0]["wordCount"], 0);
    assert_eq!(listed["versions"][0]["createdAt"], "");

    let saved = snapshot(&tc, &project_id, &draft_id, Some("new"));
    assert!(!saved["version"]["createdAt"]
        .as_str()
        .unwrap_or("")
        .is_empty());
    let listed = versions(&tc, &project_id, &draft_id);
    assert_eq!(listed["versions"].as_array().expect("versions").len(), 2);

    let restored = restore(&tc, &project_id, &draft_id, "old");
    assert_eq!(restored["draft"]["title"], "Draft title");
    assert_eq!(
        restored["draft"]["sections"]
            .as_array()
            .expect("sections")
            .len(),
        0
    );
    assert_eq!(restored["draft"]["latexSource"], "");

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM draft_versions", [], |row| row.get(0))
        .expect("count versions");
    assert_eq!(count, 2);
}

#[test]
fn draft_versions_missing_a_required_column_is_a_storage_error() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Broken history");
    let draft = save_test_draft(&tc, &project_id, "Title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();

    install(
        &tc,
        "CREATE TABLE draft_versions (draft_id TEXT NOT NULL, label TEXT NOT NULL);",
    );
    assert_eq!(
        tc.err(
            "drafts.versions",
            json!({ "projectId": project_id, "draftId": draft_id })
        ),
        "storage_error"
    );
    assert_eq!(
        tc.err(
            "drafts.snapshot",
            json!({ "projectId": project_id, "draftId": draft_id })
        ),
        "storage_error"
    );
}

#[test]
fn versions_list_caps_at_thirty_rows_newest_first() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Many versions");
    let draft = save_test_draft(&tc, &project_id, "Title");
    let draft_id = draft["id"].as_str().expect("draft id").to_string();
    snapshot(&tc, &project_id, &draft_id, Some("native"));

    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute(
        "UPDATE draft_versions SET created_at = '2020-01-01T00:00:00.000Z'",
        [],
    )
    .expect("backdate initial native snapshot");
    for index in 0..35 {
        conn.execute(
            "INSERT INTO draft_versions \
             (id, draft_id, label, title, sections, latex_source, template_id, created_at) \
             VALUES (?1, ?2, ?3, 'Title', '[]', '', NULL, ?4)",
            params![
                format!("v{index:02}"),
                draft_id,
                format!("label {index}"),
                format!("2027-01-01T00:00:{index:02}.000Z")
            ],
        )
        .expect("insert version");
    }

    let listed = versions(&tc, &project_id, &draft_id);
    let listed = listed["versions"].as_array().expect("versions");
    assert_eq!(listed.len(), 30);
    assert_eq!(listed[0]["id"], "v34");
    assert_eq!(listed[29]["id"], "v05");
}

#[test]
fn bibtex_uses_legacy_papers_and_is_deterministic() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography");
    install(&tc, LEGACY_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute(
        "INSERT INTO papers \
         (id, project_id, title, authors, year, venue, doi, abstract, url, metadata, \
          added_at, updated_at) \
         VALUES ('p1', ?1, 'A Study of Things', '[\"Ada Lovelace\"]', 2024, \
                 'Journal of Tests', '10.1/x', \
                 'An abstract with 100% correctness & more.', \
                 'https://example.com/x', '{\"itemType\":\"article\"}', \
                 '2024-01-01T00:00:00.000Z', '2024-01-01T00:00:00.000Z')",
        [&project_id],
    )
    .expect("insert p1");
    conn.execute(
        "INSERT INTO papers \
         (id, project_id, title, authors, year, venue, metadata, added_at, updated_at) \
         VALUES ('p2', ?1, 'Conference Paper', \
                 '[\"Grace Hopper\", \"Alan Turing\"]', 2023, \
                 'Proceedings of the Symposium', \
                 '{\"itemType\":\"conferencePaper\",\"volume\":\"12\",\"number\":\"3\",\"pages\":\"1--10\",\"publisher\":\"ACM\"}', \
                 '2024-01-01T00:00:00.000Z', '2024-01-01T00:00:00.000Z')",
        [&project_id],
    )
    .expect("insert p2");
    conn.execute(
        "INSERT INTO papers \
         (id, project_id, title, authors, year, venue, added_at, updated_at) \
         VALUES ('p3', ?1, 'A Study of Things', '[\"Ada Lovelace\"]', 2024, \
                 'Journal of Tests', '2024-01-01T00:00:00.000Z', \
                 '2024-01-01T00:00:00.000Z')",
        [&project_id],
    )
    .expect("insert p3");

    let result = bibtex(&tc, &project_id, json!(["p2", "p1", "p2"]));
    let entries = result["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["paperId"], "p2");
    assert_eq!(entries[1]["paperId"], "p1");
    assert_eq!(entries[0]["key"], "hopper2023conference");
    assert_eq!(entries[1]["key"], "lovelace2024a");
    assert!(entries[0]["bibtex"]
        .as_str()
        .unwrap()
        .starts_with("@inproceedings{hopper2023conference,"));
    assert!(entries[0]["bibtex"]
        .as_str()
        .unwrap()
        .contains("booktitle = {Proceedings of the Symposium}"));
    assert!(entries[0]["bibtex"]
        .as_str()
        .unwrap()
        .contains("volume = {12}"));
    assert!(entries[0]["bibtex"]
        .as_str()
        .unwrap()
        .contains("number = {3}"));
    assert!(entries[0]["bibtex"]
        .as_str()
        .unwrap()
        .contains("pages = {1--10}"));
    assert!(entries[1]["bibtex"]
        .as_str()
        .unwrap()
        .contains("journal = {Journal of Tests}"));
    assert!(entries[1]["bibtex"]
        .as_str()
        .unwrap()
        .contains("abstract = {An abstract with 100\\% correctness \\& more.}"));
    let bibliography = result["thebibliography"].as_str().expect("thebibliography");
    assert!(bibliography.starts_with("\\begin{thebibliography}{200}"));
    assert!(bibliography.contains("\\bibitem{hopper2023conference}"));
    assert!(bibliography.contains("\\bibitem{lovelace2024a}"));
    assert!(bibliography.ends_with("\\end{thebibliography}"));

    let collision = bibtex(&tc, &project_id, json!(["p1", "p3"]));
    let keys: Vec<&str> = collision["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["key"].as_str().expect("key"))
        .collect();
    assert_eq!(keys, ["lovelace2024a", "lovelace2024aa"]);

    let empty = bibtex(&tc, &project_id, json!([]));
    assert_eq!(empty, json!({ "entries": [], "thebibliography": "" }));
}

#[test]
fn bibtex_reads_native_authors_json_and_preserves_request_order() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Native bibliography");
    install(&tc, NATIVE_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute(
        "INSERT INTO papers (id, project_id, title, authors_json, year, venue) \
         VALUES ('native1', ?1, 'Native Paper', '[\"Marie Curie\"]', 1911, 'Comptes Rendus')",
        [&project_id],
    )
    .expect("insert native paper");

    let result = bibtex(&tc, &project_id, json!(["native1"]));
    assert_eq!(result["entries"][0]["key"], "curie1911native");
    assert!(result["entries"][0]["bibtex"]
        .as_str()
        .unwrap()
        .contains("author = {Marie Curie}"));
}

#[test]
fn bibtex_rejects_bad_requests_and_reports_unknown_papers() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibtex errors");
    install(&tc, LEGACY_PAPERS_SCHEMA);

    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": ["missing"] })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": ["   "] })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("papers.bibtex", json!({ "projectId": project_id })),
        "invalid_params"
    );
    let too_many = (0..201).map(|i| format!("p{i}")).collect::<Vec<_>>();
    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": too_many })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": vec!["x".repeat(81)] })
        ),
        "invalid_params"
    );
}

#[test]
fn bibtex_without_a_database_is_side_effect_free() {
    let tc = TestCore::new();
    assert_eq!(
        tc.ok("papers.bibtex", json!({ "projectId": "p1", "ids": [] })),
        json!({ "entries": [], "thebibliography": "" })
    );
    assert!(!tc.db_path().exists());
    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": "p1", "ids": ["missing"] })
        ),
        "not_found"
    );
    assert!(!tc.db_path().exists());
}

#[test]
fn papers_table_missing_a_required_column_is_a_storage_error() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Broken papers");
    install(
        &tc,
        "CREATE TABLE papers (id TEXT PRIMARY KEY, project_id TEXT);",
    );
    assert_eq!(
        tc.err(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": ["p1"] })
        ),
        "storage_error"
    );
}
