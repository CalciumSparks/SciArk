//! M2.2 contract: native PDF attachment import, lookup and list metadata.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::TestCore;
use rusqlite::Connection;
use serde_json::{json, Value};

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

const LEGACY_NATIVE_PAPERS_SCHEMA: &str = "\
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
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn install(tc: &TestCore, schema: &str) {
    let conn = Connection::open(tc.db_path()).expect("open fixture database");
    conn.execute_batch(schema).expect("install fixture schema");
}

fn write_pdf(tc: &TestCore, name: &str, bytes: &[u8]) -> PathBuf {
    let path = tc.dir().join(name);
    fs::write(&path, bytes).expect("write fixture PDF");
    path
}

fn import_pdf(tc: &TestCore, params: Value) -> Value {
    tc.ok("papers.importPdf", params)
}

fn list(tc: &TestCore, project_id: &str) -> Value {
    tc.ok("papers.list", json!({ "projectId": project_id }))
}

fn attachment_path(tc: &TestCore) -> PathBuf {
    let directory = tc.dir().join("attachments");
    let mut files = fs::read_dir(&directory)
        .expect("read attachments")
        .map(|entry| entry.expect("attachment entry").path())
        .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("pdf"))
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), 1, "expected exactly one attachment: {files:?}");
    files.remove(0)
}

#[test]
fn import_creates_a_paper_attachment_and_list_metadata() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    let source = write_pdf(&tc, "attention.pdf", b"%PDF-1.4\nfixture bytes\n");
    let source_size = fs::metadata(&source).expect("source metadata").len() as i64;

    let result = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": source,
            "title": " Attention Is All You Need ",
            "authors": [" Ada Lovelace ", "", "Grace Hopper"],
            "year": 2017,
            "doi": "https://doi.org/10.5555/Attention"
        }),
    );
    assert_eq!(result["title"], "Attention Is All You Need");
    assert_eq!(result["hasPdf"], true);
    assert_eq!(result["pdfSize"], source_size);
    assert_eq!(result["duplicate"], false);
    let paper_id = result["paperId"].as_str().expect("paper id").to_string();
    assert!(!paper_id.is_empty());
    assert_eq!(
        result.as_object().expect("result object").len(),
        5,
        "{result}"
    );

    let page = list(&tc, &project_id);
    assert_eq!(page["total"], 1);
    let paper = &page["papers"][0];
    assert_eq!(paper["id"], paper_id);
    assert_eq!(paper["title"], "Attention Is All You Need");
    assert_eq!(paper["authors"], json!(["Ada Lovelace", "Grace Hopper"]));
    assert_eq!(paper["year"], 2017);
    assert_eq!(paper["doi"], "10.5555/attention");
    assert_eq!(paper["source"], "pdf");
    assert_eq!(paper["hasPdf"], true);
    assert_eq!(paper["pdfSize"], source_size);
    assert_eq!(paper.as_object().expect("paper object").len(), 14);
    assert!(source.exists(), "the source PDF must not be moved");

    let pdf = tc.ok(
        "papers.pdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    let path = Path::new(pdf["path"].as_str().expect("path"));
    assert!(path.is_absolute(), "{path:?}");
    assert_eq!(path.parent(), Some(tc.dir().join("attachments").as_path()));
    assert_eq!(pdf["size"], source_size);
    assert_eq!(
        pdf["fileName"].as_str().expect("file name"),
        path.file_name().and_then(|name| name.to_str()).unwrap()
    );
    assert_eq!(
        fs::read(path).expect("stored attachment"),
        b"%PDF-1.4\nfixture bytes\n"
    );
    assert_eq!(attachment_path(&tc), path);
}

#[test]
fn blank_title_falls_back_to_the_source_file_stem() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    let source = write_pdf(&tc, "A Useful Paper.pdf", b"%PDF-1.4\n");

    let result = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": source,
            "title": "   "
        }),
    );
    assert_eq!(result["title"], "A Useful Paper");
    assert_eq!(result["duplicate"], false);
    let paper = &list(&tc, &project_id)["papers"][0];
    assert_eq!(paper["title"], "A Useful Paper");
    assert_eq!(paper["authors"], json!([]));
    assert_eq!(paper["year"], Value::Null);
    assert_eq!(paper["doi"], Value::Null);
}

#[test]
fn duplicate_doi_attaches_to_the_existing_paper_without_overwriting_metadata() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    let first_source = write_pdf(&tc, "first.pdf", b"%PDF-1.4\nfirst\n");
    let first = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": first_source,
            "title": "Original title",
            "authors": ["Ada"],
            "year": 2024,
            "doi": "10.1000/ABC"
        }),
    );
    let paper_id = first["paperId"].as_str().expect("paper id").to_string();

    let second_source = write_pdf(&tc, "second.pdf", b"%PDF-1.4\nsecond and newer\n");
    let second = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": second_source,
            "title": "A different title",
            "authors": ["Grace"],
            "year": 2025,
            "doi": "https://doi.org/10.1000/abc"
        }),
    );
    assert_eq!(second["paperId"], paper_id);
    assert_eq!(second["title"], "Original title");
    assert_eq!(second["duplicate"], true);
    assert_eq!(second["hasPdf"], true);
    assert_eq!(list(&tc, &project_id)["total"], 1);

    let page = list(&tc, &project_id);
    assert_eq!(page["papers"][0]["title"], "Original title");
    assert_eq!(page["papers"][0]["authors"], json!(["Ada"]));
    assert_eq!(page["papers"][0]["year"], 2024);
    assert_eq!(page["papers"][0]["doi"], "10.1000/abc");

    let pdf = tc.ok(
        "papers.pdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    let stored = fs::read(pdf["path"].as_str().expect("path")).expect("attachment");
    assert_eq!(stored, b"%PDF-1.4\nsecond and newer\n");
}

#[test]
fn duplicate_title_normalization_matches_an_existing_paper() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    let first = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": write_pdf(&tc, "a.pdf", b"%PDF-1.4\nA\n"),
            "title": "Attention Is All You Need"
        }),
    );
    let second = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": write_pdf(&tc, "b.pdf", b"%PDF-1.4\nB\n"),
            "title": "attention is  all you need!"
        }),
    );
    assert_eq!(second["duplicate"], true);
    assert_eq!(second["paperId"], first["paperId"]);
    assert_eq!(list(&tc, &project_id)["total"], 1);
}

#[test]
fn legacy_table_is_extended_and_legacy_only_columns_are_preserved() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    install(&tc, LEGACY_PAPERS_SCHEMA);
    {
        let conn = Connection::open(tc.db_path()).expect("open fixture database");
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors, year, venue, doi, abstract, \
             source, tags, notes, metadata, full_text, added_at, updated_at) \
             VALUES ('existing', ?1, 'Attention Is All You Need', '[\"Ada\"]', 2017, \
             'NeurIPS', '10.5555/attention', 'abstract', 'crossref', '[\"nlp\"]', \
             'keep me', '{\"k\":1}', 'full text', '2026-01-01T00:00:00.000Z', \
             '2026-01-01T00:00:00.000Z')",
            [&project_id],
        )
        .expect("insert legacy desktop paper");
    }

    let source = write_pdf(&tc, "legacy desktop.pdf", b"%PDF-1.4\nlegacy desktop\n");
    let result = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": source,
            "doi": "10.5555/ATTENTION"
        }),
    );
    assert_eq!(result["paperId"], "existing");
    assert_eq!(result["title"], "Attention Is All You Need");
    assert_eq!(result["duplicate"], true);
    assert_eq!(result["hasPdf"], true);

    let conn = Connection::open(tc.db_path()).expect("open fixture database");
    let (pdf_path, pdf_size, notes, metadata): (String, i64, String, String) = conn
        .query_row(
            "SELECT pdf_path, pdf_size, notes, metadata FROM papers WHERE id = 'existing'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("read extended row");
    assert!(Path::new(&pdf_path).is_file());
    assert_eq!(pdf_size, fs::metadata(&pdf_path).unwrap().len() as i64);
    assert_eq!(notes, "keep me");
    assert_eq!(metadata, r#"{"k":1}"#);

    let page = list(&tc, &project_id);
    assert_eq!(page["total"], 1);
    assert_eq!(page["papers"][0]["hasPdf"], true);
    assert_eq!(page["papers"][0]["pdfSize"], pdf_size);
    assert_eq!(page["papers"][0]["source"], "crossref");
}

#[test]
fn legacy_native_table_lists_no_pdf_then_import_extends_it() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    install(&tc, LEGACY_NATIVE_PAPERS_SCHEMA);
    {
        let conn = Connection::open(tc.db_path()).expect("open fixture database");
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors_json, created_at) \
             VALUES ('legacy', ?1, 'Legacy paper', '[]', '2026-01-01T00:00:00.000Z')",
            [&project_id],
        )
        .expect("insert legacy paper");
    }

    let before = list(&tc, &project_id);
    assert_eq!(before["papers"][0]["hasPdf"], false);
    assert_eq!(before["papers"][0]["pdfSize"], 0);

    let result = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": write_pdf(&tc, "legacy.pdf", b"%PDF-1.4\nlegacy\n"),
            "title": "Legacy paper"
        }),
    );
    assert_eq!(result["paperId"], "legacy");
    assert_eq!(result["duplicate"], true);

    let after = list(&tc, &project_id);
    assert_eq!(after["papers"][0]["hasPdf"], true);
    assert!(after["papers"][0]["pdfSize"].as_i64().unwrap() > 0);
}

#[test]
fn invalid_sources_and_params_are_rejected_before_writing() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "PDF project");
    let missing = tc.dir().join("missing.pdf");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({ "projectId": project_id, "sourcePath": missing })
        ),
        "invalid_params"
    );

    let text = write_pdf(&tc, "paper.txt", b"%PDF-1.4\n");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({ "projectId": project_id, "sourcePath": text })
        ),
        "invalid_params"
    );

    let empty = write_pdf(&tc, "empty.pdf", b"");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({ "projectId": project_id, "sourcePath": empty })
        ),
        "invalid_params"
    );

    let oversized = tc.dir().join("oversized.pdf");
    let file = fs::File::create(&oversized).expect("create oversized PDF");
    file.set_len(50 * 1024 * 1024 + 1).expect("sparse file");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({ "projectId": project_id, "sourcePath": oversized })
        ),
        "invalid_params"
    );

    let source = write_pdf(&tc, "valid.pdf", b"%PDF-1.4\n");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({
                "projectId": project_id,
                "sourcePath": source,
                "year": 9999
            })
        ),
        "invalid_params"
    );
    assert!(!tc.dir().join("attachments").exists());
}

#[test]
fn unknown_project_is_not_found_and_does_not_store_the_attachment() {
    let tc = TestCore::new();
    let source = write_pdf(&tc, "unknown.pdf", b"%PDF-1.4\nunknown\n");
    assert_eq!(
        tc.err(
            "papers.importPdf",
            json!({ "projectId": "missing-project", "sourcePath": source })
        ),
        "not_found"
    );
    assert!(!tc.dir().join("attachments").exists());
}

#[test]
fn papers_pdf_reports_missing_paper_missing_file_and_blank_params() {
    let tc = TestCore::new();
    assert_eq!(
        tc.err(
            "papers.pdf",
            json!({ "projectId": "p1", "paperId": "paper-1" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err("papers.pdf", json!({ "projectId": "p1" })),
        "invalid_params"
    );

    let project_id = create_project(&tc, "PDF project");
    let result = import_pdf(
        &tc,
        json!({
            "projectId": project_id,
            "sourcePath": write_pdf(&tc, "gone.pdf", b"%PDF-1.4\ngone\n")
        }),
    );
    let paper_id = result["paperId"].as_str().expect("paper id").to_string();
    let pdf = tc.ok(
        "papers.pdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    let stored = PathBuf::from(pdf["path"].as_str().expect("path"));
    fs::remove_file(&stored).expect("remove attachment");
    assert_eq!(
        tc.err(
            "papers.pdf",
            json!({ "projectId": project_id, "paperId": paper_id })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.pdf",
            json!({ "projectId": project_id, "paperId": "unknown" })
        ),
        "not_found"
    );
}
