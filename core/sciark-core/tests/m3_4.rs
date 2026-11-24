//! M3.4 contract: bibliography rendering, citation renumbering and page-subset exports.
//!
//! Like the other M3 suites these tests only talk to the native dispatch, so the wire
//! shapes are exercised exactly as a client would. The PDF fixtures are real `lopdf`
//! documents, which lets the page subset and the note toggle be checked by reopening the
//! exported copy instead of trusting the returned counters.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::TestCore;
use lopdf::{Dictionary, Document, Object, Stream};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Project / paper / draft helpers
// ---------------------------------------------------------------------------

fn create_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

/// Import one metadata-only paper and return its id (looked up by title).
fn import_paper(tc: &TestCore, project_id: &str, record: Value) -> String {
    let title = record["title"].as_str().expect("record title").to_string();
    tc.ok(
        "papers.import",
        json!({ "projectId": project_id, "records": [record] }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project_id }));
    listed["papers"]
        .as_array()
        .expect("papers array")
        .iter()
        .find(|paper| paper["title"] == title.as_str())
        .and_then(|paper| paper["id"].as_str())
        .expect("imported paper id")
        .to_string()
}

fn save_draft(tc: &TestCore, project_id: &str, body: &str) -> String {
    let result = tc.ok(
        "drafts.save",
        json!({
            "projectId": project_id,
            "draft": {
                "title": "M3.4 draft",
                "sections": [{
                    "key": "body",
                    "title": "Body",
                    "content": body,
                }],
            },
        }),
    );
    result["id"].as_str().expect("draft id").to_string()
}

fn save_citation(tc: &TestCore, project_id: &str, draft_id: &str, citation: Value) -> Value {
    tc.ok(
        "drafts.saveCitation",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "citation": citation,
        }),
    )
}

/// Give one draft a distinct paper for every `(marker, citation id)` pair.
fn ledger(tc: &TestCore, project_id: &str, draft_id: &str, markers: &[(&str, &str)]) {
    for (marker, id) in markers {
        let record = json!({
            "title": format!("Paper {marker}"),
            "authors": ["Ada Lovelace"],
            "year": 2024,
        });
        let paper_id = import_paper(tc, project_id, record);
        save_citation(
            tc,
            project_id,
            draft_id,
            json!({ "paperId": paper_id, "marker": marker, "id": id }),
        );
    }
}

fn bibliography(tc: &TestCore, project_id: &str, draft_id: &str) -> Value {
    tc.ok(
        "drafts.bibliography",
        json!({ "projectId": project_id, "draftId": draft_id }),
    )
}

fn renumber(tc: &TestCore, project_id: &str, draft_id: &str, text: &str) -> Value {
    tc.ok(
        "drafts.renumberCitations",
        json!({ "projectId": project_id, "draftId": draft_id, "text": text }),
    )
}

fn entries(result: &Value) -> Vec<Value> {
    result["entries"].as_array().expect("entries array").clone()
}

/// Open a second connection to the profile database so tests can simulate legacy rows
/// (the native API refuses blank titles and unknown papers on purpose).
fn update_papers_table(tc: &TestCore, sql: &str, params: &[&str]) {
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open the profile database");
    conn.execute(sql, rusqlite::params_from_iter(params.iter()))
        .expect("update the papers table");
}

// ---------------------------------------------------------------------------
// PDF helpers
// ---------------------------------------------------------------------------

/// Write a small but well-formed PDF with `page_count` pages.
fn write_fixture_pdf(path: &Path, page_count: usize) {
    assert!(page_count > 0, "a fixture needs at least one page");
    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();
    let mut kids = Vec::new();
    for index in 0..page_count {
        let content = format!("BT /F1 18 Tf 72 720 Td (fixture page {}) Tj ET", index + 1);
        let mut stream_dict = Dictionary::new();
        stream_dict.set("Length", content.len() as i64);
        let content_id = document.add_object(Object::Stream(Stream::new(
            stream_dict,
            content.into_bytes(),
        )));
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(612),
                Object::Integer(792),
            ]),
        );
        page.set("Resources", Object::Dictionary(Dictionary::new()));
        page.set("Contents", Object::Reference(content_id));
        kids.push(Object::Reference(
            document.add_object(Object::Dictionary(page)),
        ));
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(kids));
    pages.set("Count", page_count as i64);
    document.set_object(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = document.add_object(Object::Dictionary(catalog));
    document.trailer.set("Root", Object::Reference(catalog_id));
    document.save(path).expect("write fixture PDF");

    let reloaded = Document::load(path).expect("fixture PDF is readable");
    assert_eq!(reloaded.get_pages().len(), page_count);
}

fn import_pdf(tc: &TestCore, project_id: &str, source: &Path, title: &str) -> String {
    let result = tc.ok(
        "papers.importPdf",
        json!({
            "projectId": project_id,
            "sourcePath": source.to_string_lossy(),
            "title": title,
        }),
    );
    result["paperId"].as_str().expect("paper id").to_string()
}

fn attachment_path(tc: &TestCore) -> PathBuf {
    let directory = tc.dir().join("attachments");
    let mut files = fs::read_dir(&directory)
        .expect("read attachments")
        .map(|entry| entry.expect("attachment entry").path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("pdf"))
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), 1, "expected exactly one attachment: {files:?}");
    files.remove(0)
}

fn save_annotation(tc: &TestCore, project_id: &str, paper_id: &str, annotation: Value) -> Value {
    tc.ok(
        "papers.saveAnnotation",
        json!({
            "projectId": project_id,
            "paperId": paper_id,
            "annotation": annotation,
        }),
    )
}

fn highlight(page: i64) -> Value {
    json!({
        "page": page,
        "kind": "highlight",
        "color": "#FFD400",
        "opacity": 0.4,
        "rect": { "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.05 },
    })
}

fn ink(page: i64) -> Value {
    json!({
        "page": page,
        "kind": "ink",
        "color": "#1f77b4",
        "strokeWidth": 0.004,
        "points": [
            { "x": 0.1, "y": 0.1 },
            { "x": 0.2, "y": 0.15 },
            { "x": 0.3, "y": 0.12 }
        ],
    })
}

fn note(page: i64) -> Value {
    json!({
        "page": page,
        "kind": "note",
        "color": "#FFD400",
        "note": "check this",
        "rect": { "x": 0.5, "y": 0.5, "w": 0.1, "h": 0.1 },
    })
}

/// Text of a page's first (original) content stream; appended annotation layers come last.
fn page_text(document: &Document, page_number: u32) -> String {
    let pages = document.get_pages();
    let page_id = *pages.get(&page_number).expect("page in the copy");
    let streams = document.get_page_contents(page_id);
    let first = *streams.first().expect("the page has content streams");
    let stream = document
        .get_object(first)
        .expect("content object")
        .as_stream()
        .expect("content stream");
    String::from_utf8(stream.get_plain_content().expect("read content")).expect("utf-8 content")
}

/// Content of the last content stream of one page (the appended annotation layer).
fn last_content(document: &Document, page_id: lopdf::ObjectId) -> String {
    let streams = document.get_page_contents(page_id);
    let last = *streams.last().expect("the page has content streams");
    let stream = document
        .get_object(last)
        .expect("content object")
        .as_stream()
        .expect("content stream");
    String::from_utf8(stream.get_plain_content().expect("read content")).expect("utf-8 content")
}

// ---------------------------------------------------------------------------
// drafts.bibliography
// ---------------------------------------------------------------------------

#[test]
fn bibliography_orders_entries_by_first_appearance() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography order");
    let late = import_paper(
        &tc,
        &project_id,
        json!({
            "title": "Late in the text",
            "authors": ["Ada Lovelace"],
            "year": 2024,
            "venue": "Journal of Notes",
            "doi": "10.1000/late",
        }),
    );
    let early = import_paper(
        &tc,
        &project_id,
        json!({
            "title": "Early in the text",
            "authors": ["Grace Hopper"],
            "year": 2023,
            "venue": "Proceedings of Compilers",
        }),
    );
    // The ledger order is deliberately the reverse of the text order.
    let draft_id = save_draft(&tc, &project_id, "Intro [P2] middle [P5] end");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": late, "marker": "[P5]", "key": "ada2024late" }),
    );
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": early, "marker": "[P2]", "key": "grace2023early" }),
    );

    let result = bibliography(&tc, &project_id, &draft_id);
    let entries = entries(&result);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["marker"], "[P2]");
    assert_eq!(entries[0]["paperId"].as_str(), Some(early.as_str()));
    assert_eq!(entries[1]["marker"], "[P5]");
    assert_eq!(entries[1]["paperId"].as_str(), Some(late.as_str()));
    // Entries are merged per paper, so no aliases are expected here.
    assert_eq!(entries[0]["aliases"], json!([]));
    assert_eq!(result["missingPapers"], json!([]));
}

#[test]
fn bibliography_falls_back_to_the_ledger_order() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography fallback");
    let draft_id = save_draft(&tc, &project_id, "No markers in this body.");
    ledger(
        &tc,
        &project_id,
        &draft_id,
        &[("[P1]", "cit-a"), ("[P2]", "cit-b"), ("[P3]", "cit-c")],
    );

    let entries = entries(&bibliography(&tc, &project_id, &draft_id));
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["marker"], "[P1]");
    assert_eq!(entries[1]["marker"], "[P2]");
    assert_eq!(entries[2]["marker"], "[P3]");
}

#[test]
fn bibliography_merges_duplicate_papers_into_aliases() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography aliases");
    let paper_id = import_paper(
        &tc,
        &project_id,
        json!({ "title": "One paper, two nodes", "authors": ["Ada Lovelace"] }),
    );
    let draft_id = save_draft(&tc, &project_id, "See [P1] and also [P3].");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P1]", "key": "ada2024" }),
    );
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P3]" }),
    );

    let entries = entries(&bibliography(&tc, &project_id, &draft_id));
    assert_eq!(entries.len(), 1, "one entry per paper");
    assert_eq!(entries[0]["marker"], "[P1]");
    assert_eq!(entries[0]["paperId"].as_str(), Some(paper_id.as_str()));
    assert_eq!(entries[0]["aliases"], json!(["[P3]"]));
}

#[test]
fn bibliography_renders_authors_venue_and_metadata() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography render");
    let paper_id = import_paper(
        &tc,
        &project_id,
        json!({
            "title": "Deep  learning\tnotes",
            "authors": ["Ada", "Bob", "Cyd", "Dee", "Eve", "Fay", "Gus", "Hal"],
            "year": 2024,
            "venue": "Nature   Physics",
            "doi": "10.1000/example",
            "url": " https://example.org/paper ",
        }),
    );
    let draft_id = save_draft(&tc, &project_id, "Ref [P1].");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P1]", "key": "ada2024deep" }),
    );

    let entries = entries(&bibliography(&tc, &project_id, &draft_id));
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry["authors"], "Ada, Bob, Cyd, Dee, Eve, Fay, et al.");
    assert_eq!(entry["title"], "Deep learning notes");
    assert_eq!(entry["venue"], "Nature Physics");
    assert_eq!(entry["year"], 2024);
    assert_eq!(entry["doi"], "10.1000/example");
    assert_eq!(entry["url"], "https://example.org/paper");
    assert_eq!(
        entry["text"],
        "Ada, Bob, Cyd, Dee, Eve, Fay, et al. Deep learning notes. Nature Physics, 2024."
    );
}

#[test]
fn bibliography_uses_the_paper_id_when_the_title_is_missing() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography missing title");
    let paper_id = import_paper(&tc, &project_id, json!({ "title": "Temporary title" }));
    update_papers_table(
        &tc,
        "UPDATE papers SET title = '' WHERE id = ?1",
        &[paper_id.as_str()],
    );
    let draft_id = save_draft(&tc, &project_id, "Ref [P1].");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P1]" }),
    );

    let result = bibliography(&tc, &project_id, &draft_id);
    let entries = entries(&result);
    assert_eq!(entries.len(), 1, "a missing title is still an entry");
    assert_eq!(entries[0]["title"].as_str(), Some(paper_id.as_str()));
    assert_eq!(entries[0]["text"], format!("{paper_id}."));
    assert_eq!(result["missingPapers"], json!([paper_id]));
}

#[test]
fn bibliography_skips_unknown_papers() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography unknown");
    let paper_id = import_paper(&tc, &project_id, json!({ "title": "Known paper" }));
    let draft_id = save_draft(&tc, &project_id, "See [P1] and [P8].");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P1]" }),
    );
    // Simulate the legacy rows a client may still carry: a node for a deleted paper.
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open the profile database");
    conn.execute(
        "INSERT INTO draft_citations \
         (id, project_id, draft_id, paper_id, marker, cited_key, prefix, suffix, locator, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, '', '', '', '', '2024-01-01T00:00:00Z')",
        rusqlite::params![
            "ghost-citation",
            project_id,
            draft_id,
            "paper-that-does-not-exist",
            "[P8]"
        ],
    )
    .expect("insert the ghost citation");
    drop(conn);

    let result = bibliography(&tc, &project_id, &draft_id);
    let entries = entries(&result);
    assert_eq!(entries.len(), 1, "unknown papers never render");
    assert_eq!(entries[0]["paperId"].as_str(), Some(paper_id.as_str()));
    assert_eq!(result["missingPapers"], json!([]));
}

#[test]
fn bibliography_renders_a_complete_latex_block() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography latex");
    let escaped = import_paper(
        &tc,
        &project_id,
        json!({
            "title": "A & B: 100% #1 _x_ {y}",
            "authors": ["Ada"],
            "venue": "Journal",
            "year": 2024,
        }),
    );
    let fallback = import_paper(
        &tc,
        &project_id,
        json!({ "title": "No key here", "authors": ["Bob"] }),
    );
    let draft_id = save_draft(&tc, &project_id, "[P1] [P2]");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": escaped, "marker": "[P1]", "key": "doe2024" }),
    );
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": fallback, "marker": "[P2]" }),
    );

    let result = bibliography(&tc, &project_id, &draft_id);
    let latex = result["latex"].as_str().expect("latex string");
    assert!(
        latex.starts_with("\\begin{thebibliography}{99}\n"),
        "{latex}"
    );
    assert!(latex
        .contains("\\bibitem{doe2024} Ada. A \\& B: 100\\% \\#1 \\_x\\_ \\{y\\}. Journal, 2024."));
    assert!(latex.contains(&format!("\\bibitem{{p{fallback}}} Bob. No key here.")));
    assert!(latex.ends_with("\\end{thebibliography}"), "{latex}");
    assert_eq!(
        latex.matches("\\bibitem{").count(),
        2,
        "one \\bibitem per entry"
    );
}

#[test]
fn bibliography_numbers_the_plain_text_lines() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography plain text");
    let draft_id = save_draft(&tc, &project_id, "[P1] [P2]");
    ledger(
        &tc,
        &project_id,
        &draft_id,
        &[("[P1]", "cit-a"), ("[P2]", "cit-b")],
    );

    let result = bibliography(&tc, &project_id, &draft_id);
    let plain = result["plainText"].as_str().expect("plain text");
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "{plain}");
    assert!(lines[0].starts_with("[1] "), "{plain}");
    assert!(lines[1].starts_with("[2] "), "{plain}");
    // The rendered entry text is the same as the structured field.
    let entries = entries(&result);
    assert_eq!(
        lines[0],
        format!("[1] {}", entries[0]["text"].as_str().unwrap())
    );
}

#[test]
fn bibliography_truncates_very_long_entries() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography caps");
    let paper_id = import_paper(&tc, &project_id, json!({ "title": "Short" }));
    let long_title = "x".repeat(2_400);
    update_papers_table(
        &tc,
        "UPDATE papers SET title = ?1 WHERE id = ?2",
        &[long_title.as_str(), paper_id.as_str()],
    );
    let draft_id = save_draft(&tc, &project_id, "[P1]");
    save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[P1]" }),
    );

    let entries = entries(&bibliography(&tc, &project_id, &draft_id));
    let text = entries[0]["text"].as_str().expect("entry text");
    assert_eq!(text.chars().count(), 2_000, "contract entry cap");
    assert!(text.ends_with('…'), "truncation marker");
}

#[test]
fn bibliography_requires_an_existing_draft() {
    let tc = TestCore::new();
    assert_eq!(
        tc.err(
            "drafts.bibliography",
            json!({ "projectId": "p1", "draftId": "d1" }),
        ),
        "not_found",
        "a missing profile has no drafts"
    );
    assert!(
        !tc.db_path().exists(),
        "the read must not create a database"
    );

    let project_id = create_project(&tc, "Bibliography missing draft");
    assert_eq!(
        tc.err(
            "drafts.bibliography",
            json!({ "projectId": project_id, "draftId": "no-such-draft" }),
        ),
        "not_found"
    );
}

#[test]
fn bibliography_requires_a_draft_id() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Bibliography params");
    assert_eq!(
        tc.err("drafts.bibliography", json!({ "projectId": project_id })),
        "invalid_params"
    );
}

// ---------------------------------------------------------------------------
// drafts.renumberCitations
// ---------------------------------------------------------------------------

#[test]
fn renumber_follows_first_appearance_order() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber order");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(
        &tc,
        &project_id,
        &draft_id,
        &[("[P7]", "cit-seven"), ("[P1]", "cit-one")],
    );

    let result = renumber(&tc, &project_id, &draft_id, "First [P7], then [P1].");
    assert_eq!(result["text"], "First [P1], then [P2].");
    assert_eq!(result["changed"], json!(true));
    assert_eq!(
        result["mapping"],
        json!([
            { "id": "cit-seven", "from": 7, "to": 1 },
            { "id": "cit-one", "from": 1, "to": 2 },
        ])
    );
    assert_eq!(result["orphans"], json!([]));
}

#[test]
fn renumber_leaves_fenced_code_untouched() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber fence");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(
        &tc,
        &project_id,
        &draft_id,
        &[("[P7]", "cit-seven"), ("[P1]", "cit-one")],
    );

    let source = "real [P7]\n```\ncode [P1]\n```\ntail [P1]\n";
    let result = renumber(&tc, &project_id, &draft_id, source);
    assert_eq!(
        result["text"],
        "real [P1]\n```\ncode [P1]\n```\ntail [P2]\n"
    );
    assert_eq!(result["changed"], json!(true));
}

#[test]
fn renumber_leaves_cite_commands_untouched() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber cite");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(&tc, &project_id, &draft_id, &[("[P7]", "cit-seven")]);

    let source = "as \\citep[see][p. 3]{[P1]} shows [P7]";
    let result = renumber(&tc, &project_id, &draft_id, source);
    assert_eq!(result["text"], "as \\citep[see][p. 3]{[P1]} shows [P1]");
    assert_eq!(result["changed"], json!(true));
    assert_eq!(
        result["orphans"],
        json!([]),
        "cite arguments are not markers"
    );
}

#[test]
fn renumber_leaves_markdown_links_untouched() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber links");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(&tc, &project_id, &draft_id, &[("[P7]", "cit-seven")]);

    let source = "a [P2](https://example.org) b [x]([P1]) c [P7]";
    let result = renumber(&tc, &project_id, &draft_id, source);
    assert_eq!(
        result["text"],
        "a [P2](https://example.org) b [x]([P1]) c [P1]"
    );
    assert_eq!(result["changed"], json!(true));
    assert_eq!(result["orphans"], json!([]), "link labels are not markers");
}

#[test]
fn renumber_reports_orphans_without_changing_the_text() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber orphans");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(&tc, &project_id, &draft_id, &[("[P1]", "cit-one")]);

    let result = renumber(&tc, &project_id, &draft_id, "[P1] and [P9]");
    assert_eq!(result["text"], "[P1] and [P9]");
    assert_eq!(result["changed"], json!(false));
    assert_eq!(result["orphans"], json!(["[P9]"]));
    assert_eq!(
        result["mapping"],
        json!([
            { "id": "cit-one", "from": 1, "to": 1 },
            { "id": "[P9]", "from": 9, "to": 9 },
        ])
    );
}

#[test]
fn renumber_without_a_database_treats_every_marker_as_an_orphan() {
    let tc = TestCore::new();
    let result = tc.ok(
        "drafts.renumberCitations",
        json!({ "projectId": "p1", "draftId": "d1", "text": "[P1] and [P2]" }),
    );
    assert_eq!(result["text"], "[P1] and [P2]");
    assert_eq!(result["changed"], json!(false));
    assert_eq!(result["orphans"], json!(["[P1]", "[P2]"]));
    assert_eq!(
        result["mapping"],
        json!([
            { "id": "[P1]", "from": 1, "to": 1 },
            { "id": "[P2]", "from": 2, "to": 2 },
        ])
    );
    assert!(
        !tc.db_path().exists(),
        "the rewrite must not create a database"
    );
}

#[test]
fn renumber_is_idempotent() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Renumber idempotent");
    let draft_id = save_draft(&tc, &project_id, "placeholder");
    ledger(
        &tc,
        &project_id,
        &draft_id,
        &[("[P2]", "cit-two"), ("[P1]", "cit-one")],
    );

    let once = renumber(&tc, &project_id, &draft_id, "b [P2] a [P1]");
    assert_eq!(once["text"], "b [P1] a [P2]");
    assert_eq!(once["changed"], json!(true));

    let twice = renumber(
        &tc,
        &project_id,
        &draft_id,
        once["text"].as_str().expect("text"),
    );
    assert_eq!(twice["text"], once["text"]);
    assert_eq!(twice["changed"], json!(false));
}

// ---------------------------------------------------------------------------
// papers.annotatedPdf: pages / includeNotes
// ---------------------------------------------------------------------------

#[test]
fn annotated_pdf_page_subset_keeps_the_requested_order() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Subset");
    let source = tc.dir().join("subset.pdf");
    write_fixture_pdf(&source, 4);
    let paper_id = import_pdf(&tc, &project_id, &source, "Subset paper");
    let attachment = attachment_path(&tc);
    let original = fs::read(&attachment).expect("read attachment");

    save_annotation(&tc, &project_id, &paper_id, highlight(1));
    save_annotation(&tc, &project_id, &paper_id, highlight(2));
    save_annotation(&tc, &project_id, &paper_id, ink(3));

    let result = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id, "pages": [3, 1] }),
    );
    assert_eq!(result["pages"], 2);
    // Only the annotations of pages 1 and 3 are rendered.
    assert_eq!(result["annotations"], 2);
    assert_eq!(result["includedPages"], json!([3, 1]));

    let exported = PathBuf::from(result["path"].as_str().expect("export path"));
    assert!(exported.ends_with(format!("exports/{paper_id}-annotated.pdf")));
    assert_eq!(
        fs::read(&attachment).expect("re-read attachment"),
        original,
        "the attachment is only ever read"
    );

    let document = Document::load(&exported).expect("reopen the copy");
    let pages = document.get_pages();
    assert_eq!(pages.len(), 2, "the copy keeps only the requested pages");
    assert!(
        page_text(&document, 1).contains("fixture page 3"),
        "page order"
    );
    assert!(
        page_text(&document, 2).contains("fixture page 1"),
        "page order"
    );
    // Annotation layers follow their source page through the remapping.
    assert!(last_content(&document, pages[&1]).contains(" RG"));
    assert!(last_content(&document, pages[&2]).contains(" rg"));
}

#[test]
fn annotated_pdf_full_export_still_leaves_included_pages_empty() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Full export");
    let source = tc.dir().join("full.pdf");
    write_fixture_pdf(&source, 2);
    let paper_id = import_pdf(&tc, &project_id, &source, "Full paper");
    let attachment = attachment_path(&tc);

    let copied = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    assert_eq!(copied["pages"], 2);
    assert_eq!(copied["annotations"], 0);
    assert_eq!(copied["includedPages"], json!([]));
    let exported = PathBuf::from(copied["path"].as_str().expect("export path"));
    assert_eq!(
        fs::read(&exported).expect("read export"),
        fs::read(&attachment).expect("read attachment")
    );

    save_annotation(&tc, &project_id, &paper_id, highlight(1));
    let annotated = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    assert_eq!(annotated["pages"], 2);
    assert_eq!(annotated["annotations"], 1);
    assert_eq!(
        annotated["includedPages"],
        json!([]),
        "a full export reports an empty page list"
    );
}

#[test]
fn annotated_pdf_can_copy_geometry_without_note_markers() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Notes");
    let source = tc.dir().join("notes.pdf");
    write_fixture_pdf(&source, 1);
    let paper_id = import_pdf(&tc, &project_id, &source, "Notes paper");
    let attachment = attachment_path(&tc);
    save_annotation(&tc, &project_id, &paper_id, note(1));

    let geometry_only = tc.ok(
        "papers.annotatedPdf",
        json!({
            "projectId": project_id,
            "paperId": paper_id,
            "includeNotes": false,
        }),
    );
    assert_eq!(geometry_only["annotations"], 0);
    assert_eq!(geometry_only["includedPages"], json!([]));
    let exported = PathBuf::from(geometry_only["path"].as_str().expect("export path"));
    assert_eq!(
        fs::read(&exported).expect("read export"),
        fs::read(&attachment).expect("read attachment"),
        "geometry-only export without geometry is a plain copy"
    );

    let with_notes = tc.ok(
        "papers.annotatedPdf",
        json!({
            "projectId": project_id,
            "paperId": paper_id,
            "includeNotes": true,
        }),
    );
    assert_eq!(with_notes["annotations"], 1);
    let document = Document::load(&exported).expect("reopen the copy");
    let pages = document.get_pages();
    assert!(last_content(&document, pages[&1]).contains("/SciArkGS"));
}

#[test]
fn annotated_pdf_rejects_an_empty_page_subset() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Empty subset");
    let source = tc.dir().join("empty-subset.pdf");
    write_fixture_pdf(&source, 2);
    let paper_id = import_pdf(&tc, &project_id, &source, "Empty subset paper");

    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": project_id, "paperId": paper_id, "pages": [] }),
        ),
        "invalid_params"
    );
}

#[test]
fn annotated_pdf_ignores_page_numbers_the_document_lacks() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Out of range");
    let source = tc.dir().join("out-of-range.pdf");
    write_fixture_pdf(&source, 2);
    let paper_id = import_pdf(&tc, &project_id, &source, "Out of range paper");

    // A subset that only names pages the document does not have cannot produce a copy.
    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": project_id, "paperId": paper_id, "pages": [9] }),
        ),
        "invalid_params"
    );

    let result = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id, "pages": [2, 9] }),
    );
    assert_eq!(result["pages"], 1);
    assert_eq!(result["includedPages"], json!([2]));
    let exported = PathBuf::from(result["path"].as_str().expect("export path"));
    let document = Document::load(&exported).expect("reopen the copy");
    assert!(page_text(&document, 1).contains("fixture page 2"));
}
