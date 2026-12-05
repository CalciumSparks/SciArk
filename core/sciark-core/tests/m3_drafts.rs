//! M3 contract: native `drafts.list`, `drafts.get` and `drafts.save`.
//!
//! The fixtures install the legacy desktop `drafts` table verbatim where a test is about
//! migration tolerance, and the native shape otherwise.

mod common;

use common::TestCore;
use rusqlite::Connection;
use serde_json::{json, Value};

/// Exact `drafts` schema created by the legacy desktop app (`src/main/db.ts`).
const LEGACY_DRAFTS_SCHEMA: &str = "\
CREATE TABLE drafts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    sections TEXT NOT NULL DEFAULT '[]',
    latex_source TEXT,
    template_id TEXT,
    template_name TEXT,
    template_plan TEXT,
    longform TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_drafts_project ON drafts(project_id, updated_at DESC);";

/// A deliberately older/minimal shape: only the required columns.
const MINIMAL_DRAFTS_SCHEMA: &str = "\
CREATE TABLE drafts (
    id TEXT PRIMARY KEY,
    project_id TEXT,
    title TEXT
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

fn list(tc: &TestCore, project_id: &str) -> Value {
    tc.ok("drafts.list", json!({ "projectId": project_id }))
}

fn get(tc: &TestCore, project_id: &str, draft_id: Option<&str>) -> Value {
    let mut params = json!({ "projectId": project_id });
    if let Some(draft_id) = draft_id {
        params["draftId"] = json!(draft_id);
    }
    tc.ok("drafts.get", params)
}

fn install_schema(tc: &TestCore, schema: &str) {
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute_batch(schema).expect("install drafts fixture");
}

fn section_word_counts(draft: &Value) -> Vec<i64> {
    draft["sections"]
        .as_array()
        .expect("sections array")
        .iter()
        .map(|section| section["wordCount"].as_i64().expect("section wordCount"))
        .collect()
}

#[test]
fn empty_profile_is_side_effect_free_and_unknown_reads_are_not_found() {
    let tc = TestCore::new();
    let listed = list(&tc, "p1");
    assert_eq!(listed, json!({ "drafts": [] }));
    assert!(
        !tc.db_path().exists(),
        "drafts.list must not create a database"
    );

    assert_eq!(
        tc.err("drafts.get", json!({ "projectId": "p1" })),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.get",
            json!({ "projectId": "p1", "draftId": "missing" })
        ),
        "not_found"
    );
    assert!(
        !tc.db_path().exists(),
        "drafts.get must not create a database"
    );

    let project_id = create_project(&tc, "Empty drafts");
    assert_eq!(list(&tc, &project_id), json!({ "drafts": [] }));
    assert_eq!(
        tc.err("drafts.get", json!({ "projectId": project_id })),
        "not_found"
    );

    // `projects.create` creates the projects table only; listing must not create drafts.
    let conn = Connection::open(tc.db_path()).expect("open db");
    let tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'drafts'",
            [],
            |row| row.get(0),
        )
        .expect("count drafts table");
    assert_eq!(tables, 0);
}

#[test]
fn save_creates_a_complete_draft_and_get_returns_the_same_shape() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Draft roundtrip");

    let saved = save(
        &tc,
        &project_id,
        json!({
            "title": "  My first draft  ",
            "sections": [],
            "latexSource": ""
        }),
    );

    let id = saved["id"].as_str().expect("id");
    assert_eq!(id.len(), 36, "a generated id is a UUID: {saved}");
    assert_eq!(saved["projectId"], project_id);
    assert_eq!(saved["title"], "My first draft");
    assert_eq!(saved["sections"], json!([]));
    assert_eq!(saved["latexSource"], "");
    assert!(saved.get("templateId").is_none(), "{saved}");
    assert_eq!(saved["createdAt"], saved["updatedAt"]);
    assert_eq!(saved["createdAt"].as_str().expect("createdAt").len(), 24);
    assert!(saved["createdAt"]
        .as_str()
        .expect("createdAt")
        .ends_with('Z'));

    let by_id = get(&tc, &project_id, Some(id));
    assert_eq!(by_id, saved);
    let newest = get(&tc, &project_id, None);
    assert_eq!(newest, saved);

    let listed = list(&tc, &project_id);
    assert_eq!(
        listed,
        json!({
            "drafts": [{
                "id": id,
                "title": "My first draft",
                "updatedAt": saved["updatedAt"],
                "wordCount": 0,
                "sectionCount": 0
            }]
        })
    );
}

#[test]
fn save_computes_cjk_aware_section_and_draft_word_counts() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Word counts");

    let saved = save(
        &tc,
        &project_id,
        json!({
            "title": "字数",
            "sections": [
                {
                    "key": "intro",
                    "title": "引言",
                    "content": "数字转型改变了创新生态。",
                    "wordCount": 999
                },
                {
                    "key": "methods",
                    "title": "方法",
                    "content": "Hello, AI 驱动的世界！",
                    "wordCount": 1
                },
                {
                    "key": "empty",
                    "title": "空章",
                    "content": ""
                }
            ],
            "latexSource": "\\documentclass{article}"
        }),
    );

    // 11 Han characters; "Hello"/"AI"/"驱动"/"的"/"世界" = 1 + 1 + 2 + 1 + 2 = 7.
    assert_eq!(section_word_counts(&saved), vec![11, 7, 0]);
    assert_eq!(saved["sections"][0]["key"], "intro");
    assert_eq!(saved["sections"][1]["content"], "Hello, AI 驱动的世界！");

    let listed = list(&tc, &project_id);
    assert_eq!(listed["drafts"][0]["wordCount"], 18);
    assert_eq!(listed["drafts"][0]["sectionCount"], 3);
    assert_eq!(listed["drafts"][0]["title"], "字数");

    // The LaTeX source is a parallel export and is not part of the count.
    let got = get(&tc, &project_id, Some(saved["id"].as_str().expect("id")));
    assert_eq!(got["latexSource"], "\\documentclass{article}");
    assert_eq!(section_word_counts(&got), vec![11, 7, 0]);
}

#[test]
fn save_defaults_a_blank_title_and_accepts_an_empty_sections_array() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Default title");
    let saved = save(
        &tc,
        &project_id,
        json!({ "title": "   ", "sections": [], "latexSource": "" }),
    );
    assert_eq!(saved["title"], "未命名文稿");
    assert_eq!(saved["sections"], json!([]));
}

#[test]
fn save_update_preserves_identity_and_created_at() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Update");

    let first = save(
        &tc,
        &project_id,
        json!({
            "title": "First",
            "sections": [{ "key": "intro", "title": "引言", "content": "旧稿" }],
            "latexSource": "old",
            "templateId": "nature"
        }),
    );
    let id = first["id"].as_str().expect("id").to_string();
    let created_at = first["createdAt"].as_str().expect("createdAt").to_string();
    assert_eq!(first["templateId"], "nature");

    let updated = save(
        &tc,
        &project_id,
        json!({
            "id": id,
            "title": "Second",
            "sections": [
                { "key": "intro", "title": "引言", "content": "新稿" },
                { "key": "methods", "title": "方法", "content": "Methods" }
            ],
            "latexSource": "new"
        }),
    );

    assert_eq!(updated["id"], id);
    assert_eq!(updated["createdAt"], created_at);
    assert_eq!(updated["title"], "Second");
    assert_eq!(updated["latexSource"], "new");
    assert!(updated.get("templateId").is_none(), "{updated}");
    assert!(updated["updatedAt"].as_str().expect("updatedAt") >= created_at.as_str());
    assert_eq!(section_word_counts(&updated), vec![2, 1]);

    let listed = list(&tc, &project_id);
    assert_eq!(listed["drafts"].as_array().expect("drafts").len(), 1);
    assert_eq!(listed["drafts"][0]["id"], id);
    assert_eq!(listed["drafts"][0]["title"], "Second");
    assert_eq!(listed["drafts"][0]["wordCount"], 3);
    assert_eq!(listed["drafts"][0]["sectionCount"], 2);

    let conn = Connection::open(tc.db_path()).expect("open db");
    let template_id: Option<String> = conn
        .query_row(
            "SELECT template_id FROM drafts WHERE id = ?1",
            [&id],
            |row| row.get(0),
        )
        .expect("read template_id");
    assert_eq!(template_id, None, "omitting templateId clears it");
}

#[test]
fn list_orders_by_updated_at_desc_then_id_and_reports_counts() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Ordering");
    let older = save(
        &tc,
        &project_id,
        json!({
            "id": "draft-a",
            "title": "Older",
            "sections": [{ "key": "a", "title": "A", "content": "一二三" }],
            "latexSource": ""
        }),
    );
    let newer = save(
        &tc,
        &project_id,
        json!({
            "id": "draft-b",
            "title": "Newer",
            "sections": [
                { "key": "b", "title": "B", "content": "Hello world" },
                { "key": "c", "title": "C", "content": "世界" }
            ],
            "latexSource": "",
            "templateId": "apa"
        }),
    );

    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "UPDATE drafts SET updated_at = '2026-01-01T00:00:00.000Z' WHERE id = ?1",
        ["draft-a"],
    )
    .expect("pin older timestamp");
    conn.execute(
        "UPDATE drafts SET updated_at = '2026-01-02T00:00:00.000Z' WHERE id = ?1",
        ["draft-b"],
    )
    .expect("pin newer timestamp");
    drop(conn);

    assert!(
        older.get("wordCount").is_none(),
        "save returns the document shape"
    );
    assert_eq!(newer["id"], "draft-b");

    let listed = list(&tc, &project_id);
    let drafts = listed["drafts"].as_array().expect("drafts");
    assert_eq!(drafts.len(), 2);
    assert_eq!(drafts[0]["id"], "draft-b");
    assert_eq!(drafts[0]["updatedAt"], "2026-01-02T00:00:00.000Z");
    assert_eq!(drafts[0]["templateId"], "apa");
    assert_eq!(drafts[0]["wordCount"], 2 + 2);
    assert_eq!(drafts[0]["sectionCount"], 2);
    assert_eq!(drafts[1]["id"], "draft-a");
    assert_eq!(drafts[1]["updatedAt"], "2026-01-01T00:00:00.000Z");
    assert!(drafts[1].get("templateId").is_none(), "{}", drafts[1]);
    assert_eq!(drafts[1]["wordCount"], 3);
    assert_eq!(drafts[1]["sectionCount"], 1);
}

#[test]
fn save_rejects_invalid_payloads() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Validation");

    let missing_sections = json!({ "title": "No sections" });
    assert_eq!(
        tc.err(
            "drafts.save",
            json!({ "projectId": project_id, "draft": missing_sections })
        ),
        "invalid_params"
    );

    for draft in [
        json!({ "title": "Bad type", "sections": {} }),
        json!({ "title": "Bad section", "sections": [{ "key": " ", "title": "T", "content": "" }] }),
        json!({ "title": "Bad section", "sections": [{ "key": "k", "title": " ", "content": "" }] }),
        json!({ "title": "Bad id", "id": "x".repeat(81), "sections": [] }),
        json!({ "title": "x".repeat(301), "sections": [] }),
        json!({
            "title": "Bad template",
            "templateId": "x".repeat(121),
            "sections": []
        }),
        json!({
            "title": "Too long",
            "sections": [{ "key": "k", "title": "T", "content": "x".repeat(1_500_001) }]
        }),
        json!({ "title": "Too long latex", "latexSource": "x".repeat(8_000_001), "sections": [] }),
    ] {
        let code = tc.err(
            "drafts.save",
            json!({ "projectId": project_id, "draft": draft }),
        );
        assert_eq!(code, "invalid_params");
    }

    assert_eq!(
        tc.err(
            "drafts.save",
            json!({ "projectId": " ", "draft": { "sections": [] } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("drafts.save", json!({ "projectId": project_id })),
        "invalid_params"
    );

    let too_many: Vec<Value> = (0..201)
        .map(|index| json!({ "key": format!("s{index}"), "title": "T", "content": "" }))
        .collect();
    assert_eq!(
        tc.err(
            "drafts.save",
            json!({ "projectId": project_id, "draft": { "title": "Too many", "sections": too_many } })
        ),
        "invalid_params"
    );
}

#[test]
fn save_unknown_project_is_not_found_and_creates_no_drafts_table() {
    let tc = TestCore::new();
    let code = tc.err(
        "drafts.save",
        json!({
            "projectId": "missing",
            "draft": { "title": "Orphan", "sections": [], "latexSource": "" }
        }),
    );
    assert_eq!(code, "not_found");

    // The native projects schema is opened for the check, but drafts itself is untouched.
    let conn = Connection::open(tc.db_path()).expect("open db");
    let tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'drafts'",
            [],
            |row| row.get(0),
        )
        .expect("count drafts table");
    assert_eq!(tables, 0);
}

#[test]
fn an_id_cannot_be_reused_in_another_project() {
    let tc = TestCore::new();
    let first_project = create_project(&tc, "Owner");
    let second_project = create_project(&tc, "Intruder");
    save(
        &tc,
        &first_project,
        json!({ "id": "shared", "title": "Mine", "sections": [], "latexSource": "" }),
    );

    let code = tc.err(
        "drafts.save",
        json!({
            "projectId": second_project,
            "draft": { "id": "shared", "title": "Stolen", "sections": [], "latexSource": "" }
        }),
    );
    assert_eq!(code, "invalid_params");
    assert_eq!(get(&tc, &first_project, Some("shared"))["title"], "Mine");
}

#[test]
fn legacy_shaped_table_maps_columns_and_preserves_legacy_only_fields() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "legacy desktop shape");
    install_schema(&tc, LEGACY_DRAFTS_SCHEMA);

    let sections = json!([
        {
            "key": "intro",
            "title": "引言",
            "content": "数字转型改变了创新生态。",
            "wordCount": 999
        },
        {
            "key": "methods",
            "title": "方法",
            "content": "Hello, AI 驱动的世界！",
            "wordCount": 1
        }
    ])
    .to_string();
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "INSERT INTO drafts \
         (id, project_id, title, sections, latex_source, template_id, template_name, \
          template_plan, longform, created_at, updated_at) \
         VALUES ('legacy', ?1, 'Legacy draft', ?2, '\\\\section{Intro}', 'nature', \
                 'Nature', '{\"sections\":[]}', 'long form text', \
                 '2026-01-01T00:00:00.000Z', '2026-01-02T00:00:00.000Z')",
        rusqlite::params![&project_id, sections],
    )
    .expect("insert legacy desktop-shaped draft");
    conn.execute(
        "INSERT INTO drafts (id, project_id, title, sections, created_at, updated_at) \
         VALUES ('other', ?1, 'Other', '[]', '2025-01-01T00:00:00.000Z', \
                 '2025-01-01T00:00:00.000Z')",
        [&project_id],
    )
    .expect("insert second draft");
    drop(conn);

    let listed = list(&tc, &project_id);
    let drafts = listed["drafts"].as_array().expect("drafts");
    assert_eq!(drafts.len(), 2);
    assert_eq!(drafts[0]["id"], "legacy");
    assert_eq!(drafts[0]["updatedAt"], "2026-01-02T00:00:00.000Z");
    assert_eq!(drafts[0]["templateId"], "nature");
    assert_eq!(drafts[0]["wordCount"], 18);
    assert_eq!(drafts[0]["sectionCount"], 2);
    assert_eq!(drafts[1]["wordCount"], 0);

    let got = get(&tc, &project_id, Some("legacy"));
    assert_eq!(got["title"], "Legacy draft");
    assert_eq!(got["latexSource"], "\\\\section{Intro}");
    assert_eq!(got["templateId"], "nature");
    assert_eq!(got["createdAt"], "2026-01-01T00:00:00.000Z");
    assert_eq!(got["updatedAt"], "2026-01-02T00:00:00.000Z");
    assert_eq!(section_word_counts(&got), vec![11, 7]);

    // Updating through the core must not touch the legacy desktop-only columns.
    let updated = save(
        &tc,
        &project_id,
        json!({
            "id": "legacy",
            "title": "Updated",
            "sections": [{ "key": "intro", "title": "引言", "content": "新稿" }],
            "latexSource": "new source"
        }),
    );
    assert_eq!(updated["createdAt"], "2026-01-01T00:00:00.000Z");
    assert!(updated.get("templateId").is_none());

    let conn = Connection::open(tc.db_path()).expect("open db");
    let (title, latex, template_id, name, plan, longform, created): (
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT title, latex_source, template_id, template_name, template_plan, \
             longform, created_at FROM drafts WHERE id = 'legacy'",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .expect("read legacy desktop columns");
    assert_eq!(title, "Updated");
    assert_eq!(latex, "new source");
    assert_eq!(template_id, None);
    assert_eq!(name, "Nature");
    assert_eq!(plan, "{\"sections\":[]}");
    assert_eq!(longform, "long form text");
    assert_eq!(created, "2026-01-01T00:00:00.000Z");

    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(drafts)")
        .expect("inspect drafts")
        .query_map([], |row| row.get(1))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("read columns");
    for column in [
        "id",
        "project_id",
        "title",
        "sections",
        "latex_source",
        "template_id",
        "template_name",
        "template_plan",
        "longform",
        "created_at",
        "updated_at",
    ] {
        assert!(
            columns.iter().any(|name| name == column),
            "missing {column}: {columns:?}"
        );
    }
}

#[test]
fn minimal_legacy_table_is_read_with_defaults_then_extended_additively() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Minimal drafts");
    install_schema(&tc, MINIMAL_DRAFTS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "INSERT INTO drafts (id, project_id, title) VALUES ('legacy', ?1, 'Only columns')",
        [&project_id],
    )
    .expect("insert minimal row");
    drop(conn);

    let got = get(&tc, &project_id, Some("legacy"));
    assert_eq!(got["title"], "Only columns");
    assert_eq!(got["sections"], json!([]));
    assert_eq!(got["latexSource"], "");
    assert_eq!(got["createdAt"], "");
    assert_eq!(got["updatedAt"], "");
    assert!(got.get("templateId").is_none());

    let listed = list(&tc, &project_id);
    assert_eq!(listed["drafts"][0]["wordCount"], 0);
    assert_eq!(listed["drafts"][0]["sectionCount"], 0);

    let saved = save(
        &tc,
        &project_id,
        json!({
            "id": "legacy",
            "title": "Extended",
            "sections": [{ "key": "intro", "title": "引言", "content": "数字" }],
            "latexSource": "source"
        }),
    );
    assert_eq!(saved["id"], "legacy");
    assert_eq!(saved["title"], "Extended");
    assert_eq!(saved["sections"].as_array().expect("sections").len(), 1);
    assert_eq!(section_word_counts(&saved), vec![2]);
    assert_ne!(
        saved["createdAt"], "",
        "the first save fills an unknown created_at"
    );
    assert_eq!(saved["createdAt"], saved["updatedAt"]);
    assert_eq!(get(&tc, &project_id, Some("legacy")), saved);

    let conn = Connection::open(tc.db_path()).expect("open db");
    let rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM drafts WHERE project_id = ?1",
            [&project_id],
            |row| row.get(0),
        )
        .expect("count rows");
    assert_eq!(rows, 1);
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(drafts)")
        .expect("inspect drafts")
        .query_map([], |row| row.get(1))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("read columns");
    for column in [
        "sections",
        "latex_source",
        "template_id",
        "created_at",
        "updated_at",
    ] {
        assert!(
            columns.iter().any(|name| name == column),
            "missing {column}: {columns:?}"
        );
    }
}

#[test]
fn malformed_sections_json_reads_as_an_empty_section_list() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Malformed");
    let saved = save(
        &tc,
        &project_id,
        json!({ "id": "broken", "title": "Broken", "sections": [], "latexSource": "" }),
    );
    assert_eq!(saved["id"], "broken");
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "UPDATE drafts SET sections = 'not json' WHERE id = 'broken'",
        [],
    )
    .expect("corrupt sections");
    drop(conn);

    let got = get(&tc, &project_id, Some("broken"));
    assert_eq!(got["sections"], json!([]));
    assert_eq!(got["latexSource"], "");
    let listed = list(&tc, &project_id);
    assert_eq!(listed["drafts"][0]["wordCount"], 0);
    assert_eq!(listed["drafts"][0]["sectionCount"], 0);
}

#[test]
fn a_drafts_table_missing_a_required_column_is_a_storage_error() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Broken schema");
    install_schema(
        &tc,
        "CREATE TABLE drafts (id TEXT PRIMARY KEY, project_id TEXT);",
    );

    assert_eq!(
        tc.err("drafts.list", json!({ "projectId": project_id })),
        "storage_error"
    );
    assert_eq!(
        tc.err("drafts.get", json!({ "projectId": project_id })),
        "storage_error"
    );
    assert_eq!(
        tc.err(
            "drafts.save",
            json!({ "projectId": project_id, "draft": { "title": "X", "sections": [] } })
        ),
        "storage_error"
    );
}
