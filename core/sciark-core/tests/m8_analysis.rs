//! AN-1 structured analysis, classification and topic coverage over the JSON contract.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn import(tc: &TestCore, project: &str, records: Value) -> Value {
    tc.ok(
        "papers.import",
        json!({ "projectId": project, "records": records }),
    )
}

fn paper_id(tc: &TestCore, project: &str, title: &str) -> String {
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    listed["papers"]
        .as_array()
        .expect("papers")
        .iter()
        .find(|paper| paper["title"] == title)
        .and_then(|paper| paper["id"].as_str())
        .expect("paper id")
        .to_string()
}

fn set_tags(tc: &TestCore, project: &str, paper: &str, tags: &[&str]) {
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open test db");
    let encoded = serde_json::to_string(tags).expect("tags json");
    conn.execute(
        "UPDATE papers SET tags_json = ?1 WHERE id = ?2 AND project_id = ?3",
        rusqlite::params![encoded, paper, project],
    )
    .expect("set tags");
}

fn params(project: &str, paper: &str) -> Value {
    json!({ "projectId": project, "paperId": paper })
}

#[test]
fn get_before_analysis_returns_null() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    import(
        &tc,
        &project,
        json!([{ "title": "Paper A", "abstract": "An abstract." }]),
    );
    let paper = paper_id(&tc, &project, "Paper A");
    let result = tc.ok("analysis.get", params(&project, &paper));
    assert!(result["analysis"].is_null());
}

#[test]
fn run_classifies_rct_and_persists_labels() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    import(
        &tc,
        &project,
        json!([{
            "title": "Sleep restriction and cognition",
            "abstract": "We randomized 120 adults. The intervention significantly improved working memory. However the sample was small.",
            "year": 2024,
            "source": "manual"
        }]),
    );
    let paper = paper_id(&tc, &project, "Sleep restriction and cognition");
    set_tags(&tc, &project, &paper, &["sleep"]);
    let stored = tc.ok("analysis.run", params(&project, &paper));
    assert_eq!(stored["analysis"]["design"], "rct");
    assert_eq!(stored["analysis"]["stance"], "supports");
    assert_eq!(stored["analysis"]["sample"], "n = 120");
    assert_eq!(stored["analysis"]["engine"], "rule");
    let axes: Vec<&str> = stored["analysis"]["labels"]
        .as_array()
        .expect("labels")
        .iter()
        .filter_map(|label| label["axis"].as_str())
        .collect();
    assert!(axes.contains(&"design"));
    assert!(axes.contains(&"topic"));
    assert!(axes.contains(&"evidence"));

    let fetched = tc.ok("analysis.get", params(&project, &paper));
    assert_eq!(fetched["analysis"]["analysis"]["design"], "rct");
}

#[test]
fn save_accepts_ai_and_manual_engines() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    import(
        &tc,
        &project,
        json!([{ "title": "Paper A", "abstract": "A cohort study of 300 patients." }]),
    );
    let paper = paper_id(&tc, &project, "Paper A");
    let mut analysis = tc.ok("analysis.run", params(&project, &paper))["analysis"].clone();
    analysis["engine"] = json!("ai");
    analysis["model"] = json!("deepseek-chat");
    analysis["design"] = json!("cohort");
    let saved = tc.ok(
        "analysis.save",
        json!({ "projectId": project, "paperId": paper, "analysis": analysis }),
    );
    assert_eq!(saved["analysis"]["engine"], "ai");
    assert_eq!(saved["analysis"]["model"], "deepseek-chat");

    let mut manual = saved["analysis"].clone();
    manual["engine"] = json!("manual");
    manual["confidence"] = json!(0.42);
    let saved = tc.ok(
        "analysis.save",
        json!({ "projectId": project, "paperId": paper, "analysis": manual }),
    );
    assert_eq!(saved["analysis"]["engine"], "manual");
    let listed = tc.ok("analysis.list", json!({ "projectId": project }));
    assert_eq!(listed["schema"], "sciark-analysis@1");
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["records"][0]["analysis"]["confidence"], 0.42);
}

#[test]
fn invalid_payloads_are_rejected() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    import(&tc, &project, json!([{ "title": "Paper A" }]));
    let paper = paper_id(&tc, &project, "Paper A");
    assert_eq!(
        tc.err(
            "analysis.save",
            json!({
                "projectId": project,
                "paperId": paper,
                "analysis": { "design": "not-a-design" }
            })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "analysis.save",
            json!({ "projectId": project, "paperId": paper })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("analysis.list", json!({ "projectId": project, "limit": 0 })),
        "invalid_params"
    );
}

#[test]
fn unknown_or_cross_project_paper_is_not_found() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    let other = new_project(&tc, "Other");
    import(&tc, &other, json!([{ "title": "Foreign" }]));
    let foreign = paper_id(&tc, &other, "Foreign");
    assert_eq!(
        tc.err("analysis.run", params(&project, "missing")),
        "not_found"
    );
    assert_eq!(
        tc.err("analysis.get", params(&project, &foreign)),
        "not_found"
    );
}

#[test]
fn missing_abstract_reports_missing_instead_of_inventing() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Analysis");
    import(&tc, &project, json!([{ "title": "Bare record" }]));
    let paper = paper_id(&tc, &project, "Bare record");
    let stored = tc.ok("analysis.run", params(&project, &paper));
    let missing: Vec<&str> = stored["analysis"]["missing"]
        .as_array()
        .expect("missing")
        .iter()
        .filter_map(|item| item.as_str())
        .collect();
    assert!(missing.contains(&"摘要"));
    assert!(missing.contains(&"样本量"));
    assert!(missing.contains(&"主题标签"));
    assert!(
        stored["analysis"]["confidence"]
            .as_f64()
            .expect("confidence")
            < 0.6
    );
}

#[test]
fn coverage_counts_topics_and_reports_gaps() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Coverage");
    import(
        &tc,
        &project,
        json!([
            {
                "title": "Trial one",
                "abstract": "We randomized 80 adults. The intervention significantly improved recall."
            },
            {
                "title": "Cohort two",
                "abstract": "This cohort study followed 300 patients. No significant difference was found."
            },
            { "title": "Unanalysed", "abstract": "Some abstract without clear design." }
        ]),
    );
    let trial = paper_id(&tc, &project, "Trial one");
    let cohort = paper_id(&tc, &project, "Cohort two");
    let unanalysed = paper_id(&tc, &project, "Unanalysed");
    set_tags(&tc, &project, &trial, &["sleep"]);
    set_tags(&tc, &project, &cohort, &["sleep"]);
    set_tags(&tc, &project, &unanalysed, &["aging"]);
    tc.ok("analysis.run", params(&project, &trial));
    tc.ok("analysis.run", params(&project, &cohort));

    let report = tc.ok("analysis.coverage", json!({ "projectId": project }));
    assert_eq!(report["schema"], "sciark-analysis@1");
    assert_eq!(report["totalPapers"], 3);
    assert_eq!(report["analyzed"], 2);
    assert_eq!(report["missingAnalysis"], 1);
    let rows = report["rows"].as_array().expect("rows");
    let sleep = rows
        .iter()
        .find(|row| row["topic"] == "sleep")
        .expect("sleep row");
    assert_eq!(sleep["total"], 2);
    assert_eq!(sleep["supports"], 1);
    assert_eq!(sleep["refutes"], 1);
    assert!(report["gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|gap| gap["kind"] == "thin"));
    assert!(report["markdown"]
        .as_str()
        .expect("markdown")
        .contains("主题覆盖声明"));
    assert!(report["generatedAt"].as_str().expect("generated").len() > 10);
}

#[test]
fn coverage_without_papers_is_not_found() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Empty");
    assert_eq!(
        tc.err("analysis.coverage", json!({ "projectId": project })),
        "not_found"
    );
}
