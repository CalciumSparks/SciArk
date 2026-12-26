//! Phase 1 (0.23.0): unified source reports, campus calibration ledger, exportable
//! discovery reports and migration `004_discovery_reports`. No test performs network I/O.

mod common;

use std::fs;

use common::TestCore;
use rusqlite::Connection;
use sciark_core::literature::{classify_provider_error, dedupe, dedupe_detailed, SearchRecord};
use sciark_core::{Core, CorePaths};
use serde_json::{json, Value};

const CALIBRATION_ADAPTERS: [&str; 31] = [
    "cnki",
    "webofscience",
    "sciencedirect",
    "ieee",
    "scifinder",
    "wiley",
    "wanfang",
    "acs",
    "rsc",
    "cqvip",
    "scholar",
    "guodao-dds",
    "metel",
    "chaoxing",
    "apabi",
    "drcnet",
    "bjinfobank",
    "pkulaw",
    "zhiyuebook",
    "yanzhi",
    "jd-reading",
    "qq-reading",
    "chineseall",
    "zhangyue",
    "zhibo",
    "zhixin-psy",
    "iresearchbook",
    "traditional-culture",
    "cipread",
    "lrts",
    "zhishi-shijie",
];

const FIXTURE_ADAPTERS: [&str; 31] = CALIBRATION_ADAPTERS;

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn record(
    title: &str,
    doi: Option<&str>,
    authors: &[&str],
    year: Option<i64>,
    source: &str,
) -> SearchRecord {
    SearchRecord {
        title: title.to_string(),
        authors: authors.iter().map(|name| (*name).to_string()).collect(),
        year,
        doi: doi.map(str::to_string),
        source: source.to_string(),
        ..SearchRecord::default()
    }
}

#[test]
fn classify_provider_error_rate_limit_timeout_and_generic() {
    let (rate_limited, suggestion) = classify_provider_error("HTTP 429 Too Many Requests");
    assert!(rate_limited);
    assert_eq!(
        suggestion,
        "该来源触发限流，请稍后重试或减少同时查询的来源数量。"
    );

    for message in [
        "HTTP 429",
        "rate limit exceeded",
        "Too Many Requests",
        "请求触发限流",
        "Semantic Scholar 暂限流（HTTP 429）",
    ] {
        let (limited, hint) = classify_provider_error(message);
        assert!(limited, "{message}");
        assert_eq!(
            hint, "该来源触发限流，请稍后重试或减少同时查询的来源数量。",
            "{message}"
        );
    }

    for message in [
        "request failed: operation timed out",
        "network error",
        "connection refused",
        "dns lookup failed",
        "读取超时",
    ] {
        let (limited, hint) = classify_provider_error(message);
        assert!(!limited, "{message}");
        assert_eq!(
            hint, "检查网络连接或稍后重试；其他来源不受影响。",
            "{message}"
        );
    }

    for message in [
        "HTTP 500",
        "response was not valid JSON",
        "unexpected payload",
    ] {
        let (limited, hint) = classify_provider_error(message);
        assert!(!limited, "{message}");
        assert_eq!(
            hint, "该来源暂时不可用，可稍后重试或换用其他来源。",
            "{message}"
        );
    }
}

#[test]
fn dedupe_detailed_counts_surviving_unique_records_per_source() {
    let records = vec![
        record(
            "Attention Is All You Need",
            Some("10.1/x"),
            &[],
            None,
            "crossref",
        ),
        record(
            "attention is all you need",
            Some("10.1/X"),
            &[],
            None,
            "openalex",
        ),
        record(
            "Unique crossref paper",
            Some("10.1/c"),
            &[],
            None,
            "crossref",
        ),
        record("Shared title", None, &["Ada Lovelace"], Some(2020), "arxiv"),
        record(
            "Shared title",
            None,
            &["Lovelace, A."],
            Some(2020),
            "pubmed",
        ),
        record("Another unique", Some("10.1/u"), &[], None, "arxiv"),
    ];
    let clones = records.clone();
    let (deduped, duplicates, unique_by_source) = dedupe_detailed(records);
    let (wrapper_deduped, wrapper_duplicates) = dedupe(clones);

    assert_eq!(deduped, wrapper_deduped);
    assert_eq!(duplicates, 2);
    assert_eq!(wrapper_duplicates, 2);
    assert_eq!(deduped.len(), 4);
    assert_eq!(unique_by_source.get("crossref"), Some(&2));
    // arXiv keeps the title-fallback primary plus its own unique record.
    assert_eq!(unique_by_source.get("arxiv"), Some(&2));
    assert_eq!(unique_by_source.get("openalex"), None);
    assert_eq!(unique_by_source.get("pubmed"), None);
}

#[test]
fn campus_calibration_exposes_31_honest_adapter_entries() {
    let tc = TestCore::new();
    let calibration = tc.ok("campus.calibration", json!({}));
    assert_eq!(calibration["schema"], "sciark-campus-calibration@1");
    let platforms = calibration["platforms"]
        .as_array()
        .expect("platforms array");
    assert_eq!(platforms.len(), 31);

    let adapters: Vec<&str> = platforms
        .iter()
        .map(|platform| platform["adapter"].as_str().expect("adapter"))
        .collect();
    assert_eq!(adapters, CALIBRATION_ADAPTERS.to_vec());

    for platform in platforms {
        let adapter = platform["adapter"].as_str().expect("adapter");
        assert!(
            platform["database"]
                .as_str()
                .is_some_and(|db| !db.is_empty()),
            "missing database label for {adapter}: {platform}"
        );
        assert!(
            platform["rowsSelector"]
                .as_str()
                .is_some_and(|selector| !selector.is_empty()),
            "missing rowsSelector for {adapter}: {platform}"
        );
        assert_eq!(
            platform["calibrated"], false,
            "calibration must not claim real-site verification for {adapter}"
        );
        let mode = platform["entryMode"].as_str().expect("entryMode");
        assert!(
            mode == "template" || mode == "entry-only",
            "unexpected entryMode for {adapter}: {mode}"
        );
        let fixture = platform["fixture"].as_str().expect("fixture");
        if fixture.is_empty() {
            assert!(
                !FIXTURE_ADAPTERS.contains(&adapter),
                "{adapter} has a fixture but calibration says empty"
            );
        } else {
            assert!(
                FIXTURE_ADAPTERS.contains(&adapter),
                "{adapter} unexpectedly declares fixture {fixture}"
            );
            assert_eq!(fixture, format!("{adapter}.html"));
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../platforms/shared/campus-fixtures")
                .join(fixture);
            assert!(
                path.exists(),
                "declared fixture missing: {}",
                path.display()
            );
        }
        let notes = platform["calibrationNotes"].as_str().expect("notes");
        assert!(
            notes.contains("synthetic DOM") || notes.contains("heuristic"),
            "notes should be honest for {adapter}: {notes}"
        );
        assert!(
            notes.contains("pending real-site verification"),
            "notes should admit real-site verification is pending for {adapter}: {notes}"
        );
    }

    let by_adapter = |id: &str| {
        platforms
            .iter()
            .find(|platform| platform["adapter"] == id)
            .unwrap_or_else(|| panic!("missing adapter {id}"))
    };
    assert_eq!(by_adapter("cnki")["entryMode"], "template");
    assert_eq!(by_adapter("cnki")["database"], "CNKI 中国知网");
    assert_eq!(
        by_adapter("cnki")["rowsSelector"],
        "table.result-table-list tbody tr, .result-table-list tbody tr"
    );
    assert_eq!(by_adapter("webofscience")["entryMode"], "entry-only");
    assert_eq!(by_adapter("sciencedirect")["entryMode"], "template");
    assert_eq!(by_adapter("scholar")["entryMode"], "entry-only");
    assert_eq!(by_adapter("scifinder")["entryMode"], "entry-only");
    assert_eq!(by_adapter("wanfang")["entryMode"], "template");
    assert_eq!(by_adapter("cqvip")["entryMode"], "template");
    assert_eq!(by_adapter("bjinfobank")["entryMode"], "entry-only");
    assert_eq!(by_adapter("zhiyuebook")["entryMode"], "template");
    assert_eq!(by_adapter("jd-reading")["entryMode"], "template");
    assert_eq!(by_adapter("qq-reading")["entryMode"], "template");
    assert_eq!(by_adapter("chaoxing")["entryMode"], "template");
    assert_eq!(by_adapter("guodao-dds")["entryMode"], "template");
    assert_eq!(by_adapter("metel")["entryMode"], "template");
    assert_eq!(by_adapter("yanzhi")["entryMode"], "template");
    assert_eq!(by_adapter("scholar")["fixture"], "scholar.html");
    assert_eq!(by_adapter("zhishi-shijie")["fixture"], "zhishi-shijie.html");
}

#[test]
fn campus_calibration_dispatch_has_no_side_effects() {
    let tc = TestCore::new();
    let before = fs::read_dir(tc.dir())
        .map(|entries| entries.count())
        .unwrap_or(0);
    let calibration = tc.ok("campus.calibration", json!({}));
    assert_eq!(calibration["platforms"].as_array().unwrap().len(), 31);
    let after = fs::read_dir(tc.dir())
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(before, after);
    assert!(!tc.db_path().exists());
}

#[test]
fn discover_report_save_and_list_round_trip_ordering_and_filters() {
    let tc = TestCore::new();
    let project_a = new_project(&tc, "报告项目 A");
    let project_b = new_project(&tc, "报告项目 B");

    let payload_a = json!({
        "query": "microplastics",
        "reports": [{ "source": "crossref", "status": "ok", "count": 3 }],
        "contributions": [{ "source": "crossref", "beforeDedupe": 3, "unique": 2, "merged": 1 }],
        "totalUnique": 2,
        "ai": { "fallback": "local-keywords", "reason": "no model configured" }
    });
    let saved_a = tc.ok(
        "discover.report.save",
        json!({
            "projectId": project_a,
            "kind": "search",
            "query": "  microplastics  ",
            "payload": payload_a
        }),
    )["report"]
        .clone();
    let id_a = saved_a["id"].as_str().expect("id").to_string();
    assert!(uuid_like(&id_a), "report id should be a UUID: {id_a}");
    assert_eq!(saved_a["projectId"], project_a);
    assert_eq!(saved_a["kind"], "search");
    assert_eq!(saved_a["query"], "microplastics");
    assert_eq!(saved_a["payload"], payload_a);
    assert!(saved_a["createdAt"]
        .as_str()
        .is_some_and(|stamp| !stamp.is_empty()));

    let saved_global = tc.ok(
        "discover.report.save",
        json!({
            "kind": "ai_rank",
            "query": "rank candidates",
            "payload": { "candidates": 12, "truncated": false }
        }),
    )["report"]
        .clone();
    let id_global = saved_global["id"].as_str().expect("id").to_string();
    assert_eq!(saved_global["projectId"], "");

    let payload_b = json!({ "sources": [{ "id": "campus-cnki", "status": "paused" }] });
    let saved_b = tc.ok(
        "discover.report.save",
        json!({
            "projectId": project_b,
            "kind": "campus",
            "query": "cnki query",
            "payload": payload_b
        }),
    )["report"]
        .clone();
    let id_b = saved_b["id"].as_str().expect("id").to_string();
    assert_ne!(id_a, id_b);

    // Full list is newest-first (rowid breaks same-millisecond ties).
    let listed = tc.ok("discover.reports.list", json!({}));
    let reports = listed["reports"].as_array().expect("reports");
    assert_eq!(reports.len(), 3);
    assert_eq!(reports[0]["id"], saved_b["id"]);
    assert_eq!(reports[1]["id"], saved_global["id"]);
    assert_eq!(reports[2]["id"], saved_a["id"]);
    assert_eq!(reports[2]["payload"], payload_a);
    assert_eq!(reports[1]["kind"], "ai_rank");
    assert_eq!(reports[0]["kind"], "campus");

    // Filter by project.
    let project_a_reports = tc.ok("discover.reports.list", json!({ "projectId": project_a }));
    let only_a = project_a_reports["reports"].as_array().expect("reports");
    assert_eq!(only_a.len(), 1);
    assert_eq!(only_a[0]["id"], id_a);
    assert_eq!(only_a[0]["projectId"], project_a);

    // Blank projectId means all projects.
    let blank_filter = tc.ok("discover.reports.list", json!({ "projectId": "   " }));
    assert_eq!(blank_filter["reports"].as_array().unwrap().len(), 3);

    // Limit is applied and clamped.
    let limited = tc.ok("discover.reports.list", json!({ "limit": 2 }));
    assert_eq!(limited["reports"].as_array().unwrap().len(), 2);
    let zero_limit = tc.ok("discover.reports.list", json!({ "limit": 0 }));
    assert_eq!(zero_limit["reports"].as_array().unwrap().len(), 1);
    let high_limit = tc.ok("discover.reports.list", json!({ "limit": 500 }));
    assert_eq!(high_limit["reports"].as_array().unwrap().len(), 3);

    // Unknown project filter simply yields no rows.
    let unknown = tc.ok(
        "discover.reports.list",
        json!({ "projectId": "missing-project" }),
    );
    assert_eq!(unknown["reports"].as_array().unwrap().len(), 0);
    assert!(id_global.as_str().len() > 8);
}

fn uuid_like(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    parts.len() == 5
        && parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
        && value.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-')
}

#[test]
fn discover_report_save_validates_kind_query_payload_and_project() {
    let tc = TestCore::new();
    let project = new_project(&tc, "校验项目");

    for kind in ["search", "campus", "ai_rank"] {
        let saved = tc.ok(
            "discover.report.save",
            json!({ "projectId": project, "kind": kind, "query": "q", "payload": {} }),
        );
        assert_eq!(saved["report"]["kind"], kind);
    }

    for kind in ["", "unknown", "SEARCH", "report"] {
        assert_eq!(
            tc.err(
                "discover.report.save",
                json!({ "projectId": project, "kind": kind, "query": "q", "payload": {} })
            ),
            "invalid_params",
            "kind {kind:?}"
        );
    }

    let too_long = "检".repeat(1001);
    assert_eq!(
        tc.err(
            "discover.report.save",
            json!({ "projectId": project, "kind": "search", "query": too_long, "payload": {} })
        ),
        "invalid_params"
    );
    // Exactly 1000 characters (multi-byte) is accepted.
    let exact = "检".repeat(1000);
    let saved = tc.ok(
        "discover.report.save",
        json!({ "projectId": project, "kind": "search", "query": exact, "payload": {} }),
    );
    assert_eq!(
        saved["report"]["query"].as_str().unwrap().chars().count(),
        1000
    );

    for bad_payload in [json!(null), json!([]), json!("text"), json!(42)] {
        assert_eq!(
            tc.err(
                "discover.report.save",
                json!({ "projectId": project, "kind": "search", "query": "q", "payload": bad_payload })
            ),
            "invalid_params",
            "payload {bad_payload}"
        );
    }

    let huge = json!({ "blob": "a".repeat(200_001) });
    assert_eq!(
        tc.err(
            "discover.report.save",
            json!({ "projectId": project, "kind": "search", "query": "q", "payload": huge })
        ),
        "invalid_params"
    );

    // Non-empty unknown project ids are not silently stored as orphans.
    assert_eq!(
        tc.err(
            "discover.report.save",
            json!({ "projectId": "missing-project", "kind": "search", "query": "q", "payload": {} })
        ),
        "not_found"
    );

    // Omitted/null/blank projectId is allowed and stored as the empty string.
    let global = tc.ok(
        "discover.report.save",
        json!({ "projectId": null, "kind": "campus", "query": "q", "payload": {} }),
    );
    assert_eq!(global["report"]["projectId"], "");
    let blank = tc.ok(
        "discover.report.save",
        json!({ "projectId": "   ", "kind": "campus", "query": "q", "payload": {} }),
    );
    assert_eq!(blank["report"]["projectId"], "");

    // Malformed params types are rejected before touching storage.
    assert_eq!(
        tc.err(
            "discover.report.save",
            json!({ "projectId": 7, "kind": "search", "payload": {} })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "discover.report.save",
            json!({ "kind": "search", "query": "q", "payload": [] })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("discover.reports.list", json!({ "projectId": 7 })),
        "invalid_params"
    );
}

#[test]
fn migration_004_is_additive_backed_up_and_idempotent_on_legacy_database() {
    let dir = tempfile::tempdir().expect("temp data dir");
    let db_path = dir.path().join("sciark.db");
    {
        let conn = Connection::open(&db_path).expect("create legacy database");
        conn.execute_batch(
            "CREATE TABLE projects (
                 id TEXT PRIMARY KEY,
                 title TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );
             INSERT INTO projects (id, title, created_at, updated_at)
             VALUES ('legacy-1', 'Legacy work', '2025-01-01T00:00:00.000Z',
                     '2025-01-02T00:00:00.000Z');",
        )
        .expect("seed legacy schema");
    }

    let core = Core::new(CorePaths::new(dir.path(), db_path.clone()));
    // First call opens the store, which runs all pending workspace migrations.
    let listed = core.dispatch(r#"{"id":"m","method":"discover.reports.list","params":{}}"#);
    assert_eq!(listed.status, 0);
    let value: Value = serde_json::from_str(&listed.body).expect("json");
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(value["result"]["reports"].as_array().unwrap().len(), 0);

    {
        let conn = Connection::open(&db_path).expect("reopen migrated database");
        let mut stmt = conn
            .prepare("SELECT id FROM _sciark_migrations ORDER BY id")
            .expect("ledger query");
        let ids: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .expect("ledger rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("ledger collect");
        assert_eq!(
            ids,
            vec![
                "001_workspace_revisions_evidence",
                "002_ai_usage",
                "003_review_decisions",
                "004_discovery_reports",
                "005_knowledge_archive",
                "006_research_maps",
                "007_writing_guard",
                "008_review_reports",
                "009_memory",
                "010_workflow_runs",
                "011_plan_items",
                "012_figure_revisions",
                "013_screening",
                "014_practice",
                "015_chat_sessions",
                "016_shares",
                "017_bbox_anchors",
                "018_extraction_tables",
                "019_sync_ledger",
                "020_data_bindings",
                "021_mcp_clients",
            ]
        );

        let mut columns_stmt = conn
            .prepare("PRAGMA table_info(discovery_reports)")
            .expect("table info");
        let columns: Vec<(String, String, i64)> = columns_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .expect("table info rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("table info collect");
        let names: Vec<&str> = columns.iter().map(|(name, _, _)| name.as_str()).collect();
        assert_eq!(
            names,
            vec!["id", "project_id", "kind", "query", "payload", "created_at"]
        );
        let project_id_column = columns
            .iter()
            .find(|(name, _, _)| name == "project_id")
            .expect("project_id column");
        assert_eq!(project_id_column.1, "TEXT");
        assert_eq!(
            project_id_column.2, 1,
            "project_id is NOT NULL with an empty default"
        );

        let mut defaults_stmt = conn
            .prepare("PRAGMA table_info(discovery_reports)")
            .expect("table info");
        let defaults: Vec<(String, Option<String>)> = defaults_stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(1)?, row.get::<_, Option<String>>(4)?))
            })
            .expect("rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        let default_of = |name: &str| {
            defaults
                .iter()
                .find(|(column, _)| column == name)
                .and_then(|(_, default)| default.clone())
        };
        assert_eq!(default_of("project_id").as_deref(), Some("''"));
        assert_eq!(default_of("query").as_deref(), Some("''"));
        assert_eq!(default_of("kind"), None);

        let index_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_discovery_reports_project_created'",
                [],
                |row| row.get(0),
            )
            .expect("index lookup");
        assert_eq!(index_count, 1);

        let (title, created_at): (String, String) = conn
            .query_row(
                "SELECT title, created_at FROM projects WHERE id = 'legacy-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("legacy row survives");
        assert_eq!(title, "Legacy work");
        assert_eq!(created_at, "2025-01-01T00:00:00.000Z");
    }

    let backups_dir = dir.path().join("backups");
    let backups_before: Vec<_> = fs::read_dir(&backups_dir)
        .expect("backup directory exists")
        .collect::<Result<Vec<_>, _>>()
        .expect("backup entries");
    assert!(
        !backups_before.is_empty(),
        "migration should create a backup"
    );
    assert!(backups_before
        .iter()
        .all(|entry| entry.path().metadata().is_ok_and(|meta| meta.len() > 0)));

    // The migrated schema accepts a report tied to the legacy project.
    let saved = core.dispatch(
        &json!({
            "id": "m",
            "method": "discover.report.save",
            "params": {
                "projectId": "legacy-1",
                "kind": "search",
                "query": "legacy query",
                "payload": { "reports": [] }
            }
        })
        .to_string(),
    );
    let saved: Value = serde_json::from_str(&saved.body).expect("json");
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(saved["result"]["report"]["projectId"], "legacy-1");

    let listed = core.dispatch(
        r#"{"id":"m","method":"discover.reports.list","params":{"projectId":"legacy-1"}}"#,
    );
    let listed: Value = serde_json::from_str(&listed.body).expect("json");
    assert_eq!(listed["result"]["reports"].as_array().unwrap().len(), 1);
    assert_eq!(listed["result"]["reports"][0]["query"], "legacy query");

    // Re-running ensure_schema is a no-op and does not add another backup.
    let listed_again = core.dispatch(r#"{"id":"m","method":"projects.list","params":{}}"#);
    let listed_again: Value = serde_json::from_str(&listed_again.body).expect("json");
    assert_eq!(listed_again["ok"], true);
    assert_eq!(listed_again["result"].as_array().unwrap().len(), 1);
    assert_eq!(listed_again["result"][0]["id"], "legacy-1");
    let backups_after = fs::read_dir(&backups_dir)
        .expect("backup dir")
        .collect::<Result<Vec<_>, _>>()
        .expect("backup entries");
    assert_eq!(
        backups_after.len(),
        backups_before.len(),
        "migrations already applied must not create new backups"
    );

    let conn = Connection::open(&db_path).expect("reopen");
    let ledger_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM _sciark_migrations WHERE id = '004_discovery_reports'",
            [],
            |row| row.get(0),
        )
        .expect("ledger count");
    assert_eq!(ledger_count, 1);
}

#[test]
fn ai_literature_verify_suggestions_and_rank_egress_are_exposed() {
    let tc = TestCore::new();
    let prepared = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "literature.rank",
            "inputs": {
                "question": "microplastics and sediment flocculation",
                "candidates": [{ "index": 0, "title": "A candidate title" }]
            }
        }),
    );
    assert_eq!(prepared["egress"]["candidateCount"], 1);
    assert_eq!(prepared["egress"]["truncatedCandidates"], 0);
    assert_eq!(prepared["egress"]["abstractChars"], 420);

    let bad_rank = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.rank",
            "payload": {
                "candidateCount": 1,
                "reply": "{\"summary\":\"\",\"items\":[{\"index\":4,\"score\":0.4,\"reason\":\"ok\"}]}"
            }
        }),
    );
    assert_eq!(bad_rank["ok"], false);
    let suggestions = bad_rank["suggestions"].as_array().expect("suggestions");
    assert!(suggestions
        .iter()
        .any(|item| item == "index 超出 candidateCount，请只评价候选列表中的文献。"));
    assert!(suggestions
        .iter()
        .any(|item| item == "summary 必须是非空中文摘要。"));
    assert!(bad_rank["violations"]
        .as_array()
        .unwrap()
        .iter()
        .all(|violation| violation["suggestion"].as_str().is_some()));

    let bad_expand = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.expand",
            "payload": { "reply": "not json" }
        }),
    );
    assert_eq!(bad_expand["ok"], false);
    assert_eq!(bad_expand["violations"][0]["code"], "invalid_json");
    assert_eq!(
        bad_expand["violations"][0]["suggestion"],
        "请只返回一个 JSON 对象（不要 Markdown 围栏或额外说明）。"
    );
    assert_eq!(
        bad_expand["suggestions"],
        json!(["请只返回一个 JSON 对象（不要 Markdown 围栏或额外说明）。"])
    );

    let good = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.expand",
            "payload": {
                "reply": "{\"english\":\"microplastics\",\"chinese\":\"微塑料\",\"concepts\":[\"微塑料\"]}"
            }
        }),
    );
    assert_eq!(good["ok"], true);
    assert_eq!(good["violations"], json!([]));
    assert_eq!(good["suggestions"], json!([]));
}
