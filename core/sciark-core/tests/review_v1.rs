//! `review.run`: deterministic, neutral pre-submission review of a structured draft.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "复核测试课题" }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn import_paper(tc: &TestCore, project: &str, abstract_text: &str) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{
                "title": "Microplastic sedimentation in urban rivers",
                "authors": ["A. River"],
                "year": 2024,
                "venue": "Water",
                "doi": "10.1000/review",
                "abstract": abstract_text,
                "source": "manual"
            }]
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    listed["papers"][0]["id"]
        .as_str()
        .expect("paper id")
        .to_string()
}

fn passage_for(tc: &TestCore, project: &str, query: &str) -> String {
    tc.ok("index.sync", json!({ "projectId": project }));
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": query }),
    );
    found["hits"][0]["passageId"]
        .as_str()
        .expect("passage id")
        .to_string()
}

fn create_draft(tc: &TestCore, project: &str, sections: Value) -> String {
    let draft = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "title": "复核样稿",
            "sections": sections,
            "latexSource": "",
            "baseRevision": 0
        }),
    );
    draft["id"].as_str().expect("draft id").to_string()
}

fn find<'a>(review: &'a Value, title: &str) -> Vec<&'a Value> {
    review["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .filter(|finding| finding["title"].as_str() == Some(title))
        .collect()
}

#[test]
fn review_reports_numbers_overclaims_neutrality_and_pending_claims() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    import_paper(
        &tc,
        &project,
        "The dosage of 20 mg reduced turbidity by 35% in river samples.",
    );
    let passage_id = passage_for(&tc, &project, "turbidity");
    tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );

    let draft_id = create_draft(
        &tc,
        &project,
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "本研究首次发现，该方法使浊度降低 42.5%，并显著优于对照组。\n\n本研究存在样本量有限的局限。\n\n已有研究指出，该实验室发布的数据可能存在造假嫌疑，因此其结果需要谨慎对待，并在后续研究中重新核查原始记录。"
        }]),
    );
    let claim = tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "显著优于对照组",
            "passageId": passage_id,
            "relation": "support"
        }),
    );
    let claim_id = claim["id"].as_str().unwrap().to_string();

    let review = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(review["schema"], "sciark-review@1");
    assert_eq!(review["draftId"], draft_id.as_str());
    assert!(review["checkedAt"].as_str().is_some());

    // The 35% figure is supported by the active evidence quote; only 42.5% is flagged.
    let numbers = find(&review, "数字或统计表述未见于证据摘录");
    assert_eq!(numbers.len(), 1);
    assert_eq!(numbers[0]["category"], "statistics");
    assert_eq!(numbers[0]["severity"], "clarify");
    assert!(numbers[0]["observation"]
        .as_str()
        .unwrap()
        .contains("「42.5%」"));
    assert!(!numbers[0]["observation"].as_str().unwrap().contains("35%"));
    assert_eq!(numbers[0]["anchor"]["sectionKey"], "intro");
    assert_eq!(numbers[0]["anchor"]["paragraphIndex"], 0);
    assert_eq!(numbers[0]["anchor"]["sectionTitle"], "引言");

    let overclaims = find(&review, "绝对化或过度声称的表述");
    assert_eq!(overclaims.len(), 1);
    assert!(overclaims[0]["observation"]
        .as_str()
        .unwrap()
        .contains("「首次」"));

    // The accusatory word is reported as wording, never as a finding of misconduct.
    let neutrality = find(&review, "可能带有指控或主观定性色彩的措辞");
    assert_eq!(neutrality.len(), 1);
    assert!(neutrality[0]["observation"]
        .as_str()
        .unwrap()
        .contains("「造假」"));
    assert!(neutrality[0]["question"].as_str().unwrap().contains("转述"));

    // Paragraph 2 has no claim link at all, so the assertion wording is flagged once.
    let unsupported = find(&review, "事实或因果表述尚未连接证据");
    assert_eq!(unsupported.len(), 1);
    assert_eq!(unsupported[0]["anchor"]["paragraphIndex"], 2);
    // Paragraph 0 already has a claim link (pending) and is covered by the claim finding.
    assert!(unsupported
        .iter()
        .all(|finding| finding["anchor"]["paragraphIndex"] != 0));

    let pending = find(&review, "断言连接尚未确认");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["category"], "logic");
    assert!(pending[0]["observation"].as_str().unwrap().contains("支持"));

    // The second paragraph mentions 局限, so the limitation reminder stays silent.
    assert!(find(&review, "未发现局限性讨论").is_empty());
    assert!(find(&review, "章节尚未填写正文").is_empty());

    for finding in review["findings"].as_array().unwrap() {
        for field in ["observation", "alternative", "question", "title", "id"] {
            assert!(
                !finding[field].as_str().unwrap_or("").trim().is_empty(),
                "missing {field} in {finding}"
            );
        }
        assert!(["high", "clarify", "note"].contains(&finding["severity"].as_str().unwrap()));
    }

    let summary = &review["summary"];
    assert_eq!(summary["paragraphs"], 3);
    assert_eq!(summary["claims"], 1);
    assert_eq!(summary["pendingClaims"], 1);
    assert_eq!(summary["acceptedClaims"], 0);
    assert_eq!(summary["evidence"], 1);
    assert_eq!(summary["activeEvidence"], 1);
    assert_eq!(summary["staleEvidence"], 0);
    assert_eq!(summary["truncated"], false);
    let total = summary["total"].as_u64().unwrap() as usize;
    assert_eq!(total, review["findings"].as_array().unwrap().len());
    assert_eq!(
        total,
        summary["high"].as_u64().unwrap() as usize
            + summary["clarify"].as_u64().unwrap() as usize
            + summary["note"].as_u64().unwrap() as usize
    );
    let by_category = &summary["byCategory"];
    let category_sum: u64 = ["citation", "statistics", "logic", "language", "structure"]
        .iter()
        .map(|key| by_category[*key].as_u64().unwrap())
        .sum();
    assert_eq!(category_sum as usize, total);

    // Re-running over the same state gives byte-identical findings (checkedAt aside).
    let again = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(review["findings"], again["findings"]);
    assert_eq!(review["summary"], again["summary"]);

    // Rejecting the claim turns the pending finding into a "kept but rejected" note.
    tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": claim_id, "decision": "reject" }),
    );
    let after_reject = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert!(find(&after_reject, "断言连接尚未确认").is_empty());
    let rejected = find(&after_reject, "断言连接已被拒绝，正文仍保留该主张");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["severity"], "note");
}

#[test]
fn review_marks_stale_evidence_empty_sections_and_validates_inputs() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let paper = import_paper(&tc, &project, "Initial abstract about coagulation.");
    let quote = "Removal depends on dosage and flocculation time.";
    let fulltext = "Urban river study. ".repeat(8)
        + quote
        + " "
        + &"Additional methods and results. ".repeat(10);
    tc.ok(
        "fulltext.begin",
        json!({
            "projectId": project,
            "paperId": paper,
            "acquisition": "direct_pdf",
            "source": "arxiv",
            "url": "https://arxiv.org/pdf/2401.00002"
        }),
    );
    tc.ok(
        "fulltext.finish",
        json!({
            "projectId": project,
            "paperId": paper,
            "state": "parsed",
            "sha256": "b".repeat(64),
            "bytes": 12345,
            "pages": 3,
            "text": fulltext
        }),
    );
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "flocculation", "sourceType": "fulltext" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();
    tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id, "quote": quote }),
    );

    // Mutate the stored fulltext and resync so the evidence card becomes stale.
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open core db");
    let new_text = "Completely different fulltext. ".repeat(14);
    conn.execute(
        "UPDATE fulltext_records SET text=?1, chars=?2 WHERE project_id=?3 AND paper_id=?4",
        rusqlite::params![new_text, new_text.chars().count() as i64, project, paper],
    )
    .expect("mutate fulltext");
    tc.ok("index.sync", json!({ "projectId": project }));

    let draft_id = create_draft(
        &tc,
        &project,
        json!([
            { "key": "intro", "title": "引言", "content": "" },
            { "key": "discussion", "title": "讨论", "content": "   " }
        ]),
    );
    let review = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );

    let stale_cards = find(&review, "证据卡待复核");
    assert_eq!(stale_cards.len(), 1);
    assert_eq!(stale_cards[0]["anchor"]["paragraphIndex"], -1);
    assert_eq!(stale_cards[0]["anchor"]["sectionKey"], "");
    assert!(stale_cards[0]["observation"]
        .as_str()
        .unwrap()
        .contains("stale"));

    let empty_sections = find(&review, "章节尚未填写正文");
    assert_eq!(empty_sections.len(), 2);
    assert_eq!(empty_sections[0]["severity"], "note");
    assert!(find(&review, "未发现局限性讨论").is_empty());
    assert_eq!(review["summary"]["paragraphs"], 0);
    assert_eq!(review["summary"]["evidence"], 1);
    assert_eq!(review["summary"]["activeEvidence"], 0);
    assert_eq!(review["summary"]["staleEvidence"], 1);

    assert_eq!(
        tc.err("review.run", json!({ "projectId": "" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("review.run", json!({ "projectId": "missing-project" })),
        "not_found"
    );

    let empty_project = new_project(&tc);
    assert_eq!(
        tc.err("review.run", json!({ "projectId": empty_project })),
        "not_found"
    );
}

#[test]
fn review_distinguishes_stale_claims_from_out_of_range_anchors() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    import_paper(
        &tc,
        &project,
        "Flocculation removes turbidity; dosage matters for removal efficiency.",
    );
    let passage_id = passage_for(&tc, &project, "flocculation");
    let draft_id = create_draft(
        &tc,
        &project,
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "第一段主张：效果依赖投加量。\n\n第二段主张：浊度随投加量下降。"
        }]),
    );
    let first = tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "效果依赖投加量",
            "passageId": passage_id,
            "relation": "support"
        }),
    );
    let second = tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 1,
            "claimText": "浊度随投加量下降",
            "passageId": passage_id,
            "relation": "support"
        }),
    );
    let first_id = first["id"].as_str().unwrap().to_string();
    let second_id = second["id"].as_str().unwrap().to_string();

    // Shrink the section to one paragraph and rewrite it: claim 1's text disappears and
    // claim 2's block index is now outside the section.
    let current = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    let revision = current["revision"].as_i64().unwrap();
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "baseRevision": revision,
            "content": "改写后的唯一段落，不再包含旧断言。"
        }),
    );
    // Accepting claim 1 re-checks its text and marks it stale.
    let stale = tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": first_id, "decision": "accept" }),
    );
    assert_eq!(stale["status"], "stale");

    let review = tc.ok("review.run", json!({ "projectId": project }));
    assert_eq!(review["draftId"], draft_id.as_str());

    let stale_findings = find(&review, "断言连接已过期");
    assert_eq!(stale_findings.len(), 1);
    assert_eq!(stale_findings[0]["severity"], "high");
    assert_eq!(stale_findings[0]["anchor"]["paragraphIndex"], 0);

    let out_of_range = find(&review, "断言锚点已超出当前章节");
    assert_eq!(out_of_range.len(), 1);
    assert_eq!(out_of_range[0]["severity"], "clarify");
    assert_eq!(out_of_range[0]["anchor"]["paragraphIndex"], 1);
    assert!(out_of_range[0]["observation"]
        .as_str()
        .unwrap()
        .contains("第 1 段"));
    let _ = second_id;

    // Findings are ordered by severity: high first, then clarify, then note.
    let severities: Vec<&str> = review["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["severity"].as_str().unwrap())
        .collect();
    let rank = |s: &str| match s {
        "high" => 0,
        "clarify" => 1,
        _ => 2,
    };
    assert!(severities
        .windows(2)
        .all(|pair| rank(pair[0]) <= rank(pair[1])));
}

#[test]
fn review_decisions_track_progress_and_are_keyed_by_finding_fingerprint() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    import_paper(
        &tc,
        &project,
        "The dosage of 20 mg reduced turbidity by 35% in river samples.",
    );
    let passage_id = passage_for(&tc, &project, "turbidity");
    tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let draft_id = create_draft(
        &tc,
        &project,
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "本研究存在样本量有限的局限，并首次报告该方法使浊度降低 42.5%。"
        }]),
    );

    let review = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    let findings = review["findings"].as_array().unwrap();
    assert!(findings.len() >= 2);
    for finding in findings {
        assert_eq!(finding["disposition"], "pending");
        assert_eq!(finding["note"], "");
        let fingerprint = finding["fingerprint"].as_str().unwrap();
        assert_eq!(fingerprint.len(), 16);
        assert!(fingerprint.chars().all(|c| c.is_ascii_hexdigit()));
    }
    let numbers = find(&review, "数字或统计表述未见于证据摘录");
    assert_eq!(numbers.len(), 1);
    let numbers_fingerprint = numbers[0]["fingerprint"].as_str().unwrap().to_string();
    let total = review["summary"]["total"].as_u64().unwrap() as usize;
    assert_eq!(review["summary"]["reviewed"], 0);
    assert_eq!(
        review["summary"]["byDisposition"]["pending"]
            .as_u64()
            .unwrap() as usize,
        total
    );
    assert_eq!(review["summary"]["byDisposition"]["resolved"], 0);

    // Record a disposition with a note; re-running annotates the same finding.
    let decided = tc.ok(
        "review.decide",
        json!({
            "projectId": project,
            "fingerprint": numbers_fingerprint,
            "disposition": "needs_material",
            "note": "补充原文表格中的百分比来源"
        }),
    );
    assert_eq!(decided["fingerprint"], numbers_fingerprint.as_str());
    assert_eq!(decided["disposition"], "needs_material");
    assert_eq!(decided["note"], "补充原文表格中的百分比来源");

    let annotated = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    let updated_numbers = find(&annotated, "数字或统计表述未见于证据摘录");
    assert_eq!(updated_numbers[0]["disposition"], "needs_material");
    assert_eq!(updated_numbers[0]["note"], "补充原文表格中的百分比来源");
    assert_eq!(annotated["summary"]["reviewed"], 1);
    assert_eq!(annotated["summary"]["byDisposition"]["needsMaterial"], 1);
    assert_eq!(
        annotated["summary"]["byDisposition"]["pending"]
            .as_u64()
            .unwrap() as usize,
        total - 1
    );

    // Upsert the same fingerprint to another disposition: still one reviewed finding.
    tc.ok(
        "review.decide",
        json!({
            "projectId": project,
            "fingerprint": numbers_fingerprint,
            "disposition": "false_positive",
            "note": ""
        }),
    );
    let flipped = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(flipped["summary"]["reviewed"], 1);
    assert_eq!(flipped["summary"]["byDisposition"]["falsePositive"], 1);
    assert_eq!(flipped["summary"]["byDisposition"]["needsMaterial"], 0);

    // Decisions are scoped to the project ledger.
    let other_project = new_project(&tc);
    let other_draft = create_draft(
        &tc,
        &other_project,
        json!([{ "key": "intro", "title": "引言", "content": "本研究存在局限，并首次报告 42.5% 的提升。" }]),
    );
    let other = tc.ok(
        "review.run",
        json!({ "projectId": other_project, "draftId": other_draft }),
    );
    assert_eq!(other["summary"]["reviewed"], 0);

    // Resetting to pending removes the stored decision.
    tc.ok(
        "review.decide",
        json!({
            "projectId": project,
            "fingerprint": numbers_fingerprint,
            "disposition": "pending"
        }),
    );
    let reset = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(reset["summary"]["reviewed"], 0);
    assert_eq!(reset["summary"]["byDisposition"]["pending"], total as u64);

    // Validation: dispositions, fingerprints and project existence.
    assert_eq!(
        tc.err(
            "review.decide",
            json!({ "projectId": project, "fingerprint": numbers_fingerprint, "disposition": "done" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "review.decide",
            json!({ "projectId": project, "fingerprint": "not hex!", "disposition": "resolved" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "review.decide",
            json!({ "projectId": "missing-project", "fingerprint": numbers_fingerprint, "disposition": "resolved" })
        ),
        "not_found"
    );

    // cannot_verify is an accepted disposition (from the "对个数" recompute vocabulary).
    let verify = tc.ok(
        "review.decide",
        json!({
            "projectId": project,
            "fingerprint": numbers_fingerprint,
            "disposition": "cannot_verify",
            "note": "原文未提供分母"
        }),
    );
    assert_eq!(verify["disposition"], "cannot_verify");
    let final_review = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(final_review["summary"]["byDisposition"]["cannotVerify"], 1);
    assert_eq!(final_review["summary"]["reviewed"], 1);
}
