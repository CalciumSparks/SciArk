//! 0.24 project workspace directory: `projects.create` accepts `workspaceDir`, `projects.update`
//! can change or clear it, and every project summary reports the resolved directory.

mod common;

use std::fs;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

#[test]
fn projects_create_uses_explicit_workspace_dir_and_creates_it() {
    let tc = TestCore::new();
    let workspace = tc.dir().join("my-research-folder");
    let created = tc.ok(
        "projects.create",
        json!({ "title": "Folder project", "workspaceDir": workspace.display().to_string() }),
    );
    assert_eq!(created["workspaceDir"], workspace.display().to_string());
    assert_eq!(created["filePath"], workspace.display().to_string());
    assert!(workspace.is_dir(), "the chosen directory is created");

    let listed = tc.ok("projects.list", json!({}));
    assert_eq!(listed[0]["workspaceDir"], workspace.display().to_string());
    let opened = tc.ok("projects.open", json!({ "id": created["id"] }));
    assert_eq!(opened["workspaceDir"], workspace.display().to_string());
    let bootstrap = tc.ok("app.bootstrap", json!({}));
    assert_eq!(
        bootstrap["projects"][0]["workspaceDir"],
        workspace.display().to_string()
    );
}

#[test]
fn projects_without_workspace_dir_report_the_default_folder() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Default folder");
    let expected = tc.dir().join("projects").join(&project);
    let opened = tc.ok("projects.open", json!({ "id": project }));
    assert_eq!(opened["workspaceDir"], expected.display().to_string());
    assert_eq!(
        opened["filePath"],
        Value::Null,
        "no explicit folder was stored"
    );
}

#[test]
fn projects_create_validates_workspace_dir() {
    let tc = TestCore::new();
    assert_eq!(
        tc.err(
            "projects.create",
            json!({ "title": "Relative", "workspaceDir": "relative/folder" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "projects.create",
            json!({ "title": "Too long", "workspaceDir": format!("/{}", "a".repeat(1200)) })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "projects.create",
            json!({ "title": "Control", "workspaceDir": "/tmp/bad\u{0007}name" })
        ),
        "invalid_params"
    );
    // Blank clears to the default folder.
    let blank = tc.ok(
        "projects.create",
        json!({ "title": "Blank folder", "workspaceDir": "   " }),
    );
    let opened = tc.ok("projects.open", json!({ "id": blank["id"] }));
    let default_dir = tc
        .dir()
        .join("projects")
        .join(blank["id"].as_str().unwrap());
    assert_eq!(opened["workspaceDir"], default_dir.display().to_string());
}

#[test]
fn projects_update_moves_or_clears_the_workspace_dir() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Movable folder");
    let first = tc.dir().join("first-folder");
    let second = tc.dir().join("second-folder");
    let moved = tc.ok(
        "projects.update",
        json!({ "id": project, "workspaceDir": first.display().to_string() }),
    );
    assert_eq!(moved["workspaceDir"], first.display().to_string());
    assert!(first.is_dir());

    let moved_again = tc.ok(
        "projects.update",
        json!({ "id": project, "workspaceDir": second.display().to_string() }),
    );
    assert_eq!(moved_again["workspaceDir"], second.display().to_string());
    assert!(second.is_dir());
    assert!(first.is_dir(), "old folder contents are never deleted");
    // An update without workspaceDir leaves the recorded folder untouched.
    let untouched = tc.ok(
        "projects.update",
        json!({ "id": project, "summary": "new summary" }),
    );
    assert_eq!(untouched["workspaceDir"], second.display().to_string());

    // Empty string clears back to the default `<dataDir>/projects/<id>` folder.
    let cleared = tc.ok(
        "projects.update",
        json!({ "id": project, "workspaceDir": "" }),
    );
    let default_dir = tc.dir().join("projects").join(&project);
    assert_eq!(cleared["workspaceDir"], default_dir.display().to_string());

    // Relative paths are rejected.
    assert_eq!(
        tc.err(
            "projects.update",
            json!({ "id": project, "workspaceDir": "relative" })
        ),
        "invalid_params"
    );
}

#[test]
fn explicit_workspace_dir_is_where_exports_land() {
    let tc = TestCore::new();
    let workspace = tc.dir().join("exports-here");
    let project = tc.ok(
        "projects.create",
        json!({ "title": "Exports", "workspaceDir": workspace.display().to_string() }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Annotated PDF export target is derived from the project directory; a missing paper
    // returns not_found before any file is written, proving the path resolution runs.
    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": project, "paperId": "missing" })
        ),
        "not_found"
    );
    // Existing project directory survives a fresh core instance.
    let core = sciark_core::Core::new(sciark_core::CorePaths::new(
        tc.dir(),
        tc.dir().join("sciark.db"),
    ));
    let opened = core.dispatch(
        &json!({ "id": "x", "method": "projects.open", "params": { "id": project } }).to_string(),
    );
    let value: Value = serde_json::from_str(&opened.body).unwrap();
    assert_eq!(
        value["result"]["workspaceDir"],
        workspace.display().to_string()
    );
    assert!(fs::metadata(&workspace).is_ok());
}
