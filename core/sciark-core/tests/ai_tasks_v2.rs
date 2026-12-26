//! 0.22+ AI task contracts: bounded prompt preparation, output verification and the
//! deterministic fidelity guard in front of the human-review suggestion ledger.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, content: &str) -> String {
    tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "AI guard demo",
                "sections": [{ "key": "intro", "title": "引言", "content": content }],
                "latexSource": ""
            }
        }),
    )["id"]
        .as_str()
        .expect("draft id")
        .to_string()
}

#[test]
fn tasks_list_exposes_versioned_contracts_and_guards() {
    let tc = TestCore::new();
    let listed = tc.ok("ai.tasks.list", json!({}));
    assert_eq!(listed["schema"], "sciark-ai-tasks@1");
    let tasks = listed["tasks"].as_array().expect("tasks");
    let ids: Vec<&str> = tasks.iter().filter_map(|t| t["id"].as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "copilot.answer",
            "copilot.explain",
            "review.paragraph",
            "literature.expand",
            "literature.rank",
            "copilot.clarify",
            "memory.summarize",
            "paper.adversarialReview",
        ]
    );
    assert!(tasks
        .iter()
        .all(|t| t["version"] == "1" && t["temperature"].as_f64().unwrap() > 0.0));
    let guards = listed["guards"].as_array().unwrap();
    assert!(guards.contains(&json!("citation_set")));
    assert!(guards.contains(&json!("hedge_set")));
}

#[test]
fn prepare_answer_bounds_evidence_and_never_drops_fences() {
    let tc = TestCore::new();
    let long = "微塑料颗粒会改变絮凝与沉降过程。".repeat(80);
    let evidence: Vec<Value> = (0..10)
        .map(|i| {
            json!({
                "passageId": format!("passage-{i}"),
                "paperId": format!("paper-{i}"),
                "source": if i == 2 { "fulltext" } else { "abstract" },
                "text": format!("【证据{i}】{long}")
            })
        })
        .collect();
    // The client may send more than the contract allows; the core rejects rather than silently dropping.
    let too_many = tc.err(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.answer",
            "inputs": { "question": "沉降机理是什么？", "researchQuestion": "微塑料", "evidence": evidence }
        }),
    );
    assert_eq!(too_many, "invalid_params");

    let prepared = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.answer",
            "inputs": {
                "question": "沉降机理是什么？",
                "researchQuestion": "微塑料如何改变沉降？",
                "evidence": evidence[..5]
            }
        }),
    );
    assert_eq!(prepared["schema"], "sciark-ai-tasks@1");
    assert_eq!(prepared["taskId"], "copilot.answer");
    assert_eq!(prepared["output"], "text");
    let messages = prepared["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert!(messages[0]["content"]
        .as_str()
        .unwrap()
        .contains("证据 Copilot"));
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("<evidence>") && user.contains("</evidence>"));
    assert!(user.contains("[P1]") && user.contains("passage-0"));
    assert!(user.contains("沉降机理是什么？"));
    // Every excerpt is bounded by the per-item ceiling, so a huge passage cannot flood the prompt.
    assert!(
        user.chars().count() < 6000,
        "user prompt too large: {}",
        user.chars().count()
    );
    let egress = &prepared["egress"];
    assert_eq!(egress["evidenceCount"], 5);
    assert_eq!(egress["hasFulltext"], true);
    assert_eq!(egress["passageIds"].as_array().unwrap().len(), 5);
    assert!(egress["evidenceChars"].as_u64().unwrap() <= 6000);
    assert!(egress["totalChars"].as_u64().unwrap() > egress["evidenceChars"].as_u64().unwrap());

    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "copilot.answer", "inputs": { "question": "q", "evidence": [] } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "copilot.answer", "inputs": { "question": "", "evidence": [evidence[0]] } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "nope", "inputs": {} })
        ),
        "invalid_params"
    );
}

#[test]
fn prepare_review_compiles_json_task_and_handles_no_evidence() {
    let tc = TestCore::new();
    let paragraph = "已有研究表明，投加量为 2.5 mg/L 时去除率提高 18%[P1]。但样本量有限。";
    let prepared = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "review.paragraph",
            "inputs": {
                "paragraph": paragraph,
                "evidence": [
                    { "passageId": "abc", "paperId": "p1", "source": "fulltext", "text": "Removal reached 18% at 2.5 mg/L." }
                ]
            }
        }),
    );
    assert_eq!(prepared["output"], "json");
    let schema = &prepared["outputSchema"];
    assert_eq!(schema["type"], "object");
    let required = schema["required"].as_array().unwrap();
    assert!(required.contains(&json!("proposedText")) && required.contains(&json!("rationale")));
    assert_eq!(
        schema["properties"]["relation"]["enum"],
        json!(["support", "contradict", "mention"])
    );
    let messages = prepared["messages"].as_array().unwrap();
    assert!(messages[1]["content"]
        .as_str()
        .unwrap()
        .contains("<paragraph>"));
    assert!(messages[1]["content"]
        .as_str()
        .unwrap()
        .contains("2.5 mg/L"));
    assert_eq!(prepared["egress"]["evidenceCount"], 1);

    let without = tc.ok(
        "ai.tasks.prepare",
        json!({ "taskId": "review.paragraph", "inputs": { "paragraph": paragraph, "evidence": [] } }),
    );
    assert_eq!(without["egress"]["evidenceCount"], 0);
    assert_eq!(without["egress"]["hasFulltext"], false);
    assert!(without["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("claimText 留空"));
    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "review.paragraph", "inputs": { "paragraph": "短" } })
        ),
        "invalid_params"
    );
}

#[test]
fn verify_review_accepts_grounded_rewrite_and_reports_every_violation() {
    let tc = TestCore::new();
    let verify = |original: &str, proposed: &str| {
        tc.ok(
            "ai.verify",
            json!({ "taskId": "review.paragraph", "payload": { "original": original, "proposed": proposed } }),
        )
    };
    let original = "已有研究表明，投加量为 2.5 mg/L 时去除率提高 18%[P1]，详见 https://example.org/a。但样本量有限，没有显著差异。";
    // "表明" -> "提示" stays inside the reporting-hedge class; all protected tokens are preserved.
    let clean = "已有研究提示，投加量为 2.5 mg/L 时去除率提高 18%[P1]，详见 https://example.org/a。但样本量有限，没有显著差异。";
    let good = verify(original, clean);
    assert_eq!(good["ok"], true, "{good}");
    assert!(good["violations"].as_array().unwrap().is_empty());

    let unchanged = verify(original, original);
    assert_eq!(unchanged["ok"], false);
    assert_eq!(unchanged["violations"][0]["code"], "unchanged");

    let empty = verify(original, "   ");
    assert_eq!(empty["ok"], false);
    assert_eq!(empty["violations"][0]["code"], "empty");

    let dropped_citation = verify(original, &clean.replace("[P1]", ""));
    assert_eq!(dropped_citation["ok"], false);
    let codes = |value: &Value| -> Vec<String> {
        value["violations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["code"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(codes(&dropped_citation).contains(&"citation_dropped".to_string()));

    let invented_number = verify(original, &clean.replace("样本量有限", "样本量为 40 例"));
    assert!(codes(&invented_number).contains(&"number_added".to_string()));

    let changed_dose = verify(original, &clean.replace("2.5 mg/L", "2.8 mg/L"));
    let dose_codes = codes(&changed_dose);
    assert!(dose_codes.contains(&"number_dropped".to_string()));
    assert!(dose_codes.contains(&"number_added".to_string()));

    let url_changed = verify(
        original,
        &clean.replace("https://example.org/a", "https://other.example/b"),
    );
    let url_codes = codes(&url_changed);
    assert!(url_codes.contains(&"url_dropped".to_string()));
    assert!(url_codes.contains(&"url_added".to_string()));

    let negation_dropped = verify(original, &clean.replace("没有显著差异", "差异显著"));
    assert!(codes(&negation_dropped).contains(&"hedge_dropped".to_string()));

    let hedge_added = verify(original, &clean.replace("去除率提高", "去除率可能提高"));
    assert!(codes(&hedge_added).contains(&"hedge_added".to_string()));

    // Punctuation-only differences do not change the protected token sets.
    let punctuation = verify("样本量有限。", "样本量有限。");
    assert_eq!(punctuation["ok"], false); // unchanged text is still rejected
    let trimmed = verify("样本量有限，结论需复核。", "样本量有限；结论需复核。");
    assert_eq!(trimmed["ok"], true, "{trimmed}");
}

#[test]
fn verify_answer_requires_existing_evidence_citations() {
    let tc = TestCore::new();
    let verify = |answer: &str| {
        tc.ok(
            "ai.verify",
            json!({
                "taskId": "copilot.answer",
                "payload": { "answer": answer, "evidenceIds": ["passage-a", "passage-b"] }
            }),
        )
    };
    let good = verify("已有综述指出该工艺广泛使用 [P1]，但新兴污染物仍需评估[P2]。");
    assert_eq!(good["ok"], true);
    assert_eq!(good["citations"], json!([1, 2]));
    assert_eq!(good["invalidCitations"], json!([]));

    let too_high = verify("结论来自 [P3]。");
    assert_eq!(too_high["ok"], false);
    assert_eq!(too_high["invalidCitations"], json!(["[P3]"]));
    assert_eq!(too_high["violations"][0]["code"], "unknown_citation");

    let uncited = verify("没有任何引用标记的回答。");
    assert_eq!(uncited["ok"], false);
    assert_eq!(uncited["violations"][0]["code"], "missing_citation");

    let mixed = verify("有依据 [P1]，另有不存在 [P0]。");
    assert_eq!(mixed["ok"], false);
    assert_eq!(mixed["citations"], json!([1]));
    assert_eq!(mixed["invalidCitations"], json!(["[P0]"]));

    assert_eq!(
        tc.err(
            "ai.verify",
            json!({ "taskId": "copilot.answer", "payload": { "answer": "x", "evidenceIds": [] } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("ai.verify", json!({ "taskId": "other", "payload": {} })),
        "invalid_params"
    );
}

#[test]
fn editor_blocks_ai_suggestions_that_break_fidelity_at_create_and_accept() {
    let tc = TestCore::new();
    let project = new_project(&tc, "AI fidelity");
    let original = "已有研究表明，去除率为 82%[P1]，但样本量有限。";
    let draft = save_draft(&tc, &project, original);

    let bad_create = tc.call(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": original,
            "proposedText": "已有研究表明，去除率为 82%，但样本量有限。",
            "rationale": "drop citation",
            "source": "ai"
        }),
    );
    assert_eq!(bad_create.1["ok"], false);
    assert_eq!(bad_create.1["error"]["code"], "invalid_params");
    assert!(bad_create.1["error"]["message"]
        .as_str()
        .unwrap()
        .contains("citation_dropped"));

    let created = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": original,
            "proposedText": "现有研究提示，去除率为 82%[P1]，但样本量有限。",
            "rationale": "soften reporting verb",
            "source": "ai"
        }),
    );
    assert_eq!(created["source"], "ai");
    assert_eq!(created["status"], "pending");
    let accepted = tc.ok(
        "editor.decide",
        json!({ "projectId": project, "draftId": draft, "suggestionId": created["id"], "decision": "accept" }),
    );
    assert_eq!(accepted["applied"], true);
    assert!(accepted["draft"]["sections"][0]["content"]
        .as_str()
        .unwrap()
        .starts_with("现有研究提示，去除率为 82%[P1]"));
    let history = tc.ok(
        "document.history",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(history["revisions"][0]["kind"], "accept");
    assert_eq!(history["revisions"][0]["label"], "采纳建议");

    // Simulate a pre-guard AI suggestion row whose proposal tampered with a number after storage.
    let second = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": "",
            "proposedText": "现有研究提示，去除率为 82%[P1]，但样本量有限，结论需谨慎。",
            "rationale": "second review",
            "source": "ai"
        }),
    );
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open fixture database");
    conn.execute(
        "UPDATE editor_suggestions SET proposed_text = ?1 WHERE id = ?2",
        rusqlite::params![
            "现有研究提示，去除率为 95%[P1]，但样本量有限。",
            second["id"].as_str().unwrap()
        ],
    )
    .expect("tamper fixture row");
    let before = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    let rejected = tc.call(
        "editor.decide",
        json!({ "projectId": project, "draftId": draft, "suggestionId": second["id"], "decision": "accept" }),
    );
    assert_eq!(rejected.1["ok"], false);
    assert_eq!(rejected.1["error"]["code"], "invalid_params");
    let after = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(before["sections"], after["sections"]);
    let listed = tc.ok(
        "editor.listSuggestions",
        json!({ "projectId": project, "draftId": draft, "status": "pending" }),
    );
    assert_eq!(listed["suggestions"][0]["status"], "pending");
}

#[test]
fn crlf_paragraphs_from_windows_textbox_align_with_editor_blocks() {
    let tc = TestCore::new();
    let project = new_project(&tc, "CRLF paragraphs");
    let draft = save_draft(
        &tc,
        &project,
        "第一段已有研究表明，去除率为 82%[P1]。\r\r第二段样本量有限，仍需复核。",
    );
    let diag = tc.ok(
        "editor.diagnostics",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    );
    assert_eq!(diag["paragraphCount"], 2);
    let created = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 1,
            "originalText": "第二段样本量有限，仍需复核。",
            "proposedText": "第二段样本量有限，结论仍需复核。",
            "rationale": "clarity",
            "source": "ai"
        }),
    );
    assert_eq!(created["blockIndex"], 1);
    assert_eq!(created["originalText"], "第二段样本量有限，仍需复核。");
    let accepted = tc.ok(
        "editor.decide",
        json!({ "projectId": project, "draftId": draft, "suggestionId": created["id"], "decision": "accept" }),
    );
    assert_eq!(accepted["applied"], true);
    let content = accepted["draft"]["sections"][0]["content"]
        .as_str()
        .unwrap();
    assert!(
        content
            .contains("第一段已有研究表明，去除率为 82%[P1]。\n\n第二段样本量有限，结论仍需复核。"),
        "{content:?}"
    );
    assert!(!content.contains('\r'));

    // New document writes canonicalise line endings at the core boundary as well.
    let current = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    let saved = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft,
            "baseRevision": current["revision"],
            "title": current["title"],
            "sections": [{
                "key": "intro",
                "title": "引言",
                "content": "段落一。\r\n\r\n段落二。\r\r段落三。"
            }],
            "latexSource": current["latexSource"]
        }),
    );
    let saved_content = saved["sections"][0]["content"].as_str().unwrap();
    assert_eq!(saved_content, "段落一。\n\n段落二。\n\n段落三。");
}

#[test]
fn prepare_explain_sends_only_sentence_context_and_background() {
    let tc = TestCore::new();
    let prepared = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": {
                "sentence": "Scaled dot-product attention divides by the square root of d_k.",
                "context": "上一句介绍 Query/Key/Value；下一句解释为什么需要缩放。",
                "background": "软件工程大一，会数组和循环，没学过线性代数",
                "researchQuestion": "注意力机制为什么需要缩放？"
            }
        }),
    );
    assert_eq!(prepared["schema"], "sciark-ai-tasks@1");
    assert_eq!(prepared["taskId"], "copilot.explain");
    assert_eq!(prepared["version"], "1");
    assert_eq!(prepared["output"], "text");
    assert_eq!(prepared["temperature"], 0.3);
    assert_eq!(prepared["maxTokens"], 2000);

    let messages = prepared["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    let system = messages[0]["content"].as_str().unwrap();
    assert!(system.contains("逐句精讲"));
    for heading in ["【通俗易懂】", "【专业解读】", "【深入探究】"] {
        assert!(system.contains(heading), "missing heading {heading}");
    }
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("<sentence>\nScaled dot-product attention"));
    assert!(user.contains("<context>\n上一句介绍 Query/Key/Value"));
    assert!(user.contains("读者背景：软件工程大一"));
    assert!(user.contains("研究问题：注意力机制为什么需要缩放？"));
    assert!(user.contains("<evidence>\n（本次没有附带证据摘录）\n</evidence>"));

    let egress = &prepared["egress"];
    assert_eq!(egress["evidenceCount"], 0);
    assert_eq!(egress["hasFulltext"], false);
    assert!(egress["sentenceChars"].as_u64().unwrap() > 4);
    assert!(egress["contextChars"].as_u64().unwrap() > 4);
    assert!(egress["backgroundChars"].as_u64().unwrap() > 4);
    assert!(egress["totalChars"].as_u64().unwrap() > 0);
}

#[test]
fn prepare_explain_bounds_inputs_and_accepts_bounded_evidence() {
    let tc = TestCore::new();
    let empty = tc.err(
        "ai.tasks.prepare",
        json!({ "taskId": "copilot.explain", "inputs": { "sentence": "   " } }),
    );
    assert_eq!(empty, "invalid_params");
    let too_long_sentence = tc.err(
        "ai.tasks.prepare",
        json!({ "taskId": "copilot.explain", "inputs": { "sentence": "句".repeat(1201) } }),
    );
    assert_eq!(too_long_sentence, "invalid_params");
    let too_long_context = tc.err(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": "这句话需要解释。", "context": "文".repeat(1601) }
        }),
    );
    assert_eq!(too_long_context, "invalid_params");
    let too_long_background = tc.err(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": { "sentence": "这句话需要解释。", "background": "背".repeat(301) }
        }),
    );
    assert_eq!(too_long_background, "invalid_params");

    let prepared = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.explain",
            "inputs": {
                "sentence": "去除率在 30 分钟内达到 82%。",
                "evidence": [{
                    "passageId": "p-1",
                    "paperId": "paper-1",
                    "source": "fulltext",
                    "text": "实验结果显示 30 分钟内去除率达到 82%。"
                }]
            }
        }),
    );
    let user = prepared["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("[P1] 全文 · 段落 p-1 · 论文 paper-1"));
    assert!(user.contains("（未提供前后文）"));
    assert!(user.contains("（未提供，按一般研究生读者处理）"));
    assert_eq!(prepared["egress"]["evidenceCount"], 1);
    assert_eq!(prepared["egress"]["hasFulltext"], true);
    assert_eq!(prepared["egress"]["passageIds"][0], "p-1");
    assert_eq!(prepared["egress"]["contextChars"], 0);
    assert_eq!(prepared["egress"]["backgroundChars"], 0);
}

#[test]
fn verify_explain_requires_three_tiers_and_known_citations() {
    let tc = TestCore::new();
    let complete = "【通俗易懂】\n- 这句话在说什么：a\n- 拆开看：b\n- 前置与关联概念：c\n【专业解读】\n- 这句话在说什么：a\n- 拆开看：b\n- 前置与关联概念：c\n【深入探究】\n- 这句话在说什么：a [P1]\n- 拆开看：b\n- 前置与关联概念：c";
    let ok = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.explain",
            "payload": { "answer": complete, "evidenceIds": ["p-1"] }
        }),
    );
    assert_eq!(ok["ok"], true);
    assert_eq!(ok["citations"], json!([1]));
    assert_eq!(ok["invalidCitations"], json!([]));

    let partial = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.explain",
            "payload": { "answer": "【通俗易懂】\n这句话在说什么：a [P2]", "evidenceIds": ["p-1"] }
        }),
    );
    assert_eq!(partial["ok"], false);
    let codes: Vec<&str> = partial["violations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["code"].as_str())
        .collect();
    assert!(codes.contains(&"missing_section"));
    assert!(codes.contains(&"missing_part"));
    assert!(codes.contains(&"unknown_citation"));
    assert_eq!(partial["invalidCitations"], json!(["[P2]"]));

    let no_evidence = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.explain",
            "payload": { "answer": complete, "evidenceIds": [] }
        }),
    );
    assert_eq!(no_evidence["ok"], false);
    assert_eq!(no_evidence["invalidCitations"], json!(["[P1]"]));

    let empty = tc.err(
        "ai.verify",
        json!({ "taskId": "copilot.explain", "payload": { "answer": "  ", "evidenceIds": [] } }),
    );
    assert_eq!(empty, "invalid_params");
}

#[test]
fn literature_expand_and_rank_prepare_bounded_prompts() {
    let tc = TestCore::new();
    let expanded = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "literature.expand",
            "inputs": { "query": "微塑料如何影响沉积物絮凝？" }
        }),
    );
    assert_eq!(expanded["taskId"], "literature.expand");
    assert_eq!(expanded["output"], "json");
    assert_eq!(expanded["temperature"], 0.1);
    let system = expanded["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("english"));
    assert!(system.contains("concepts"));
    assert!(expanded["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("微塑料如何影响沉积物絮凝？"));
    assert!(expanded["egress"]["queryChars"].as_u64().unwrap() > 0);

    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({ "taskId": "literature.expand", "inputs": { "query": "x" } })
        ),
        "invalid_params"
    );

    let long_abstract = "evidence ".repeat(200);
    let ranked = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "literature.rank",
            "inputs": {
                "question": "microplastics and sediment flocculation",
                "candidates": [
                    {
                        "index": 0,
                        "title": "Microplastics alter sediment flocculation",
                        "authors": ["Ada Lovelace", "Alan Turing"],
                        "year": 2024,
                        "venue": "Water Research",
                        "abstract": long_abstract,
                        "source": "crossref"
                    }
                ]
            }
        }),
    );
    assert_eq!(ranked["taskId"], "literature.rank");
    assert_eq!(ranked["maxTokens"], 2400);
    assert_eq!(ranked["egress"]["candidateCount"], 1);
    let user = ranked["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("Microplastics alter sediment flocculation"));
    // Abstract excerpts are bounded by the core, not the model.
    assert!(
        user.len() < 2500,
        "candidate prompt unexpectedly large: {}",
        user.len()
    );

    assert_eq!(
        tc.err(
            "ai.tasks.prepare",
            json!({
                "taskId": "literature.rank",
                "inputs": { "question": "valid question", "candidates": [] }
            })
        ),
        "invalid_params"
    );
}

#[test]
fn verify_literature_search_json_contracts() {
    let tc = TestCore::new();
    let good_expand = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.expand",
            "payload": {
                "reply": "```json\n{\"english\":\"microplastics AND sediment flocculation\",\"chinese\":\"微塑料 沉积物 絮凝\",\"concepts\":[\"微塑料\",\"絮凝\"]}\n```"
            }
        }),
    );
    assert_eq!(good_expand["ok"], true);
    assert_eq!(good_expand["violations"], json!([]));

    let bad_expand = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.expand",
            "payload": { "reply": "{\"english\":\"\",\"chinese\":\"\",\"concepts\":[1]}" }
        }),
    );
    assert_eq!(bad_expand["ok"], false);
    let codes: Vec<&str> = bad_expand["violations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["code"].as_str())
        .collect();
    assert!(codes.contains(&"missing_query"));
    assert!(codes.contains(&"invalid_concepts"));

    let good_rank = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.rank",
            "payload": {
                "candidateCount": 2,
                "reply": "{\"summary\":\"一篇直接相关，另一篇较远。\",\"items\":[{\"index\":0,\"score\":0.92,\"reason\":\"主题与方法均匹配。\"},{\"index\":1,\"score\":0.2,\"reason\":\"仅背景相关。\"}]}"
            }
        }),
    );
    assert_eq!(good_rank["ok"], true);

    let bad_rank = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.rank",
            "payload": {
                "candidateCount": 1,
                "reply": "{\"summary\":\"\",\"items\":[{\"index\":5,\"score\":1.4,\"reason\":\"\"},{\"index\":5,\"score\":0.2,\"reason\":\"ok\"}]}"
            }
        }),
    );
    assert_eq!(bad_rank["ok"], false);
    let codes: Vec<&str> = bad_rank["violations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["code"].as_str())
        .collect();
    assert!(codes.contains(&"unknown_index"));
    assert!(codes.contains(&"duplicate_index"));
    assert!(codes.contains(&"invalid_score"));
    assert!(codes.contains(&"missing_reason"));
    assert!(codes.contains(&"invalid_summary"));

    let malformed = tc.ok(
        "ai.verify",
        json!({
            "taskId": "literature.rank",
            "payload": { "reply": "not json" }
        }),
    );
    assert_eq!(malformed["ok"], false);
}

#[test]
fn ai_context_estimate_reports_buckets_statuses_and_validates_window() {
    let tc = TestCore::new();

    // Deterministic baseline (ok)
    let first = tc.ok(
        "ai.context.estimate",
        json!({
            "systemPromptChars": 200,
            "taskPromptChars": 100,
            "evidenceChars": 400,
            "historyChars": 0,
            "queryChars": 60,
            "outputBudget": 1024,
            "modelContextWindow": 8192
        }),
    );
    let second = tc.ok(
        "ai.context.estimate",
        json!({
            "systemPromptChars": 200,
            "taskPromptChars": 100,
            "evidenceChars": 400,
            "historyChars": 0,
            "queryChars": 60,
            "outputBudget": 1024,
            "modelContextWindow": 8192
        }),
    );
    assert_eq!(first, second);
    assert_eq!(first["schema"], "sciark-context@1");
    assert_eq!(first["isEstimate"], true);
    assert_eq!(first["status"], "ok");
    assert_eq!(first["breakdown"]["system"], 100);
    assert_eq!(first["breakdown"]["taskPrompt"], 50);
    assert_eq!(first["breakdown"]["evidence"], 200);
    assert_eq!(first["breakdown"]["query"], 30);
    assert_eq!(first["breakdown"]["outputBudget"], 1024);
    assert_eq!(first["estimatedTokens"], 1404);

    // Near limit (>= 80% and < 100%)
    let near = tc.ok(
        "ai.context.estimate",
        json!({
            "evidenceChars": 1400,
            "outputBudget": 200,
            "modelContextWindow": 1000
        }),
    );
    assert_eq!(near["status"], "near_limit");

    // Over limit (>= 100%)
    let over = tc.ok(
        "ai.context.estimate",
        json!({
            "evidenceChars": 2000,
            "outputBudget": 200,
            "modelContextWindow": 1000
        }),
    );
    assert_eq!(over["status"], "over_limit");

    // CJK vs ASCII messages weighting
    let cjk = tc.ok(
        "ai.context.estimate",
        json!({
            "messages": [
                { "role": "system", "content": "系统提示词" },
                { "role": "user", "content": "微塑料沉降通量与降雨事件的关系是什么？" }
            ],
            "outputBudget": 0
        }),
    );
    let ascii = tc.ok(
        "ai.context.estimate",
        json!({
            "messages": [
                { "role": "system", "content": "hello" },
                { "role": "user", "content": "microplastics flux" }
            ],
            "outputBudget": 0
        }),
    );
    assert!(
        cjk["estimatedTokens"].as_u64().unwrap() > ascii["estimatedTokens"].as_u64().unwrap(),
        "CJK should estimate more tokens per character than ASCII"
    );

    // Invalid modelContextWindow rejected
    let invalid = tc.call(
        "ai.context.estimate",
        json!({
            "modelContextWindow": 0
        }),
    );
    assert_eq!(invalid.1["ok"], false);
    assert_eq!(invalid.1["error"]["code"], "invalid_params");
}
