//! M2 `literature`: source catalogue contract, request validation and the pure
//! Crossref/OpenAlex parsing + dedupe pipeline. No test performs network I/O.

use serde_json::{json, Value};

use sciark_core::literature::{
    dedupe, normalize_doi, normalize_title_key, parse_crossref, parse_openalex, strip_markup,
    SearchRecord,
};

const CROSSREF: &str = include_str!("fixtures/crossref_works.json");
const OPENALEX: &str = include_str!("fixtures/openalex_works.json");

fn call(core: &sciark_core::Core, request: &str) -> (i32, Value) {
    let outcome = core.dispatch(request);
    (
        outcome.status,
        serde_json::from_str(&outcome.body).expect("dispatch body must be JSON"),
    )
}

fn empty_record() -> SearchRecord {
    SearchRecord {
        title: String::new(),
        authors: Vec::new(),
        year: None,
        venue: String::new(),
        doi: None,
        abstract_text: String::new(),
        url: None,
        source: "test".to_string(),
    }
}

#[test]
fn sources_follow_the_contract_and_disable_unimplemented_providers() {
    let core = sciark_core::Core::new(sciark_core::CorePaths::new(
        std::env::temp_dir().join("sciark-m2-literature-sources"),
        std::env::temp_dir()
            .join("sciark-m2-literature-sources")
            .join("sciark.db"),
    ));
    let (status, value) = call(&core, r#"{"id":1,"method":"literature.sources"}"#);
    assert_eq!(status, 0);
    assert_eq!(value["ok"], true, "{value}");
    let sources = value["result"]["sources"].as_array().unwrap();
    let ids: Vec<&str> = sources.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "crossref",
            "europepmc",
            "arxiv",
            "pubmed",
            "openalex",
            "doaj",
            "semanticscholar",
            "google-scholar",
            "google-research",
            "campus-cnki",
            "campus-wanfang",
            "campus-scholar"
        ]
    );

    for source in sources {
        let id = source["id"].as_str().unwrap();
        assert!(
            source["name"].as_str().is_some_and(|n| !n.is_empty()),
            "{source}"
        );
        assert_eq!(
            source["enabled"],
            json!(id == "crossref" || id == "openalex"),
            "{source}"
        );
        let campus = id.starts_with("campus-");
        assert_eq!(source["campus"], json!(campus), "{source}");
        if source["enabled"] == json!(false) {
            assert!(
                source["reason"].as_str().is_some_and(|r| !r.is_empty()),
                "disabled sources carry a reason: {source}"
            );
        }
    }
}

#[test]
fn invalid_search_requests_are_rejected_before_any_provider_call() {
    let core = sciark_core::Core::new(sciark_core::CorePaths::new(
        std::env::temp_dir().join("sciark-m2-literature-invalid"),
        std::env::temp_dir()
            .join("sciark-m2-literature-invalid")
            .join("sciark.db"),
    ));

    let cases = [
        json!({}),
        json!({ "query": "x" }),
        json!({ "query": 7 }),
        json!({ "query": "valid query", "sources": "crossref" }),
        json!({ "query": "valid query", "sources": ["crossref", 4] }),
        json!({ "query": "valid query", "sources": ["nope"] }),
        // Implemented in legacy desktop, not in native M2.
        json!({ "query": "valid query", "sources": ["pubmed"] }),
        json!({ "query": "valid query", "limit": 0 }),
        json!({ "query": "valid query", "limit": 51 }),
        json!({ "query": "valid query", "limit": "5" }),
    ];
    for params in cases {
        let (status, value) = call(
            &core,
            &json!({ "id": 1, "method": "literature.search", "params": params }).to_string(),
        );
        assert_eq!(status, 0, "{value}");
        assert_eq!(
            value["ok"], false,
            "expected rejection for {params}: {value}"
        );
        assert_eq!(
            value["error"]["code"], "invalid_params",
            "unexpected code for {params}: {value}"
        );
    }
}

#[test]
fn crossref_items_are_normalized() {
    let records = parse_crossref(CROSSREF).expect("valid crossref payload");
    assert_eq!(records.len(), 2);

    let first = &records[0];
    assert_eq!(first.title, "Hydrothermal vent ecology");
    assert_eq!(first.authors, vec!["Ada Lovelace"]);
    assert_eq!(first.year, Some(2024));
    assert_eq!(first.venue, "Deep Sea Letters");
    assert_eq!(first.doi.as_deref(), Some("10.1000/abc"));
    assert_eq!(first.abstract_text, "Vents host life.");
    assert_eq!(first.url.as_deref(), Some("https://doi.org/10.1000/abc"));
    assert_eq!(first.source, "crossref");

    let second = &records[1];
    assert_eq!(second.title, "Chemosynthesis in the dark");
    assert_eq!(second.authors, vec!["Sagan"]);
    assert_eq!(second.year, Some(1999));
    assert_eq!(second.doi, None);
    assert_eq!(second.abstract_text, "");
}

#[test]
fn openalex_items_are_normalized_and_abstracts_rebuilt() {
    let records = parse_openalex(OPENALEX).expect("valid openalex payload");
    assert_eq!(records.len(), 2);

    let first = &records[0];
    assert_eq!(first.title, "Hydrothermal vent ecology");
    assert_eq!(first.authors, vec!["Ada Lovelace"]);
    assert_eq!(first.year, Some(2024));
    assert_eq!(first.venue, "Deep Sea Letters");
    assert_eq!(first.doi.as_deref(), Some("10.1000/abc"));
    assert_eq!(first.abstract_text, "Vents host microbial life.");
    assert_eq!(first.url.as_deref(), Some("https://example.org/oa/1"));
    assert_eq!(first.source, "openalex");

    let second = &records[1];
    assert_eq!(second.title, "Attention Is All You Need");
    assert_eq!(second.year, Some(2017));
    assert_eq!(second.venue, "NeurIPS");
    assert_eq!(second.doi, None);
}

#[test]
fn records_are_deduped_by_doi_then_title_and_merged() {
    let mut records = parse_crossref(CROSSREF).unwrap();
    records.extend(parse_openalex(OPENALEX).unwrap());

    let (unique, duplicates) = dedupe(records);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 3);
    assert_eq!(unique[0].title, "Hydrothermal vent ecology");
    // The merged abstract is the longer one, regardless of which source came first.
    assert_eq!(unique[0].abstract_text, "Vents host microbial life.");
    assert_eq!(unique[0].source, "crossref");
}

#[test]
fn dedupe_fills_missing_fields_from_the_duplicate() {
    let mut primary = empty_record();
    primary.title = "Shared title".into();
    primary.source = "crossref".into();

    let mut duplicate = empty_record();
    duplicate.title = "SHARED  title".into();
    duplicate.venue = "A venue".into();
    duplicate.year = Some(2020);
    duplicate.doi = Some("10.1/late".into());

    let (unique, duplicates) = dedupe(vec![primary, duplicate]);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 1);
    assert_eq!(unique[0].source, "crossref");
    assert_eq!(unique[0].venue, "A venue");
    assert_eq!(unique[0].year, Some(2020));
    assert_eq!(unique[0].doi.as_deref(), Some("10.1/late"));
}

#[test]
fn normalization_helpers_match_the_legacy_rules() {
    assert_eq!(
        normalize_doi(" https://doi.org/10.1000/ABC ").as_deref(),
        Some("10.1000/abc")
    );
    assert_eq!(
        normalize_doi("http://dx.doi.org/10.1/X").as_deref(),
        Some("10.1/x")
    );
    assert_eq!(
        normalize_doi("10.1000/TRAILING.").as_deref(),
        Some("10.1000/trailing")
    );
    assert_eq!(normalize_doi("   "), None);

    assert_eq!(
        strip_markup("<i>Attention</i> &amp; memory"),
        "Attention & memory"
    );
    assert_eq!(
        normalize_title_key("<i>Attention</i> Is All You &amp; Need!"),
        "attentionisallyouandneed"
    );
    assert_eq!(normalize_title_key("  "), "");
}
