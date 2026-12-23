//! Phase 4 (0.27.0): writing guard — diff preview, partial adoption/revert, literacy
//! diagnostics, longform audit, bilingual ledger and external reference classification.
//! Offline temporary databases only; no test performs network I/O.

mod common;

use common::TestCore;
use rusqlite::Connection;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, content: &str) -> String {
    let saved = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "写作护栏演示",
                "sections": [{ "key": "intro", "title": "引言", "content": content }],
                "latexSource": ""
            }
        }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn open_db(tc: &TestCore) -> Connection {
    Connection::open(tc.db_path()).expect("open test db")
}

fn create_live_draft(tc: &TestCore, project: &str, sections: Value) -> String {
    let result = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "title": "写作护栏",
            "sections": sections,
            "latexSource": "",
            "baseRevision": 0
        }),
    );
    result["id"].as_str().expect("draft id").to_string()
}

// ---------------------------------------------------------------------------
// Migration 007
// ---------------------------------------------------------------------------

#[test]
fn migration_007_tables_indexes_ledger_and_idempotent() {
    let tc = TestCore::new();
    let _project = new_project(&tc, "Migration 007");
    let _ = tc.ok("projects.list", json!({}));
    let _ = tc.ok("projects.list", json!({}));
    let conn = open_db(&tc);
    for table in ["editor_applications", "bilingual_paragraphs"] {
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
            "SELECT COUNT(*) FROM _sciark_migrations WHERE id='007_writing_guard'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ledger, 1);
    let index: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_editor_applications_draft'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1);
    let mut stmt = conn
        .prepare("PRAGMA table_info(editor_applications)")
        .unwrap();
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for column in [
        "suggestion_id",
        "project_id",
        "draft_id",
        "section_key",
        "block_index",
        "original_text",
        "applied_text",
        "applied_hash",
        "hunks_json",
        "created_at",
    ] {
        assert!(columns.contains(&column.to_string()), "missing {column}");
    }
    let backups = std::fs::read_dir(tc.dir().join("backups")).expect("backup dir");
    assert!(backups.count() >= 1);
}

// ---------------------------------------------------------------------------
// editor.previewDiff
// ---------------------------------------------------------------------------

#[test]
fn preview_diff_identical_and_replacement_stats_and_guard() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Preview");
    let same = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": "样本量很小。", "proposedText": "样本量很小。" }),
    );
    assert_eq!(same["schema"], "sciark-editor@1");
    assert_eq!(same["same"], true);
    assert_eq!(same["hunks"].as_array().unwrap().len(), 1);
    assert_eq!(same["hunks"][0]["kind"], "equal");
    assert_eq!(same["guard"]["ok"], true);
    assert_eq!(same["guard"]["summary"], "原文与建议相同。");
    assert_eq!(same["stats"]["equalChars"], 6);

    let changed = tc.ok(
        "editor.previewDiff",
        json!({
            "projectId": project,
            "originalText": "A 1 [P1] B C",
            "proposedText": "A 1 [P1] X C"
        }),
    );
    assert_eq!(changed["same"], false);
    let hunks = changed["hunks"].as_array().unwrap();
    assert!(hunks
        .iter()
        .any(|hunk| hunk["kind"] == "delete" && hunk["original"] == "B"));
    assert!(hunks
        .iter()
        .any(|hunk| hunk["kind"] == "insert" && hunk["proposed"] == "X"));
    for (index, hunk) in hunks.iter().enumerate() {
        assert_eq!(hunk["index"].as_i64(), Some(index as i64));
    }
    let stats = &changed["stats"];
    assert_eq!(stats["originalChars"], 12);
    assert_eq!(stats["proposedChars"], 12);
    assert_eq!(
        stats["equalChars"].as_i64().unwrap() + stats["deletedChars"].as_i64().unwrap(),
        12
    );
    assert_eq!(
        stats["equalChars"].as_i64().unwrap() + stats["insertedChars"].as_i64().unwrap(),
        12
    );
    assert_eq!(stats["deletedChars"], 1);
    assert_eq!(stats["insertedChars"], 1);
    assert_eq!(changed["guard"]["ok"], true);

    let unsafe_rewrite = tc.ok(
        "editor.previewDiff",
        json!({
            "projectId": project,
            "originalText": "样本量为 120 例[P1]，没有显著差异。",
            "proposedText": "样本量很多，差异显著。"
        }),
    );
    assert_eq!(unsafe_rewrite["guard"]["ok"], false);
    let violations = unsafe_rewrite["guard"]["violations"].as_array().unwrap();
    assert!(
        violations.iter().any(|v| v["code"] == "number_dropped"),
        "{violations:?}"
    );
    assert!(unsafe_rewrite["guard"]["summary"]
        .as_str()
        .unwrap()
        .starts_with("保真校验未通过："));

    let repeat = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": "A 1 [P1] B C", "proposedText": "A 1 [P1] X C" }),
    );
    assert_eq!(repeat["hunks"], changed["hunks"]);
}

#[test]
fn preview_diff_validation_suggestion_source_and_large_fallback() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Preview errors");
    assert_eq!(
        tc.err(
            "editor.previewDiff",
            json!({ "projectId": project, "originalText": "a" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("editor.previewDiff", json!({ "projectId": "" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "editor.previewDiff",
            json!({ "projectId": project, "suggestionId": "missing" })
        ),
        "not_found"
    );
    let huge = "a".repeat(20_001);
    assert_eq!(
        tc.err(
            "editor.previewDiff",
            json!({ "projectId": project, "originalText": huge, "proposedText": "b" })
        ),
        "invalid_params"
    );
    let draft = save_draft(&tc, &project, "A 1 [P1] B C");
    let suggestion = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "proposedText": "A 1 [P1] X C",
            "source": "manual"
        }),
    );
    let by_suggestion = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "suggestionId": suggestion["id"] }),
    );
    let direct = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": "A 1 [P1] B C", "proposedText": "A 1 [P1] X C" }),
    );
    assert_eq!(by_suggestion["hunks"], direct["hunks"]);
    assert_eq!(by_suggestion["stats"], direct["stats"]);
    // Deletion of the whole proposed text is previewed as delete-only, but the guard notes
    // that the proposal is empty.
    let deletion = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": "一些文字", "proposedText": "" }),
    );
    assert_eq!(deletion["same"], false);
    assert_eq!(deletion["guard"]["ok"], false);
    assert!(deletion["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|hunk| hunk["kind"] != "equal"));
    // Large-text fallback uses common prefix/suffix trimming and stays deterministic.
    let prefix = "甲".repeat(5_000);
    let suffix = "丙".repeat(5_000);
    let original = format!("{prefix}中间旧内容{suffix}");
    let proposed = format!("{prefix}中间新内容{suffix}");
    let first = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": original, "proposedText": proposed }),
    );
    let second = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "originalText": original, "proposedText": proposed }),
    );
    assert_eq!(first["hunks"], second["hunks"]);
    assert!(first["hunks"].as_array().unwrap().len() <= 4);
}

// ---------------------------------------------------------------------------
// editor.applyPartial / editor.revert
// ---------------------------------------------------------------------------

#[test]
fn full_accept_then_revert_restores_original_and_second_revert_fails() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Revert full");
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{ "key": "intro", "title": "引言", "content": "综上所述，样本量很小，因此结论仍需验证。" }]),
    );
    let suggestion = tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    )["suggestions"][0]
        .clone();
    let accepted = tc.ok(
        "editor.decide",
        json!({ "projectId": project, "draftId": draft, "suggestionId": suggestion["id"], "decision": "accept" }),
    );
    assert_eq!(accepted["applied"], true);
    let history_after_accept = tc.ok(
        "document.history",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(history_after_accept["revision"], 2);
    let conn = open_db(&tc);
    let applied_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM editor_applications", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(applied_count, 1);

    let reverted = tc.ok(
        "editor.revert",
        json!({ "projectId": project, "draftId": draft, "suggestionId": suggestion["id"] }),
    );
    assert_eq!(reverted["reverted"], true);
    assert_eq!(reverted["reason"], "");
    assert_eq!(reverted["suggestion"]["status"], "accepted");
    assert_eq!(
        reverted["draft"]["sections"][0]["content"],
        "综上所述，样本量很小，因此结论仍需验证。"
    );
    // Revert appended a restore revision through the dispatcher.
    let history = tc.ok(
        "document.history",
        json!({ "projectId": project, "draftId": draft }),
    );
    let revisions = history["revisions"].as_array().unwrap();
    assert_eq!(history["revision"], 3, "{history}");
    assert!(revisions
        .iter()
        .any(|rev| rev["kind"] == "restore" && rev["label"] == "撤回已采纳建议"));
    assert_eq!(
        tc.err(
            "editor.revert",
            json!({ "projectId": project, "draftId": draft, "suggestionId": suggestion["id"] })
        ),
        "invalid_params"
    );
    // baseRevision guard works when supplied and matches.
    let conflict = tc.err(
        "editor.revert",
        json!({ "projectId": project, "draftId": draft, "suggestionId": suggestion["id"], "baseRevision": 0 }),
    );
    assert_eq!(conflict, "invalid_params");
}

#[test]
fn partial_apply_merges_selected_hunks_tracks_revision_and_provenance() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Partial");
    let original = "A 1 [P1] B C";
    let proposed = "A 1 [P1] X C";
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{ "key": "intro", "title": "引言", "content": original }]),
    );
    let suggestion = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": original,
            "proposedText": proposed,
            "source": "ai"
        }),
    );
    let preview = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "suggestionId": suggestion["id"] }),
    );
    let insert_index = preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hunk| hunk["kind"] == "insert")
        .and_then(|hunk| hunk["index"].as_i64())
        .expect("insert hunk");

    let applied = tc.ok(
        "editor.applyPartial",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": suggestion["id"],
            "selectedHunks": [insert_index]
        }),
    );
    assert_eq!(applied["applied"], true);
    assert_eq!(applied["suggestion"]["status"], "accepted");
    assert_eq!(applied["appliedHunks"], json!([insert_index]));
    let delete_index = preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hunk| hunk["kind"] == "delete")
        .and_then(|hunk| hunk["index"].as_i64())
        .expect("delete hunk");
    assert_eq!(applied["mergedText"], "A 1 [P1] BX C");
    assert_eq!(applied["skippedHunks"], json!([delete_index]));
    assert_eq!(applied["draft"]["sections"][0]["content"], "A 1 [P1] BX C");
    let history_after_partial = tc.ok(
        "document.history",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(history_after_partial["revision"], 2);

    let conn = open_db(&tc);
    let (applied_text, applied_hash, hunks_json): (String, String, String) = conn
        .query_row(
            "SELECT applied_text, applied_hash, hunks_json FROM editor_applications WHERE suggestion_id=?1",
            [suggestion["id"].as_str().unwrap()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(applied_text, "A 1 [P1] BX C");
    assert_eq!(applied_hash.len(), 64);
    assert_eq!(hunks_json, format!("[{insert_index}]"));

    let events = tc.ok(
        "editor.events",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert!(events["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|event| event["kind"] == "accepted_partial"));
    let provenance = tc.ok(
        "editor.provenance",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(
        provenance["paragraphs"][0]["provenance"],
        "accepted_suggestion"
    );

    // Patch the paragraph, then revert must conflict because the anchor changed.
    let patched = tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "content": "被手动改过的段落。",
            "baseRevision": 2
        }),
    );
    assert_eq!(patched["revision"], 3);
    let conflict = tc.err(
        "editor.revert",
        json!({ "projectId": project, "suggestionId": suggestion["id"] }),
    );
    assert_eq!(conflict, "conflict");
    let after_conflict = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(
        after_conflict["sections"][0]["content"],
        "被手动改过的段落。"
    );
}

#[test]
fn partial_apply_validates_selection_guard_stale_and_revert_base_revision() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Partial errors");
    let original = "A 1 [P1] B C";
    let proposed = "A 1 [P1] X C";
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{ "key": "intro", "title": "引言", "content": original }]),
    );
    let suggestion = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "proposedText": proposed,
            "source": "manual"
        }),
    );
    let preview = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "suggestionId": suggestion["id"] }),
    );
    let equal_index = preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hunk| hunk["kind"] == "equal")
        .and_then(|hunk| hunk["index"].as_i64())
        .expect("equal hunk");
    let changed_index = preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hunk| hunk["kind"] != "equal")
        .and_then(|hunk| hunk["index"].as_i64())
        .expect("changed hunk");
    for bad in [
        json!([]),
        json!([changed_index, changed_index]),
        json!([equal_index]),
        json!([99]),
    ] {
        let err = tc.err(
            "editor.applyPartial",
            json!({
                "projectId": project,
                "suggestionId": suggestion["id"],
                "selectedHunks": bad
            }),
        );
        assert_eq!(err, "invalid_params", "{bad}");
    }
    // A manual proposal that drops a number is allowed to exist but fails the partial guard.
    let unsafe_draft = save_draft(&tc, &project, "样本量为 120 例[P1]。");
    let unsafe_suggestion = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": unsafe_draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "proposedText": "样本量很多，差异显著。",
            "source": "manual"
        }),
    );
    let unsafe_preview = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "suggestionId": unsafe_suggestion["id"] }),
    );
    let unsafe_changed: Vec<i64> = unsafe_preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|hunk| hunk["kind"] != "equal")
        .filter_map(|hunk| hunk["index"].as_i64())
        .collect();
    let guard_err = tc.err(
        "editor.applyPartial",
        json!({
            "projectId": project,
            "suggestionId": unsafe_suggestion["id"],
            "selectedHunks": unsafe_changed
        }),
    );
    assert_eq!(guard_err, "invalid_params");
    // Selecting only the delete hunk leaves an empty merge and is rejected by the guard too.
    let delete_indices: Vec<i64> = unsafe_preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|hunk| hunk["kind"] == "delete")
        .filter_map(|hunk| hunk["index"].as_i64())
        .collect();
    assert_eq!(
        tc.err(
            "editor.applyPartial",
            json!({
                "projectId": project,
                "suggestionId": unsafe_suggestion["id"],
                "selectedHunks": delete_indices
            })
        ),
        "invalid_params"
    );

    // Stale suggestion: edit the paragraph after the suggestion was written.
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "content": "A 1 [P1] 已经变了 C",
            "baseRevision": 1
        }),
    );
    let stale = tc.ok(
        "editor.applyPartial",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": suggestion["id"],
            "selectedHunks": [changed_index]
        }),
    );
    assert_eq!(stale["applied"], false);
    assert_eq!(stale["suggestion"]["status"], "stale");
    assert_eq!(stale["draft"], Value::Null);
    assert_eq!(stale["mergedText"], "");
    assert!(stale["appliedHunks"].as_array().unwrap().is_empty());
    let all_changed: Vec<i64> = preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|hunk| hunk["kind"] != "equal")
        .filter_map(|hunk| hunk["index"].as_i64())
        .collect();
    assert_eq!(stale["skippedHunks"], json!(all_changed));
    let unchanged = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(unchanged["sections"][0]["content"], "A 1 [P1] 已经变了 C");
    assert_eq!(
        tc.err(
            "editor.applyPartial",
            json!({
                "projectId": project,
                "suggestionId": suggestion["id"],
                "selectedHunks": [changed_index]
            })
        ),
        "invalid_params",
        "stale suggestion is no longer pending"
    );

    // Apply a fresh suggestion, then verify baseRevision conflict on revert.
    let fresh = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "proposedText": "A 1 [P1] 新的 C",
            "source": "manual"
        }),
    );
    let fresh_preview = tc.ok(
        "editor.previewDiff",
        json!({ "projectId": project, "suggestionId": fresh["id"] }),
    );
    let fresh_changed: Vec<i64> = fresh_preview["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|hunk| hunk["kind"] != "equal")
        .filter_map(|hunk| hunk["index"].as_i64())
        .collect();
    let applied = tc.ok(
        "editor.applyPartial",
        json!({
            "projectId": project,
            "suggestionId": fresh["id"],
            "selectedHunks": fresh_changed
        }),
    );
    assert_eq!(applied["applied"], true);
    let conflict = tc.err(
        "editor.revert",
        json!({ "projectId": project, "suggestionId": fresh["id"], "baseRevision": 1 }),
    );
    assert_eq!(conflict, "conflict");
    let reverted = tc.ok(
        "editor.revert",
        json!({ "projectId": project, "suggestionId": fresh["id"], "baseRevision": 3 }),
    );
    assert_eq!(reverted["reverted"], true);
    assert_eq!(reverted["suggestion"]["status"], "accepted");
    assert_eq!(
        reverted["draft"]["sections"][0]["content"],
        "A 1 [P1] 已经变了 C"
    );
    let provenance = tc.ok(
        "editor.provenance",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(provenance["paragraphs"][0]["provenance"], "human_edited");
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

#[test]
fn diagnostics_add_template_repeat_and_long_paragraph_without_breaking_existing() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Diagnostics");
    let repeated_sentence = "研究表明该机制重要。";
    let phrase = "重要组成";
    let block = format!(
        "随着社会的发展，{phrase}具有重要的理论和实践意义。{repeated_sentence}{repeated_sentence}{phrase}{phrase}{phrase}",
    );
    let long_words: Vec<String> = (0..120)
        .map(|index| format!("token{index}value{index}"))
        .collect();
    let long = format!("{}。", long_words.join(" "));
    let content = format!("{block}\n\n{long}");
    let draft = save_draft(&tc, &project, &content);
    let result = tc.ok(
        "editor.diagnostics",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    );
    assert_eq!(result["schema"], "sciark-editor@1");
    let first = &result["paragraphs"][0];
    assert_eq!(first["blockIndex"], 0);
    let kinds: Vec<String> = first["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_string())
        .collect();
    // New checks appear after the existing ones in a stable order.
    let expected_tail = ["template_tone", "repeated_sentence", "repeated_phrase"];
    assert!(
        kinds.ends_with(
            &expected_tail
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        ),
        "{kinds:?}"
    );
    let template = first["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "template_tone")
        .unwrap();
    assert!(template["message"]
        .as_str()
        .unwrap()
        .contains("随着社会的发展"));
    assert!(template["message"]
        .as_str()
        .unwrap()
        .contains("具有重要的理论和实践意义"));
    let repeated = first["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "repeated_sentence")
        .unwrap();
    assert_eq!(repeated["severity"], "warn");
    assert!(repeated["message"].as_str().unwrap().contains("2 次"));
    let phrase_diag = first["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "repeated_phrase")
        .unwrap();
    assert!(phrase_diag["message"].as_str().unwrap().contains(phrase));
    assert!(phrase_diag["message"].as_str().unwrap().contains("4 次"));
    // The long paragraph has no new phrase warnings other than length.
    let second = &result["paragraphs"][1];
    assert_eq!(second["blockIndex"], 1);
    let second_kinds: Vec<String> = second["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(second_kinds, vec!["long_sentence", "long_paragraph"]);

    // Existing kinds and order are preserved for a stock-phrase paragraph.
    let draft2 = save_draft(&tc, &project, "综上所述，样本量很小，因此结论仍需验证。");
    let common = tc.ok(
        "editor.diagnostics",
        json!({ "projectId": project, "draftId": draft2, "sectionKey": "intro" }),
    );
    let kinds2: Vec<String> = common["paragraphs"][0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds2, vec!["stock_phrase"]);
}

// ---------------------------------------------------------------------------
// longform.audit
// ---------------------------------------------------------------------------

fn import_paper(tc: &TestCore, project: &str, title: &str, abstract_text: &str) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{
                "title": title,
                "authors": ["A. Author"],
                "year": 2024,
                "venue": "Journal of Tests",
                "abstract": abstract_text,
                "source": "manual"
            }]
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    listed["papers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|paper| paper["title"] == title)
        .and_then(|paper| paper["id"].as_str())
        .unwrap()
        .to_string()
}

#[test]
fn longform_audit_unbuilt_and_built_counts_warnings_and_summary() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Audit");
    let unbuilt = tc.ok("longform.audit", json!({ "projectId": project }));
    assert_eq!(unbuilt["schema"], "sciark-longform@1");
    assert_eq!(unbuilt["built"], false);
    assert_eq!(unbuilt["completeBlocked"], true);
    assert_eq!(unbuilt["chapters"], json!([]));
    assert!(!unbuilt["warnings"].as_array().unwrap().is_empty());
    assert_eq!(unbuilt["summary"]["chapters"], 0);
    assert_eq!(unbuilt["summary"]["percent"], 0);

    // Build a draft with two chapters and linked evidence.
    let project = new_project(&tc, "Audit built");
    import_paper(
        &tc,
        &project,
        "Sediment flocculation study",
        "The dosage of 20 mg reduced turbidity by 35% in 120 river samples.",
    );
    tc.ok("index.sync", json!({ "projectId": project }));
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "turbidity" }),
    );
    let passage_id = found["hits"][0]["passageId"].as_str().unwrap().to_string();
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    let intro_content = "该剂量降低了浊度[P1]。\\cite{smith2024} 图 1 展示结果，Table 2 列出参数，Fig. 3 给出曲线，Figure 4 作为补充。";
    let draft = create_live_draft(
        &tc,
        &project,
        json!([
            { "key": "intro", "title": "引言", "content": intro_content },
            { "key": "method", "title": "方法", "content": "方法段落。" }
        ]),
    );
    let built = tc.ok("longform.build", json!({ "projectId": project }))["blueprint"].clone();
    let chapters = built["chapters"].as_array().unwrap();
    let intro_id = chapters[0]["id"].as_str().unwrap().to_string();
    let method_id = chapters[1]["id"].as_str().unwrap().to_string();
    tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "该剂量降低了浊度",
            "passageId": passage_id,
            "evidenceCardId": card_id,
            "relation": "support"
        }),
    );
    tc.ok(
        "longform.chapter",
        json!({
            "projectId": project,
            "chapterId": intro_id,
            "status": "done",
            "targetWords": 500,
            "evidence": { "papers": 1, "citations": 2, "figures": 4 }
        }),
    );
    let first = tc.ok("longform.audit", json!({ "projectId": project }));
    assert_eq!(first["built"], true);
    assert_eq!(first["completeBlocked"], true);
    let audit_chapters = first["chapters"].as_array().unwrap();
    assert_eq!(audit_chapters.len(), 2);
    let intro = &audit_chapters[0];
    assert_eq!(intro["chapterId"], intro_id);
    assert_eq!(intro["status"], "done");
    assert_eq!(intro["contract"]["papers"], 1);
    assert_eq!(intro["contract"]["citations"], 2);
    assert_eq!(intro["contract"]["figures"], 4);
    assert_eq!(intro["actual"]["papers"], 1);
    assert_eq!(intro["actual"]["citations"], 2, "one [P#] plus one \\cite");
    assert_eq!(
        intro["actual"]["figures"], 4,
        "图 1, Table 2, Fig. 3, Figure 4"
    );
    let intro_kinds: Vec<&str> = intro["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["kind"].as_str().unwrap())
        .collect();
    assert_eq!(intro_kinds, vec!["words_under"], "{intro}");
    let method = &audit_chapters[1];
    let method_kinds: Vec<&str> = method["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["kind"].as_str().unwrap())
        .collect();
    assert!(method_kinds.contains(&"chapter_not_done"));
    assert!(method_kinds.contains(&"words_under"));
    assert!(method_kinds.contains(&"papers_under"));
    assert!(method_kinds.contains(&"citations_under"));
    assert!(method_kinds.contains(&"figures_under"));
    assert_eq!(first["summary"]["chapters"], 2);
    assert_eq!(first["summary"]["done"], 1);
    assert_eq!(first["summary"]["planned"], 1);
    assert_eq!(first["summary"]["targetWords"], 600);

    // Marking every chapter done unblocks completion.
    tc.ok(
        "longform.chapter",
        json!({ "projectId": project, "chapterId": method_id, "status": "done" }),
    );
    let second = tc.ok("longform.audit", json!({ "projectId": project }));
    assert_eq!(second["completeBlocked"], false);
    assert!(second["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| !warning.as_str().unwrap().contains("尚未标记为完成")));

    // Rebuild keeps ids/status/budgets and digests list.
    let digest = tc.ok(
        "longform.digest",
        json!({
            "projectId": project,
            "chapterId": intro_id,
            "summary": "完成引言",
            "citations": 2,
            "words": 500
        }),
    );
    assert_eq!(digest["chapter"]["id"], intro_id);
    let rebuilt = tc.ok("longform.build", json!({ "projectId": project }))["blueprint"].clone();
    let rebuilt_chapters = rebuilt["chapters"].as_array().unwrap();
    assert_eq!(rebuilt_chapters[0]["id"], intro_id);
    assert_eq!(rebuilt_chapters[0]["status"], "done");
    assert_eq!(rebuilt_chapters[0]["contract"]["figures"], 4);
    assert_eq!(rebuilt_chapters[1]["id"], method_id);
    let listed_digests = tc.ok("longform.digests", json!({ "projectId": project }));
    assert_eq!(listed_digests["digests"].as_array().unwrap().len(), 1);
    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["done"], 2);
}

#[test]
fn longform_audit_flags_words_over() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Audit over");
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{ "key": "intro", "title": "引言", "content": "字".repeat(700) }]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let chapter_id = tc.ok("longform.get", json!({ "projectId": project }))["blueprint"]
        ["chapters"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    tc.ok(
        "longform.chapter",
        json!({ "projectId": project, "chapterId": chapter_id, "targetWords": 200, "status": "done" }),
    );
    assert!(!draft.is_empty());
    let audit = tc.ok("longform.audit", json!({ "projectId": project }));
    let kinds: Vec<&str> = audit["chapters"][0]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"words_over"), "{kinds:?}");
    assert_eq!(audit["chapters"][0]["percent"], 100);
    assert_eq!(audit["chapters"][0]["actualWords"], 700);
}

// ---------------------------------------------------------------------------
// Bilingual
// ---------------------------------------------------------------------------

fn bilingual_compare(tc: &TestCore, project: &str, draft: &str, lang: Option<&str>) -> Value {
    let mut params = json!({ "projectId": project, "draftId": draft });
    if let Some(lang) = lang {
        params["lang"] = json!(lang);
    }
    tc.ok("bilingual.compare", params)
}

#[test]
fn bilingual_save_validation_list_order_and_source_changed() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Bilingual");
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "第一段 120 例。\n\n第二段[P1]。"
        }]),
    );
    let base = json!({
        "projectId": project,
        "draftId": draft,
        "sectionKey": "intro",
        "blockIndex": 0,
        "lang": "EN",
        "text": "First paragraph, 120 cases."
    });
    let saved = tc.ok("bilingual.save", base.clone());
    let pair = &saved["pair"];
    assert_eq!(pair["lang"], "en");
    assert_eq!(pair["sectionTitle"], "引言");
    assert_eq!(pair["sourceText"], "第一段 120 例。");
    assert_eq!(pair["sourceHash"].as_str().unwrap().len(), 64);
    assert_eq!(pair["sourceChanged"], false);
    assert_eq!(pair["currentSourceHash"], pair["sourceHash"]);
    let pair_id = pair["id"].as_str().unwrap().to_string();
    let created_at: String = open_db(&tc)
        .query_row(
            "SELECT created_at FROM bilingual_paragraphs WHERE id=?1",
            [&pair_id],
            |row| row.get(0),
        )
        .unwrap();

    // Re-save preserves id/created_at and updates text hash.
    let updated = tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "lang": "en",
            "text": "First paragraph, 120 cases, revised."
        }),
    );
    assert_eq!(updated["pair"]["id"], pair_id);
    assert_eq!(updated["pair"]["sourceHash"], pair["sourceHash"]);
    let after: (String, String) = open_db(&tc)
        .query_row(
            "SELECT created_at, text FROM bilingual_paragraphs WHERE id=?1",
            [&pair_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(after.0, created_at);
    assert_eq!(after.1, "First paragraph, 120 cases, revised.");

    let second = tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 1,
            "lang": "zh-cn",
            "text": "第二段[P1]。"
        }),
    );
    assert_eq!(second["pair"]["lang"], "zh-cn");
    let second_id = second["pair"]["id"].as_str().unwrap().to_string();

    // Validation paths.
    let bad_lang = |lang: &str| {
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project,
                "draftId": draft,
                "sectionKey": "intro",
                "blockIndex": 0,
                "lang": lang,
                "text": "text"
            }),
        )
    };
    assert_eq!(bad_lang("x"), "invalid_params");
    assert_eq!(bad_lang("en1"), "invalid_params");
    assert_eq!(bad_lang(""), "invalid_params");
    assert_eq!(bad_lang("englishlanguage"), "invalid_params");
    assert_eq!(
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project, "draftId": draft, "sectionKey": "intro",
                "blockIndex": 9, "lang": "en", "text": "text"
            })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project, "draftId": draft, "sectionKey": "nope",
                "blockIndex": 0, "lang": "en", "text": "text"
            })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project, "draftId": draft, "sectionKey": "intro",
                "blockIndex": 0, "lang": "en", "text": "   "
            })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project, "draftId": draft, "sectionKey": "intro",
                "blockIndex": 0, "lang": "en", "text": "x".repeat(20_001)
            })
        ),
        "invalid_params"
    );
    let empty_draft = save_draft(&tc, &project, "");
    assert_eq!(
        tc.err(
            "bilingual.save",
            json!({
                "projectId": project, "draftId": empty_draft, "sectionKey": "intro",
                "blockIndex": 0, "lang": "en", "text": "translation"
            })
        ),
        "invalid_params"
    );

    // List is ordered by section order, block index and language.
    let listed = tc.ok(
        "bilingual.list",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(listed["schema"], "sciark-bilingual@1");
    let pairs = listed["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0]["blockIndex"], 0);
    assert_eq!(pairs[0]["lang"], "en");
    assert_eq!(pairs[1]["blockIndex"], 1);
    assert_eq!(listed["summary"]["pairs"], 2);
    assert_eq!(listed["summary"]["sourceChanged"], 0);
    let filtered = tc.ok(
        "bilingual.list",
        json!({ "projectId": project, "draftId": draft, "lang": "zh-cn" }),
    );
    assert_eq!(filtered["pairs"].as_array().unwrap().len(), 1);
    assert_eq!(
        tc.err(
            "bilingual.list",
            json!({ "projectId": project, "draftId": draft, "lang": "bad lang!" })
        ),
        "invalid_params"
    );

    // Editing the source marks the stored pair as sourceChanged.
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "content": "第一段 150 例。\n\n第二段[P1]。",
            "baseRevision": 1
        }),
    );
    let listed = tc.ok(
        "bilingual.list",
        json!({ "projectId": project, "draftId": draft }),
    );
    let pairs = listed["pairs"].as_array().unwrap();
    assert_eq!(pairs[0]["sourceChanged"], true);
    assert_ne!(pairs[0]["sourceHash"], pairs[0]["currentSourceHash"]);
    assert_eq!(pairs[0]["sourceText"], "第一段 150 例。");
    assert_eq!(listed["summary"]["sourceChanged"], 1);

    // Delete removes a pair; unknown id is not_found.
    let deleted = tc.ok(
        "bilingual.delete",
        json!({ "projectId": project, "id": second_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "bilingual.delete",
            json!({ "projectId": project, "id": second_id })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "bilingual.list",
            json!({ "projectId": project, "draftId": "missing" })
        ),
        "not_found"
    );
    let no_drafts = new_project(&tc, "No drafts");
    assert_eq!(
        tc.err("bilingual.list", json!({ "projectId": no_drafts })),
        "not_found"
    );
    let _ = pair_id;
}

#[test]
fn bilingual_compare_missing_aligned_needs_review_and_terms() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Bilingual compare");
    let draft = create_live_draft(
        &tc,
        &project,
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "样本量为 120 例[P1]，没有显著差异。\n\n沉积速率在 2 年内翻倍。\n\n第二段链接 https://example.org/data 并引用[P2]。"
        }]),
    );
    tc.ok(
        "glossary.add",
        json!({
            "projectId": project,
            "term": "沉积速率",
            "definition": "单位时间沉积量",
            "aliases": ["sedimentation rate"]
        }),
    );
    // Add a paragraph with a glossary term at block 2 (block 1 is blank/whitespace).
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "content": "样本量为 120 例[P1]，没有显著差异。\n\n沉积速率在 2 年内翻倍。\n\n第二段链接 https://example.org/data 并引用[P2]。",
            "baseRevision": 1
        }),
    );
    // Missing by default (none stored -> default lang "en").
    let missing = bilingual_compare(&tc, &project, &draft, None);
    assert_eq!(missing["schema"], "sciark-bilingual@1");
    let pairs = missing["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 3);
    assert_eq!(pairs[0]["lang"], "en");
    assert_eq!(pairs[0]["status"], "missing");
    assert_eq!(pairs[0]["sourceLang"], "zh");
    assert_eq!(pairs[0]["issues"][0]["kind"], "missing_translation");
    assert_eq!(missing["summary"]["paragraphs"], 3);
    assert_eq!(missing["summary"]["missing"], 3);
    assert_eq!(missing["summary"]["translated"], 0);
    assert_eq!(missing["summary"]["aligned"], 0);
    assert_eq!(missing["summary"]["needsReview"], 0);

    // Save aligned translations for blocks 0 and 1.
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "lang": "en",
            "text": "The sample size was 120 cases [P1], with no significant difference."
        }),
    );
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 1,
            "lang": "en",
            "text": "The sedimentation rate doubled within 2 years."
        }),
    );
    let aligned = bilingual_compare(&tc, &project, &draft, Some("en"));
    let pairs = aligned["pairs"].as_array().unwrap();
    assert_eq!(pairs[0]["status"], "aligned", "{:?}", pairs[0]);
    assert!(pairs[0]["issues"].as_array().unwrap().is_empty());
    assert_eq!(pairs[1]["status"], "aligned", "{:?}", pairs[1]);
    // Missing translation for block 2.
    assert_eq!(pairs[2]["status"], "missing");
    assert_eq!(aligned["summary"]["translated"], 2);
    assert_eq!(aligned["summary"]["aligned"], 2);
    assert_eq!(aligned["summary"]["missing"], 1);
    assert_eq!(aligned["summary"]["needsReview"], 0);

    // A translation dropping the number, citation, url and negation needs review.
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "lang": "en",
            "text": "The sample was large with a significant difference."
        }),
    );
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 2,
            "lang": "en",
            "text": "The second paragraph cites [P2] without the link."
        }),
    );
    let review = bilingual_compare(&tc, &project, &draft, Some("en"));
    let pairs = review["pairs"].as_array().unwrap();
    let first_issues = pairs[0]["issues"].as_array().unwrap();
    let first_kinds: Vec<&str> = first_issues
        .iter()
        .map(|issue| issue["kind"].as_str().unwrap())
        .collect();
    assert!(first_kinds.contains(&"number"), "{first_kinds:?}");
    assert!(first_kinds.contains(&"citation"), "{first_kinds:?}");
    assert!(first_kinds.contains(&"negation"), "{first_kinds:?}");
    assert_eq!(pairs[0]["status"], "needs_review");
    let number_issue = first_issues
        .iter()
        .find(|issue| issue["kind"] == "number" && issue["source"] == "120")
        .expect("dropped 120");
    assert_eq!(number_issue["target"], Value::Null);
    let third_issues = pairs[2]["issues"].as_array().unwrap();
    let third_kinds: Vec<&str> = third_issues
        .iter()
        .map(|issue| issue["kind"].as_str().unwrap())
        .collect();
    assert!(third_kinds.contains(&"url"), "{third_kinds:?}");
    assert_eq!(review["summary"]["needsReview"], 2);
    assert_eq!(review["summary"]["aligned"], 1);

    // Glossary term missing in translation vs present via alias.
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 1,
            "lang": "en",
            "text": "The rate doubled within 2 years."
        }),
    );
    let term_missing = bilingual_compare(&tc, &project, &draft, Some("en"));
    let term_issues = term_missing["pairs"][1]["issues"].as_array().unwrap();
    assert!(
        term_issues
            .iter()
            .any(|issue| issue["kind"] == "term" && issue["source"] == "沉积速率"),
        "{term_issues:?}"
    );
    assert_eq!(term_missing["pairs"][1]["status"], "needs_review");
    tc.ok(
        "bilingual.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 1,
            "lang": "en",
            "text": "The Sedimentation Rate doubled within 2 years."
        }),
    );
    let term_alias = bilingual_compare(&tc, &project, &draft, Some("en"));
    assert!(term_alias["pairs"][1]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .all(|issue| issue["kind"] != "term"));

    // Source edit produces a source_changed issue on top of stale translation.
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "content": "样本量为 120 例[P1]，没有显著差异。\n\n沉积速率在 3 年内翻倍。\n\n第二段链接 https://example.org/data 并引用[P2]。",
            "baseRevision": 2
        }),
    );
    let changed = bilingual_compare(&tc, &project, &draft, Some("en"));
    let changed_issues = changed["pairs"][1]["issues"].as_array().unwrap();
    let kinds: Vec<&str> = changed_issues
        .iter()
        .map(|issue| issue["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"source_changed"), "{kinds:?}");
    assert!(kinds.contains(&"number"), "{kinds:?}");
    assert_eq!(changed["pairs"][1]["sourceChanged"], true);

    // Compare is deterministic.
    let again = bilingual_compare(&tc, &project, &draft, Some("en"));
    assert_eq!(changed, again);
}

// ---------------------------------------------------------------------------
// reference.check
// ---------------------------------------------------------------------------

#[test]
fn reference_classification_and_validation_without_network() {
    use sciark_core::reference::{classify_reference_match, validate, ReferenceCheckParams};
    assert_eq!(
        classify_reference_match(
            Some("https://doi.org/10.1000/ABC"),
            None,
            Some("10.1000/abc"),
            "Different title"
        ),
        "doi_match"
    );
    assert_eq!(
        classify_reference_match(Some("10.1000/abc"), Some("A Study"), None, "a study"),
        "title_match"
    );
    assert_eq!(
        classify_reference_match(
            None,
            Some("A Study: On Flows"),
            Some("10.1000/zzz"),
            "A study on flows!"
        ),
        "title_match"
    );
    assert_eq!(
        classify_reference_match(None, Some("Nope"), None, "Other"),
        "unconfirmed"
    );
    assert_eq!(
        classify_reference_match(None, None, Some("10.1000/x"), "Any"),
        "unconfirmed"
    );
    assert!(validate(&ReferenceCheckParams::default()).is_err());
    assert!(validate(&ReferenceCheckParams {
        query: Some("x".to_string()),
        ..ReferenceCheckParams::default()
    })
    .is_err());
    assert!(validate(&ReferenceCheckParams {
        doi: Some("d".repeat(201)),
        ..ReferenceCheckParams::default()
    })
    .is_err());
    assert!(validate(&ReferenceCheckParams {
        title: Some("t".repeat(501)),
        ..ReferenceCheckParams::default()
    })
    .is_err());
    assert!(validate(&ReferenceCheckParams {
        query: Some("q".repeat(501)),
        ..ReferenceCheckParams::default()
    })
    .is_err());

    let tc = TestCore::new();
    assert_eq!(tc.err("reference.check", json!({})), "invalid_params");
    assert_eq!(
        tc.err("reference.check", json!({ "query": "x" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("reference.check", json!({ "title": "t".repeat(501) })),
        "invalid_params"
    );
    // Unknown project fails before any lookup.
    assert_eq!(
        tc.err(
            "reference.check",
            json!({ "projectId": "missing", "query": "flocculation" })
        ),
        "not_found"
    );
    let project = new_project(&tc, "Reference");
    assert_eq!(
        tc.err(
            "reference.check",
            json!({ "projectId": project, "doi": "10.1000/abc", "query": "" , "title": "x".repeat(501) })
        ),
        "invalid_params"
    );
    // Valid request but the project does not exist -> not_found without network.
    assert_eq!(
        tc.err(
            "reference.check",
            json!({ "projectId": "no-such-project", "doi": "10.1000/abc" })
        ),
        "not_found"
    );
}
