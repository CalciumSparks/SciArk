//! M3.3 contract: paper annotations, flattened annotated PDFs and citation nodes.
//!
//! The PDF fixtures are real documents built with `lopdf`, so `papers.annotatedPdf` is
//! exercised end to end: the exported copy is reopened and its appended content stream
//! and page-local `/ExtGState` are inspected.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::TestCore;
use lopdf::{Dictionary, Document, Object, Stream};
use serde_json::{json, Value};

fn create_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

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

/// Import one metadata-only paper (no PDF attachment) and return its id.
fn import_metadata_paper(tc: &TestCore, project_id: &str, title: &str) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project_id,
            "records": [{ "title": title, "authors": ["Ada"], "year": 2024 }],
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project_id }));
    listed["papers"][0]["id"]
        .as_str()
        .expect("paper id")
        .to_string()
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

fn annotations(tc: &TestCore, project_id: &str, paper_id: &str) -> Vec<Value> {
    let result = tc.ok(
        "papers.annotations",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    result["annotations"]
        .as_array()
        .expect("annotations array")
        .clone()
}

fn save_draft(tc: &TestCore, project_id: &str, title: &str) -> String {
    let result = tc.ok(
        "drafts.save",
        json!({
            "projectId": project_id,
            "draft": { "title": title, "sections": [] },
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

fn citations(tc: &TestCore, project_id: &str, draft_id: &str) -> Vec<Value> {
    let result = tc.ok(
        "drafts.citations",
        json!({ "projectId": project_id, "draftId": draft_id }),
    );
    result["citations"]
        .as_array()
        .expect("citations array")
        .clone()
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

#[test]
fn annotations_are_empty_without_a_database() {
    let tc = TestCore::new();
    let result = tc.ok(
        "papers.annotations",
        json!({ "projectId": "p1", "paperId": "paper-1" }),
    );
    assert_eq!(result["annotations"], json!([]));
    // A pure read must not migrate a legacy profile.
    assert!(!tc.db_path().exists(), "listing must not create a database");
}

#[test]
fn save_and_list_annotations_normalizes_the_record() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Annotations");
    let paper_id = import_metadata_paper(&tc, &project_id, "Annotated paper");

    let saved = save_annotation(&tc, &project_id, &paper_id, highlight(1));
    let annotation = &saved["annotation"];
    assert_eq!(annotation["paperId"], paper_id);
    assert_eq!(annotation["page"], 1);
    assert_eq!(annotation["kind"], "highlight");
    assert_eq!(annotation["color"], "#ffd400");
    assert_eq!(annotation["opacity"].as_f64(), Some(0.4));
    assert_eq!(
        annotation["rect"],
        json!({ "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.05 })
    );
    // `quads` omitted means "the rect itself".
    assert_eq!(
        annotation["quads"],
        json!([{ "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.05 }])
    );
    assert_eq!(annotation["points"], json!([]));
    assert_eq!(annotation["note"], "");
    assert!(!annotation["id"].as_str().expect("id").is_empty());
    let created = annotation["createdAt"].as_str().expect("createdAt");
    assert_eq!(created, annotation["updatedAt"]);
    assert_eq!(saved["annotations"].as_array().expect("list").len(), 1);

    let listed = annotations(&tc, &project_id, &paper_id);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["id"], annotation["id"]);
}

#[test]
fn saving_an_annotation_again_upserts_it_and_keeps_created_at() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Upsert");
    let paper_id = import_metadata_paper(&tc, &project_id, "Upsert paper");

    let first = save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "id": "ann-1",
            "page": 1,
            "kind": "note",
            "rect": { "x": 0.2, "y": 0.2, "w": 0.05, "h": 0.05 },
            "note": "  first  ",
        }),
    );
    assert_eq!(first["annotation"]["note"], "first");
    let created = first["annotation"]["createdAt"]
        .as_str()
        .expect("createdAt")
        .to_string();

    let second = save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "id": "ann-1",
            "page": 2,
            "kind": "rect",
            "rect": { "x": 0.3, "y": 0.3, "w": 0.1, "h": 0.1 },
            "note": "second",
        }),
    );
    assert_eq!(second["annotation"]["page"], 2);
    assert_eq!(second["annotation"]["kind"], "rect");
    assert_eq!(second["annotation"]["note"], "second");
    assert_eq!(second["annotation"]["createdAt"], created);
    assert_eq!(second["annotations"].as_array().expect("list").len(), 1);
}

#[test]
fn annotations_require_a_page_and_a_kind() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Required");
    let paper_id = import_metadata_paper(&tc, &project_id, "Required paper");

    let no_page =
        json!({ "kind": "highlight", "rect": { "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1 } });
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "annotation": no_page }),
        ),
        "invalid_params"
    );

    let no_kind = json!({ "page": 1, "rect": { "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1 } });
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "annotation": no_kind }),
        ),
        "invalid_params"
    );

    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id }),
        ),
        "invalid_params"
    );
}

#[test]
fn annotations_reject_unknown_kinds_and_bad_colors() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Kinds");
    let paper_id = import_metadata_paper(&tc, &project_id, "Kinds paper");

    let mut unknown_kind = highlight(1);
    unknown_kind["kind"] = json!("squiggle");
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "annotation": unknown_kind }),
        ),
        "invalid_params"
    );

    let mut bad_color = highlight(1);
    bad_color["color"] = json!("yellow");
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "annotation": bad_color }),
        ),
        "invalid_params"
    );

    assert!(annotations(&tc, &project_id, &paper_id).is_empty());
}

#[test]
fn rect_kinds_require_a_rect_but_ink_does_not() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Geometry");
    let paper_id = import_metadata_paper(&tc, &project_id, "Geometry paper");

    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({
                "projectId": project_id,
                "paperId": paper_id,
                "annotation": { "page": 1, "kind": "highlight" },
            }),
        ),
        "invalid_params"
    );

    let ink = save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "page": 1,
            "kind": "ink",
            "color": "#d62728",
            "points": [{ "x": 0.1, "y": 0.1 }, { "x": 0.2, "y": 0.2 }],
        }),
    );
    assert_eq!(ink["annotation"]["rect"], Value::Null);
    assert_eq!(
        ink["annotation"]["points"],
        json!([{ "x": 0.1, "y": 0.1 }, { "x": 0.2, "y": 0.2 }])
    );
}

#[test]
fn ink_requires_between_two_and_four_thousand_points() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Ink");
    let paper_id = import_metadata_paper(&tc, &project_id, "Ink paper");

    for points in [
        json!([]),
        json!([{ "x": 0.1, "y": 0.1 }]),
        json!([
            { "x": 0.1, "y": 0.1 },
            { "x": 1.5, "y": 0.2 }
        ]),
    ] {
        assert_eq!(
            tc.err(
                "papers.saveAnnotation",
                json!({
                    "projectId": project_id,
                    "paperId": paper_id,
                    "annotation": { "page": 1, "kind": "ink", "points": points },
                }),
            ),
            "invalid_params"
        );
    }

    // The upper bound is part of the contract too.
    let too_many = json!((0..4001)
        .map(|_| json!({ "x": 0.1, "y": 0.1 }))
        .collect::<Vec<_>>());
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({
                "projectId": project_id,
                "paperId": paper_id,
                "annotation": { "page": 1, "kind": "ink", "points": too_many },
            }),
        ),
        "invalid_params"
    );
}

#[test]
fn opacity_and_stroke_width_are_clamped() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Clamp");
    let paper_id = import_metadata_paper(&tc, &project_id, "Clamp paper");

    let high = save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "page": 1,
            "kind": "rect",
            "opacity": 5.0,
            "strokeWidth": 1.0,
            "rect": { "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1 },
        }),
    );
    assert_eq!(high["annotation"]["opacity"].as_f64(), Some(1.0));
    assert_eq!(high["annotation"]["strokeWidth"].as_f64(), Some(0.02));

    let low = save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "page": 1,
            "kind": "rect",
            "opacity": -3.0,
            "strokeWidth": 0.0,
            "rect": { "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1 },
        }),
    );
    assert_eq!(low["annotation"]["opacity"].as_f64(), Some(0.05));
    assert_eq!(low["annotation"]["strokeWidth"].as_f64(), Some(0.0005));
}

#[test]
fn geometry_must_stay_inside_the_page_box() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Boxes");
    let paper_id = import_metadata_paper(&tc, &project_id, "Boxes paper");

    for rect in [
        json!({ "x": 1.5, "y": 0.1, "w": 0.1, "h": 0.1 }),
        json!({ "x": 0.1, "y": -0.1, "w": 0.1, "h": 0.1 }),
        json!({ "x": 0.1, "y": 0.1, "w": 0.0, "h": 0.1 }),
        json!({ "x": 0.9, "y": 0.1, "w": 0.2, "h": 0.1 }),
    ] {
        assert_eq!(
            tc.err(
                "papers.saveAnnotation",
                json!({
                    "projectId": project_id,
                    "paperId": paper_id,
                    "annotation": { "page": 1, "kind": "rect", "rect": rect },
                }),
            ),
            "invalid_params"
        );
    }
}

#[test]
fn annotations_require_a_known_project_and_paper() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Ownership");
    let paper_id = import_metadata_paper(&tc, &project_id, "Ownership paper");

    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({
                "projectId": "no-such-project",
                "paperId": paper_id,
                "annotation": highlight(1),
            }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.saveAnnotation",
            json!({
                "projectId": project_id,
                "paperId": "no-such-paper",
                "annotation": highlight(1),
            }),
        ),
        "not_found"
    );
    // Reading stays tolerant: an unknown paper still answers with an empty list.
    let unknown = tc.ok(
        "papers.annotations",
        json!({ "projectId": project_id, "paperId": "no-such-paper" }),
    );
    assert_eq!(unknown["annotations"], json!([]));
}

#[test]
fn deleting_an_annotation_is_idempotent() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Delete");
    let paper_id = import_metadata_paper(&tc, &project_id, "Delete paper");

    let unknown = tc.ok(
        "papers.deleteAnnotation",
        json!({ "projectId": project_id, "paperId": paper_id, "id": "nope" }),
    );
    assert_eq!(unknown["deleted"], false);
    assert_eq!(unknown["annotations"], json!([]));

    save_annotation(&tc, &project_id, &paper_id, highlight(1));
    let deleted = tc.ok(
        "papers.deleteAnnotation",
        json!({ "projectId": project_id, "paperId": paper_id, "id": "missing" }),
    );
    assert_eq!(deleted["deleted"], false);

    let listed = annotations(&tc, &project_id, &paper_id);
    let id = listed[0]["id"].as_str().expect("annotation id").to_string();
    let removed = tc.ok(
        "papers.deleteAnnotation",
        json!({ "projectId": project_id, "paperId": paper_id, "id": id }),
    );
    assert_eq!(removed["deleted"], true);
    assert_eq!(removed["annotations"], json!([]));
    assert!(annotations(&tc, &project_id, &paper_id).is_empty());
}

#[test]
fn annotated_pdf_writes_a_copy_into_the_project_exports_folder() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Flatten");
    let source = tc.dir().join("flatten.pdf");
    write_fixture_pdf(&source, 2);
    let paper_id = import_pdf(&tc, &project_id, &source, "Flatten paper");

    let attachment = attachment_path(&tc);
    let original = fs::read(&attachment).expect("read attachment");

    save_annotation(&tc, &project_id, &paper_id, highlight(1));
    save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "page": 2,
            "kind": "ink",
            "color": "#1f77b4",
            "strokeWidth": 0.004,
            "points": [
                { "x": 0.1, "y": 0.1 },
                { "x": 0.2, "y": 0.15 },
                { "x": 0.3, "y": 0.12 }
            ],
        }),
    );
    // A page the document does not have is skipped, not an error.
    save_annotation(
        &tc,
        &project_id,
        &paper_id,
        json!({
            "page": 9,
            "kind": "rect",
            "rect": { "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1 },
        }),
    );

    let result = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    assert_eq!(result["pages"], 2);
    assert_eq!(result["annotations"], 2);

    let exported = PathBuf::from(result["path"].as_str().expect("export path"));
    assert!(exported.is_absolute(), "{exported:?}");
    assert!(exported.is_file(), "{exported:?}");
    assert!(
        exported.ends_with(format!("exports/{paper_id}-annotated.pdf")),
        "{exported:?}"
    );
    // The original attachment is only ever read.
    assert_eq!(fs::read(&attachment).expect("re-read attachment"), original);

    let document = Document::load(&exported).expect("reopen the annotated copy");
    let pages = document.get_pages();
    assert_eq!(pages.len(), 2);
    let highlight_content = last_content(&document, pages[&1]);
    assert!(
        highlight_content.contains("/SciArkGS"),
        "{highlight_content}"
    );
    assert!(highlight_content.contains(" rg"), "{highlight_content}");
    assert!(highlight_content.contains(" re"), "{highlight_content}");
    assert!(highlight_content.contains("\nf\n"), "{highlight_content}");

    let ink_content = last_content(&document, pages[&2]);
    assert!(ink_content.contains(" RG"), "{ink_content}");
    assert!(ink_content.contains(" w"), "{ink_content}");
    assert!(ink_content.contains(" l"), "{ink_content}");
    assert!(ink_content.contains("\nS\n"), "{ink_content}");

    // Normalized points are mapped into the *user* space of a 612x792 page: the y axis
    // flips, so an ink stroke at normalized y = 0.10..0.15 lands in the upper half.
    let mut upper_half = 0;
    for line in ink_content.lines() {
        if !(line.ends_with(" m") || line.ends_with(" l")) {
            continue;
        }
        let mut parts = line.split_whitespace();
        let x: f64 = parts
            .next()
            .expect("x coordinate")
            .parse()
            .expect("x is a number");
        let y: f64 = parts
            .next()
            .expect("y coordinate")
            .parse()
            .expect("y is a number");
        assert!(
            (0.0..=612.0).contains(&x),
            "x stays inside the page: {line}"
        );
        assert!(
            (0.0..=792.0).contains(&y),
            "y stays inside the page: {line}"
        );
        if y > 396.0 {
            upper_half += 1;
        }
    }
    assert_eq!(upper_half, 3, "every ink point flips into the upper half");

    // The translucency lives in a page-local `/ExtGState`, so other pages stay untouched.
    let page = document.get_dictionary(pages[&1]).expect("page dictionary");
    let resources = page
        .get_deref(b"Resources", &document)
        .expect("page resources")
        .as_dict()
        .expect("resources dictionary");
    let states = resources
        .get(b"ExtGState")
        .expect("extgstate")
        .as_dict()
        .expect("extgstate dictionary");
    assert!(states.has(b"SciArkGS0"), "the highlight state is missing");
}

/// Content of the last content stream of one page (the appended annotation layer).
fn last_content(document: &Document, page_id: lopdf::ObjectId) -> String {
    let streams = document.get_page_contents(page_id);
    let last = *streams.last().expect("the copy has content streams");
    let stream = document
        .get_object(last)
        .expect("stream object")
        .as_stream()
        .expect("content stream");
    // `get_plain_content` also handles the unfiltered streams written here.
    let bytes = stream.get_plain_content().expect("read content");
    String::from_utf8(bytes).expect("content is utf-8")
}

#[test]
fn annotated_pdf_without_annotations_copies_the_original() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Copy");
    let source = tc.dir().join("copy.pdf");
    write_fixture_pdf(&source, 1);
    let paper_id = import_pdf(&tc, &project_id, &source, "Copy paper");
    let attachment = attachment_path(&tc);

    let result = tc.ok(
        "papers.annotatedPdf",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    assert_eq!(result["pages"], 1);
    assert_eq!(result["annotations"], 0);
    let exported = PathBuf::from(result["path"].as_str().expect("export path"));
    assert_eq!(
        fs::read(&exported).expect("read export"),
        fs::read(&attachment).expect("read attachment")
    );
}

#[test]
fn annotated_pdf_requires_a_stored_pdf_and_a_known_paper() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Missing");
    let paper_id = import_metadata_paper(&tc, &project_id, "No PDF");

    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": project_id, "paperId": paper_id }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": project_id, "paperId": "no-such-paper" }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.annotatedPdf",
            json!({ "projectId": "no-such-project", "paperId": paper_id }),
        ),
        "not_found"
    );
}

#[test]
fn citations_are_empty_without_a_database() {
    let tc = TestCore::new();
    let result = tc.ok(
        "drafts.citations",
        json!({ "projectId": "p1", "draftId": "draft-1" }),
    );
    assert_eq!(result["citations"], json!([]));
    assert!(!tc.db_path().exists(), "listing must not create a database");
}

#[test]
fn citation_marker_defaults_to_the_paper_position() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Citations");
    let draft_id = save_draft(&tc, &project_id, "Cited draft");
    let first = import_metadata_paper(&tc, &project_id, "First paper");
    let second = import_metadata_paper(&tc, &project_id, "Second paper");

    // The marker must match the position `papers.list` shows for that paper.
    let listed = tc.ok("papers.list", json!({ "projectId": project_id }));
    let papers = listed["papers"].as_array().expect("papers array");
    let position = |id: &str| -> i64 {
        papers
            .iter()
            .position(|paper| paper["id"] == json!(id))
            .expect("paper is listed") as i64
            + 1
    };

    let saved = save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": first, "key": "ada2024first" }),
    );
    assert_eq!(
        saved["citation"]["marker"],
        format!("[P{}]", position(&first))
    );
    assert_eq!(saved["citation"]["key"], "ada2024first");

    let explicit = save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": second, "marker": " [2] ", "locator": " p. 12 " }),
    );
    assert_eq!(explicit["citation"]["marker"], "[2]");
    assert_eq!(explicit["citation"]["locator"], "p. 12");
    assert_eq!(explicit["citations"].as_array().expect("list").len(), 2);
}

#[test]
fn citations_require_a_known_paper_and_draft() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Citation checks");
    let draft_id = save_draft(&tc, &project_id, "Draft");
    let paper_id = import_metadata_paper(&tc, &project_id, "Known paper");

    assert_eq!(
        tc.err(
            "drafts.saveCitation",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "citation": { "paperId": "no-such-paper" },
            }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.saveCitation",
            json!({
                "projectId": project_id,
                "draftId": "no-such-draft",
                "citation": { "paperId": paper_id },
            }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "drafts.saveCitation",
            json!({ "projectId": project_id, "draftId": draft_id }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "drafts.saveCitation",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "citation": {},
            }),
        ),
        "invalid_params"
    );
}

#[test]
fn citations_are_isolated_per_draft() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Isolation");
    let first_draft = save_draft(&tc, &project_id, "First");
    let second_draft = save_draft(&tc, &project_id, "Second");
    let paper_id = import_metadata_paper(&tc, &project_id, "Shared paper");

    save_citation(
        &tc,
        &project_id,
        &first_draft,
        json!({ "paperId": paper_id }),
    );
    assert_eq!(citations(&tc, &project_id, &first_draft).len(), 1);
    assert!(citations(&tc, &project_id, &second_draft).is_empty());
}

#[test]
fn deleting_a_citation_is_idempotent() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "Citation delete");
    let draft_id = save_draft(&tc, &project_id, "Draft");
    let paper_id = import_metadata_paper(&tc, &project_id, "Cited paper");

    let unknown = tc.ok(
        "drafts.deleteCitation",
        json!({ "projectId": project_id, "draftId": draft_id, "id": "nope" }),
    );
    assert_eq!(unknown["deleted"], false);
    assert_eq!(unknown["citations"], json!([]));

    let saved = save_citation(
        &tc,
        &project_id,
        &draft_id,
        json!({ "paperId": paper_id, "marker": "[1]" }),
    );
    let id = saved["citation"]["id"]
        .as_str()
        .expect("citation id")
        .to_string();
    let removed = tc.ok(
        "drafts.deleteCitation",
        json!({ "projectId": project_id, "draftId": draft_id, "id": id }),
    );
    assert_eq!(removed["deleted"], true);
    assert_eq!(removed["citations"], json!([]));
    assert!(citations(&tc, &project_id, &draft_id).is_empty());
}
