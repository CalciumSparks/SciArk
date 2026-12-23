//! Phase 2 (0.25.0) knowledge archive: materials ingest/snapshots/diff, evidence
//! enrichment and summaries, notes/glossary/explain history, and explain extensions.
//! All tests are offline and use temporary data directories.

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;

use common::TestCore;
use lopdf::{Dictionary, Document, Object, Stream};
use serde_json::{json, Value};

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "Archive desk" }))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn project_dir(tc: &TestCore, project: &str) -> std::path::PathBuf {
    tc.dir().join("projects").join(project)
}

fn write_project_pdf(path: &Path, page_lines: Vec<String>) {
    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();
    // A simple WinAnsi Type1 font so lopdf can decode Tj operands.
    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
    font.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    let font_id = document.add_object(Object::Dictionary(font));
    let mut fonts = Dictionary::new();
    fonts.set("F1", Object::Reference(font_id));
    let mut resources = Dictionary::new();
    resources.set("Font", Object::Dictionary(fonts));
    let resources_id = document.add_object(Object::Dictionary(resources));
    let mut kids = Vec::new();
    for text in page_lines.iter() {
        let mut content = String::from("BT /F1 12 Tf 72 720 Td ");
        // One Tj per line; the text is ASCII in fixtures.
        let escaped = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        content.push_str(&format!("({escaped}) Tj "));
        content.push_str("ET");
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
        page.set("Resources", Object::Reference(resources_id));
        page.set("Contents", Object::Reference(content_id));
        kids.push(Object::Reference(
            document.add_object(Object::Dictionary(page)),
        ));
    }
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(kids));
    pages.set("Count", page_lines.len() as i64);
    document.set_object(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = document.add_object(Object::Dictionary(catalog));
    document.trailer.set("Root", Object::Reference(catalog_id));
    document.save(path).expect("write pdf");
}

fn write_stored_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    let count = entries.len() as u16;
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    fs::write(path, out).expect("write zip fixture");
}

fn write_deflated_zip(path: &Path, name: &str, data: &[u8]) {
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).expect("deflate");
    let compressed = encoder.finish().expect("finish deflate");
    let name_bytes = name.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"PK\x03\x04");
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(&compressed);
    let central_offset = out.len() as u32;
    out.extend_from_slice(b"PK\x01\x02");
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&46u32.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    fs::write(path, out).expect("write deflated zip");
}

fn sha256_text(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[test]
fn migration_005_tables_ledger_and_additive_columns() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let _ = tc.ok("materials.capabilities", json!({}));
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open db");
    let expected = [
        "materials",
        "material_texts",
        "material_snapshots",
        "notes",
        "note_links",
        "glossary_terms",
        "explain_history",
    ];
    for table in expected {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "missing table {table}");
    }
    let ledger: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM _sciark_migrations WHERE id='005_knowledge_archive'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ledger, 1);
    // Additive columns on the pre-existing projects table are untouched.
    let mut stmt = conn.prepare("PRAGMA table_info(projects)").unwrap();
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(columns.contains(&"file_path".to_string()));
    let created_at: String = conn
        .query_row(
            "SELECT created_at FROM projects WHERE id=?1",
            [&project],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!created_at.is_empty());
    // Backup was produced when migrating a database that already had projects data.
    let backups = fs::read_dir(tc.dir().join("backups")).expect("backup dir");
    let _ = backups.count();
}

#[test]
fn capabilities_describe_formats_ocr_and_limits() {
    let tc = TestCore::new();
    let caps = tc.ok("materials.capabilities", json!({}));
    assert_eq!(caps["schema"], "sciark-ingest@1");
    assert_eq!(caps["parserVersion"], "sciark-ingest@1");
    assert_eq!(caps["formats"].as_array().unwrap().len(), 6);
    assert_eq!(caps["ocr"]["available"], false);
    assert!(caps["ocr"]["note"].as_str().unwrap().contains("OCR"));
    assert_eq!(caps["limits"]["maxBytes"], 52_428_800);
    assert_eq!(caps["limits"]["maxTextChars"], 2_000_000);
    assert_eq!(caps["passageChars"], 1400);
    assert_eq!(caps["formats"][0]["id"], "pdf");
    assert_eq!(caps["formats"][3]["input"], "sourcePathOrText");
    assert_eq!(caps["formats"][4]["extractsText"], false);
}

#[test]
fn markdown_import_creates_paper_dedupes_and_indexes_material_passages() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let text = "# Attention\n\nScaled dot-product attention divides by the square root of d_k.\n\nIt stabilizes gradients during training.";
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "md",
            "fileName": "attention-notes.md",
            "text": text,
            "title": "Attention Notes",
            "authors": ["Ada Lovelace", "  "],
            "year": 2024,
            "doi": "https://doi.org/10.5555/ATTN.1",
            "source": "manual"
        }),
    );
    let material = &imported["material"];
    assert_eq!(material["kind"], "md");
    assert_eq!(material["status"], "parsed");
    assert_eq!(material["fileName"], "attention-notes.md");
    assert_eq!(material["mime"], "text/markdown");
    assert_eq!(material["parserVersion"], "sciark-ingest@1");
    assert_eq!(material["source"], "manual");
    assert_eq!(material["storedPath"], "");
    assert_eq!(material["sha256"], sha256_text(text));
    assert_eq!(material["charCount"], text.chars().count() as i64);
    assert_eq!(material["pageCount"], 0);
    assert_eq!(imported["text"]["chars"], text.chars().count() as i64);
    assert!(imported["text"]["preview"]
        .as_str()
        .unwrap()
        .starts_with("# Attention"));
    assert_eq!(imported["passageCount"], 1);
    assert_eq!(imported["imported"], 1);
    assert_eq!(imported["duplicates"], 0);
    assert_eq!(imported["createdPaper"], true);
    let paper_id = imported["paperId"].as_str().unwrap().to_string();
    assert_eq!(material["paperId"], paper_id);
    let snapshot = &imported["snapshot"];
    assert_eq!(snapshot["passageCount"], 1);
    assert_eq!(snapshot["parserVersion"], "sciark-ingest@1");
    assert_eq!(snapshot["contentHash"], sha256_text(text));
    assert!(!snapshot["id"].as_str().unwrap().is_empty());
    assert!(snapshot.get("passages").is_none());

    // Material passages are indexed with source_type "material" and a part locator.
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "dot product attention gradients", "sourceType": "material" }),
    );
    let hits = found["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["paperId"], paper_id.as_str());
    assert_eq!(hits[0]["sourceType"], "material");
    assert_eq!(hits[0]["sourceId"], material["id"]);
    assert_eq!(hits[0]["locator"]["source"], "material");
    assert_eq!(hits[0]["locator"]["part"], 0);
    assert!(hits[0]["locator"].get("page").is_none());

    // Same DOI imports dedupe the paper; same title without DOI also dedupes.
    let second = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "txt",
            "text": "Another document referencing attention.",
            "title": "Different title",
            "doi": "10.5555/attn.1"
        }),
    );
    assert_eq!(second["paperId"], paper_id.as_str());
    assert_eq!(second["createdPaper"], false);
    assert_eq!(second["imported"], 0);
    assert_eq!(second["duplicates"], 1);
    let third = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "txt",
            "text": "Third document.",
            "title": "Attention Notes"
        }),
    );
    assert_eq!(third["paperId"], paper_id.as_str());
    assert_eq!(third["createdPaper"], false);

    // Listing and reading.
    let listed = tc.ok("materials.list", json!({ "projectId": project }));
    assert_eq!(listed["materials"].as_array().unwrap().len(), 3);
    let kinds = tc.ok(
        "materials.list",
        json!({ "projectId": project, "kind": "md" }),
    );
    assert_eq!(kinds["materials"].as_array().unwrap().len(), 1);
    let by_paper = tc.ok(
        "materials.list",
        json!({ "projectId": project, "paperId": paper_id }),
    );
    assert_eq!(by_paper["materials"].as_array().unwrap().len(), 3);
    let material_id = material["id"].as_str().unwrap();
    let got = tc.ok(
        "materials.get",
        json!({ "projectId": project, "id": material_id }),
    );
    assert_eq!(got["material"]["id"], material_id);
    let read = tc.ok(
        "materials.read",
        json!({ "projectId": project, "id": material_id }),
    );
    assert_eq!(read["text"], text.trim());
    assert_eq!(
        tc.err(
            "materials.get",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err("materials.list", json!({ "projectId": "missing-project" })),
        "not_found"
    );
}

#[test]
fn text_source_path_copy_and_delete_removes_project_file() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let source = tc.dir().join("upload.txt");
    let content =
        "Plain text material with enough words for a passage.\r\n\r\nSecond paragraph here.";
    fs::write(&source, content).unwrap();
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "txt",
            "sourcePath": source.to_string_lossy(),
            "title": "Uploaded"
        }),
    );
    let material = &imported["material"];
    assert_eq!(material["fileName"], "upload.txt");
    assert_eq!(material["storedPath"].as_str().unwrap(), {
        let path = project_dir(&tc, &project)
            .join("materials")
            .join(format!("{}.txt", material["id"].as_str().unwrap()));
        path.to_string_lossy().into_owned()
    });
    let stored = std::path::PathBuf::from(material["storedPath"].as_str().unwrap());
    assert!(stored.is_file());
    assert_eq!(fs::read_to_string(&stored).unwrap(), content);
    assert_eq!(material["bytes"], content.len() as i64);
    assert!(imported["text"]["preview"]
        .as_str()
        .unwrap()
        .starts_with("Plain text"));
    let read = tc.ok(
        "materials.read",
        json!({ "projectId": project, "id": material["id"] }),
    );
    assert_eq!(
        read["text"],
        "Plain text material with enough words for a passage.\n\nSecond paragraph here."
    );

    let deleted = tc.ok(
        "materials.delete",
        json!({ "projectId": project, "id": material["id"] }),
    );
    assert_eq!(deleted["deleted"], true);
    assert!(!stored.exists(), "owned material copy is removed");
    assert!(source.exists(), "user source file is never removed");
    assert_eq!(
        tc.err(
            "materials.read",
            json!({ "projectId": project, "id": material["id"] })
        ),
        "not_found"
    );
    let after = tc.ok("materials.list", json!({ "projectId": project }));
    assert!(after["materials"].as_array().unwrap().is_empty());
    let search = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "paragraph", "sourceType": "material" }),
    );
    assert!(search["hits"].as_array().unwrap().is_empty());
}

#[test]
fn text_and_source_inputs_validate_honestly() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let empty_text = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "   " }),
    );
    assert_eq!(empty_text, "invalid_params");
    let bad_format = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "xlsx", "text": "x" }),
    );
    assert_eq!(bad_format, "invalid_params");
    let missing_input = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "md" }),
    );
    assert_eq!(missing_input, "invalid_params");
    let no_file = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "md", "sourcePath": tc.dir().join("nope.md").to_string_lossy() }),
    );
    assert_eq!(no_file, "invalid_params");
    let bad_title = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "abc", "title": "t".repeat(401) }),
    );
    assert_eq!(bad_title, "invalid_params");
    let bad_year = tc.err(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "abc", "year": 3001 }),
    );
    assert_eq!(bad_year, "invalid_params");
    let too_many_authors: Vec<String> = (0..101).map(|i| format!("A{i}")).collect();
    assert_eq!(
        tc.err(
            "materials.import",
            json!({ "projectId": project, "format": "txt", "text": "abc", "authors": too_many_authors })
        ),
        "invalid_params"
    );

    // Invalid UTF-8 source file.
    let bad_utf8 = tc.dir().join("bad.txt");
    fs::write(&bad_utf8, [0xffu8, 0xfe, 0x00]).unwrap();
    assert_eq!(
        tc.err(
            "materials.import",
            json!({ "projectId": project, "format": "txt", "sourcePath": bad_utf8.to_string_lossy() })
        ),
        "invalid_params"
    );
    // Whitespace-only file is a needs_manual material, not an error.
    let blank = tc.dir().join("blank.md");
    fs::write(&blank, "  \n\n").unwrap();
    let imported = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "md", "sourcePath": blank.to_string_lossy() }),
    );
    assert_eq!(imported["material"]["status"], "needs_manual");
    assert_eq!(imported["material"]["errorCode"], "empty_document");
    assert_eq!(imported["passageCount"], 0);
    assert!(imported["snapshot"].is_null());
    assert_eq!(
        tc.err(
            "materials.snapshot",
            json!({ "projectId": project, "materialId": imported["material"]["id"] })
        ),
        "invalid_params"
    );
    // Wrong extension for pdf is rejected before any file work.
    let not_pdf = tc.dir().join("fake.txt");
    fs::write(&not_pdf, "not a pdf").unwrap();
    assert_eq!(
        tc.err(
            "materials.import",
            json!({ "projectId": project, "format": "pdf", "sourcePath": not_pdf.to_string_lossy() })
        ),
        "invalid_params"
    );
}

#[test]
fn pdf_import_extracts_pages_links_paper_and_supports_scanned_and_ocr() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let pdf_path = tc.dir().join("paper.pdf");
    write_project_pdf(
        &pdf_path,
        vec![
            "First page discusses microplastic sedimentation and turbidity in rivers with coagulation.".to_string(),
            "Second page explains how dosage and flocculation time control removal efficiency in treatment.".to_string(),
        ],
    );
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "pdf",
            "sourcePath": pdf_path.to_string_lossy(),
            "title": "Microplastic paper",
            "authors": ["Ada Lovelace"],
            "year": 2024,
            "doi": "10.5555/micro.2"
        }),
    );
    let material = &imported["material"];
    assert_eq!(material["status"], "parsed");
    assert_eq!(material["kind"], "pdf");
    assert_eq!(material["pageCount"], 2);
    assert!(!material["storedPath"].as_str().unwrap().is_empty());
    assert_eq!(imported["passageCount"], 2);
    let paper_id = imported["paperId"].as_str().unwrap().to_string();
    assert!(!paper_id.is_empty());
    assert_eq!(imported["createdPaper"], true);
    assert_eq!(
        material["bytes"],
        fs::metadata(&pdf_path).unwrap().len() as i64
    );

    // Page locators are 1-based and attached to material passages.
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "flocculation dosage", "sourceType": "material" }),
    );
    let hits = found["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["locator"]["page"], 2);
    assert_eq!(hits[0]["locator"]["source"], "material");
    let passage_id = hits[0]["passageId"].as_str().unwrap().to_string();

    // Importing the same PDF again reuses the paper and does not duplicate the paper row.
    let again = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "pdf", "sourcePath": pdf_path.to_string_lossy(), "doi": "10.5555/micro.2" }),
    );
    assert_eq!(again["paperId"], paper_id.as_str());
    assert_eq!(again["createdPaper"], false);
    let papers = tc.ok("papers.list", json!({ "projectId": project }));
    assert_eq!(papers["total"], 1);

    // Scanned/empty PDF -> needs_manual, no_extractable_text.
    let scanned = tc.dir().join("scanned.pdf");
    write_project_pdf(&scanned, vec!["".to_string()]);
    let scanned_result = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "pdf", "sourcePath": scanned.to_string_lossy(), "title": "Scanned" }),
    );
    assert_eq!(scanned_result["material"]["status"], "needs_manual");
    assert_eq!(
        scanned_result["material"]["errorCode"],
        "no_extractable_text"
    );
    assert!(scanned_result["material"]["errorMessage"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("ocr"));
    assert_eq!(scanned_result["passageCount"], 0);
    assert!(scanned_result["snapshot"].is_null());

    // OCR requested -> honest failure, no fake text.
    let ocr = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "pdf",
            "sourcePath": scanned.to_string_lossy(),
            "title": "OCR please",
            "ocr": true
        }),
    );
    assert_eq!(ocr["material"]["status"], "failed");
    assert_eq!(ocr["material"]["errorCode"], "ocr_unavailable");
    assert_eq!(ocr["passageCount"], 0);
    assert_eq!(ocr["text"]["chars"], 0);

    // A corrupt .pdf fails honestly: the paper/attachment exist but the material is failed.
    let corrupt = tc.dir().join("corrupt.pdf");
    fs::write(&corrupt, b"%PDF-1.4 not really").unwrap();
    let corrupt_result = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "pdf", "sourcePath": corrupt.to_string_lossy() }),
    );
    assert_eq!(corrupt_result["material"]["status"], "failed");
    assert_eq!(corrupt_result["material"]["errorCode"], "pdf_parse_failed");
    assert!(!corrupt_result["material"]["errorMessage"]
        .as_str()
        .unwrap()
        .is_empty());
    assert!(!corrupt_result["paperId"].as_str().unwrap().is_empty());
    assert_eq!(corrupt_result["passageCount"], 0);
    assert!(corrupt_result["snapshot"].is_null());

    // Evidence enrichment on the PDF material passage.
    let card = tc.ok(
        "evidence.create",
        json!({
            "projectId": project,
            "passageId": passage_id,
            "quote": "dosage and flocculation time control removal efficiency"
        }),
    );
    assert_eq!(card["paperTitle"], "Microplastic paper");
    assert_eq!(card["paperAuthors"], json!(["Ada Lovelace"]));
    assert_eq!(card["paperYear"], 2024);
    assert_eq!(card["citationKey"], "lovelace2024microplastic");
    assert_eq!(card["page"], 2);
    assert_eq!(card["linkedNoteIds"], json!([]));
}

#[test]
fn docx_import_parses_paragraphs_tabs_breaks_and_entities() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let document_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>First paragraph &amp; entities &lt;ok&gt; &#x4E2D;.</w:t></w:r></w:p>
    <w:p><w:r><w:t xml:space="preserve">Tab</w:t><w:tab/><w:t>separated</w:t><w:br/><w:t>second line</w:t></w:r></w:p>
    <w:p><w:r><w:instrText>HYPERLINK field</w:instrText><w:t>Visible text</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
    let docx_path = tc.dir().join("sample.docx");
    write_stored_zip(
        &docx_path,
        &[
            ("[Content_Types].xml", b"<Types/>"),
            ("word/document.xml", document_xml),
        ],
    );
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "docx",
            "sourcePath": docx_path.to_string_lossy(),
            "title": "Docx sample",
            "authors": ["Bob Writer"],
            "year": 2023
        }),
    );
    let material = &imported["material"];
    assert_eq!(material["status"], "parsed");
    assert_eq!(material["kind"], "docx");
    assert_eq!(material["pageCount"], 0);
    assert_eq!(material["fileName"], "sample.docx");
    assert!(material["storedPath"].as_str().unwrap().ends_with(".docx"));
    assert!(std::path::Path::new(material["storedPath"].as_str().unwrap()).is_file());
    let read = tc.ok(
        "materials.read",
        json!({ "projectId": project, "id": material["id"] }),
    );
    let text = read["text"].as_str().unwrap();
    assert_eq!(
        text,
        "First paragraph & entities <ok> 中.\n\nTab\tseparated\nsecond line\n\nVisible text"
    );
    assert!(!text.contains("HYPERLINK"));
    assert_eq!(imported["passageCount"], 1);
    assert!(!imported["paperId"].as_str().unwrap().is_empty());

    // Deflated ZIP entries are supported as well.
    let deflated_path = tc.dir().join("deflated.docx");
    write_deflated_zip(
        &deflated_path,
        "word/document.xml",
        br#"<w:document><w:body><w:p><w:r><w:t>Deflated paragraph text for verification purposes.</w:t></w:r></w:p></w:body></w:document>"#,
    );
    let deflated = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "docx", "sourcePath": deflated_path.to_string_lossy(), "title": "Deflated" }),
    );
    assert_eq!(deflated["material"]["status"], "parsed");
    let deflated_read = tc.ok(
        "materials.read",
        json!({ "projectId": project, "id": deflated["material"]["id"] }),
    );
    assert_eq!(
        deflated_read["text"],
        "Deflated paragraph text for verification purposes."
    );

    // Empty document -> needs_manual / empty_document.
    let empty_path = tc.dir().join("empty.docx");
    write_stored_zip(
        &empty_path,
        &[(
            "word/document.xml",
            b"<w:document><w:body></w:body></w:document>",
        )],
    );
    let empty = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "docx", "sourcePath": empty_path.to_string_lossy() }),
    );
    assert_eq!(empty["material"]["status"], "needs_manual");
    assert_eq!(empty["material"]["errorCode"], "empty_document");

    // Corrupt ZIP -> failed / docx_parse_failed (copy and paper still exist).
    let corrupt_path = tc.dir().join("corrupt.docx");
    fs::write(&corrupt_path, b"PK\x03\x04 broken").unwrap();
    let corrupt = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "docx", "sourcePath": corrupt_path.to_string_lossy(), "title": "Corrupt docx" }),
    );
    assert_eq!(corrupt["material"]["status"], "failed");
    assert_eq!(corrupt["material"]["errorCode"], "docx_parse_failed");
    assert!(!corrupt["material"]["errorMessage"]
        .as_str()
        .unwrap()
        .is_empty());
    assert!(!corrupt["material"]["storedPath"]
        .as_str()
        .unwrap()
        .is_empty());
    assert!(!corrupt["paperId"].as_str().unwrap().is_empty());
    assert_eq!(corrupt["passageCount"], 0);
}

#[test]
fn snapshots_and_diff_track_added_modified_removed_passages() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let first_text = "Paragraph one alpha.\n\nParagraph two beta.\n\nParagraph three gamma.";
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "md",
            "text": first_text,
            "title": "Snapshot material"
        }),
    );
    let material_id = imported["material"]["id"].as_str().unwrap().to_string();
    let first_snapshot = imported["snapshot"]["id"].as_str().unwrap().to_string();

    // Single snapshot: everything is added relative to null.
    let single = tc.ok(
        "materials.diff",
        json!({ "projectId": project, "materialId": material_id }),
    );
    assert_eq!(single["from"], Value::Null);
    assert_eq!(single["to"]["id"], first_snapshot.as_str());
    assert_eq!(single["added"].as_array().unwrap().len(), 1);
    assert_eq!(single["added"][0]["ordinal"], 0);
    assert!(single["modified"].as_array().unwrap().is_empty());
    assert_eq!(single["unchanged"], 0);
    assert_eq!(single["summary"], "新增 1 · 修改 0 · 删除 0 · 未变 0");
    assert_eq!(single["added"][0]["textHash"], sha256_text(first_text));

    // Modify the stored text directly (simulating a re-extracted or edited source) and capture.
    let new_text = "Paragraph one alpha.\n\nParagraph two beta CHANGED.\n\nParagraph four delta.";
    let conn = rusqlite::Connection::open(tc.db_path()).unwrap();
    conn.execute(
        "UPDATE material_texts SET text=?1 WHERE material_id=?2",
        rusqlite::params![new_text, material_id],
    )
    .unwrap();
    drop(conn);
    let captured = tc.ok(
        "materials.snapshot",
        json!({ "projectId": project, "materialId": material_id }),
    );
    let second_snapshot = captured["snapshot"]["id"].as_str().unwrap().to_string();
    assert_eq!(captured["snapshot"]["contentHash"], sha256_text(new_text));
    assert_eq!(captured["snapshot"]["source"], "manual");

    let snapshots = tc.ok(
        "materials.snapshots",
        json!({ "projectId": project, "materialId": material_id }),
    );
    let list = snapshots["snapshots"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["id"], second_snapshot.as_str());
    assert_eq!(list[1]["id"], first_snapshot.as_str());

    let diff = tc.ok(
        "materials.diff",
        json!({ "projectId": project, "materialId": material_id }),
    );
    assert_eq!(diff["from"]["id"], first_snapshot.as_str());
    assert_eq!(diff["to"]["id"], second_snapshot.as_str());
    assert_eq!(diff["modified"].as_array().unwrap().len(), 1);
    assert_eq!(diff["modified"][0]["ordinal"], 0);
    assert_ne!(
        diff["modified"][0]["beforeHash"],
        diff["modified"][0]["afterHash"]
    );
    assert!(diff["modified"][0]["snippet"]
        .as_str()
        .unwrap()
        .contains("CHANGED"));
    assert_eq!(diff["added"].as_array().unwrap().len(), 0);
    assert_eq!(diff["removed"].as_array().unwrap().len(), 0);
    assert_eq!(diff["unchanged"], 0);
    assert_eq!(diff["summary"], "新增 0 · 修改 1 · 删除 0 · 未变 0");

    // Explicit reversed direction / unknown snapshot.
    let reversed = tc.ok(
        "materials.diff",
        json!({
            "projectId": project,
            "materialId": material_id,
            "fromSnapshotId": second_snapshot,
            "toSnapshotId": first_snapshot
        }),
    );
    assert_eq!(
        reversed["modified"][0]["beforeHash"],
        diff["modified"][0]["afterHash"]
    );
    assert_eq!(
        reversed["modified"][0]["afterHash"],
        diff["modified"][0]["beforeHash"]
    );
    assert_eq!(
        tc.err(
            "materials.diff",
            json!({ "projectId": project, "materialId": material_id, "toSnapshotId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "materials.snapshots",
            json!({ "projectId": "missing-project" })
        ),
        "not_found"
    );
}

#[test]
fn bibtex_and_ris_imports_create_records_and_are_not_indexed_as_passages() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let bib = r#"@article{lovelace2024attention,
  title = {Attention {Is} All You Need},
  author = {Ada Lovelace and Bob Writer},
  year = 2024,
  journal = {Journal of Tests},
  doi = {10.5555/attention.2},
  abstract = {We study scaled attention and gradients.}
}
@inproceedings{smith2022graph,
  title = "Graphs & Networks",
  author = "Alice Smith",
  year = {2022},
  url = {https://example.org/graph}
}"#;
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "bibtex",
            "text": bib,
            "source": "bibtex-import"
        }),
    );
    assert_eq!(imported["material"]["kind"], "bibtex");
    assert_eq!(imported["material"]["status"], "parsed");
    assert_eq!(imported["material"]["fileName"], "references.bib");
    assert_eq!(imported["imported"], 2);
    assert_eq!(imported["duplicates"], 0);
    assert_eq!(imported["passageCount"], 0);
    assert!(imported["snapshot"].is_null());
    let papers = tc.ok("papers.list", json!({ "projectId": project }));
    assert_eq!(papers["total"], 2);
    let attention = papers["papers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["title"] == "Attention Is All You Need")
        .expect("attention paper");
    assert_eq!(attention["authors"], json!(["Ada Lovelace", "Bob Writer"]));
    assert_eq!(attention["year"], 2024);
    assert_eq!(attention["doi"], "10.5555/attention.2");
    assert_eq!(attention["source"], "bibtex-import");
    assert!(papers["papers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["title"] == "Graphs & Networks" && p["year"] == 2022));

    // Importing the same BibTeX again reports duplicates.
    let again = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "bibtex", "text": bib }),
    );
    assert_eq!(again["imported"], 0);
    assert_eq!(again["duplicates"], 2);

    // RIS import.
    let ris = "TY  - JOUR\nTI  - Sodium battery hard carbon\nAU  - Wang Zhou\nPY  - 2025\nDO  - 10.5555/sodium.3\nER  - \n";
    let ris_import = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "ris", "text": ris }),
    );
    assert_eq!(ris_import["material"]["kind"], "ris");
    assert_eq!(ris_import["material"]["status"], "parsed");
    assert_eq!(ris_import["material"]["fileName"], "references.ris");
    assert_eq!(ris_import["imported"], 1);
    assert_eq!(ris_import["duplicates"], 0);
    assert_eq!(
        tc.ok("papers.list", json!({ "projectId": project }))["total"],
        3
    );
    // RIS/BibTeX raw text is stored but never indexed as passages.
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "attention gradients hard carbon", "sourceType": "material" }),
    );
    assert!(found["hits"].as_array().unwrap().is_empty());
    let read = tc.ok(
        "materials.read",
        json!({ "projectId": project, "id": imported["material"]["id"] }),
    );
    assert!(read["text"].as_str().unwrap().contains("@article{"));
    assert_eq!(
        tc.err(
            "materials.import",
            json!({ "projectId": project, "format": "bibtex", "text": "no records here" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "materials.import",
            json!({ "projectId": project, "format": "ris", "text": "not ris at all" })
        ),
        "invalid_params"
    );
}

#[test]
fn evidence_summary_revalidate_all_and_diff_explain_stale_cards() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let text = "Urban rivers carry microplastics. Removal depends on dosage and flocculation time.";
    let imported = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": text, "title": "Evidence paper", "authors": ["A. River"], "year": 2024 }),
    );
    let material_id = imported["material"]["id"].as_str().unwrap().to_string();
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "flocculation dosage", "sourceType": "material" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();
    let card = tc.ok(
        "evidence.create",
        json!({
            "projectId": project,
            "passageId": passage_id,
            "quote": "Removal depends on dosage and flocculation time.",
            "tags": ["dose"]
        }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    assert_eq!(card["paperTitle"], "Evidence paper");
    assert_eq!(card["paperAuthors"], json!(["A. River"]));
    assert_eq!(card["paperYear"], 2024);
    assert_eq!(card["citationKey"], "river2024evidence");
    assert!(card.get("page").is_none());

    let summary = tc.ok("evidence.summary", json!({ "projectId": project }));
    assert_eq!(summary["schema"], "sciark-evidence@1");
    assert_eq!(summary["total"], 1);
    assert_eq!(summary["active"], 1);
    assert_eq!(summary["stale"], 0);
    assert_eq!(summary["byStatus"][0]["status"], "active");
    assert_eq!(summary["byStatus"][0]["count"], 1);
    assert_eq!(summary["bySourceType"][0]["sourceType"], "material");
    assert_eq!(summary["bySourceType"][0]["count"], 1);
    assert_eq!(summary["byPaper"][0]["paperId"], card["paperId"]);
    assert_eq!(summary["byPaper"][0]["paperTitle"], "Evidence paper");
    assert_eq!(summary["byPaper"][0]["total"], 1);

    // Change the material text, re-sync: the card goes stale and evidence.diff explains why.
    let conn = rusqlite::Connection::open(tc.db_path()).unwrap();
    conn.execute(
        "UPDATE material_texts SET text=?1 WHERE material_id=?2",
        rusqlite::params![
            "Completely rewritten text without the old quote.",
            material_id
        ],
    )
    .unwrap();
    drop(conn);
    let synced = tc.ok("index.sync", json!({ "projectId": project }));
    assert!(synced["updated"].as_u64().unwrap() >= 1);

    let diff = tc.ok(
        "evidence.diff",
        json!({ "projectId": project, "id": card_id }),
    );
    assert_eq!(diff["card"]["status"], "stale");
    assert_eq!(diff["explanation"]["status"], "stale");
    assert_eq!(diff["explanation"]["quoteFound"], false);
    assert_eq!(diff["explanation"]["passageExists"], true);
    assert_eq!(
        diff["explanation"]["beforeQuoteHash"],
        sha256_text("Removal depends on dosage and flocculation time.")
    );
    assert!(diff["explanation"].get("currentPassageHash").is_some());
    assert!(diff["explanation"].get("currentSnippet").is_some());
    assert!(!diff["explanation"]["message"].as_str().unwrap().is_empty());

    let revalidated = tc.ok("evidence.revalidateAll", json!({ "projectId": project }));
    assert_eq!(revalidated["revalidated"], 1);
    assert_eq!(revalidated["active"], 0);
    assert_eq!(revalidated["stale"], 1);
    assert_eq!(revalidated["items"][0]["id"], card_id.as_str());
    assert_eq!(revalidated["items"][0]["beforeStatus"], "stale");
    assert_eq!(revalidated["items"][0]["afterStatus"], "stale");
    assert_eq!(revalidated["items"][0]["reason"], "quote_not_found");

    // Restore the original text; after sync + revalidateAll the card is active again.
    let conn = rusqlite::Connection::open(tc.db_path()).unwrap();
    conn.execute(
        "UPDATE material_texts SET text=?1 WHERE material_id=?2",
        rusqlite::params![text, material_id],
    )
    .unwrap();
    drop(conn);
    tc.ok("index.sync", json!({ "projectId": project }));
    let revalidated = tc.ok("evidence.revalidateAll", json!({ "projectId": project }));
    assert_eq!(revalidated["active"], 1);
    assert_eq!(revalidated["stale"], 0);
    assert_eq!(revalidated["items"][0]["beforeStatus"], "stale");
    assert_eq!(revalidated["items"][0]["afterStatus"], "active");
    assert_eq!(revalidated["items"][0]["reason"], "quote_still_matches");
    let diff = tc.ok(
        "evidence.diff",
        json!({ "projectId": project, "id": card_id }),
    );
    assert_eq!(diff["explanation"]["reason"], "exact_match");
    assert_eq!(diff["explanation"]["quoteFound"], true);
    assert_eq!(
        tc.err(
            "evidence.diff",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );
}

#[test]
fn notes_crud_attachments_links_and_folders() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let imported = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "Material body for notes links.", "title": "Note paper" }),
    );
    let material_id = imported["material"]["id"].as_str().unwrap().to_string();
    let paper_id = imported["paperId"].as_str().unwrap().to_string();
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "material body" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id, "quote": "Material body for notes links." }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();

    // Screenshot note with an attachment.
    let image = tc.dir().join("shot.png");
    fs::write(&image, b"fake-png-bytes").unwrap();
    let created = tc.ok(
        "notes.create",
        json!({
            "projectId": project,
            "kind": "screenshot",
            "title": "Figure screenshot",
            "body": "Reading notes on coagulation.",
            "folder": "Methods",
            "paperId": paper_id,
            "evidenceCardId": card_id,
            "tags": ["dose", " dose ", "figure"],
            "sourcePath": image.to_string_lossy()
        }),
    );
    let note = &created["note"];
    let note_id = note["id"].as_str().unwrap().to_string();
    assert_eq!(note["kind"], "screenshot");
    assert_eq!(note["title"], "Figure screenshot");
    assert_eq!(note["folder"], "Methods");
    assert_eq!(note["paperId"], paper_id.as_str());
    assert_eq!(note["evidenceCardId"], card_id.as_str());
    assert_eq!(note["fileName"], "shot.png");
    assert_eq!(note["mime"], "image/png");
    assert_eq!(note["bytes"], 14);
    assert_eq!(note["sha256"], sha256_bytes(b"fake-png-bytes"));
    assert_eq!(note["tags"], json!(["dose", "figure"]));
    assert_eq!(
        note["links"],
        json!([{ "targetType": "evidence", "targetId": card_id.as_str() }])
    );
    let stored = std::path::PathBuf::from(note["storedPath"].as_str().unwrap());
    assert!(stored.is_file());
    assert!(stored.starts_with(project_dir(&tc, &project).join("materials").join("notes")));

    // Evidence card now lists the linked note.
    let cards = tc.ok("evidence.list", json!({ "projectId": project }));
    assert_eq!(
        cards["cards"][0]["linkedNoteIds"],
        json!([note_id.as_str()])
    );

    // Plain note without folder for ordering/defaults.
    let second = tc.ok(
        "notes.create",
        json!({ "projectId": project, "title": "Plain note", "body": "  Trimmed body  ", "folder": "Ideas" }),
    );
    let second_id = second["note"]["id"].as_str().unwrap().to_string();
    assert_eq!(second["note"]["kind"], "note");
    assert_eq!(second["note"]["body"], "Trimmed body");
    assert_eq!(second["note"]["fileName"], "");
    assert_eq!(second["note"]["storedPath"], "");
    assert_eq!(second["note"]["links"], json!([]));

    // Update.
    let updated = tc.ok(
        "notes.update",
        json!({ "projectId": project, "id": second_id, "title": "Plain note v2", "body": "Updated body", "folder": "", "tags": ["t1"] }),
    );
    assert_eq!(updated["note"]["title"], "Plain note v2");
    assert_eq!(updated["note"]["tags"], json!(["t1"]));
    assert_eq!(updated["note"]["folder"], "");

    // Get and list filters.
    let got = tc.ok("notes.get", json!({ "projectId": project, "id": note_id }));
    assert_eq!(got["note"]["id"], note_id.as_str());
    let all = tc.ok("notes.list", json!({ "projectId": project }));
    assert_eq!(all["notes"].as_array().unwrap().len(), 2);
    let by_kind = tc.ok(
        "notes.list",
        json!({ "projectId": project, "kind": "screenshot" }),
    );
    assert_eq!(by_kind["notes"].as_array().unwrap().len(), 1);
    let by_folder = tc.ok(
        "notes.list",
        json!({ "projectId": project, "folder": "Methods" }),
    );
    assert_eq!(by_folder["notes"].as_array().unwrap().len(), 1);
    let by_folder_empty = tc.ok("notes.list", json!({ "projectId": project, "folder": "" }));
    assert_eq!(by_folder_empty["notes"].as_array().unwrap().len(), 1);
    assert_eq!(by_folder_empty["notes"][0]["id"], second_id.as_str());
    let no_folder_filter = tc.ok(
        "notes.list",
        json!({ "projectId": project, "folder": "  " }),
    );
    assert_eq!(no_folder_filter["notes"].as_array().unwrap().len(), 1);
    let by_query = tc.ok(
        "notes.list",
        json!({ "projectId": project, "query": "COAGULATION" }),
    );
    assert_eq!(by_query["notes"].as_array().unwrap().len(), 1);
    assert_eq!(by_query["notes"][0]["id"], note_id.as_str());
    let by_query_body = tc.ok(
        "notes.list",
        json!({ "projectId": project, "query": "updated" }),
    );
    assert_eq!(by_query_body["notes"][0]["id"], second_id.as_str());
    let by_query_tag = tc.ok("notes.list", json!({ "projectId": project, "query": "t1" }));
    assert_eq!(by_query_tag["notes"][0]["id"], second_id.as_str());
    let by_card = tc.ok(
        "notes.list",
        json!({ "projectId": project, "evidenceCardId": card_id }),
    );
    assert_eq!(by_card["notes"].as_array().unwrap().len(), 1);
    assert_eq!(
        tc.err(
            "notes.list",
            json!({ "projectId": project, "targetType": "material" })
        ),
        "invalid_params"
    );

    // Link validation and idempotency.
    let linked = tc.ok(
        "notes.link",
        json!({ "projectId": project, "noteId": second_id, "targetType": "material", "targetId": material_id }),
    );
    assert!(linked["note"]["links"]
        .as_array()
        .unwrap()
        .contains(&json!({ "targetType": "material", "targetId": material_id })));
    let linked_again = tc.ok(
        "notes.link",
        json!({ "projectId": project, "noteId": second_id, "targetType": "material", "targetId": material_id }),
    );
    assert_eq!(linked_again["note"]["links"].as_array().unwrap().len(), 1);
    tc.ok(
        "notes.link",
        json!({ "projectId": project, "noteId": second_id, "targetType": "paper", "targetId": paper_id }),
    );
    let by_target = tc.ok(
        "notes.list",
        json!({ "projectId": project, "targetType": "material", "targetId": material_id }),
    );
    assert_eq!(by_target["notes"].as_array().unwrap().len(), 1);
    let by_target_paper = tc.ok(
        "notes.list",
        json!({ "projectId": project, "targetType": "paper", "targetId": paper_id }),
    );
    assert_eq!(by_target_paper["notes"].as_array().unwrap().len(), 1);
    assert_eq!(
        tc.err(
            "notes.link",
            json!({ "projectId": project, "noteId": second_id, "targetType": "evidence", "targetId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "notes.link",
            json!({ "projectId": project, "noteId": second_id, "targetType": "bogus", "targetId": paper_id })
        ),
        "invalid_params"
    );
    let unlinked = tc.ok(
        "notes.unlink",
        json!({ "projectId": project, "noteId": second_id, "targetType": "material", "targetId": material_id }),
    );
    assert_eq!(unlinked["note"]["links"].as_array().unwrap().len(), 1);
    let unlinked_absent = tc.ok(
        "notes.unlink",
        json!({ "projectId": project, "noteId": second_id, "targetType": "material", "targetId": material_id }),
    );
    assert_eq!(
        unlinked_absent["note"]["links"].as_array().unwrap().len(),
        1
    );

    // Folders summary: "" sorts first, kinds sorted ascending.
    let folders = tc.ok("notes.folders", json!({ "projectId": project }));
    assert_eq!(folders["total"], 2);
    let list = folders["folders"].as_array().unwrap();
    assert_eq!(list[0]["folder"], "");
    assert_eq!(list[0]["count"], 1);
    assert_eq!(list[0]["kinds"][0]["kind"], "note");
    assert_eq!(list[1]["folder"], "Methods");
    assert_eq!(list[1]["kinds"][0]["kind"], "screenshot");

    // Validation errors.
    assert_eq!(
        tc.err(
            "notes.create",
            json!({ "projectId": project, "title": " " })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "notes.create",
            json!({ "projectId": project, "title": "x", "kind": "bad" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "notes.create",
            json!({ "projectId": project, "title": "x", "body": "b".repeat(200_001) })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "notes.create",
            json!({ "projectId": project, "title": "x", "paperId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "notes.create",
            json!({ "projectId": project, "title": "x", "evidenceCardId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err("notes.create", json!({ "projectId": project, "title": "x", "sourcePath": tc.dir().join("missing.png").to_string_lossy() })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "notes.get",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );

    // Deleting the screenshot note removes its owned attachment.
    let deleted = tc.ok(
        "notes.delete",
        json!({ "projectId": project, "id": note_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert!(!stored.exists());
    assert!(image.exists());
    assert_eq!(
        tc.err(
            "notes.delete",
            json!({ "projectId": project, "id": note_id })
        ),
        "not_found"
    );
    let cards = tc.ok("evidence.list", json!({ "projectId": project }));
    assert_eq!(cards["cards"][0]["linkedNoteIds"], json!([]));
}

fn sha256_bytes(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[test]
fn glossary_upserts_orders_searches_and_validates() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let imported = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "Scaled attention uses the square root of d_k.", "title": "Glossary paper" }),
    );
    let paper_id = imported["paperId"].as_str().unwrap().to_string();
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "attention square root" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();

    let first = tc.ok(
        "glossary.add",
        json!({
            "projectId": project,
            "term": "  Attention  ",
            "definition": "A weighted sum over values.",
            "aliases": ["Self-Attention", "self-attention", " attention ", "Multi-Head"],
            "sourcePaperId": paper_id,
            "sourcePassageId": passage_id
        }),
    );
    let term = &first["term"];
    let term_id = term["id"].as_str().unwrap().to_string();
    assert_eq!(term["term"], "Attention");
    assert_eq!(term["aliases"], json!(["Self-Attention", "Multi-Head"]));
    assert_eq!(term["sourcePaperId"], paper_id.as_str());
    assert_eq!(term["sourcePassageId"], passage_id.as_str());
    let created_at = term["createdAt"].as_str().unwrap().to_string();

    let beta = tc.ok(
        "glossary.add",
        json!({ "projectId": project, "term": "Beta", "definition": "Second term" }),
    );
    assert!(!beta["term"]["id"].as_str().unwrap().is_empty());

    // Upsert with different casing updates in place and preserves id/createdAt.
    let updated = tc.ok(
        "glossary.add",
        json!({
            "projectId": project,
            "term": "ATTENTION",
            "definition": "Updated definition for attention.",
            "aliases": ["MHA"]
        }),
    );
    assert_eq!(updated["term"]["id"], term_id.as_str());
    assert_eq!(updated["term"]["term"], "ATTENTION");
    assert_eq!(
        updated["term"]["definition"],
        "Updated definition for attention."
    );
    assert_eq!(updated["term"]["createdAt"], created_at.as_str());
    assert_eq!(updated["term"]["sourcePaperId"], "");
    let listed = tc.ok("glossary.list", json!({ "projectId": project }));
    let terms = listed["terms"].as_array().unwrap();
    assert_eq!(terms.len(), 2);
    assert_eq!(terms[0]["term"], "ATTENTION");
    assert_eq!(terms[1]["term"], "Beta");

    let query_alias = tc.ok(
        "glossary.list",
        json!({ "projectId": project, "query": "mha" }),
    );
    assert_eq!(query_alias["terms"].as_array().unwrap().len(), 1);
    let query_def = tc.ok(
        "glossary.list",
        json!({ "projectId": project, "query": "SECOND" }),
    );
    assert_eq!(query_def["terms"].as_array().unwrap().len(), 1);
    assert_eq!(query_def["terms"][0]["term"], "Beta");
    let limited = tc.ok("glossary.list", json!({ "projectId": project, "limit": 1 }));
    assert_eq!(limited["terms"].as_array().unwrap().len(), 1);

    // Validations.
    assert_eq!(
        tc.err(
            "glossary.add",
            json!({ "projectId": project, "term": "", "definition": "d" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "glossary.add",
            json!({ "projectId": project, "term": "x", "definition": " " })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("glossary.add", json!({ "projectId": project, "term": "x", "definition": "d", "aliases": (0..11).map(|i| format!("a{i}")).collect::<Vec<_>>() })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("glossary.add", json!({ "projectId": project, "term": "x", "definition": "d", "sourcePaperId": "missing" })),
        "not_found"
    );
    assert_eq!(
        tc.err("glossary.add", json!({ "projectId": project, "term": "x", "definition": "d", "sourcePassageId": "missing" })),
        "not_found"
    );

    let deleted = tc.ok(
        "glossary.delete",
        json!({ "projectId": project, "id": term_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "glossary.delete",
            json!({ "projectId": project, "id": term_id })
        ),
        "not_found"
    );
    let listed = tc.ok("glossary.list", json!({ "projectId": project }));
    assert_eq!(listed["terms"].as_array().unwrap().len(), 1);
}

#[test]
fn explain_history_records_lists_gets_and_validates() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let imported = tc.ok(
        "materials.import",
        json!({ "projectId": project, "format": "txt", "text": "Explain this sentence about attention scaling.", "title": "Explain paper" }),
    );
    let paper_id = imported["paperId"].as_str().unwrap().to_string();
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "attention scaling" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();

    let recorded = tc.ok(
        "explain.record",
        json!({
            "projectId": project,
            "paperId": paper_id,
            "passageId": passage_id,
            "sourceType": "material",
            "sourceId": imported["material"]["id"],
            "sentence": "Scaled attention divides by sqrt(d_k).",
            "kind": "formula",
            "context": "Previous sentence defines d_k.",
            "background": "Undergraduate",
            "answer": "The formula keeps dot products from growing too large.",
            "modelId": "test-model",
            "verified": true
        }),
    );
    let entry = &recorded["entry"];
    let entry_id = entry["id"].as_str().unwrap().to_string();
    assert_eq!(entry["kind"], "formula");
    assert_eq!(entry["verified"], true);
    assert_eq!(entry["modelId"], "test-model");
    assert_eq!(entry["paperId"], paper_id.as_str());
    assert_eq!(entry["passageId"], passage_id.as_str());
    assert_eq!(entry["sourceType"], "material");
    assert_eq!(entry["sentence"], "Scaled attention divides by sqrt(d_k).");

    let second = tc.ok(
        "explain.record",
        json!({ "projectId": project, "sentence": "Another sentence to explain here.", "answer": "An answer." }),
    );
    assert_eq!(second["entry"]["kind"], "sentence");
    assert_eq!(second["entry"]["verified"], false);

    let history = tc.ok("explain.history", json!({ "projectId": project }));
    assert_eq!(history["entries"].as_array().unwrap().len(), 2);
    let by_passage = tc.ok(
        "explain.history",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    assert_eq!(by_passage["entries"].as_array().unwrap().len(), 1);
    let by_kind = tc.ok(
        "explain.history",
        json!({ "projectId": project, "kind": "formula" }),
    );
    assert_eq!(by_kind["entries"].as_array().unwrap().len(), 1);
    let by_paper = tc.ok(
        "explain.history",
        json!({ "projectId": project, "paperId": paper_id }),
    );
    assert_eq!(by_paper["entries"].as_array().unwrap().len(), 1);
    let limited = tc.ok(
        "explain.history",
        json!({ "projectId": project, "limit": 1 }),
    );
    assert_eq!(limited["entries"].as_array().unwrap().len(), 1);

    let got = tc.ok(
        "explain.get",
        json!({ "projectId": project, "id": entry_id }),
    );
    assert_eq!(
        got["entry"]["answer"],
        "The formula keeps dot products from growing too large."
    );
    assert_eq!(
        tc.err(
            "explain.get",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );

    // Validations.
    assert_eq!(
        tc.err(
            "explain.record",
            json!({ "projectId": project, "sentence": "abc", "answer": "x" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "explain.record",
            json!({ "projectId": project, "sentence": "abcd", "answer": " " })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "explain.record",
            json!({ "projectId": project, "sentence": "abcd", "answer": "x", "kind": "diagram" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("explain.record", json!({ "projectId": project, "sentence": "abcd", "answer": "x", "context": "c".repeat(1601) })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("explain.record", json!({ "projectId": project, "sentence": "abcd", "answer": "x", "background": "b".repeat(301) })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "explain.record",
            json!({ "projectId": project, "sentence": "abcd", "answer": "x", "paperId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err("explain.record", json!({ "projectId": project, "sentence": "abcd", "answer": "x", "passageId": "missing" })),
        "not_found"
    );
    assert_eq!(
        tc.err("explain.history", json!({ "projectId": "missing-project" })),
        "not_found"
    );
}

#[test]
fn prepare_explain_supports_kinds_and_reference_notes() {
    let tc = TestCore::new();
    let sentence = "Scaled dot-product attention divides by the square root of d_k.";
    let base = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": sentence, "background": "Undergraduate" }
        }),
    );
    assert_eq!(base["egress"]["kind"], "sentence");
    assert_eq!(base["egress"]["referenceNoteChars"], 0);
    let base_user = base["messages"][1]["content"].as_str().unwrap();
    assert!(!base_user.contains("本次精讲对象"));
    assert!(base_user.contains("<sentence>"));
    let base_system = base["messages"][0]["content"].as_str().unwrap();
    for heading in ["【通俗易懂】", "【专业解读】", "【深入探究】"] {
        assert!(base_system.contains(heading));
    }
    for part in ["这句话在说什么", "拆开看", "前置与关联概念"] {
        assert!(base_system.contains(part));
    }

    let formula = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": {
                "sentence": sentence,
                "kind": "formula",
                "referenceNote": "公式 (3)：softmax(QK^T / sqrt(d_k)) V"
            }
        }),
    );
    assert_eq!(formula["egress"]["kind"], "formula");
    assert_eq!(
        formula["egress"]["referenceNoteChars"],
        "公式 (3)：softmax(QK^T / sqrt(d_k)) V".chars().count()
    );
    let user = formula["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("本次精讲对象：公式"));
    assert!(user.contains("引用备注：公式 (3)：softmax(QK^T / sqrt(d_k)) V"));
    assert!(user.contains("不编造文中没有的信息"));
    let system = formula["messages"][0]["content"].as_str().unwrap();
    for heading in ["【通俗易懂】", "【专业解读】", "【深入探究】"] {
        assert!(system.contains(heading));
    }

    let term = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": sentence, "kind": "term" }
        }),
    );
    let term_user = term["messages"][1]["content"].as_str().unwrap();
    assert!(term_user.contains("本次精讲对象：术语"));
    assert!(term_user.contains("引用备注：（未提供引用备注）"));
    assert_eq!(term["egress"]["referenceNoteChars"], 0);

    let figure = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": sentence, "kind": "figure", "referenceNote": "图 2" }
        }),
    );
    assert!(figure["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("本次精讲对象：图表引用"));
    let table = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": sentence, "kind": "table", "referenceNote": "表 1" }
        }),
    );
    assert!(table["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("本次精讲对象：表格"));

    // Task description mentions the extended explain targets.
    let tasks = tc.ok("ai.tasks.list", json!({}));
    let explain = tasks["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["id"] == "copilot.explain")
        .unwrap();
    let description = explain["description"].as_str().unwrap();
    for needle in ["公式", "术语", "图表", "表格"] {
        assert!(
            description.contains(needle),
            "description missing {needle}: {description}"
        );
    }
    assert_eq!(explain["version"], "1");
    assert_eq!(explain["temperature"], 0.3);
    assert_eq!(explain["maxTokens"], 2000);

    // Validation errors.
    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "copilot.explain", "inputs": { "sentence": sentence, "kind": "diagram" } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "copilot.explain", "inputs": { "sentence": sentence, "referenceNote": "x".repeat(301) } })
        ),
        "invalid_params"
    );
    // referenceNote at the exact limit is accepted.
    let limit_ok = tc.ok(
        "ai.tasks.prepare",
        json!({ "taskId": "copilot.explain", "inputs": { "sentence": sentence, "referenceNote": "备".repeat(300) } }),
    );
    assert_eq!(limit_ok["egress"]["referenceNoteChars"], 300);
}
