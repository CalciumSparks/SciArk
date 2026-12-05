//! M2 storage resilience: the legacy desktop recent-projects index is a read-only fallback,
//! and a database that exists but cannot be read is a typed `storage_error`, never a
//! silently empty project list.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use sciark_core::{Core, CorePaths, StorageKind};

fn core_at(dir: &Path) -> Core {
    Core::new(CorePaths::new(dir, dir.join("sciark.db")))
}

fn call(core: &Core, request: &str) -> (i32, Value) {
    let outcome = core.dispatch(request);
    (
        outcome.status,
        serde_json::from_str(&outcome.body).expect("dispatch body must be JSON"),
    )
}

fn descriptor(id: &str, title: &str, stage: &str, research_type: &str) -> String {
    json!({
        "format": "sciark-project",
        "version": 1,
        "savedAt": "2026-02-01T10:00:00.000Z",
        "project": {
            "id": id,
            "title": title,
            "field": "Marine biology",
            "question": "How do vent communities recover?",
            "summary": "A descriptor summary",
            "stage": stage,
            "researchType": research_type,
            "skippedStages": ["design"],
            "color": "#244D40",
            "createdAt": "2026-01-01T00:00:00.000Z"
        },
        "workspace": { "folder": ".", "exports": "exports", "attachments": "attachments" }
    })
    .to_string()
}

fn write_index(dir: &Path, entries: Value) {
    fs::write(
        dir.join("recent-projects.json"),
        json!({ "version": 1, "entries": entries }).to_string(),
    )
    .unwrap();
}

#[test]
fn legacy_index_lists_projects_without_creating_a_database() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();

    let with_descriptor = dir.join("projects").join("vents");
    let without_descriptor = dir.join("projects").join("moved-away");
    fs::create_dir_all(&with_descriptor).unwrap();
    let descriptor_path = with_descriptor.join("project.sciarkproj");
    fs::write(
        &descriptor_path,
        descriptor("p-descriptor", "Descriptor title", "design", "review"),
    )
    .unwrap();

    write_index(
        dir,
        json!([
            {
                "id": "p-descriptor",
                "filePath": descriptor_path,
                "title": "Index title (older)",
                "field": "Index field",
                "updatedAt": "2025-12-01T00:00:00.000Z",
                "openedAt": "2025-12-02T00:00:00.000Z"
            },
            {
                "id": "p-missing",
                "filePath": without_descriptor.join("project.sciarkproj"),
                "title": "Moved away",
                "field": "",
                "updatedAt": "2026-03-01T00:00:00.000Z",
                "openedAt": "2026-03-01T00:00:00.000Z"
            }
        ]),
    );

    let core = core_at(dir);
    let (status, value) = call(&core, r#"{"id":1,"method":"projects.list"}"#);
    assert_eq!(status, 0, "{value}");
    assert_eq!(value["ok"], true, "{value}");
    let projects = value["result"].as_array().unwrap();
    assert_eq!(projects.len(), 2, "{projects:?}");
    // Newest first, from the index metadata.
    assert_eq!(projects[0]["id"], "p-missing");
    assert_eq!(projects[1]["id"], "p-descriptor");
    // The descriptor is richer than the index entry, so it wins.
    assert_eq!(projects[1]["title"], "Descriptor title");
    assert_eq!(projects[1]["stage"], "design");
    assert_eq!(projects[1]["researchType"], "review");
    assert_eq!(
        projects[1]["filePath"].as_str().unwrap(),
        descriptor_path.display().to_string()
    );
    // A missing descriptor still appears as a stub and is never modified.
    assert_eq!(projects[0]["title"], "Moved away");
    assert_eq!(projects[0]["stage"], "question");
    assert_eq!(projects[0]["researchType"], "empirical");
    assert!(!dir.join("sciark.db").exists(), "listing must be read-only");

    // The same projects feed app.bootstrap.
    let bootstrap = call(&core, r#"{"id":2,"method":"app.bootstrap"}"#).1;
    assert_eq!(bootstrap["result"]["projects"].as_array().unwrap().len(), 2);
    assert_eq!(
        bootstrap["result"]["dataDir"].as_str().unwrap(),
        dir.display().to_string()
    );
}

#[test]
fn index_entries_are_deduped_by_id_and_normalized_path() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let project_dir = dir.join("Projects").join("One");
    fs::create_dir_all(&project_dir).unwrap();
    let file = project_dir.join("project.sciarkproj");
    fs::write(&file, descriptor("p-1", "One", "writing", "empirical")).unwrap();

    // Same id with a different path, then the same path with different letter case.
    let same_path_upper = Path::new(&file.display().to_string().to_uppercase()).to_path_buf();
    write_index(
        dir,
        json!([
            {
                "id": "P-1",
                "filePath": file,
                "title": "One",
                "field": "",
                "updatedAt": "2026-01-01T00:00:00.000Z",
                "openedAt": "2026-01-01T00:00:00.000Z"
            },
            {
                "id": "p-1",
                "filePath": same_path_upper,
                "title": "One again",
                "field": "",
                "updatedAt": "2026-01-01T00:00:00.000Z",
                "openedAt": "2026-01-01T00:00:00.000Z"
            },
            {
                "id": "p-2",
                "filePath": file,
                "title": "Same file, new id",
                "field": "",
                "updatedAt": "2026-01-02T00:00:00.000Z",
                "openedAt": "2026-01-02T00:00:00.000Z"
            }
        ]),
    );

    let core = core_at(dir);
    let projects = call(&core, r#"{"id":1,"method":"projects.list"}"#).1["result"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(projects.len(), 1, "{projects:?}");
    // The surviving row is one of the two case variants of the same id.
    assert_eq!(
        projects[0]["id"].as_str().unwrap().to_ascii_lowercase(),
        "p-1"
    );
}

#[test]
fn an_unreadable_database_is_a_typed_storage_error() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("sciark.db"), b"this is not a sqlite database").unwrap();
    write_index(
        dir,
        json!([{
            "id": "p-index",
            "filePath": dir.join("nowhere.sciarkproj"),
            "title": "Recoverable from the index",
            "field": "",
            "updatedAt": "2026-01-01T00:00:00.000Z",
            "openedAt": "2026-01-01T00:00:00.000Z"
        }]),
    );

    let core = core_at(dir);
    let (status, value) = call(&core, r#"{"id":1,"method":"projects.list"}"#);
    assert_eq!(status, 0, "the envelope is still transported: {value}");
    assert_eq!(value["ok"], false, "{value}");
    assert_eq!(value["error"]["code"], "storage_error");
    let data = &value["error"]["data"];
    assert_eq!(data["dataDir"], dir.display().to_string(), "{data}");
    assert!(data["dbPath"].as_str().unwrap().ends_with("sciark.db"));
    assert_eq!(data["storage"]["kind"], "schema_missing", "{data}");
    assert_eq!(data["storage"]["dbExists"], true);
    assert!(data["storage"]["writable"].is_boolean());
    // The recoverable list travels with the failure so the launcher can still offer it.
    assert_eq!(data["projects"].as_array().unwrap().len(), 1);

    // Bootstrap reports the same actionable failure rather than pretending the profile is empty.
    let (status, bootstrap) = call(&core, r#"{"id":2,"method":"app.bootstrap"}"#);
    assert_eq!(status, 0);
    assert_eq!(bootstrap["error"]["code"], "storage_error");
    assert_eq!(
        bootstrap["error"]["data"]["storage"]["kind"],
        "schema_missing"
    );
}

#[test]
fn a_database_path_that_is_a_directory_is_an_open_failure() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("sciark.db")).unwrap();

    let core = core_at(dir);
    let value = call(&core, r#"{"id":1,"method":"projects.list"}"#).1;
    assert_eq!(value["ok"], false, "{value}");
    assert_eq!(value["error"]["code"], "storage_error");
    let kind = value["error"]["data"]["storage"]["kind"].as_str().unwrap();
    assert!(
        kind == "open_failed" || kind == "permission_denied",
        "unexpected kind {kind}: {value}"
    );
}

#[test]
fn database_rows_win_over_the_index_and_index_only_rows_are_appended() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);

    let created = call(
        &core,
        r#"{"id":1,"method":"projects.create","params":{"title":"Authoritative","field":"DB"}}"#,
    )
    .1;
    let id = created["result"]["id"].as_str().unwrap().to_string();

    write_index(
        dir,
        json!([
            {
                "id": id,
                "filePath": dir.join("stale-path.sciarkproj"),
                "title": "Stale index title",
                "field": "Index",
                "updatedAt": "2030-01-01T00:00:00.000Z",
                "openedAt": "2030-01-01T00:00:00.000Z"
            },
            {
                "id": "p-only-index",
                "filePath": dir.join("only-index.sciarkproj"),
                "title": "Index only",
                "field": "",
                "updatedAt": "2029-01-01T00:00:00.000Z",
                "openedAt": "2029-01-01T00:00:00.000Z"
            }
        ]),
    );

    let projects = call(&core, r#"{"id":2,"method":"projects.list"}"#).1["result"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(projects.len(), 2, "{projects:?}");
    let db_row = projects.iter().find(|p| p["id"] == id).unwrap();
    assert_eq!(db_row["title"], "Authoritative");
    assert_eq!(db_row["field"], "DB");
    assert!(projects.iter().any(|p| p["id"] == "p-only-index"));
}

#[test]
fn index_projects_open_by_id_without_a_database() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let project_dir = dir.join("by-id");
    fs::create_dir_all(&project_dir).unwrap();
    let file = project_dir.join("project.sciarkproj");
    fs::write(&file, descriptor("p-open", "Openable", "data", "case")).unwrap();
    write_index(
        dir,
        json!([{
            "id": "p-open",
            "filePath": file,
            "title": "Openable",
            "field": "",
            "updatedAt": "2026-01-01T00:00:00.000Z",
            "openedAt": "2026-01-01T00:00:00.000Z"
        }]),
    );

    let core = core_at(dir);
    let value = call(
        &core,
        r#"{"id":1,"method":"projects.open","params":{"id":"P-OPEN"}}"#,
    )
    .1;
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(value["result"]["title"], "Openable");
    assert_eq!(value["result"]["researchType"], "case");

    let missing = call(
        &core,
        r#"{"id":2,"method":"projects.open","params":{"id":"nope"}}"#,
    )
    .1;
    assert_eq!(missing["error"]["code"], "not_found");
    assert!(!dir.join("sciark.db").exists());
}

#[test]
fn corrupt_or_oversized_index_files_degrade_to_empty() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let core = core_at(dir);

    fs::write(dir.join("recent-projects.json"), b"{not json").unwrap();
    let value = call(&core, r#"{"id":1,"method":"projects.list"}"#).1;
    assert_eq!(
        value["ok"], true,
        "a corrupt index is not a hard failure: {value}"
    );
    assert_eq!(value["result"].as_array().unwrap().len(), 0);

    fs::remove_file(dir.join("recent-projects.json")).unwrap();
    let value = call(&core, r#"{"id":2,"method":"projects.list"}"#).1;
    assert_eq!(value["ok"], true);
    assert_eq!(value["result"].as_array().unwrap().len(), 0);
}

#[test]
fn storage_kinds_are_stable_wire_values() {
    assert_eq!(StorageKind::OpenFailed.as_str(), "open_failed");
    assert_eq!(StorageKind::PermissionDenied.as_str(), "permission_denied");
    assert_eq!(StorageKind::SchemaMissing.as_str(), "schema_missing");
    assert_eq!(StorageKind::QueryFailed.as_str(), "query_failed");
}
