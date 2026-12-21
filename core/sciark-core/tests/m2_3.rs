//! M2.3a contract tests: `papers.importRis` and `literature.campusSources`.

mod common;

use std::collections::HashSet;

use common::TestCore;
use rusqlite::Connection;
use serde_json::{json, Value};

fn create_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn import_ris(tc: &TestCore, project_id: &str, ris: &str) -> Value {
    tc.ok(
        "papers.importRis",
        json!({ "projectId": project_id, "ris": ris }),
    )
}

fn import_ris_with(
    tc: &TestCore,
    project_id: &str,
    ris: &str,
    source: &str,
    tags: &[&str],
) -> Value {
    tc.ok(
        "papers.importRis",
        json!({ "projectId": project_id, "ris": ris, "source": source, "tags": tags }),
    )
}

fn papers(tc: &TestCore, project_id: &str) -> Vec<Value> {
    let page = tc.ok(
        "papers.list",
        json!({ "projectId": project_id, "limit": 200 }),
    );
    page["papers"].as_array().expect("papers array").to_vec()
}

fn paper_by_title<'a>(papers: &'a [Value], title: &str) -> &'a Value {
    papers
        .iter()
        .find(|paper| paper["title"] == title)
        .unwrap_or_else(|| panic!("missing paper {title:?} in {papers:?}"))
}

const WOS_RIS: &str = "TY  - JOUR\r\n\
TI  - Hard carbon anodes for sodium-ion batteries\r\n\
AU  - Zhang, San\r\n\
AU  - Li, Si AND Wang, Wu\r\n\
PY  - 2021\r\n\
JO  - Journal of Power Sources\r\n\
DO  - https://doi.org/10.1016/J.JPOWSOUR.2021.123456.\r\n\
AB  - Porous hard carbon delivers a high reversible capacity.\r\n\
UR  - https://example.org/wos\r\n\
AN  - WOS:001234567800001\r\n\
C3  - Qingdao University\r\n\
C3  - Shandong University\r\n\
TC  - 37\r\n\
KW  - hard carbon\r\n\
KW  - sodium-ion battery\r\n\
ER  - \r\n";

#[test]
fn ris_line_endings_are_accepted_equally() {
    let variants = [
        ("crlf", WOS_RIS.to_string()),
        ("lf", WOS_RIS.replace("\r\n", "\n")),
        ("cr", WOS_RIS.replace("\r\n", "\r")),
    ];
    for (name, ris) in variants {
        let tc = TestCore::new();
        let project_id = create_project(&tc, name);
        let result = import_ris(&tc, &project_id, &ris);
        assert_eq!(result, json!({ "imported": 1, "duplicates": 0 }), "{name}");
        let listed = papers(&tc, &project_id);
        assert_eq!(listed.len(), 1, "{name}");
        assert_eq!(
            listed[0]["title"], "Hard carbon anodes for sodium-ion batteries",
            "{name}"
        );
    }
}

#[test]
fn wos_metadata_is_captured_and_listed() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "WOS metadata");
    let result = import_ris_with(&tc, &project_id, WOS_RIS, "campus-db-1", &["radar"]);
    assert_eq!(result, json!({ "imported": 1, "duplicates": 0 }));

    let listed = papers(&tc, &project_id);
    assert_eq!(listed.len(), 1);
    let paper = &listed[0];
    assert_eq!(paper.as_object().expect("paper object").len(), 14);
    assert_eq!(paper["source"], "campus-db-1");
    assert_eq!(paper["doi"], "10.1016/j.jpowsour.2021.123456");
    assert_eq!(paper["year"], 2021);
    assert_eq!(
        paper["authors"],
        json!(["Zhang, San", "Li, Si", "Wang, Wu"])
    );
    assert_eq!(paper["citationCount"], 37);
    assert_eq!(
        paper["tags"],
        json!(["radar", "hard carbon", "sodium-ion battery", "WOS"])
    );
    assert_eq!(
        paper["institutions"],
        json!(["Qingdao University", "Shandong University"])
    );

    // `accession` is stored even though the list shape does not expose it.
    let conn = Connection::open(tc.db_path()).expect("open database");
    let (accession, citation_count, tags_json, institutions_json): (String, i64, String, String) =
        conn.query_row(
            "SELECT accession, citation_count, tags_json, institutions_json \
             FROM papers WHERE project_id = ?1",
            [&project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("read stored metadata");
    assert_eq!(accession, "WOS:001234567800001");
    assert_eq!(citation_count, 37);
    assert_eq!(
        tags_json,
        r#"["radar","hard carbon","sodium-ion battery","WOS"]"#
    );
    assert_eq!(
        institutions_json,
        r#"["Qingdao University","Shandong University"]"#
    );
}

#[test]
fn caller_source_and_tags_win_and_non_wos_defaults_to_campus() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "caller metadata");
    let ris = WOS_RIS.replace("AN  - WOS:001234567800001\r\n", "");
    let result = import_ris_with(&tc, &project_id, &ris, "my-lab", &["imported"]);
    assert_eq!(result["imported"], 1);
    let paper = &papers(&tc, &project_id)[0];
    assert_eq!(paper["source"], "my-lab");
    assert_eq!(
        paper["tags"],
        json!(["imported", "hard carbon", "sodium-ion battery"])
    );

    let plain_project = create_project(&tc, "plain defaults");
    let plain = "TY  - JOUR\nTI  - A plain record\nAU  - Ada Lovelace; Grace Hopper\n\
                 PY  - 2019\nJO  - Test Journal\nDO  - 10.1000/plain\n\
                 AB  - Abstract text.\nUR  - https://example.org/plain\nER  - \n";
    let result = import_ris(&tc, &plain_project, plain);
    assert_eq!(result["imported"], 1);
    let paper = &papers(&tc, &plain_project)[0];
    assert_eq!(paper["source"], "campus");
    assert_eq!(paper["authors"], json!(["Ada Lovelace", "Grace Hopper"]));
    assert_eq!(paper["tags"], json!([]));
    assert_eq!(paper["institutions"], json!([]));
}

#[test]
fn dedupe_prefers_doi_then_title_across_and_within_batches() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "dedupe");
    let ris = "TY  - JOUR\nTI  - Hard carbon anodes\nDO  - 10.1016/j.jpowsour.2021.123456\nER  - \n\
               TY  - JOUR\nTI  - Another title\nDO  - https://doi.org/10.1016/J.JPOWSOUR.2021.123456\nER  - \n\
               TY  - JOUR\nTI  - Same Title\nAU  - A\nER  - \n\
               TY  - JOUR\nTI  - same title!\nAU  - B\nER  - \n";
    assert_eq!(
        import_ris(&tc, &project_id, ris),
        json!({ "imported": 2, "duplicates": 2 })
    );
    assert_eq!(
        import_ris(&tc, &project_id, ris),
        json!({ "imported": 0, "duplicates": 4 })
    );
    assert_eq!(papers(&tc, &project_id).len(), 2);
}

#[test]
fn ris_record_and_size_limits_are_enforced() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "limits");

    let five_hundred: String = (0..500)
        .map(|index| format!("TY  - JOUR\nTI  - Record {index}\nDO  - 10.1000/r{index}\nER  - \n"))
        .collect();
    assert_eq!(import_ris(&tc, &project_id, &five_hundred)["imported"], 500);

    let five_hundred_one: String = (0..=500)
        .map(|index| format!("TY  - JOUR\nTI  - Extra {index}\nDO  - 10.1000/x{index}\nER  - \n"))
        .collect();
    assert_eq!(
        tc.err(
            "papers.importRis",
            json!({ "projectId": project_id, "ris": five_hundred_one }),
        ),
        "invalid_params"
    );

    let oversized = format!(
        "TY  - JOUR\nTI  - {}\nER  - \n",
        "A".repeat(sciark_core::papers::MAX_RIS_BYTES)
    );
    assert_eq!(
        tc.err(
            "papers.importRis",
            json!({ "projectId": project_id, "ris": oversized }),
        ),
        "invalid_params"
    );
}

#[test]
fn import_ris_validation_and_unknown_project() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "validation");
    assert_eq!(
        tc.err("papers.importRis", json!({ "projectId": "  ", "ris": "x" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "papers.importRis",
            json!({ "projectId": project_id, "ris": "  \n " }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "papers.importRis",
            json!({ "projectId": project_id, "ris": "JA  - only noise\nER  - \n" }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "papers.importRis",
            json!({ "projectId": "missing", "ris": WOS_RIS }),
        ),
        "not_found"
    );
    assert!(papers(&tc, &project_id).is_empty());
}

#[test]
fn legacy_papers_table_is_extended_additively() {
    let tc = TestCore::new();
    let project_id = create_project(&tc, "legacy");
    {
        let conn = Connection::open(tc.db_path()).expect("open database");
        conn.execute_batch(&format!(
            "CREATE TABLE papers (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                title TEXT NOT NULL,
                authors TEXT NOT NULL DEFAULT '[]',
                year INTEGER,
                venue TEXT NOT NULL DEFAULT '',
                doi TEXT,
                abstract TEXT NOT NULL DEFAULT '',
                url TEXT,
                source TEXT NOT NULL DEFAULT 'manual',
                tags TEXT NOT NULL DEFAULT '[]',
                citation_count INTEGER,
                added_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT INTO papers
                (id, project_id, title, authors, year, venue, doi, abstract, url,
                 source, tags, citation_count, added_at, updated_at)
            VALUES
                ('legacy-1', '{project_id}', 'Legacy paper', '[\"Legacy Author\"]',
                 2019, '', NULL, '', NULL, 'manual', '[\"legacy\"]', 7,
                 '2024-01-01T00:00:00.000Z', '2024-01-01T00:00:00.000Z');"
        ))
        .expect("create legacy table");
    }

    let result = import_ris(&tc, &project_id, WOS_RIS);
    assert_eq!(result, json!({ "imported": 1, "duplicates": 0 }));

    let conn = Connection::open(tc.db_path()).expect("open database");
    let mut stmt = conn
        .prepare("PRAGMA table_info(papers)")
        .expect("table info");
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("column names");
    for required in [
        "authors",
        "tags",
        "citation_count",
        "added_at",
        "updated_at",
        "tags_json",
        "institutions_json",
        "accession",
    ] {
        assert!(
            columns.iter().any(|column| column == required),
            "missing {required}: {columns:?}"
        );
    }

    let listed = papers(&tc, &project_id);
    assert_eq!(listed.len(), 2);
    let legacy = paper_by_title(&listed, "Legacy paper");
    assert_eq!(legacy["tags"], json!(["legacy"]));
    assert_eq!(legacy["citationCount"], 7);
    assert_eq!(legacy["institutions"], json!([]));
    assert_eq!(legacy["authors"], json!(["Legacy Author"]));
    let imported = paper_by_title(&listed, "Hard carbon anodes for sodium-ion batteries");
    assert_eq!(
        imported["institutions"],
        json!(["Qingdao University", "Shandong University"])
    );
}

#[test]
fn campus_sources_expose_the_33_source_catalog() {
    let tc = TestCore::new();
    let result = tc.ok("literature.campusSources", json!({}));
    let sources = result["sources"].as_array().expect("sources array");
    assert_eq!(sources.len(), 33, "{sources:?}");

    let mut ids = HashSet::new();
    let mut groups = std::collections::BTreeMap::new();
    let mut manual = 0;
    for source in sources {
        let id = source["id"].as_str().expect("id");
        assert!(ids.insert(id.to_string()), "duplicate id {id}");
        assert!(!source["label"].as_str().expect("label").trim().is_empty());
        *groups
            .entry(source["group"].as_str().expect("group").to_string())
            .or_insert(0) += 1;
        if source["manual"] == true {
            manual += 1;
        }
        if let Some(url) = source["searchUrl"].as_str() {
            assert!(url.starts_with("http"), "{id}: {url}");
            assert!(!url.contains("token="), "{id} must not carry credentials");
        }
    }
    assert_eq!(manual, 14, "{sources:?}");
    assert_eq!(groups.get("channel"), Some(&3));
    assert_eq!(groups.get("foreign"), Some(&10));
    assert_eq!(groups.get("chinese"), Some(&10));
    assert_eq!(groups.get("trial"), Some(&10));

    assert_eq!(sources[0]["id"], "campus-cnki");
    assert_eq!(sources[1]["id"], "campus-wanfang");
    assert_eq!(sources[2]["id"], "campus-scholar");
    let mut db_ids: Vec<&str> = sources
        .iter()
        .filter_map(|source| source["id"].as_str())
        .filter(|id| id.starts_with("campus-db-"))
        .collect();
    db_ids.sort();
    assert_eq!(db_ids.len(), 30);
    assert!(db_ids.contains(&"campus-db-1"), "{db_ids:?}");
    assert!(db_ids.contains(&"campus-db-30"), "{db_ids:?}");

    let science_direct = sources
        .iter()
        .find(|source| source["id"] == "campus-db-2")
        .expect("ScienceDirect");
    assert_eq!(science_direct["label"], "ScienceDirect");
    assert_eq!(science_direct["manual"], false);
    assert_eq!(
        science_direct["searchUrl"],
        "https://www.sciencedirect.com/search?qs={q}"
    );
    let wos = sources
        .iter()
        .find(|source| source["id"] == "campus-db-1")
        .expect("Web of Science");
    assert_eq!(wos["manual"], true);
}
