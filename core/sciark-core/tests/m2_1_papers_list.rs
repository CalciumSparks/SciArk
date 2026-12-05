//! M2.1 contract: `papers.list` against native and legacy desktop-shaped databases.

mod common;

use common::TestCore;
use rusqlite::Connection;
use serde_json::{json, Value};

/// Exact `papers` schema created by the legacy desktop app (`src/main/db.ts`).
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

/// The native schema created by `papers.import` (no legacy desktop-only columns).
const NATIVE_PAPERS_SCHEMA: &str = "\
CREATE TABLE papers (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    authors_json TEXT NOT NULL DEFAULT '[]',
    year INTEGER,
    venue TEXT NOT NULL DEFAULT '',
    doi TEXT,
    abstract TEXT NOT NULL DEFAULT '',
    url TEXT,
    source TEXT NOT NULL DEFAULT 'manual',
    created_at TEXT NOT NULL
);";

fn create_project(tc: &TestCore, title: &str) -> String {
    let (status, response) = tc.call("projects.create", json!({ "title": title }));
    assert_eq!(status, 0, "{response}");
    assert_eq!(response["ok"], true, "{response}");
    response["result"]["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn install_schema(tc: &TestCore, schema: &str) {
    let conn = Connection::open(tc.db_path()).expect("open fixture db");
    conn.execute_batch(schema).expect("create papers fixture");
}

fn list(tc: &TestCore, params: Value) -> (i32, Value) {
    tc.call("papers.list", params)
}

fn paper(response: &Value, index: usize) -> &Value {
    &response["result"]["papers"][index]
}

#[test]
fn missing_database_and_missing_table_are_empty_reads() {
    let tc = TestCore::new();
    let (status, response) = list(&tc, json!({ "projectId": "p1" }));
    assert_eq!(status, 0);
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["result"]["total"], 0);
    assert_eq!(response["result"]["papers"], json!([]));
    // A pure listing must not create the database as a side effect.
    assert!(!tc.db_path().exists());

    let project_id = create_project(&tc, "List");
    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0);
    assert_eq!(response["result"]["total"], 0);
    assert_eq!(response["result"]["papers"], json!([]));

    // `projects.create` must not have created the papers table either.
    let conn = Connection::open(tc.db_path()).expect("open db");
    let tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'papers'",
            [],
            |row| row.get(0),
        )
        .expect("count tables");
    assert_eq!(tables, 0);

    // An unknown project is an empty page, because index-only legacy projects have no row.
    let (status, response) = list(&tc, json!({ "projectId": "does-not-exist" }));
    assert_eq!(status, 0);
    assert_eq!(response["result"]["total"], 0);
    assert_eq!(response["result"]["papers"], json!([]));
}

#[test]
fn rows_are_ordered_by_time_desc_then_id_asc() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Ordering");
    install_schema(&tc, NATIVE_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "INSERT INTO papers (id, project_id, title, authors_json, created_at)
         VALUES ('c', ?1, 'Third', '[]', '2026-01-01T00:00:00.000Z'),
                ('a', ?1, 'First', '[]', '2026-01-01T00:00:00.000Z'),
                ('b', ?1, 'Second', '[]', '2026-01-01T00:00:00.000Z'),
                ('d', ?1, 'Oldest', '[]', '2025-12-31T23:59:59.000Z')",
        [&project_id],
    )
    .expect("insert fixture rows");
    drop(conn);

    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0, "{response}");
    assert_eq!(response["result"]["total"], 4);
    let ids: Vec<&str> = response["result"]["papers"]
        .as_array()
        .expect("papers array")
        .iter()
        .map(|paper| paper["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["a", "b", "c", "d"]);
}

#[test]
fn pagination_keeps_project_wide_total() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Paging");
    install_schema(&tc, LEGACY_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open db");
    for index in 0..5 {
        conn.execute(
            "INSERT INTO papers (id, project_id, title, added_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            rusqlite::params![
                format!("p{index}"),
                &project_id,
                format!("Paper {index}"),
                format!("2026-02-0{}T00:00:00.000Z", index + 1),
            ],
        )
        .expect("insert fixture row");
    }
    drop(conn);

    let (status, response) = list(
        &tc,
        json!({ "projectId": &project_id, "limit": 2, "offset": 1 }),
    );
    assert_eq!(status, 0, "{response}");
    assert_eq!(response["result"]["total"], 5);
    let ids: Vec<&str> = response["result"]["papers"]
        .as_array()
        .expect("papers array")
        .iter()
        .map(|paper| paper["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["p3", "p2"]);

    let (_, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(response["result"]["total"], 5);
    assert_eq!(response["result"]["papers"].as_array().unwrap().len(), 5);

    let (_, response) = list(
        &tc,
        json!({ "projectId": &project_id, "limit": 2, "offset": 10 }),
    );
    assert_eq!(response["result"]["total"], 5);
    assert_eq!(response["result"]["papers"], json!([]));
}

#[test]
fn legacy_columns_are_mapped_without_losing_extra_columns() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "legacy desktop");
    install_schema(&tc, LEGACY_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "INSERT INTO papers (
            id, project_id, title, authors, year, venue, doi, abstract, url, pdf_url,
            source, citation_count, open_access, tags, notes, reading_status, starred,
            metadata, full_text, added_at, updated_at
         ) VALUES (
            'paper-1', ?1, 'Attention Is All You Need', '[\"Ada Lovelace\",\"Grace Hopper\"]',
            2017, 'NeurIPS', '10.5555/attention', 'A transformer paper', 'https://example.test',
            'https://example.test/paper.pdf', 'crossref', 42, 1, '[\"nlp\",\"transformers\"]',
            'notes', 'read', 1, '{}', 'full text', '2026-03-04T05:06:07.000Z',
            '2026-03-05T00:00:00.000Z'
         )",
        [&project_id],
    )
    .expect("insert legacy desktop row");
    // Missing citation count and malformed tags still map to contract defaults.
    conn.execute(
        "INSERT INTO papers (id, project_id, title, added_at, updated_at)
         VALUES ('paper-2', ?1, 'Sparse row', '2026-03-03T00:00:00.000Z',
                 '2026-03-03T00:00:00.000Z')",
        [&project_id],
    )
    .expect("insert sparse row");
    drop(conn);

    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0, "{response}");
    assert_eq!(response["result"]["total"], 2);

    let newest = paper(&response, 0);
    assert_eq!(newest["id"], "paper-1");
    assert_eq!(newest["title"], "Attention Is All You Need");
    assert_eq!(newest["authors"], json!(["Ada Lovelace", "Grace Hopper"]));
    assert_eq!(newest["year"], 2017);
    assert_eq!(newest["venue"], "NeurIPS");
    assert_eq!(newest["doi"], "10.5555/attention");
    assert_eq!(newest["abstract"], "A transformer paper");
    assert_eq!(newest["source"], "crossref");
    assert_eq!(newest["citationCount"], 42);
    assert_eq!(newest["tags"], json!(["nlp", "transformers"]));
    assert_eq!(newest["addedAt"], "2026-03-04T05:06:07.000Z");

    let sparse = paper(&response, 1);
    assert_eq!(sparse["citationCount"], 0);
    assert_eq!(sparse["tags"], json!([]));
    assert_eq!(sparse["authors"], json!([]));
    assert_eq!(sparse["abstract"], "");
    assert_eq!(sparse["source"], "manual");
    assert_eq!(sparse["year"], Value::Null);
    assert_eq!(sparse["doi"], Value::Null);

    // Read-only: the legacy desktop-only columns are untouched.
    let conn = Connection::open(tc.db_path()).expect("open db");
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(papers)")
        .expect("prepare pragma")
        .query_map([], |row| row.get(1))
        .expect("query pragma")
        .collect::<Result<_, _>>()
        .expect("collect columns");
    for expected in [
        "pdf_url",
        "notes",
        "reading_status",
        "starred",
        "metadata",
        "full_text",
        "updated_at",
    ] {
        assert!(
            columns.iter().any(|column| column == expected),
            "{expected}"
        );
    }
}

#[test]
fn native_table_falls_back_to_created_at_and_authors_json() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Native");
    install_schema(&tc, NATIVE_PAPERS_SCHEMA);
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute(
        "INSERT INTO papers (id, project_id, title, authors_json, year, venue, doi, abstract, source, created_at)
         VALUES ('n1', ?1, 'Native paper', '[\"Xin\"]', 2024, 'Journal', '10.1/n', 'Native abstract', 'openalex', '2026-04-05T06:07:08.000Z')",
        [&project_id],
    )
    .expect("insert native row");
    drop(conn);

    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0, "{response}");
    let native = paper(&response, 0);
    assert_eq!(native["authors"], json!(["Xin"]));
    assert_eq!(native["year"], 2024);
    assert_eq!(native["venue"], "Journal");
    assert_eq!(native["doi"], "10.1/n");
    assert_eq!(native["abstract"], "Native abstract");
    assert_eq!(native["source"], "openalex");
    assert_eq!(native["citationCount"], 0);
    assert_eq!(native["tags"], json!([]));
    assert_eq!(native["addedAt"], "2026-04-05T06:07:08.000Z");
}

#[test]
fn imported_papers_are_listed_with_contract_defaults() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Roundtrip");
    let (status, response) = tc.call(
        "papers.import",
        json!({
            "projectId": &project_id,
            "records": [
                {
                    "title": "Imported paper",
                    "authors": ["Ada"],
                    "year": 2024,
                    "venue": "Venue",
                    "doi": "10.1000/XYZ",
                    "abstract": "Imported abstract",
                    "source": "crossref"
                }
            ]
        }),
    );
    assert_eq!(status, 0, "{response}");
    assert_eq!(
        response["result"],
        json!({ "imported": 1, "duplicates": 0 })
    );

    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0, "{response}");
    assert_eq!(response["result"]["total"], 1);
    let imported = paper(&response, 0);
    assert_eq!(imported["title"], "Imported paper");
    assert_eq!(imported["authors"], json!(["Ada"]));
    assert_eq!(imported["year"], 2024);
    assert_eq!(imported["doi"], "10.1000/xyz");
    assert_eq!(imported["citationCount"], 0);
    assert_eq!(imported["tags"], json!([]));
    let added_at = imported["addedAt"].as_str().expect("addedAt string");
    assert_eq!(added_at.len(), 24, "{added_at}");
    assert!(added_at.ends_with('Z'), "{added_at}");
}

#[test]
fn invalid_paging_and_missing_project_are_invalid_params() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Validation");

    for params in [
        json!({}),
        json!({ "projectId": "  " }),
        json!({ "projectId": 7 }),
        json!({ "projectId": &project_id, "limit": 0 }),
        json!({ "projectId": &project_id, "limit": 201 }),
        json!({ "projectId": &project_id, "limit": -1 }),
        json!({ "projectId": &project_id, "limit": "10" }),
        json!({ "projectId": &project_id, "offset": -1 }),
        json!({ "projectId": &project_id, "offset": "0" }),
    ] {
        let (status, response) = list(&tc, params.clone());
        assert_eq!(status, 0, "{params}");
        assert_eq!(response["ok"], false, "{params} -> {response}");
        assert_eq!(response["error"]["code"], "invalid_params", "{params}");
    }

    let (status, response) = list(
        &tc,
        json!({ "projectId": &project_id, "limit": 200, "offset": 0 }),
    );
    assert_eq!(status, 0);
    assert_eq!(response["ok"], true, "{response}");
}

#[test]
fn papers_table_without_required_columns_is_a_storage_error() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Broken");
    let conn = Connection::open(tc.db_path()).expect("open db");
    conn.execute_batch(
        "DROP TABLE IF EXISTS papers;
         CREATE TABLE papers (id TEXT PRIMARY KEY, title TEXT NOT NULL);",
    )
    .expect("create broken table");
    drop(conn);

    let (status, response) = list(&tc, json!({ "projectId": &project_id }));
    assert_eq!(status, 0);
    assert_eq!(response["ok"], false, "{response}");
    assert_eq!(response["error"]["code"], "storage_error");
    let message = response["error"]["message"].as_str().expect("message");
    assert!(message.contains("missing required column"), "{message}");
    assert!(message.contains("project_id"), "{message}");
}

#[test]
fn corrupt_database_is_a_storage_error_with_recovery_data() {
    let tc = TestCore::new();
    std::fs::write(tc.db_path(), b"not a sqlite database").expect("write corrupt db");

    let (status, response) = list(&tc, json!({ "projectId": "p1" }));
    assert_eq!(status, 0);
    assert_eq!(response["ok"], false, "{response}");
    assert_eq!(response["error"]["code"], "storage_error");
    let data = &response["error"]["data"];
    assert!(data["dataDir"].is_string(), "{response}");
    assert!(data["dbPath"].is_string(), "{response}");
    assert!(data["storage"]["kind"].is_string(), "{response}");
}
