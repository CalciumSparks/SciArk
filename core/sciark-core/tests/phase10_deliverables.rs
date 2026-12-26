//! Phase 10 (0.34.0) integration tests: screening/PRISMA, deliverables export, and 10-item LaTeX lint.

mod common;

use common::TestCore;
use serde_json::json;

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

#[test]
fn screening_prisma_svg_is_escaped_and_csv_exports() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Screening test");

    tc.ok(
        "screening.set",
        json!({
            "projectId": project,
            "paperKey": "doi:10.1/a",
            "stage": "title_abstract",
            "decision": "include",
            "title": "<script>alert(1)</script> 微塑料"
        }),
    );
    tc.ok(
        "screening.set",
        json!({
            "projectId": project,
            "paperKey": "doi:10.1/b",
            "stage": "title_abstract",
            "decision": "exclude",
            "reason": "不相关"
        }),
    );
    tc.ok(
        "screening.set",
        json!({
            "projectId": project,
            "paperKey": "doi:10.1/a",
            "stage": "fulltext",
            "decision": "include"
        }),
    );

    let prisma = tc.ok("screening.prisma", json!({ "projectId": project }));
    assert_eq!(prisma["counts"]["titleAbstractScreened"], 2);
    assert_eq!(prisma["counts"]["titleAbstractExcluded"], 1);
    assert_eq!(prisma["counts"]["included"], 1);
    let svg = prisma["svg"].as_str().unwrap();
    assert!(!svg.contains("<script"));

    let csv = tc.ok("screening.exportCsv", json!({ "projectId": project }));
    assert!(csv["csv"].as_str().unwrap().contains("doi:10.1/a"));
}

#[test]
fn deliverables_build_and_export_write_manifest_with_disclosure() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Deliverable test");

    let list = tc.ok("deliverable.list", json!({}));
    assert_eq!(list["templates"].as_array().unwrap().len(), 6);

    let preview = tc.ok(
        "deliverable.build",
        json!({ "projectId": project, "kind": "submission-pack", "simulatedData": true }),
    );
    assert_eq!(preview["simulatedData"], true);
    assert!(!preview["missing"].as_array().unwrap().is_empty());
    assert!(preview["disclosure"].as_array().unwrap().len() >= 3);

    let exported = tc.ok(
        "deliverable.export",
        json!({ "projectId": project, "kind": "submission-pack", "simulatedData": true }),
    );
    let path = std::path::PathBuf::from(exported["path"].as_str().unwrap());
    assert!(path.join("manifest.json").is_file());
    assert!(path.join("README.md").is_file());
    assert!(path.join("bundle.json").is_file());
}

#[test]
fn latex_lint_runs_all_10_deterministic_rules() {
    let tc = TestCore::new();
    let lint = tc.ok(
        "latex.lint",
        json!({
            "source": "\\section{Intro}\n中文内容 \\cite{missing2024} \\ref{fig:nope}\n\\label{fig:unused}\n\\label{dup}\\label{dup}\n\\includegraphics{a.png}\n",
            "bibKeys": ["known2023"]
        }),
    );
    assert_eq!(lint["checkedRules"], 10);
    let rules: Vec<&str> = lint["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule"].as_str())
        .collect();
    assert!(rules.contains(&"undefined_cite"));
    assert!(rules.contains(&"undefined_ref"));
    assert!(rules.contains(&"unreferenced_float"));
    assert!(rules.contains(&"duplicate_label"));
    assert!(rules.contains(&"cjk_package_hint"));
    assert!(rules.contains(&"image_path_hint"));
}
