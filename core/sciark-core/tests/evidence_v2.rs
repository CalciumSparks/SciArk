//! Evidence ledger, hybrid retrieval, vector guards and claim anchors.

mod common;

use common::TestCore;
use serde_json::json;

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "Evidence desk" }))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn import_papers(tc: &TestCore, project: &str) -> (String, String) {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [
                {
                    "title": "Microplastic sedimentation in urban rivers",
                    "authors": ["A. River"],
                    "year": 2024,
                    "venue": "Water",
                    "doi": "10.1000/micro",
                    "abstract": "Microplastics in urban rivers reduce sedimentation through coagulation and change turbidity. Removal depends on dosage and flocculation time.",
                    "source": "manual"
                },
                {
                    "title": "钠离子电池硬碳负极首效衰减",
                    "authors": ["王舟"],
                    "year": 2025,
                    "venue": "储能学报",
                    "doi": "10.1000/sodium",
                    "abstract": "钠离子电池硬碳负极首效衰减与闭孔结构及 SEI 成膜密切相关，预钠化可以改善可逆容量。",
                    "source": "manual"
                }
            ]
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    let papers = listed["papers"].as_array().unwrap();
    let micro = papers
        .iter()
        .find(|p| p["title"].as_str().unwrap().contains("Microplastic"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let sodium = papers
        .iter()
        .find(|p| p["title"].as_str().unwrap().contains("钠离子"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    (micro, sodium)
}

fn begin_fulltext(tc: &TestCore, project: &str, paper: &str, text: &str) {
    tc.ok(
        "fulltext.begin",
        json!({
            "projectId": project,
            "paperId": paper,
            "acquisition": "direct_pdf",
            "source": "arxiv",
            "url": "https://arxiv.org/pdf/2401.00001"
        }),
    );
    tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "a".repeat(64),
            "bytes": 12345,
            "pages": 3,
            "text": text
        }),
    );
}

#[test]
fn lexical_search_works_for_english_and_chinese() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (micro, sodium) = import_papers(&tc, &project);

    let english = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "microplastics sedimentation turbidity" }),
    );
    assert_eq!(english["hits"][0]["paperId"], micro.as_str());
    assert_eq!(english["hits"][0]["sourceType"], "abstract");
    assert!(!english["hits"].as_array().unwrap().is_empty());

    let chinese = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "钠离子电池 首效 闭孔" }),
    );
    assert_eq!(chinese["hits"][0]["paperId"], sodium.as_str());
    assert!(chinese["hits"][0]["scores"]["lexical"].as_f64().unwrap() > 0.0);

    let filtered = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "coagulation", "paperId": micro }),
    );
    assert!(filtered["hits"]
        .as_array()
        .unwrap()
        .iter()
        .all(|hit| hit["paperId"] == micro.as_str()));
}

#[test]
fn vector_round_trip_validates_hash_and_fuses_with_lexical() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (micro, sodium) = import_papers(&tc, &project);
    let pending = tc.ok(
        "index.pending",
        json!({ "projectId": project, "modelId": "test-embed-2d", "limit": 20 }),
    );
    let items = pending["pending"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let mut vectors = Vec::new();
    for item in items {
        let paper = item["paperId"].as_str().unwrap();
        let vector = if paper == micro {
            vec![1.0f32, 0.0]
        } else {
            vec![0.0f32, 1.0]
        };
        vectors.push(json!({
            "passageId": item["passageId"],
            "textHash": item["textHash"],
            "vector": vector
        }));
    }
    let written = tc.ok(
        "index.putVectors",
        json!({ "projectId": project, "modelId": "test-embed-2d", "items": vectors }),
    );
    assert_eq!(written["written"], 2);

    // Changing a passage hash after embedding is a conflict.
    let mut bad = vectors[0].clone();
    bad["textHash"] = json!("deadbeef");
    assert_eq!(
        tc.err(
            "index.putVectors",
            json!({ "projectId": project, "modelId": "test-embed-2d", "items": [bad] })
        ),
        "conflict"
    );

    // Pure vector semantics: an unrelated query still finds the semantically nearest paper.
    let semantic = tc.ok(
        "search.query",
        json!({
            "projectId": project,
            "query": "zzzz unrelated tokens",
            "modelId": "test-embed-2d",
            "queryVector": [0.99, 0.01],
            "limit": 5
        }),
    );
    let hits = semantic["hits"].as_array().unwrap();
    assert_eq!(hits[0]["paperId"], micro.as_str());
    assert!(hits[0]["matchedBy"]
        .as_array()
        .unwrap()
        .contains(&json!("vector")));
    assert!(hits.iter().all(|hit| hit["matchedBy"]
        .as_array()
        .unwrap()
        .contains(&json!("vector"))));

    // Hybrid mode combines channels for a matching lexical query.
    let hybrid = tc.ok(
        "search.query",
        json!({
            "projectId": project,
            "query": "sodium hard carbon",
            "modelId": "test-embed-2d",
            "queryVector": [0.0, 1.0],
            "limit": 5
        }),
    );
    assert_eq!(hybrid["hits"][0]["paperId"], sodium.as_str());

    // Pending vectors for a new model lists every passage again; old models stay isolated.
    let pending_new = tc.ok(
        "index.pending",
        json!({ "projectId": project, "modelId": "other-model" }),
    );
    assert_eq!(pending_new["pending"].as_array().unwrap().len(), 2);
    let status = tc.ok("index.status", json!({ "projectId": project }));
    assert_eq!(status["vectors"], 2);
    assert_eq!(status["models"][0]["modelId"], "test-embed-2d");
    assert_eq!(status["models"][0]["dim"], 2);
}

#[test]
fn evidence_requires_exact_quote_and_goes_stale_when_source_changes() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (micro, _) = import_papers(&tc, &project);
    let quote = "Removal depends on dosage and flocculation time.";
    let fulltext = "Urban river study. ".repeat(8)
        + quote
        + " "
        + &"Additional methods and results. ".repeat(10);
    begin_fulltext(&tc, &project, &micro, &fulltext);
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "flocculation", "sourceType": "fulltext" }),
    );
    assert!(
        !found["hits"].as_array().unwrap().is_empty(),
        "unexpected search response: {found}"
    );
    let hit = &found["hits"][0];
    let passage_id = hit["passageId"].as_str().unwrap().to_string();
    assert_eq!(hit["sourceType"], "fulltext");
    assert_eq!(hit["locator"]["section"], "fulltext");

    let rejected = tc.err(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id, "quote": "this sentence is not in the source" }),
    );
    assert_eq!(rejected, "invalid_params");

    let card = tc.ok(
        "evidence.create",
        json!({
            "projectId": project,
            "passageId": passage_id,
            "quote": quote,
            "note": "dose-dependent",
            "tags": ["coagulation", "dose"]
        }),
    );
    assert_eq!(card["status"], "active");
    assert_eq!(card["paperId"], micro.as_str());
    assert_eq!(card["quote"], quote);
    let card_id = card["id"].as_str().unwrap().to_string();
    let listed = tc.ok("evidence.list", json!({ "projectId": project }));
    assert_eq!(listed["cards"].as_array().unwrap().len(), 1);
    let updated = tc.ok(
        "evidence.update",
        json!({ "projectId": project, "id": card_id, "note": "revised note", "tags": ["dose"] }),
    );
    assert_eq!(updated["note"], "revised note");
    assert_eq!(updated["tags"][0], "dose");

    // Change the stored fulltext behind the index and sync: old evidence must be stale.
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open core db for fixture mutation");
    let new_text = "Completely different fulltext. ".repeat(14);
    conn.execute(
        "UPDATE fulltext_records SET text=?1, chars=?2 WHERE project_id=?3 AND paper_id=?4",
        rusqlite::params![new_text, new_text.chars().count() as i64, project, micro],
    )
    .expect("mutate fulltext fixture");
    let synced = tc.ok("index.sync", json!({ "projectId": project }));
    assert!(synced["updated"].as_u64().unwrap() >= 1 || synced["deleted"].as_u64().unwrap() >= 1);
    let stale = tc.ok(
        "evidence.list",
        json!({ "projectId": project, "status": "stale" }),
    );
    assert_eq!(stale["cards"].as_array().unwrap().len(), 1);
    let revalidated = tc.ok(
        "evidence.revalidate",
        json!({ "projectId": project, "id": card_id }),
    );
    assert_eq!(revalidated["status"], "stale");
    let deleted = tc.ok(
        "evidence.delete",
        json!({ "projectId": project, "id": card_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "evidence.delete",
            json!({ "projectId": project, "id": card_id })
        ),
        "not_found"
    );
}

#[test]
fn claim_links_are_anchored_to_blocks_and_go_stale_after_edit() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (_micro, _) = import_papers(&tc, &project);
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "coagulation dosage" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();
    let draft = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "Claims",
                "sections": [{
                    "key": "intro",
                    "title": "引言",
                    "content": "背景段落。\n\n微塑料会改变絮凝沉降，但效果依赖投加量。"
                }],
                "latexSource": ""
            }
        }),
    );
    let draft_id = draft["id"].as_str().unwrap().to_string();
    let link = tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 1,
            "claimText": "效果依赖投加量",
            "passageId": passage_id,
            "relation": "support",
            "score": 0.82,
            "modelId": "manual-test"
        }),
    );
    assert_eq!(link["status"], "proposed");
    assert_eq!(link["relation"], "support");
    let link_id = link["id"].as_str().unwrap().to_string();
    let accepted = tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": link_id, "decision": "accept" }),
    );
    assert_eq!(accepted["status"], "accepted");
    assert_eq!(
        tc.err(
            "claims.decide",
            json!({ "projectId": project, "id": link_id, "decision": "accept" })
        ),
        "invalid_params"
    );

    let second = tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 1,
            "claimText": "效果依赖投加量",
            "passageId": passage_id,
            "relation": "contradict"
        }),
    );
    let second_id = second["id"].as_str().unwrap().to_string();
    // Edit the block through document.apply; accepting the old claim must become stale.
    let current = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "baseRevision": current["revision"],
            "sections": [{
                "key": "intro",
                "title": "引言",
                "content": "背景段落。\n\n这句已被完全改写。"
            }]
        }),
    );
    let stale = tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": second_id, "decision": "accept" }),
    );
    assert_eq!(stale["status"], "stale");
    let listed = tc.ok(
        "claims.list",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(listed["claims"].as_array().unwrap().len(), 2);
    // Unanchored claims are rejected before insert.
    let rejected = tc.err(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "效果依赖投加量",
            "passageId": passage_id
        }),
    );
    assert_eq!(rejected, "invalid_params");
}
