//! Executable form of `protocol/native-core-v1.md`.
//!
//! These tests only use the public JSON surface, exactly like a native client, plus raw
//! SQLite for legacy-database fixtures.

mod common;

use std::fs;

use serde_json::{json, Value};

use common::TestCore;
use sciark_core::{Core, CorePaths, CONTRACT_VERSION, VERSION};

#[test]
fn core_version_reports_contract() {
    let core = TestCore::new();
    let result = core.ok("core.version", json!({}));
    assert_eq!(result["version"], VERSION);
    assert_eq!(result["contract"], CONTRACT_VERSION);
    assert_eq!(CONTRACT_VERSION, 1);
}

#[test]
fn response_id_is_echoed_verbatim() {
    let core = TestCore::new();
    for id in [json!("abc"), json!(17), json!(null)] {
        let request = json!({ "id": id, "method": "core.version", "params": {} });
        let (status, value) = core.dispatch(&request.to_string());
        assert_eq!(status, 0, "{value}");
        assert_eq!(value["id"], id);
        assert_eq!(value["ok"], true);
    }
}

#[test]
fn unknown_method_is_a_contract_error() {
    let core = TestCore::new();
    assert_eq!(
        core.err("projects.archive", json!({})),
        "unknown_method",
        "unsupported methods must not hit storage"
    );
}

#[test]
fn malformed_envelopes_are_decode_failures() {
    let core = TestCore::new();

    let (status, value) = core.dispatch("{not json");
    assert_eq!(status, 1);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "invalid_request");

    let (status, value) = core.dispatch("[1,2,3]");
    assert_eq!(status, 1);
    assert_eq!(value["error"]["code"], "invalid_request");

    let (status, value) = core.dispatch(r#"{"id":"x"}"#);
    assert_eq!(status, 1);
    assert_eq!(value["id"], "x");
    assert_eq!(value["error"]["code"], "invalid_request");

    let (status, value) = core.dispatch(r#"{"id":"x","method":7}"#);
    assert_eq!(status, 1);
    assert_eq!(value["error"]["code"], "invalid_request");

    // A missing `params` member is tolerated: the contract defaults it to `{}`.
    let (status, value) = core.dispatch(r#"{"id":"x","method":"core.version"}"#);
    assert_eq!(status, 0);
    assert_eq!(value["ok"], true);
}

#[test]
fn projects_create_applies_legacy_defaults() {
    let core = TestCore::new();

    let created = core.ok(
        "projects.create",
        json!({ "title": "  Deep-sea vents  ", "field": " Biology ", "question": " How do they work? " }),
    );

    assert_eq!(created["title"], "Deep-sea vents");
    assert_eq!(created["field"], "Biology");
    assert_eq!(created["question"], "How do they work?");
    assert_eq!(created["summary"], "");
    assert_eq!(created["researchType"], "empirical");
    // A question was provided, so the route starts at literature (src/main/db.ts).
    assert_eq!(created["stage"], "literature");
    assert_eq!(created["filePath"], Value::Null);
    let updated_at = created["updatedAt"].as_str().expect("updatedAt string");
    assert!(updated_at.ends_with('Z'), "{updated_at}");
    assert_eq!(updated_at.len(), 24, "{updated_at}");
    assert_eq!(created["id"].as_str().unwrap().len(), 36, "uuid v4");

    let untitled = core.ok("projects.create", json!({ "title": "   " }));
    assert_eq!(untitled["title"], "未命名研究");
    assert_eq!(untitled["stage"], "question");
}

#[test]
fn projects_create_accepts_explicit_route_fields() {
    let core = TestCore::new();
    let created = core.ok(
        "projects.create",
        json!({
            "title": "A systematic review",
            "researchType": "review",
            "stage": "design",
        }),
    );
    assert_eq!(created["researchType"], "review");
    assert_eq!(created["stage"], "design");
}

#[test]
fn projects_create_rejects_invalid_enum_values() {
    let core = TestCore::new();
    assert_eq!(
        core.err(
            "projects.create",
            json!({ "title": "x", "researchType": "quantum" })
        ),
        "invalid_params"
    );
    assert_eq!(
        core.err(
            "projects.create",
            json!({ "title": "x", "stage": "review" })
        ),
        "invalid_params"
    );
}

#[test]
fn projects_list_returns_newest_first() {
    let core = TestCore::new();
    let first = core.ok("projects.create", json!({ "title": "First" }));
    let second = core.ok("projects.create", json!({ "title": "Second" }));

    let listed = core.ok("projects.list", json!({}));
    let projects = listed.as_array().expect("projects array");
    assert_eq!(projects.len(), 2);

    let ids: Vec<&str> = projects.iter().filter_map(|p| p["id"].as_str()).collect();
    assert!(ids.contains(&first["id"].as_str().unwrap()));
    assert!(ids.contains(&second["id"].as_str().unwrap()));

    // ORDER BY updated_at DESC, then id DESC: when both timestamps land in the same
    // millisecond (common on fast CI runners) the id tie-breaker decides, not insertion order.
    let newest_is_first = first["updatedAt"].as_str() >= second["updatedAt"].as_str();
    let newer = if newest_is_first { &first } else { &second };
    let older = if newest_is_first { &second } else { &first };
    let expected = if newer["updatedAt"] == older["updatedAt"] {
        if newer["id"].as_str().unwrap() >= older["id"].as_str().unwrap() {
            newer["id"].as_str().unwrap()
        } else {
            older["id"].as_str().unwrap()
        }
    } else {
        newer["id"].as_str().unwrap()
    };
    assert_eq!(projects[0]["id"], expected);
}

#[test]
fn projects_open_reads_one_project() {
    let core = TestCore::new();
    let created = core.ok("projects.create", json!({ "title": "Open me" }));
    let id = created["id"].as_str().unwrap();

    let opened = core.ok("projects.open", json!({ "id": id }));
    assert_eq!(opened, created);

    assert_eq!(
        core.err("projects.open", json!({ "id": "does-not-exist" })),
        "not_found"
    );
    assert_eq!(core.err("projects.open", json!({})), "invalid_params");
    assert_eq!(
        core.err("projects.open", json!({ "id": "  " })),
        "invalid_params"
    );
}

#[test]
fn bootstrap_carries_projects_settings_and_data_dir() {
    let core = TestCore::new();
    core.ok("projects.create", json!({ "title": "Bootstrap me" }));

    let bootstrap = core.ok("app.bootstrap", json!({}));
    assert_eq!(bootstrap["projects"].as_array().unwrap().len(), 1);
    assert_eq!(bootstrap["settings"]["theme"], "voyage");
    assert_eq!(bootstrap["settings"]["locale"], "zh-CN");
    assert_eq!(bootstrap["settings"]["onboarded"], false);
    let data_dir = bootstrap["dataDir"].as_str().expect("dataDir string");
    assert_eq!(data_dir, core.dir().to_string_lossy());
}

#[test]
fn settings_get_reads_launcher_fields_only() {
    let core = TestCore::new();
    fs::write(
        core.dir().join("settings.json"),
        serde_json::to_string_pretty(&json!({
            "version": 2,
            "onboarded": true,
            "locale": "en-US",
            "ui": { "theme": "herbarium", "sidebar": "wide" },
            "ai": { "baseUrl": "https://example.invalid", "apiKey": "never-read" }
        }))
        .unwrap(),
    )
    .unwrap();

    let settings = core.ok("settings.get", json!({}));
    assert_eq!(settings["theme"], "herbarium");
    assert_eq!(settings["locale"], "en-US");
    assert_eq!(settings["onboarded"], true);
    assert_eq!(
        settings.as_object().unwrap().len(),
        3,
        "settings.get only exposes launcher fields"
    );
}

#[test]
fn legacy_projects_table_is_migrated_additively() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("sciark.db");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE projects (
                 id TEXT PRIMARY KEY,
                 title TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );
             INSERT INTO projects (id, title, created_at, updated_at)
             VALUES ('legacy-1', 'Old work', '2025-01-01T00:00:00.000Z',
                     '2025-01-02T00:00:00.000Z');",
        )
        .unwrap();
    }

    let core = Core::new(CorePaths::new(dir.path(), db_path.clone()));
    let listed = core.dispatch(r#"{"id":"m","method":"projects.list","params":{}}"#);
    assert_eq!(listed.status, 0);
    let value: Value = serde_json::from_str(&listed.body).unwrap();
    assert_eq!(value["ok"], true, "{value}");
    let projects = value["result"].as_array().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["id"], "legacy-1");
    assert_eq!(projects[0]["title"], "Old work");
    assert_eq!(projects[0]["researchType"], "empirical");
    assert_eq!(projects[0]["stage"], "question");
    assert_eq!(projects[0]["filePath"], Value::Null);

    // Running the migration again is a no-op and must not duplicate or rewrite rows.
    let core2 = Core::new(CorePaths::new(dir.path(), db_path.clone()));
    let listed_again = core2.dispatch(r#"{"id":"m","method":"projects.list","params":{}}"#);
    let value: Value = serde_json::from_str(&listed_again.body).unwrap();
    assert_eq!(value["result"].as_array().unwrap().len(), 1);

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let (title, created_at): (String, String) = conn
        .query_row(
            "SELECT title, created_at FROM projects WHERE id = 'legacy-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(title, "Old work");
    assert_eq!(created_at, "2025-01-01T00:00:00.000Z");
}

#[test]
fn archived_projects_are_hidden_but_openable() {
    let core = TestCore::new();
    let created = core.ok("projects.create", json!({ "title": "Archive me" }));
    let id = created["id"].as_str().unwrap().to_string();

    {
        let conn = rusqlite::Connection::open(core.db_path()).unwrap();
        conn.execute("UPDATE projects SET archived = 1 WHERE id = ?1", [&id])
            .unwrap();
    }

    let listed = core.ok("projects.list", json!({}));
    assert_eq!(listed.as_array().unwrap().len(), 0);
    let opened = core.ok("projects.open", json!({ "id": id }));
    assert_eq!(opened["id"], created["id"]);
}

#[test]
fn existing_database_without_projects_table_gets_one() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("sciark.db");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch("CREATE TABLE unrelated (k TEXT PRIMARY KEY);")
            .unwrap();
    }
    let core = Core::new(CorePaths::new(dir.path(), db_path));
    let result = core.dispatch(r#"{"id":"m","method":"projects.list","params":{}}"#);
    let value: Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(value["result"].as_array().unwrap().len(), 0);
}
