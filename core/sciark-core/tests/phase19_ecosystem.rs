//! Phase 19 (0.43.0) integration tests: CSL 1.0, Zotero/NoteExpress migration,
//! Typst export, standard ZIP `.docx`, and Obsidian vault mirror.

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
fn csl_styles_validation_and_gb_t_7714_render() {
    let tc = TestCore::new();
    let project = new_project(&tc, "CSL test");

    let styles = tc.ok("csl.styles", json!({}));
    assert_eq!(styles["styles"].as_array().unwrap().len(), 6);

    let ok_xml = "<style><info><title>Demo</title></info><bibliography></bibliography></style>";
    assert_eq!(
        tc.ok("csl.validate", json!({ "xml": ok_xml }))["valid"],
        true
    );
    assert_eq!(
        tc.err("csl.validate", json!({ "xml": "<style><script/></style>" })),
        "invalid_params"
    );

    let zotero_json = json!([
        { "title": "Imported Zotero Study", "author": [{ "given": "Wei", "family": "Zhang" }], "issued": { "date-parts": [[2025]] }, "container-title": "SciArk J", "DOI": "10.1234/z" }
    ])
    .to_string();
    let mig = tc.ok(
        "migrate.zotero",
        json!({ "projectId": project, "cslJson": zotero_json }),
    );
    assert_eq!(mig["imported"], 1);
    assert_eq!(mig["readOnlySource"], true);

    let rendered = tc.ok(
        "csl.render",
        json!({ "projectId": project, "styleId": "gb-t-7714-2015-numeric" }),
    );
    assert!(rendered["entries"][0].as_str().unwrap().contains("[J]"));
}

#[test]
fn typst_docx_zip_and_obsidian_vault_export() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Ecosystem Export");

    let draft = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "生态导出测试",
                "sections": [{ "key": "intro", "title": "引言", "content": "测试段落内容。" }]
            }
        }),
    );
    let did = draft["id"].as_str().unwrap().to_string();

    let typ = tc.ok(
        "drafts.exportTypst",
        json!({ "projectId": project, "draftId": did }),
    );
    assert!(typ["typst"].as_str().unwrap().contains("== 引言"));

    let docx = tc.ok(
        "drafts.exportDocx",
        json!({ "projectId": project, "draftId": did }),
    );
    assert_eq!(docx["zipMagic"], true);
    let bytes = std::fs::read(docx["path"].as_str().unwrap()).unwrap();
    assert!(bytes.starts_with(b"PK\x03\x04"));

    let vault = tc.ok("obsidian.exportVault", json!({ "projectId": project }));
    let index_path = std::path::PathBuf::from(vault["path"].as_str().unwrap()).join("README.md");
    assert!(index_path.is_file());
    let diff = tc.ok(
        "obsidian.diffImport",
        json!({ "markdownPath": index_path.to_string_lossy(), "baselineText": "old text" }),
    );
    assert_eq!(diff["changed"], true);
    assert_eq!(diff["autoOverwrite"], false);
}
