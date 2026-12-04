//! FT-1 full-text ledger: capabilities, state machine, attempts and validation.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "FT Ledger" }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn new_paper(tc: &TestCore, project: &str, title: &str) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{
                "title": title,
                "authors": ["Ada Lovelace"],
                "year": 2024,
                "venue": "Demo",
                "doi": "10.1000/demo",
                "abstract": "An abstract.",
                "url": "https://example.org/paper",
                "source": "manual"
            }]
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    let papers = listed["papers"].as_array().expect("paper array");
    papers
        .iter()
        .find(|paper| paper["title"] == title)
        .and_then(|paper| paper["id"].as_str())
        .expect("imported paper id")
        .to_string()
}

fn text(chars: usize) -> String {
    "x".repeat(chars)
}

fn begin(tc: &TestCore, project: &str, paper: &str) -> Value {
    tc.ok(
        "fulltext.begin",
        json!({
            "projectId": project,
            "paperId": paper,
            "acquisition": "direct_pdf",
            "source": "arxiv",
            "url": "https://arxiv.org/pdf/2401.00001"
        }),
    )
}

#[test]
fn capabilities_cover_every_source_and_keep_campus_manual() {
    let tc = TestCore::new();
    let result = tc.ok("fulltext.capabilities", json!({}));

    assert_eq!(result["schema"], "sciark-fulltext@1");
    assert_eq!(result["minChars"], 200);
    let sources = result["sources"].as_array().expect("source array");
    assert!(sources.len() >= 10);

    let arxiv = sources.iter().find(|s| s["id"] == "arxiv").unwrap();
    assert_eq!(arxiv["acquisition"], "direct_pdf");
    assert_eq!(arxiv["access"], "full");

    let campus = sources
        .iter()
        .find(|s| s["campus"] == true)
        .expect("campus source");
    assert_eq!(campus["acquisition"], "manual");
    assert!(campus["note"].as_str().unwrap().contains("手动"));
}

#[test]
fn begin_rejects_unknown_projects_and_papers() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Known");

    assert_eq!(
        tc.err(
            "fulltext.begin",
            json!({
                "projectId": project,
                "paperId": "missing",
                "acquisition": "manual"
            })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "fulltext.begin",
            json!({
                "projectId": "no-such-project",
                "paperId": paper,
                "acquisition": "manual"
            })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "fulltext.begin",
            json!({
                "projectId": project,
                "paperId": paper,
                "acquisition": "telepathy"
            })
        ),
        "invalid_params"
    );
}

#[test]
fn open_access_flow_records_text_attempts_and_read_back() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Open access");

    let started = begin(&tc, &project, &paper);
    assert_eq!(started["record"]["state"], "fetching");
    assert_eq!(started["record"]["attempts"], 1);

    let finished = tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "a".repeat(64),
            "bytes": 12_345,
            "pages": 7,
            "text": text(1_200)
        }),
    );
    assert_eq!(finished["record"]["state"], "parsed");
    assert_eq!(finished["record"]["chars"], 1_200);
    assert_eq!(finished["record"]["pages"], 7);
    assert!(finished["record"]["fetchedAt"].is_string());

    let read = tc.ok(
        "fulltext.read",
        json!({ "projectId": project, "paperId": paper }),
    );
    assert_eq!(read["record"]["state"], "parsed");
    assert_eq!(read["text"].as_str().unwrap().chars().count(), 1_200);

    let listed = tc.ok(
        "fulltext.get",
        json!({ "projectId": project, "paperId": paper }),
    );
    assert_eq!(listed["record"]["sha256"], "a".repeat(64));

    let attempts = tc.ok(
        "fulltext.attempts",
        json!({ "projectId": project, "paperId": paper }),
    );
    let rows = attempts["attempts"].as_array().expect("attempt rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["outcome"], "ok");
    assert_eq!(rows[1]["outcome"], "started");
}

#[test]
fn parsed_without_hash_pages_or_text_is_rejected() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Strict");
    begin(&tc, &project, &paper);

    let short = tc.call(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "b".repeat(64),
            "bytes": 10,
            "pages": 1,
            "text": text(12)
        }),
    );
    assert_eq!(short.1["error"]["code"], "invalid_params");
    let no_pages = tc.call(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "b".repeat(64),
            "bytes": 10,
            "text": text(300)
        }),
    );
    assert_eq!(no_pages.1["error"]["code"], "invalid_params");
    let bad_hash = tc.call(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "not-hex",
            "bytes": 10,
            "pages": 2,
            "text": text(300)
        }),
    );
    assert_eq!(bad_hash.1["error"]["code"], "invalid_params");
}

#[test]
fn failed_requires_a_code_and_keeps_the_http_status() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Blocked");
    begin(&tc, &project, &paper);

    let no_code = tc.call(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "failed",
            "httpStatus": 403
        }),
    );
    assert_eq!(no_code.1["error"]["code"], "invalid_params");

    let failed = tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "failed",
            "errorCode": "blocked",
            "errorMessage": "403 from the publisher",
            "httpStatus": 403
        }),
    );
    assert_eq!(failed["record"]["state"], "failed");
    assert_eq!(failed["record"]["errorCode"], "blocked");

    let attempts = tc.ok(
        "fulltext.attempts",
        json!({ "projectId": project, "paperId": paper }),
    );
    assert_eq!(attempts["attempts"][0]["httpStatus"], 403);
    assert_eq!(attempts["attempts"][0]["outcome"], "failed");
}

#[test]
fn finish_requires_an_open_attempt_and_terminal_state() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Ordering");

    assert_eq!(
        tc.err(
            "fulltext.finish",
            json!({
                "projectId": project,
                "paperId": paper,
                "state": "parsed",
                "sha256": "c".repeat(64),
                "bytes": 1,
                "pages": 1,
                "text": text(300)
            })
        ),
        "invalid_params"
    );

    begin(&tc, &project, &paper);
    assert_eq!(
        tc.err(
            "fulltext.finish",
            json!({
                "projectId": project,
                "paperId": paper,
                "state": "fetching"
            })
        ),
        "invalid_params"
    );
    tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "cancelled"
        }),
    );
}

#[test]
fn retry_increments_attempts_and_clears_the_previous_error() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Retry");
    begin(&tc, &project, &paper);
    tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "failed",
            "errorCode": "network_error",
            "errorMessage": "dns"
        }),
    );

    let retried = tc.ok(
        "fulltext.begin",
        json!({
            "projectId": project,
            "paperId": paper,
            "acquisition": "oa_lookup",
            "source": "europepmc",
            "url": "https://europepmc.org/article/PMC/1"
        }),
    );
    assert_eq!(retried["record"]["state"], "fetching");
    assert_eq!(retried["record"]["attempts"], 2);
    assert_eq!(retried["record"]["errorCode"], "");
    assert_eq!(retried["record"]["acquisition"], "oa_lookup");
}

#[test]
fn manual_import_can_be_recorded_without_a_url() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Manual");
    tc.ok(
        "fulltext.begin",
        json!({
            "projectId": project,
            "paperId": paper,
            "acquisition": "manual"
        }),
    );
    let finished = tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "d".repeat(64),
            "bytes": 999,
            "pages": 2,
            "text": text(400)
        }),
    );
    assert_eq!(finished["record"]["acquisition"], "manual");
    assert_eq!(finished["record"]["state"], "parsed");
}

#[test]
fn list_filters_and_rejects_bad_limits() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Listed");
    begin(&tc, &project, &paper);

    let fetching = tc.ok(
        "fulltext.list",
        json!({ "projectId": project, "state": "fetching" }),
    );
    assert_eq!(fetching["records"].as_array().unwrap().len(), 1);
    let parsed = tc.ok(
        "fulltext.list",
        json!({ "projectId": project, "state": "parsed" }),
    );
    assert_eq!(parsed["records"].as_array().unwrap().len(), 0);

    assert_eq!(
        tc.err(
            "fulltext.list",
            json!({ "projectId": project, "state": "nonsense" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "fulltext.list",
            json!({ "projectId": project, "limit": 0 })
        ),
        "invalid_params"
    );
}

#[test]
fn get_returns_null_before_the_first_attempt() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = new_paper(&tc, &project, "Empty");
    let result = tc.ok(
        "fulltext.get",
        json!({ "projectId": project, "paperId": paper }),
    );
    assert!(result["record"].is_null());
}
