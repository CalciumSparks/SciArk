//! M12 consistency regressions: atomic editor decisions, anchor-aware suggestion dedupe,
//! non-destructive long-form rebuilds, transactional checkpoint updates and ordered progress.

mod common;

use std::sync::Barrier;

use common::TestCore;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, draft_id: Option<&str>, sections: Value) -> String {
    let mut draft = json!({
        "title": "一致性演示",
        "sections": sections,
        "latexSource": ""
    });
    if let Some(id) = draft_id {
        draft["id"] = json!(id);
    }
    let saved = tc.ok(
        "drafts.save",
        json!({ "projectId": project, "draft": draft }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn editor_content(tc: &TestCore, project: &str, draft: &str) -> String {
    tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    )["sections"][0]["content"]
        .as_str()
        .expect("section content")
        .to_string()
}

fn suggestions(tc: &TestCore, project: &str, draft: &str) -> Vec<Value> {
    tc.ok(
        "editor.listSuggestions",
        json!({ "projectId": project, "draftId": draft, "limit": 100 }),
    )["suggestions"]
        .as_array()
        .expect("suggestions")
        .clone()
}

fn event_kinds(tc: &TestCore, project: &str, draft: &str) -> Vec<String> {
    tc.ok(
        "editor.events",
        json!({ "projectId": project, "draftId": draft, "limit": 100 }),
    )["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|event| event["kind"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn open_db(tc: &TestCore) -> Connection {
    Connection::open(tc.db_path()).expect("open test database")
}

fn chapters(tc: &TestCore, project: &str) -> Vec<Value> {
    tc.ok("longform.get", json!({ "projectId": project }))["blueprint"]["chapters"]
        .as_array()
        .expect("chapters")
        .clone()
}

fn by_section<'a>(chapters: &'a [Value], key: &str) -> &'a Value {
    chapters
        .iter()
        .find(|chapter| chapter["sectionKey"].as_str() == Some(key))
        .unwrap_or_else(|| panic!("missing chapter for section {key}: {chapters:?}"))
}

fn id_of(chapter: &Value) -> &str {
    chapter["id"].as_str().expect("chapter id")
}

#[test]
fn suggest_counts_only_new_records_anchored_to_current_paragraph() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Suggestion anchor");
    let content = "综上所述，样本量很小，因此结论仍需验证。";
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": content }]),
    );
    let params = json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" });
    let first = tc.ok("editor.suggest", params.clone());
    assert_eq!(first["created"].as_i64(), Some(1));
    assert_eq!(first["skipped"].as_i64(), Some(0));
    let first_record = first["suggestions"][0].clone();
    assert_eq!(first_record["originalText"], content);

    let repeat = tc.ok("editor.suggest", params.clone());
    assert_eq!(repeat["created"].as_i64(), Some(0), "{repeat}");
    assert_eq!(repeat["skipped"].as_i64(), Some(1), "{repeat}");
    assert_eq!(repeat["suggestions"][0]["id"], first_record["id"]);
    assert_eq!(suggestions(&tc, &project, &draft).len(), 1);

    // Same stock-phrase proposal, but the paragraph (and therefore its anchor hash) changed.
    let changed = "综上所述， 样本量很小，因此结论仍需验证。";
    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([{ "key": "intro", "title": "引言", "content": changed }]),
    );
    let after_edit = tc.ok("editor.suggest", params);
    assert_eq!(after_edit["created"].as_i64(), Some(1), "{after_edit}");
    assert_eq!(after_edit["skipped"].as_i64(), Some(0), "{after_edit}");
    let second_record = after_edit["suggestions"][0].clone();
    assert_ne!(second_record["id"], first_record["id"]);
    assert_ne!(second_record["baseHash"], first_record["baseHash"]);
    assert_eq!(second_record["originalText"], changed);
    assert_eq!(second_record["proposedText"], first_record["proposedText"]);
    assert_eq!(suggestions(&tc, &project, &draft).len(), 2);
}

#[test]
fn create_suggestion_reuses_pending_only_for_the_same_paragraph() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Suggestion dedupe");
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": "原文段落。" }]),
    );
    let make = |original: &str, rationale: &str| {
        tc.ok(
            "editor.createSuggestion",
            json!({
                "projectId": project,
                "draftId": draft,
                "sectionKey": "intro",
                "blockIndex": 0,
                "originalText": original,
                "proposedText": "改写后的段落。",
                "rationale": rationale,
                "source": "manual"
            }),
        )
    };
    let first = make("原文段落。", "第一版");
    let reused = make("原文段落。", "第二版");
    assert_eq!(reused["id"], first["id"]);
    assert_eq!(reused["rationale"], "第一版");

    let changed = "原文段落，已修订。";
    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([{ "key": "intro", "title": "引言", "content": changed }]),
    );
    let fresh = make("", "针对新段落");
    assert_ne!(fresh["id"], first["id"]);
    assert_ne!(fresh["baseHash"], first["baseHash"]);
    assert_eq!(fresh["originalText"], changed);
    assert_eq!(fresh["rationale"], "针对新段落");
    let pending = tc.ok(
        "editor.listSuggestions",
        json!({ "projectId": project, "draftId": draft, "status": "pending" }),
    );
    assert_eq!(pending["suggestions"].as_array().map(Vec::len), Some(2));
}

#[test]
fn decide_checks_optional_draft_id_without_breaking_omitted_field() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Decide draft guard");
    let original = "综上所述，样本量很小，因此结论仍需验证。";
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": original }]),
    );
    let suggestion = tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    )["suggestions"][0]
        .clone();
    let other_draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "other", "title": "其他", "content": "其他段落。" }]),
    );
    let mismatch = tc.err(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": other_draft,
            "suggestionId": suggestion["id"],
            "decision": "accept"
        }),
    );
    assert_eq!(mismatch, "invalid_params");
    let pending = suggestions(&tc, &project, &draft);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["status"], "pending");
    assert_eq!(editor_content(&tc, &project, &draft), original);

    let accepted = tc.ok(
        "editor.decide",
        json!({
            "projectId": project,
            "suggestionId": suggestion["id"],
            "decision": "accept"
        }),
    );
    assert_eq!(accepted["applied"], true);
    assert_eq!(accepted["suggestion"]["status"], "accepted");
    assert_eq!(
        editor_content(&tc, &project, &draft),
        "样本量很小，因此结论仍需验证。"
    );
}

#[test]
fn accept_rolls_back_status_draft_provenance_and_event_together() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Atomic accept");
    let original = "综上所述，样本量很小，因此结论仍需验证。";
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": original }]),
    );
    let suggestion = tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    )["suggestions"][0]
        .clone();
    open_db(&tc)
        .execute_batch(
            "CREATE TRIGGER m12_fail_accept_event BEFORE INSERT ON editor_events \
             WHEN NEW.kind = 'accepted' \
             BEGIN SELECT RAISE(ABORT, 'injected accept failure'); END;",
        )
        .expect("install accept failure trigger");

    let decide = json!({
        "projectId": project,
        "draftId": draft,
        "suggestionId": suggestion["id"],
        "decision": "accept"
    });
    assert_eq!(tc.err("editor.decide", decide.clone()), "storage_error");

    let pending = suggestions(&tc, &project, &draft);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["status"], "pending");
    assert_eq!(pending[0]["decidedAt"], Value::Null);
    assert_eq!(editor_content(&tc, &project, &draft), original);
    let provenance = tc.ok(
        "editor.provenance",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(provenance["paragraphs"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        provenance["summary"]["acceptedSuggestion"].as_i64(),
        Some(0)
    );
    let kinds = event_kinds(&tc, &project, &draft);
    assert!(kinds.iter().any(|kind| kind == "created"), "{kinds:?}");
    assert!(!kinds.iter().any(|kind| kind == "accepted"), "{kinds:?}");

    open_db(&tc)
        .execute_batch("DROP TRIGGER m12_fail_accept_event;")
        .expect("drop accept failure trigger");
    let accepted = tc.ok("editor.decide", decide);
    assert_eq!(accepted["applied"], true);
    assert_eq!(accepted["suggestion"]["status"], "accepted");
    assert_eq!(
        editor_content(&tc, &project, &draft),
        "样本量很小，因此结论仍需验证。"
    );
    let provenance = tc.ok(
        "editor.provenance",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(
        provenance["summary"]["acceptedSuggestion"].as_i64(),
        Some(1)
    );
    let kinds = event_kinds(&tc, &project, &draft);
    assert_eq!(kinds.iter().filter(|kind| *kind == "accepted").count(), 1);
}

#[test]
fn reject_rolls_back_its_status_and_event_together() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Atomic reject");
    let original = "综上所述，样本量很小，因此结论仍需验证。";
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": original }]),
    );
    let suggestion = tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    )["suggestions"][0]
        .clone();
    open_db(&tc)
        .execute_batch(
            "CREATE TRIGGER m12_fail_reject_event BEFORE INSERT ON editor_events \
             WHEN NEW.kind = 'rejected' \
             BEGIN SELECT RAISE(ABORT, 'injected reject failure'); END;",
        )
        .expect("install reject failure trigger");
    let decide = json!({
        "projectId": project,
        "draftId": draft,
        "suggestionId": suggestion["id"],
        "decision": "reject"
    });
    assert_eq!(tc.err("editor.decide", decide.clone()), "storage_error");
    let pending = suggestions(&tc, &project, &draft);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["status"], "pending");
    assert_eq!(pending[0]["decidedAt"], Value::Null);
    let kinds = event_kinds(&tc, &project, &draft);
    assert!(!kinds.iter().any(|kind| kind == "rejected"), "{kinds:?}");

    open_db(&tc)
        .execute_batch("DROP TRIGGER m12_fail_reject_event;")
        .expect("drop reject failure trigger");
    let rejected = tc.ok("editor.decide", decide);
    assert_eq!(rejected["suggestion"]["status"], "rejected");
    assert_eq!(rejected["applied"], false);
    assert_eq!(editor_content(&tc, &project, &draft), original);
    let kinds = event_kinds(&tc, &project, &draft);
    assert_eq!(kinds.iter().filter(|kind| *kind == "rejected").count(), 1);
}

#[test]
fn concurrent_accepts_apply_the_suggestion_exactly_once() {
    for round in 0..4 {
        let tc = TestCore::new();
        let project = new_project(&tc, "Concurrent accept");
        let draft = save_draft(
            &tc,
            &project,
            None,
            json!([{
                "key": "intro",
                "title": "引言",
                "content": "综上所述，样本量很小，因此结论仍需验证。"
            }]),
        );
        let suggestion = tc.ok(
            "editor.suggest",
            json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
        )["suggestions"][0]
            .clone();
        let suggestion_id = suggestion["id"]
            .as_str()
            .expect("suggestion id")
            .to_string();
        let barrier = Barrier::new(2);
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..2)
                .map(|_| {
                    let tc = &tc;
                    let barrier = &barrier;
                    let project = project.as_str();
                    let draft = draft.as_str();
                    let suggestion_id = suggestion_id.as_str();
                    scope.spawn(move || {
                        barrier.wait();
                        tc.call(
                            "editor.decide",
                            json!({
                                "projectId": project,
                                "draftId": draft,
                                "suggestionId": suggestion_id,
                                "decision": "accept"
                            }),
                        )
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("decision thread"))
                .collect::<Vec<_>>()
        });
        let mut successes = 0;
        let mut refusals = 0;
        for (status, value) in &results {
            assert_eq!(*status, 0, "{value}");
            if value["ok"] == true {
                successes += 1;
                assert_eq!(value["result"]["applied"], true);
                assert_eq!(value["result"]["suggestion"]["status"], "accepted");
            } else {
                refusals += 1;
                assert_eq!(value["error"]["code"], "invalid_params", "{value}");
            }
        }
        assert_eq!(successes, 1, "round {round}: {results:?}");
        assert_eq!(refusals, 1, "round {round}: {results:?}");

        let listed = suggestions(&tc, &project, &draft);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["status"], "accepted");
        assert_eq!(
            editor_content(&tc, &project, &draft),
            "样本量很小，因此结论仍需验证。"
        );
        let kinds = event_kinds(&tc, &project, &draft);
        assert_eq!(
            kinds.iter().filter(|kind| *kind == "accepted").count(),
            1,
            "round {round}: {kinds:?}"
        );
        let provenance = tc.ok(
            "editor.provenance",
            json!({ "projectId": project, "draftId": draft }),
        );
        assert_eq!(
            provenance["summary"]["acceptedSuggestion"].as_i64(),
            Some(1)
        );
    }
}

#[test]
fn rebuild_preserves_matched_chapters_and_drops_untouched_unmapped_ones() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Longform rebuild");
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([
            { "key": "intro", "title": "引言", "content": "研究背景。" },
            { "key": "method", "title": "方法", "content": "样本与变量。" },
            { "key": "old", "title": "旧章节", "content": "将被删除。" }
        ]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let before = chapters(&tc, &project);
    let intro_id = id_of(by_section(&before, "intro")).to_string();
    let method_id = id_of(by_section(&before, "method")).to_string();
    let old_id = id_of(by_section(&before, "old")).to_string();
    let intro_words = by_section(&before, "intro")["words"].as_i64().unwrap();

    tc.ok(
        "longform.chapter",
        json!({
            "projectId": project,
            "chapterId": intro_id,
            "status": "drafting",
            "targetWords": 4500,
            "purpose": "交代问题",
            "note": "保留这条批注",
            "evidence": { "papers": 9, "citations": 8, "figures": 4 }
        }),
    );
    let digested = tc.ok(
        "longform.digest",
        json!({
            "projectId": project,
            "chapterId": method_id,
            "summary": "方法初稿 checkpoint",
            "citations": 2,
            "words": 900,
            "markDone": true
        }),
    );
    assert_eq!(digested["chapter"]["status"], "done");

    // Reorder sections, rename one, add a new one and remove "old" on the same draft.
    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([
            { "key": "method", "title": "方法（修订）", "content": "新的方法内容长一些。" },
            { "key": "intro", "title": "引言", "content": "更长的研究背景与问题。" },
            { "key": "results", "title": "结果", "content": "新结果段落。" }
        ]),
    );
    let rebuilt = tc.ok("longform.build", json!({ "projectId": project }));
    let after = rebuilt["blueprint"]["chapters"]
        .as_array()
        .expect("chapters")
        .clone();
    assert_eq!(after.len(), 3);
    assert!(!after.iter().any(|chapter| id_of(chapter) == old_id));

    let method = by_section(&after, "method");
    assert_eq!(id_of(method), method_id);
    assert_eq!(method["order"].as_i64(), Some(1));
    assert_eq!(method["title"], "方法（修订）");
    assert_eq!(method["status"], "done");
    assert_eq!(method["words"].as_i64(), Some(900));

    let intro = by_section(&after, "intro");
    assert_eq!(id_of(intro), intro_id);
    assert_eq!(intro["order"].as_i64(), Some(2));
    assert_eq!(intro["status"], "drafting");
    // Targets are derived from current section words unless the caller supplies targetWords.
    assert_eq!(intro["targetWords"].as_i64(), Some(100));
    assert_eq!(intro["purpose"], "交代问题");
    assert_eq!(intro["note"], "保留这条批注");
    assert_eq!(
        intro["contract"],
        json!({ "papers": 9, "citations": 8, "figures": 4 })
    );
    assert_eq!(intro["words"].as_i64(), Some(intro_words));

    let results = by_section(&after, "results");
    assert_eq!(results["status"], "planned");
    assert_eq!(
        results["contract"],
        json!({ "papers": 5, "citations": 3, "figures": 1 })
    );
    assert!(results["words"].as_i64().unwrap_or(0) > 0);
    assert_eq!(results["order"].as_i64(), Some(3));

    let listed = tc.ok(
        "longform.digests",
        json!({ "projectId": project, "chapterId": method_id }),
    );
    assert_eq!(listed["digests"][0]["summary"], "方法初稿 checkpoint");
    assert_eq!(listed["digests"].as_array().map(Vec::len), Some(1));

    let again = tc.ok("longform.build", json!({ "projectId": project }));
    let stable = again["blueprint"]["chapters"].as_array().expect("chapters");
    assert_eq!(stable.len(), 3);
    assert_eq!(id_of(by_section(stable, "method")), method_id);
    assert_eq!(id_of(by_section(stable, "intro")), intro_id);
    assert_eq!(id_of(by_section(stable, "results")), id_of(results));
    assert_eq!(by_section(stable, "intro")["status"], "drafting");
    assert_eq!(by_section(stable, "intro")["note"], "保留这条批注");
}

#[test]
fn rebuild_keeps_unmatched_chapters_with_digests_or_progress() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Longform unmatched");
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([
            { "key": "keep", "title": "保留", "content": "当前保留的章节。" },
            { "key": "history", "title": "历史", "content": "带检查点的章节。" },
            { "key": "finished", "title": "完成", "content": "已完成的章节。" }
        ]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let before = chapters(&tc, &project);
    let history_id = id_of(by_section(&before, "history")).to_string();
    let finished_id = id_of(by_section(&before, "finished")).to_string();
    let digested = tc.ok(
        "longform.digest",
        json!({
            "projectId": project,
            "chapterId": history_id,
            "summary": "历史章节的检查点",
            "citations": 1,
            "words": 500
        }),
    );
    assert_eq!(digested["chapter"]["status"], "planned");
    assert_eq!(digested["chapter"]["words"].as_i64(), Some(500));
    tc.ok(
        "longform.chapter",
        json!({ "projectId": project, "chapterId": finished_id, "status": "done" }),
    );

    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([
            { "key": "keep", "title": "保留", "content": "修改后的保留章节。" },
            { "key": "next", "title": "新章", "content": "新加入的章节。" }
        ]),
    );
    let rebuilt = tc.ok("longform.build", json!({ "projectId": project }));
    let after = rebuilt["blueprint"]["chapters"]
        .as_array()
        .expect("chapters")
        .clone();
    assert_eq!(after.len(), 4, "{after:?}");
    assert_eq!(by_section(&after, "keep")["order"].as_i64(), Some(1));
    assert_eq!(by_section(&after, "next")["order"].as_i64(), Some(2));

    let history = by_section(&after, "history");
    assert_eq!(id_of(history), history_id);
    assert_eq!(history["order"].as_i64(), Some(3));
    assert_eq!(history["status"], "planned");
    assert_eq!(history["words"].as_i64(), Some(500));
    let finished = by_section(&after, "finished");
    assert_eq!(id_of(finished), finished_id);
    assert_eq!(finished["order"].as_i64(), Some(4));
    assert_eq!(finished["status"], "done");

    let listed = tc.ok("longform.digests", json!({ "projectId": project }));
    assert_eq!(listed["digests"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["digests"][0]["chapterId"], history_id);

    let again = tc.ok("longform.build", json!({ "projectId": project }));
    let stable = again["blueprint"]["chapters"].as_array().expect("chapters");
    assert_eq!(stable.len(), 4);
    assert_eq!(
        stable
            .iter()
            .filter(|chapter| id_of(chapter) == history_id)
            .count(),
        1
    );
    assert_eq!(
        stable
            .iter()
            .filter(|chapter| id_of(chapter) == finished_id)
            .count(),
        1
    );

    // Re-adding a removed section reconnects its preserved chapter instead of duplicating it.
    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([
            { "key": "history", "title": "历史（回归）", "content": "重新加入的章节。" },
            { "key": "keep", "title": "保留", "content": "修改后的保留章节。" },
            { "key": "next", "title": "新章", "content": "新加入的章节。" }
        ]),
    );
    let readded = tc.ok("longform.build", json!({ "projectId": project }));
    let final_chapters = readded["blueprint"]["chapters"]
        .as_array()
        .expect("chapters");
    assert_eq!(final_chapters.len(), 4);
    let history = by_section(final_chapters, "history");
    assert_eq!(id_of(history), history_id);
    assert_eq!(history["order"].as_i64(), Some(1));
    assert_eq!(history["title"], "历史（回归）");
    assert_eq!(history["words"].as_i64(), Some(500));
    assert_eq!(
        final_chapters
            .iter()
            .filter(|chapter| id_of(chapter) == history_id)
            .count(),
        1
    );
}

#[test]
fn build_honors_explicit_targets_and_uses_documented_derived_range() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Longform targets");
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([
            { "key": "tiny", "title": "极短", "content": "字" },
            { "key": "medium", "title": "中等", "content": "字".repeat(400) },
            { "key": "huge", "title": "很长", "content": "字".repeat(12_000) }
        ]),
    );
    assert!(!draft.is_empty());
    let first = tc.ok("longform.build", json!({ "projectId": project }));
    let initial = first["blueprint"]["chapters"].as_array().expect("chapters");
    assert_eq!(initial[0]["targetWords"].as_i64(), Some(100));
    assert_eq!(initial[1]["targetWords"].as_i64(), Some(800));
    assert_eq!(initial[2]["targetWords"].as_i64(), Some(20_000));
    let ids: Vec<String> = initial
        .iter()
        .map(|chapter| id_of(chapter).to_string())
        .collect();

    let invalid = tc.err(
        "longform.build",
        json!({ "projectId": project, "targetWords": 50 }),
    );
    assert_eq!(invalid, "invalid_params");
    let unchanged = chapters(&tc, &project);
    assert_eq!(unchanged[0]["targetWords"].as_i64(), Some(100));

    let explicit = tc.ok(
        "longform.build",
        json!({ "projectId": project, "targetWords": 5000 }),
    );
    let explicit_chapters = explicit["blueprint"]["chapters"]
        .as_array()
        .expect("chapters");
    for (index, chapter) in explicit_chapters.iter().enumerate() {
        assert_eq!(chapter["targetWords"].as_i64(), Some(5000));
        assert_eq!(id_of(chapter), ids[index]);
    }
    assert_eq!(
        explicit["blueprint"]["volumes"][0]["targetWords"].as_i64(),
        Some(15_000)
    );

    let no_draft = new_project(&tc, "Longform placeholder target");
    let placeholder = tc.ok(
        "longform.build",
        json!({ "projectId": no_draft, "targetWords": 2500 }),
    );
    assert_eq!(
        placeholder["blueprint"]["chapters"][0]["targetWords"].as_i64(),
        Some(2500)
    );
    assert_eq!(placeholder["blueprint"]["chapters"][0]["title"], "正文");
}

#[test]
fn save_validates_order_and_progress_resumes_by_order_with_persisted_totals() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Longform order");
    tc.ok("longform.build", json!({ "projectId": project }));
    let volume = json!([{ "id": "main", "title": "正文", "targetWords": 20_000 }]);
    let chapter_a = |order: i64| {
        json!({
            "id": "chapter-a",
            "order": order,
            "volumeId": "main",
            "title": "后章",
            "sectionKey": "a",
            "targetWords": 1000,
            "status": "planned",
            "contract": { "papers": 1, "citations": 2, "figures": 3 },
            "purpose": "",
            "note": "",
            "words": 100
        })
    };
    let chapter_b = |order: i64| {
        json!({
            "id": "chapter-b",
            "order": order,
            "volumeId": "main",
            "title": "前章",
            "sectionKey": "b",
            "targetWords": 2000,
            "status": "planned",
            "contract": { "papers": 4, "citations": 5, "figures": 6 },
            "purpose": "",
            "note": "",
            "words": 200
        })
    };
    let chapter_done = |order: i64| {
        json!({
            "id": "chapter-done",
            "order": order,
            "volumeId": "main",
            "title": "已完成",
            "sectionKey": "done",
            "targetWords": 3000,
            "status": "done",
            "contract": { "papers": 0, "citations": 0, "figures": 0 },
            "purpose": "",
            "note": "",
            "words": 50
        })
    };
    tc.ok(
        "longform.save",
        json!({
            "projectId": project,
            "title": "顺序计划",
            "volumes": volume,
            "chapters": [chapter_a(20), chapter_b(5), chapter_done(8)]
        }),
    );

    let negative = tc.err(
        "longform.save",
        json!({
            "projectId": project,
            "title": "坏计划",
            "volumes": volume,
            "chapters": [chapter_a(-1), chapter_b(5), chapter_done(8)]
        }),
    );
    assert_eq!(negative, "invalid_params");
    let duplicate = tc.err(
        "longform.save",
        json!({
            "projectId": project,
            "title": "坏计划",
            "volumes": volume,
            "chapters": [chapter_a(20), chapter_b(20), chapter_done(8)]
        }),
    );
    assert_eq!(duplicate, "invalid_params");
    let unchanged = chapters(&tc, &project);
    assert_eq!(unchanged.len(), 3);
    assert_eq!(unchanged[0]["id"], "chapter-a");
    assert_eq!(unchanged[0]["order"].as_i64(), Some(20));

    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["built"], true);
    assert_eq!(progress["chapters"].as_i64(), Some(3));
    assert_eq!(progress["words"].as_i64(), Some(350));
    assert_eq!(progress["targetWords"].as_i64(), Some(6000));
    assert_eq!(progress["percent"].as_i64(), Some(6));
    assert_eq!(
        progress["evidence"],
        json!({ "papers": 5, "citations": 7, "figures": 9 })
    );
    assert_eq!(progress["nextChapter"]["id"], "chapter-b");
    assert_eq!(progress["nextChapter"]["status"], "planned");

    // Older/corrupt payloads may still tie on order. Resume must tie-break by id ascending,
    // regardless of the JSON array order or the input order used for save.
    let conn = open_db(&tc);
    let payload: String = conn
        .query_row(
            "SELECT payload FROM longform_blueprints WHERE project_id = ?1",
            params![&project],
            |row| row.get(0),
        )
        .expect("stored blueprint payload");
    let mut stored: Value = serde_json::from_str(&payload).expect("blueprint json");
    stored["chapters"] = json!([chapter_b(5), chapter_a(5), chapter_done(8)]);
    conn.execute(
        "UPDATE longform_blueprints SET payload = ?2 WHERE project_id = ?1",
        params![&project, stored.to_string()],
    )
    .expect("write tied payload");
    drop(conn);

    let tied = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(tied["nextChapter"]["id"], "chapter-a");
    assert_eq!(tied["words"].as_i64(), Some(350));
    assert_eq!(
        tied["evidence"],
        json!({ "papers": 5, "citations": 7, "figures": 9 })
    );
}

#[test]
fn digest_rolls_back_when_blueprint_persist_fails() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Atomic digest");
    save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": "研究背景。" }]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let before = chapters(&tc, &project);
    let chapter_id = before[0]["id"].as_str().expect("chapter id").to_string();
    let before_words = before[0]["words"].as_i64().expect("chapter words");
    open_db(&tc)
        .execute_batch(
            "CREATE TRIGGER m12_fail_blueprint_update BEFORE UPDATE ON longform_blueprints \
             BEGIN SELECT RAISE(ABORT, 'injected blueprint failure'); END;",
        )
        .expect("install blueprint failure trigger");
    let digest = json!({
        "projectId": project,
        "chapterId": chapter_id,
        "summary": "不应留下的检查点",
        "citations": 3,
        "words": 1200,
        "markDone": true
    });
    assert_eq!(tc.err("longform.digest", digest.clone()), "storage_error");
    let listed = tc.ok("longform.digests", json!({ "projectId": project }));
    assert_eq!(listed["digests"].as_array().map(Vec::len), Some(0));
    let after = chapters(&tc, &project);
    assert_eq!(after, before);
    assert_eq!(after[0]["status"], "planned");
    assert_eq!(after[0]["words"].as_i64(), Some(before_words));
    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["words"].as_i64(), Some(before_words));
    assert_eq!(progress["done"].as_i64(), Some(0));

    open_db(&tc)
        .execute_batch("DROP TRIGGER m12_fail_blueprint_update;")
        .expect("drop blueprint failure trigger");
    let written = tc.ok("longform.digest", digest);
    assert_eq!(written["chapter"]["words"].as_i64(), Some(1200));
    assert_eq!(written["chapter"]["status"], "done");
    let listed = tc.ok("longform.digests", json!({ "projectId": project }));
    assert_eq!(listed["digests"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["digests"][0]["summary"], "不应留下的检查点");
}

#[test]
fn chapter_save_and_build_failures_leave_the_stored_blueprint_untouched() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Atomic blueprint writes");
    let draft = save_draft(
        &tc,
        &project,
        None,
        json!([{ "key": "intro", "title": "引言", "content": "研究背景。" }]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let before = tc.ok("longform.get", json!({ "projectId": project }))["blueprint"].clone();
    let chapter = &before["chapters"][0];
    let chapter_id = chapter["id"].as_str().expect("chapter id").to_string();
    let original_target = chapter["targetWords"].as_i64().expect("target");
    open_db(&tc)
        .execute_batch(
            "CREATE TRIGGER m12_fail_blueprint_update BEFORE UPDATE ON longform_blueprints \
             BEGIN SELECT RAISE(ABORT, 'injected blueprint failure'); END;",
        )
        .expect("install blueprint failure trigger");

    let chapter_update = json!({
        "projectId": project,
        "chapterId": chapter_id,
        "status": "done",
        "targetWords": 7777,
        "purpose": "不应写入",
        "note": "不应写入"
    });
    assert_eq!(tc.err("longform.chapter", chapter_update), "storage_error");
    assert_eq!(
        tc.ok("longform.get", json!({ "projectId": project }))["blueprint"],
        before
    );

    let save_plan = json!({
        "projectId": project,
        "title": "不应保存",
        "volumes": [{ "id": "main", "title": "正文", "targetWords": 20_000 }],
        "chapters": [{
            "id": chapter_id,
            "order": 1,
            "volumeId": "main",
            "title": "被篡改的标题",
            "sectionKey": chapter["sectionKey"],
            "targetWords": original_target,
            "status": "done",
            "contract": chapter["contract"],
            "purpose": "不应保存",
            "note": "",
            "words": 999
        }]
    });
    assert_eq!(tc.err("longform.save", save_plan), "storage_error");
    assert_eq!(
        tc.ok("longform.get", json!({ "projectId": project }))["blueprint"],
        before
    );

    save_draft(
        &tc,
        &project,
        Some(&draft),
        json!([{ "key": "intro", "title": "引言（修订）", "content": "修订后的背景。" }]),
    );
    assert_eq!(
        tc.err("longform.build", json!({ "projectId": project })),
        "storage_error"
    );
    assert_eq!(
        tc.ok("longform.get", json!({ "projectId": project }))["blueprint"],
        before
    );

    open_db(&tc)
        .execute_batch("DROP TRIGGER m12_fail_blueprint_update;")
        .expect("drop blueprint failure trigger");
    let updated = tc.ok(
        "longform.chapter",
        json!({
            "projectId": project,
            "chapterId": chapter_id,
            "status": "drafting",
            "targetWords": 4321,
            "note": "现在可以写入"
        }),
    );
    assert_eq!(updated["chapter"]["status"], "drafting");
    assert_eq!(updated["chapter"]["targetWords"].as_i64(), Some(4321));
    assert_eq!(updated["chapter"]["note"], "现在可以写入");
}
