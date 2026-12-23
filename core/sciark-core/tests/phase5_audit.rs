//! Phase 5 (0.28.0): statistics consistency (GRIM/GRIMMER/p/arithmetic/group sums),
//! exportable review reports with history, integrity report, figure provenance with
//! color accessibility hints, and local PDF preflight. Offline temporary databases only.

mod common;

use std::fs;
use std::path::Path;

use common::TestCore;
use lopdf::{Dictionary, Document, Object, Stream};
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
                "title": "审计样稿",
                "sections": [{ "key": "intro", "title": "引言", "content": content }],
                "latexSource": ""
            }
        }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn create_live_draft(tc: &TestCore, project: &str, title: &str, sections: Value) -> String {
    let result = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "title": title,
            "sections": sections,
            "latexSource": "",
            "baseRevision": 0
        }),
    );
    result["id"].as_str().expect("draft id").to_string()
}

fn patch_section(tc: &TestCore, project: &str, draft: &str, content: &str) {
    let current = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    let revision = current["revision"].as_i64().expect("revision");
    tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "baseRevision": revision,
            "content": content
        }),
    );
}

fn open_db(tc: &TestCore) -> Connection {
    Connection::open(tc.db_path()).expect("open test db")
}

fn import_paper(tc: &TestCore, project: &str, title: &str, abstract_text: &str) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{
                "title": title,
                "authors": ["A. Author"],
                "year": 2024,
                "venue": "Journal",
                "doi": format!("10.1000/{}", title.replace(' ', "-")),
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

fn find<'a>(review: &'a Value, title: &str) -> Vec<&'a Value> {
    review["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .filter(|finding| finding["title"].as_str() == Some(title))
        .collect()
}

fn items_of<'a>(statcheck: &'a Value, kind: &str) -> Vec<&'a Value> {
    statcheck["items"]
        .as_array()
        .expect("items array")
        .iter()
        .filter(|item| item["kind"].as_str() == Some(kind))
        .collect()
}

// ---------------------------------------------------------------------------
// Migration 008
// ---------------------------------------------------------------------------

#[test]
fn migration_008_tables_indexes_ledger_and_idempotent() {
    let tc = TestCore::new();
    let _project = new_project(&tc, "Migration 008");
    let _ = tc.ok("projects.list", json!({}));
    let _ = tc.ok("projects.list", json!({}));
    let conn = open_db(&tc);
    for table in ["review_reports", "figure_provenance"] {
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
            "SELECT COUNT(*) FROM _sciark_migrations WHERE id='008_review_reports'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ledger, 1);
    let index: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_review_reports_project_created'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1);
    // Unique figure key per project/draft.
    let unique_ok = conn.execute(
        "INSERT INTO figure_provenance(id, project_id, draft_id, figure_key, created_at, updated_at)
         VALUES ('f1','p','d','fig-a','t','t')",
        [],
    );
    assert!(unique_ok.is_ok());
    let duplicate = conn.execute(
        "INSERT INTO figure_provenance(id, project_id, draft_id, figure_key, created_at, updated_at)
         VALUES ('f2','p','d','fig-a','t','t')",
        [],
    );
    assert!(duplicate.is_err());
    // Running migrations again is idempotent.
    let second = open_db(&tc);
    let ledger_after: i64 = second
        .query_row("SELECT COUNT(*) FROM _sciark_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(ledger_after, 8);
}

// ---------------------------------------------------------------------------
// Statistics checks in review.run
// ---------------------------------------------------------------------------

#[test]
fn review_run_reports_rule_version_and_deterministic_input_hash() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Input hash");
    let draft = save_draft(
        &tc,
        &project,
        "本研究存在样本量有限的局限，并报告干预组占 4/10 = 40%。\n\n结果为 2 + 3 = 5。",
    );
    let first = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    let second = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(first["ruleVersion"], "sciark-review-rules@1");
    assert_eq!(first["inputHash"], second["inputHash"]);
    assert_eq!(first["inputHash"].as_str().unwrap().len(), 64);
    assert_eq!(first["findings"], second["findings"]);
    assert_eq!(first["summary"], second["summary"]);
    // Correct arithmetic and percentages do not add findings.
    assert!(find(&first, "表格或段内算式与重算结果不一致").is_empty());
    assert!(find(&first, "百分比重算与所写数值不一致").is_empty());

    patch_section(
        &tc,
        &project,
        &draft,
        "改写后的段落，存在样本量有限的局限。",
    );
    let after = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_ne!(first["inputHash"], after["inputHash"]);
}

#[test]
fn review_run_adds_arithmetic_percentage_grim_grimmer_p_and_group_findings() {
    let tc = TestCore::new();
    let project = new_project(&tc, "统计复核");

    // Arithmetic + percentage mismatches.
    let draft = create_live_draft(
        &tc,
        &project,
        "统计样稿",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限：2 + 3 = 6，且该组占 4/10 = 30%。"
        }]),
    );
    let review = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    let arithmetic = find(&review, "表格或段内算式与重算结果不一致");
    assert_eq!(arithmetic.len(), 1, "{review}");
    assert_eq!(arithmetic[0]["category"], "statistics");
    assert_eq!(arithmetic[0]["severity"], "clarify");
    assert!(arithmetic[0]["observation"]
        .as_str()
        .unwrap()
        .contains("应为 5"));
    let percent = find(&review, "百分比重算与所写数值不一致");
    assert_eq!(percent.len(), 1, "{review}");
    assert!(percent[0]["observation"].as_str().unwrap().contains("40%"));

    // Correct versions: no findings.
    let good = create_live_draft(
        &tc,
        &project,
        "正确样稿",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限：2 + 3 = 5，且该组占 4/10 = 40%。"
        }]),
    );
    let review_good = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": good }),
    );
    assert!(find(&review_good, "表格或段内算式与重算结果不一致").is_empty());
    assert!(find(&review_good, "百分比重算与所写数值不一致").is_empty());

    // GRIM: N=20 with 13% is incompatible (nearest 3/20 = 15%); 15% is compatible.
    let grim_bad = create_live_draft(
        &tc,
        &project,
        "GRIM 反例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "样本量 N = 20，其中有效率为 13%。"
        }]),
    );
    let review_grim = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": grim_bad }),
    );
    let grim = find(&review_grim, "百分比与样本量不相容（GRIM）");
    assert_eq!(grim.len(), 1, "{review_grim}");
    assert_eq!(grim[0]["category"], "statistics");
    assert!(grim[0]["observation"].as_str().unwrap().contains("3/20"));
    assert!(grim[0]["observation"].as_str().unwrap().contains("15%"));
    assert!(grim[0]["alternative"].as_str().unwrap().contains("子组"));

    let grim_ok = create_live_draft(
        &tc,
        &project,
        "GRIM 正例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "样本量 N = 20，其中有效率为 15%。"
        }]),
    );
    let review_ok = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": grim_ok }),
    );
    assert!(find(&review_ok, "百分比与样本量不相容（GRIM）").is_empty());

    // GRIM beyond N=1000: granularity too fine, no finding.
    let big_n = create_live_draft(
        &tc,
        &project,
        "GRIM 大样本",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "样本量 N = 5000，其中有效率为 13%。"
        }]),
    );
    let review_big = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": big_n }),
    );
    assert!(find(&review_big, "百分比与样本量不相容（GRIM）").is_empty());

    // GRIMMER: M=3.2, SD=0.1, n=20 is incompatible; SD=0.8 is compatible.
    let grimmer_bad = create_live_draft(
        &tc,
        &project,
        "GRIMMER 反例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限，量表得分（M = 3.2, SD = 0.1, n = 20）。"
        }]),
    );
    let review_grimmer_bad = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": grimmer_bad }),
    );
    let grimmer = find(
        &review_grimmer_bad,
        "均值/标准差与样本量不相容（GRIMMER 近似）",
    );
    assert_eq!(grimmer.len(), 1, "{review_grimmer_bad}");
    assert_eq!(grimmer[0]["category"], "statistics");

    let grimmer_ok = create_live_draft(
        &tc,
        &project,
        "GRIMMER 正例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限，量表得分（M = 3.2, SD = 0.8, n = 20）。"
        }]),
    );
    let review_grimmer_ok = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": grimmer_ok }),
    );
    assert!(find(
        &review_grimmer_ok,
        "均值/标准差与样本量不相容（GRIMMER 近似）"
    )
    .is_empty());

    // p out of range.
    let p_bad = create_live_draft(
        &tc,
        &project,
        "p 值反例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限，差异显著（p = 1.2）。"
        }]),
    );
    let review_p = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": p_bad }),
    );
    let p_findings = find(&review_p, "p 值超出 0–1 范围或写法有歧义");
    assert_eq!(p_findings.len(), 1, "{review_p}");
    let p_ok = create_live_draft(
        &tc,
        &project,
        "p 值正例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限，差异显著（p < 0.05）。"
        }]),
    );
    let review_p_ok = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": p_ok }),
    );
    assert!(find(&review_p_ok, "p 值超出 0–1 范围或写法有歧义").is_empty());

    // Group sums.
    let group_bad = create_live_draft(
        &tc,
        &project,
        "分组反例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限：A 组 n = 10，B 组 n = 15，共 30 名受试者。"
        }]),
    );
    let review_group = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": group_bad }),
    );
    let group = find(&review_group, "分组样本量之和与总样本量不一致");
    assert_eq!(group.len(), 1, "{review_group}");
    assert!(group[0]["observation"].as_str().unwrap().contains("25"));
    let group_ok = create_live_draft(
        &tc,
        &project,
        "分组正例",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "本段存在样本量有限的局限：A 组 n = 10，B 组 n = 15，共 25 名受试者。"
        }]),
    );
    let review_group_ok = tc.ok(
        "review.run",
        json!({ "projectId": project, "draftId": group_ok }),
    );
    assert!(find(&review_group_ok, "分组样本量之和与总样本量不一致").is_empty());
}

// ---------------------------------------------------------------------------
// statcheck.run
// ---------------------------------------------------------------------------

#[test]
fn statcheck_run_statuses_filters_and_determinism() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Statcheck");
    let draft = create_live_draft(
        &tc,
        &project,
        "统计清单",
        json!([
            {
                "key": "one",
                "title": "第一节",
                "content": "样本量 N = 20，有效率为 13%，检验 p = 0.03。\n\nA 组 n = 10，B 组 n = 15，共 30 名受试者。"
            },
            {
                "key": "two",
                "title": "第二节",
                "content": "量表得分（M = 3.2, SD = 0.1, n = 20），算式 2 + 3 = 6，比例 4/10 = 40%。\n\n样本量 N = 5000，某率 13.1%。"
            }
        ]),
    );

    let result = tc.ok(
        "statcheck.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(result["schema"], "sciark-statcheck@1");
    assert_eq!(result["ruleVersion"], "sciark-statcheck@1");
    assert_eq!(result["draftId"], draft.as_str());
    assert!(result["generatedAt"].as_str().is_some());

    let grim = items_of(&result, "grim");
    assert_eq!(grim.len(), 2, "{result}");
    assert_eq!(grim[0]["status"], "incompatible");
    assert_eq!(grim[0]["anchor"]["sectionKey"], "one");
    assert_eq!(grim[0]["anchor"]["paragraphIndex"], 0);
    assert!(grim[0]["detail"].as_str().unwrap().contains("3/20"));
    assert_eq!(grim[1]["status"], "cannot_verify");
    assert!(grim[1]["detail"].as_str().unwrap().contains("样本量过大"));

    let grimmer = items_of(&result, "grimmer");
    assert_eq!(grimmer.len(), 1);
    assert_eq!(grimmer[0]["status"], "incompatible");
    assert_eq!(grimmer[0]["anchor"]["sectionKey"], "two");

    let p_items = items_of(&result, "p_value");
    assert_eq!(p_items.len(), 1);
    assert_eq!(p_items[0]["status"], "cannot_verify");

    let arithmetic = items_of(&result, "arithmetic");
    assert_eq!(arithmetic.len(), 1);
    assert_eq!(arithmetic[0]["status"], "incompatible");
    let percentage = items_of(&result, "percentage");
    assert_eq!(percentage.len(), 1);
    assert_eq!(percentage[0]["status"], "compatible");

    let group = items_of(&result, "group_sum");
    assert_eq!(group.len(), 1);
    assert_eq!(group[0]["status"], "incompatible");

    let summary = &result["summary"];
    let total = result["items"].as_array().unwrap().len() as u64;
    assert_eq!(summary["total"].as_u64().unwrap(), total);
    assert_eq!(
        summary["compatible"].as_u64().unwrap()
            + summary["incompatible"].as_u64().unwrap()
            + summary["cannotVerify"].as_u64().unwrap(),
        total
    );
    assert_eq!(summary["incompatible"].as_u64().unwrap(), 4);

    // Deterministic ids and order across runs (ignoring generatedAt).
    let again = tc.ok(
        "statcheck.run",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(result["items"], again["items"]);
    assert_eq!(result["summary"], again["summary"]);
    assert_eq!(result["items"][0]["id"], "stat-001");

    // Section and block filters.
    let filtered = tc.ok(
        "statcheck.run",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "two", "blockIndex": 1 }),
    );
    assert_eq!(filtered["items"].as_array().unwrap().len(), 1);
    assert_eq!(filtered["items"][0]["kind"], "grim");
    assert_eq!(filtered["items"][0]["status"], "cannot_verify");

    assert_eq!(
        tc.err(
            "statcheck.run",
            json!({ "projectId": project, "draftId": draft, "sectionKey": "missing" }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "statcheck.run",
            json!({ "projectId": project, "draftId": draft, "sectionKey": "one", "blockIndex": 9 }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "statcheck.run",
            json!({ "projectId": project, "draftId": "nope" })
        ),
        "not_found"
    );

    // Default draft resolution picks the newest draft.
    let defaulted = tc.ok("statcheck.run", json!({ "projectId": project }));
    assert_eq!(defaulted["draftId"], draft.as_str());
}

// ---------------------------------------------------------------------------
// Review reports
// ---------------------------------------------------------------------------

#[test]
fn review_report_exports_formats_history_and_validation() {
    let tc = TestCore::new();
    let project = new_project(&tc, "报告导出");
    let draft = create_live_draft(
        &tc,
        &project,
        "标题 <脚本> & \"引号\"",
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "本研究存在样本量有限的局限，并首次报告该效果。"
        }]),
    );

    let json_report = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "json" }),
    );
    assert_eq!(json_report["report"]["id"], "");
    assert_eq!(json_report["report"]["format"], "json");
    assert_eq!(
        json_report["report"]["draftTitle"],
        "标题 <脚本> & \"引号\""
    );
    assert!(json_report["report"]["findings"].as_u64().unwrap() >= 1);
    assert_eq!(
        json_report["report"]["ruleVersion"],
        "sciark-review-rules@1"
    );
    assert_eq!(
        json_report["report"]["inputHash"].as_str().unwrap().len(),
        64
    );
    let content_hash = json_report["report"]["contentHash"]
        .as_str()
        .unwrap()
        .to_string();
    let payload: Value =
        serde_json::from_str(json_report["content"].as_str().unwrap()).expect("json report");
    assert_eq!(payload["schema"], "sciark-report@1");
    assert_eq!(payload["ruleVersion"], "sciark-review-rules@1");
    assert!(!payload["findings"].as_array().unwrap().is_empty());
    assert!(payload["summary"]["reviewed"].is_u64());
    assert_eq!(payload["decisions"], json!([]));

    // Same state: same content hash and same input hash.
    let json_again = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "json", "label": "复核" }),
    );
    assert_eq!(json_again["report"]["contentHash"], content_hash.as_str());
    assert_eq!(
        json_again["report"]["inputHash"],
        json_report["report"]["inputHash"]
    );

    // HTML is standalone, escaped, has no scripts, and carries the boundary text.
    let html = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "html", "label": "投稿前" }),
    );
    let html_text = html["content"].as_str().unwrap();
    assert!(html_text.starts_with("<!doctype html>"));
    assert!(html_text.contains("<html lang=\"zh-CN\">"));
    assert!(html_text.contains("<meta charset=\"utf-8\">"));
    assert!(html_text.contains("标题 &lt;脚本&gt; &amp; &quot;引号&quot;"));
    assert!(!html_text.contains("<脚本>"));
    assert!(!html_text.to_lowercase().contains("<script"));
    assert!(html_text.contains("绝对化或过度声称的表述"));
    assert!(html_text.contains("观察"));
    assert!(html_text.contains("可能的合理解释"));
    assert!(html_text.contains("建议核查"));
    assert!(html_text.contains("不是同行评审"));
    assert!(html_text.contains("投稿前"));
    assert_eq!(html["report"]["contentHash"], content_hash.as_str());

    // Markdown.
    let md = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "markdown" }),
    );
    let md_text = md["content"].as_str().unwrap();
    assert!(md_text.starts_with("# SciArk 复核报告 · 标题 <脚本> & \"引号\""));
    assert!(md_text.contains("- 规则版本：sciark-review-rules@1"));
    assert!(md_text.contains("## 汇总"));
    assert!(md_text.contains("### review-001"));
    assert!(md_text.contains("绝对化或过度声称的表述"));
    assert!(md_text.contains("## 边界说明"));

    // Validation.
    assert_eq!(
        tc.err(
            "review.report",
            json!({ "projectId": project, "draftId": draft, "format": "pdf" }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "review.report",
            json!({ "projectId": project, "draftId": draft, "format": "json", "label": "x".repeat(201) }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "review.report",
            json!({ "projectId": project, "draftId": "missing", "format": "json" })
        ),
        "not_found"
    );

    // Save stores a row; list returns newest first; get round-trips the payload.
    let saved_first = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "json", "label": "第一份", "save": true }),
    );
    let first_id = saved_first["report"]["id"].as_str().unwrap().to_string();
    assert!(!first_id.is_empty());
    let saved_second = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "html", "label": "第二份", "save": true }),
    );
    let second_id = saved_second["report"]["id"].as_str().unwrap().to_string();
    assert_ne!(first_id, second_id);

    let listed = tc.ok("review.reports", json!({ "projectId": project }));
    let reports = listed["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 2);
    // Both rows share the same timestamp millisecond, so the id DESC tie-breaker applies;
    // the set must contain both saved ids.
    let ids: Vec<&str> = reports
        .iter()
        .map(|report| report["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&first_id.as_str()));
    assert!(ids.contains(&second_id.as_str()));
    let first_meta = reports
        .iter()
        .find(|r| r["id"] == first_id.as_str())
        .unwrap();
    assert_eq!(first_meta["label"], "第一份");
    assert_eq!(first_meta["draftTitle"], "标题 <脚本> & \"引号\"");
    assert_eq!(first_meta["contentHash"], content_hash.as_str());
    assert_eq!(first_meta["findings"], json_report["report"]["findings"]);
    assert_eq!(first_meta["reviewed"], 0);

    let limited = tc.ok(
        "review.reports",
        json!({ "projectId": project, "limit": 1 }),
    );
    assert_eq!(limited["reports"].as_array().unwrap().len(), 1);
    let clamped = tc.ok(
        "review.reports",
        json!({ "projectId": project, "limit": 0 }),
    );
    assert_eq!(clamped["reports"].as_array().unwrap().len(), 1);

    let fetched = tc.ok(
        "review.reportGet",
        json!({ "projectId": project, "id": first_id }),
    );
    assert_eq!(fetched["report"]["id"], first_id.as_str());
    assert_eq!(fetched["report"]["format"], "json");
    assert_eq!(fetched["report"]["label"], "第一份");
    assert_eq!(fetched["report"]["payload"]["schema"], "sciark-report@1");
    assert_eq!(
        fetched["report"]["payload"]["findings"],
        payload["findings"]
    );
    assert_eq!(
        fetched["report"]["payload"]["inputHash"],
        payload["inputHash"]
    );

    assert_eq!(
        tc.err(
            "review.reportGet",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );
    let deleted = tc.ok(
        "review.reportDelete",
        json!({ "projectId": project, "id": first_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "review.reportGet",
            json!({ "projectId": project, "id": first_id })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "review.reportDelete",
            json!({ "projectId": project, "id": first_id })
        ),
        "not_found"
    );

    // Editing the draft changes the content hash for the same format.
    patch_section(
        &tc,
        &project,
        &draft,
        "改写后的唯一段落，存在样本量有限的局限。",
    );
    let changed = tc.ok(
        "review.report",
        json!({ "projectId": project, "draftId": draft, "format": "json" }),
    );
    assert_ne!(changed["report"]["contentHash"], content_hash.as_str());
}

// ---------------------------------------------------------------------------
// Integrity report
// ---------------------------------------------------------------------------

fn write_pdf(path: &Path, options: PdfOptions) {
    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();

    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
    let font_id = document.add_object(Object::Dictionary(font));

    let mut fonts = Dictionary::new();
    fonts.set("F1", Object::Reference(font_id));
    let mut resources = Dictionary::new();
    resources.set("Font", Object::Dictionary(fonts));

    let content = b"BT /F1 12 Tf 72 720 Td (preflight) Tj ET".to_vec();
    let mut stream_dict = Dictionary::new();
    stream_dict.set("Length", content.len() as i64);
    let content_id = document.add_object(Object::Stream(Stream::new(stream_dict, content)));

    let mut page = Dictionary::new();
    page.set("Type", Object::Name(b"Page".to_vec()));
    page.set("Parent", Object::Reference(pages_id));
    page.set(
        "MediaBox",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(options.width),
            Object::Integer(options.height),
        ]),
    );
    page.set("Resources", Object::Dictionary(resources));
    page.set("Contents", Object::Reference(content_id));
    if options.link {
        let mut link = Dictionary::new();
        link.set("Type", Object::Name(b"Annot".to_vec()));
        link.set("Subtype", Object::Name(b"Link".to_vec()));
        link.set(
            "Rect",
            Object::Array(vec![
                Object::Integer(10),
                Object::Integer(10),
                Object::Integer(100),
                Object::Integer(30),
            ]),
        );
        let mut action = Dictionary::new();
        action.set("S", Object::Name(b"URI".to_vec()));
        action.set(
            "URI",
            Object::String(
                b"https://example.org".to_vec(),
                lopdf::StringFormat::Literal,
            ),
        );
        link.set("A", Object::Dictionary(action));
        let link_id = document.add_object(Object::Dictionary(link));
        page.set("Annots", Object::Array(vec![Object::Reference(link_id)]));
    }
    let page_id = document.add_object(Object::Dictionary(page));
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
    pages.set("Count", 1);
    document.set_object(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = document.add_object(Object::Dictionary(catalog));
    document.trailer.set("Root", Object::Reference(catalog_id));
    if options.metadata {
        let mut info = Dictionary::new();
        info.set(
            "Title",
            Object::String(b"Preflight Title".to_vec(), lopdf::StringFormat::Literal),
        );
        info.set(
            "Author",
            Object::String(b"Preflight Author".to_vec(), lopdf::StringFormat::Literal),
        );
        let info_id = document.add_object(Object::Dictionary(info));
        document.trailer.set("Info", Object::Reference(info_id));
    }
    document.save(path).expect("save fixture PDF");
}

struct PdfOptions {
    width: i64,
    height: i64,
    link: bool,
    metadata: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            width: 612,
            height: 792,
            link: false,
            metadata: false,
        }
    }
}

fn import_pdf(tc: &TestCore, project: &str, source: &Path, title: &str) -> String {
    let result = tc.ok(
        "papers.importPdf",
        json!({
            "projectId": project,
            "sourcePath": source.to_string_lossy(),
            "title": title,
        }),
    );
    result["paperId"].as_str().expect("paper id").to_string()
}

#[test]
fn integrity_report_aggregates_ledger_sources_suggestions_and_pdf() {
    let tc = TestCore::new();
    let project = new_project(&tc, "完整性报告");
    let draft = create_live_draft(
        &tc,
        &project,
        "完整性样稿",
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "本研究存在样本量有限的局限，并首次报告该方法使浊度降低 42.5%。\n\n综上所述，样本量很小，因此结论仍需验证。"
        }]),
    );

    // Sources: one paper with abstract but no PDF, one without abstract.
    let _paper_with_abstract = import_paper(
        &tc,
        &project,
        "Paper A",
        "The dosage of 20 mg reduced turbidity by 35% in river samples.",
    );
    let _paper_no_abstract = import_paper(&tc, &project, "Paper B", "");
    tc.ok("index.sync", json!({ "projectId": project }));
    let hit = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "turbidity" }),
    );
    let passage_id = hit["hits"][0]["passageId"].as_str().unwrap().to_string();

    // Evidence card, then its passage becomes stale after the material is deleted.
    let material_dir = tc.dir().join("materials");
    fs::create_dir_all(&material_dir).expect("material dir");
    let material_src = tc.dir().join("notes.md");
    fs::write(
        &material_src,
        "# Notes\n\nUnique phrase about catalyst stability and turnover.",
    )
    .unwrap();
    let imported = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "md",
            "sourcePath": material_src.to_string_lossy(),
            "title": "笔记"
        }),
    );
    let material_id = imported["material"]["id"].as_str().unwrap().to_string();
    tc.ok("index.sync", json!({ "projectId": project }));
    let material_hit = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "catalyst stability", "sourceType": "material" }),
    );
    let material_passage = material_hit["hits"][0]["passageId"]
        .as_str()
        .unwrap()
        .to_string();
    tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": material_passage }),
    );
    let _ = tc.ok(
        "materials.delete",
        json!({ "projectId": project, "id": material_id }),
    );

    // Pending claim and pending suggestion.
    tc.ok(
        "claims.create",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "首次报告该方法",
            "passageId": passage_id,
            "relation": "support"
        }),
    );
    let suggestion = tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    );
    assert!(suggestion["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["status"] == "pending"));

    // An OCR-requested material fails and needs attention.
    let failed_src = tc.dir().join("scan.pdf");
    write_pdf(&failed_src, PdfOptions::default());
    let _ = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "pdf",
            "sourcePath": failed_src.to_string_lossy(),
            "title": "扫描件",
            "ocr": true
        }),
    );

    // A PDF without metadata or embedded fonts produces preflight warnings.
    let pdf_src = tc.dir().join("preflight.pdf");
    write_pdf(
        &pdf_src,
        PdfOptions {
            link: true,
            ..PdfOptions::default()
        },
    );
    let _pdf_paper = import_pdf(&tc, &project, &pdf_src, "PDF Paper");

    let report = tc.ok(
        "integrity.report",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(report["schema"], "sciark-integrity@1");
    assert_eq!(report["ruleVersion"], "sciark-review-rules@1");
    assert_eq!(report["draftId"], draft.as_str());
    assert!(report["generatedAt"].as_str().is_some());
    let sections = report["sections"].as_array().unwrap();
    let ids: Vec<&str> = sections
        .iter()
        .map(|section| section["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        vec![
            "evidence",
            "claims",
            "evidence_status",
            "suggestions",
            "review",
            "sources",
            "pdf"
        ]
    );
    let section = |id: &str| sections.iter().find(|s| s["id"] == id).unwrap();
    let kinds = |id: &str| -> Vec<String> {
        section(id)["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["kind"].as_str().unwrap().to_string())
            .collect()
    };

    assert!(kinds("evidence").contains(&"stale_evidence".to_string()));
    let stale = section("evidence")["items"][0].clone();
    assert_eq!(stale["level"], "warning");
    assert_eq!(stale["kind"], "stale_evidence");

    assert!(kinds("claims").contains(&"pending_claim".to_string()));
    let pending = section("claims")["items"][0].clone();
    assert_eq!(pending["level"], "warning");
    assert_eq!(pending["title"], "断言连接尚未确认");

    assert!(kinds("suggestions").contains(&"unreviewed_suggestion".to_string()));
    assert_eq!(section("suggestions")["items"][0]["level"], "warning");

    // Review section: pending claim finding is a verified finding; overclaims are warnings.
    let review_items = section("review")["items"].as_array().unwrap();
    assert!(review_items.iter().any(|item| {
        item["title"] == "断言连接尚未确认" && item["level"] == "verified_finding"
    }));
    assert!(review_items.iter().any(|item| {
        item["title"] == "绝对化或过度声称的表述" && item["level"] == "warning"
    }));
    assert!(review_items.iter().any(|item| {
        item["title"] == "证据卡待复核" && item["level"] == "verified_finding"
    }));
    assert!(review_items.iter().all(|item| item["anchor"].is_object()));

    let source_kinds = kinds("sources");
    assert!(source_kinds.contains(&"missing_abstract".to_string()));
    assert!(source_kinds.contains(&"missing_pdf".to_string()));
    assert!(source_kinds.contains(&"material_needs_attention".to_string()));

    let pdf_items = section("pdf")["items"].as_array().unwrap();
    assert!(!pdf_items.is_empty(), "preflight warnings expected");
    assert!(pdf_items.iter().any(|item| item["kind"] == "pdf_preflight"));
    assert!(pdf_items
        .iter()
        .any(|item| { item["title"].as_str().unwrap().contains("字体嵌入") }));
    assert!(pdf_items
        .iter()
        .any(|item| { item["title"].as_str().unwrap().contains("标题元数据") }));

    // Summary counts are consistent with section items and status is warning.
    let summary = &report["summary"];
    let mut warnings = 0u64;
    let mut verified = 0u64;
    for section_value in sections {
        let items = section_value["items"].as_array().unwrap();
        let section_warnings = items
            .iter()
            .filter(|item| item["level"] == "warning")
            .count() as u64;
        let section_verified = items
            .iter()
            .filter(|item| item["level"] == "verified_finding")
            .count() as u64;
        assert_eq!(
            section_value["counts"]["warnings"].as_u64().unwrap(),
            section_warnings
        );
        assert_eq!(
            section_value["counts"]["verifiedFindings"]
                .as_u64()
                .unwrap(),
            section_verified
        );
        warnings += section_warnings;
        verified += section_verified;
    }
    assert_eq!(summary["warnings"].as_u64().unwrap(), warnings);
    assert_eq!(summary["verifiedFindings"].as_u64().unwrap(), verified);
    assert!(warnings > 0);
    assert!(verified >= 2);
    assert_eq!(report["status"], "warning");

    // Determinism ignoring generatedAt.
    let again = tc.ok(
        "integrity.report",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(report["sections"], again["sections"]);
    assert_eq!(report["summary"], again["summary"]);
    assert_eq!(report["status"], again["status"]);
}

#[test]
fn integrity_report_is_verified_for_a_clean_project() {
    let tc = TestCore::new();
    let project = new_project(&tc, "干净项目");
    let draft = create_live_draft(
        &tc,
        &project,
        "干净样稿",
        json!([{
            "key": "discussion",
            "title": "讨论",
            "content": "本研究存在样本量有限的局限，结果仅适用于本实验条件。"
        }]),
    );
    let report = tc.ok(
        "integrity.report",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(report["status"], "verified");
    assert_eq!(report["summary"]["warnings"], 0);
    assert_eq!(report["summary"]["verifiedFindings"], 0);
    assert_eq!(report["sections"].as_array().unwrap().len(), 7);
    for section in report["sections"].as_array().unwrap() {
        assert!(section["items"].as_array().unwrap().is_empty());
        assert_eq!(section["counts"]["warnings"], 0);
        assert_eq!(section["counts"]["verifiedFindings"], 0);
    }
    // Draft resolution default (newest draft) and missing draft errors.
    let defaulted = tc.ok("integrity.report", json!({ "projectId": project }));
    assert_eq!(defaulted["draftId"], draft.as_str());
    assert_eq!(
        tc.err(
            "integrity.report",
            json!({ "projectId": project, "draftId": "missing" })
        ),
        "not_found"
    );
}

// ---------------------------------------------------------------------------
// Figure provenance + color check
// ---------------------------------------------------------------------------

#[test]
fn figure_color_check_contrast_pairwise_and_validation() {
    let tc = TestCore::new();
    let result = tc.ok(
        "figure.colorCheck",
        json!({ "colors": ["#000000", "#767676", "#cccccc", "#cccccc"] }),
    );
    assert_eq!(result["schema"], "sciark-colors@1");
    assert_eq!(result["background"], "#ffffff");
    let colors = result["colors"].as_array().unwrap();
    assert_eq!(colors[0]["color"], "#000000");
    assert_eq!(colors[0]["ratio"], 21.0);
    assert_eq!(colors[0]["level"], "AA");
    assert_eq!(colors[1]["color"], "#767676");
    assert!(colors[1]["ratio"].as_f64().unwrap() >= 4.5);
    assert_eq!(colors[1]["level"], "AA");
    assert_eq!(colors[2]["level"], "fail");
    assert_eq!(result["summary"]["total"], 4);
    assert_eq!(result["summary"]["aa"], 2);
    assert_eq!(result["summary"]["aaLarge"], 0);
    assert_eq!(result["summary"]["fail"], 2);
    assert_eq!(result["summary"]["similarPairs"], 1);
    let pairwise = result["pairwise"].as_array().unwrap();
    assert_eq!(pairwise.len(), 6);
    assert_eq!(pairwise[0]["first"], "#000000");
    assert_eq!(pairwise[0]["second"], "#767676");
    assert_eq!(pairwise[0]["distinguishable"], true);
    assert_eq!(pairwise[5]["first"], "#cccccc");
    assert_eq!(pairwise[5]["second"], "#cccccc");
    assert_eq!(pairwise[5]["distinguishable"], false);
    assert!(pairwise[0]["note"].as_str().unwrap().contains("近似提示"));
    assert!(result["cvdBoundary"]
        .as_str()
        .unwrap()
        .contains("不替代色觉障碍模拟"));

    // Short hex and a dark background.
    let dark = tc.ok(
        "figure.colorCheck",
        json!({ "colors": ["#fff"], "background": "#000" }),
    );
    assert_eq!(dark["background"], "#000000");
    assert_eq!(dark["colors"][0]["color"], "#ffffff");
    assert_eq!(dark["colors"][0]["level"], "AA");
    // #777777 on white is below AA (4.48) but above AA_large (3.0).
    let mid = tc.ok("figure.colorCheck", json!({ "colors": ["#777777"] }));
    assert_eq!(mid["colors"][0]["level"], "AA_large");

    // Validation.
    assert_eq!(
        tc.err("figure.colorCheck", json!({ "colors": [] })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("figure.colorCheck", json!({ "colors": ["red"] })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("figure.colorCheck", json!({ "colors": ["#12345"] })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.colorCheck",
            json!({ "colors": ["#000000"], "background": "white" }),
        ),
        "invalid_params"
    );
    let too_many: Vec<String> = vec!["#000000".to_string(); 41];
    assert_eq!(
        tc.err("figure.colorCheck", json!({ "colors": too_many })),
        "invalid_params"
    );
}

#[test]
fn figure_provenance_save_list_get_delete_and_validation() {
    let tc = TestCore::new();
    let project = new_project(&tc, "图表溯源");
    let draft = create_live_draft(
        &tc,
        &project,
        "图表样稿",
        json!([{ "key": "intro", "title": "引言", "content": "图表样稿正文段落。" }]),
    );

    // Create an evidence card and a material to reference.
    let _paper = import_paper(
        &tc,
        &project,
        "Figure Paper",
        "Figure source paper with a quantified outcome of 35%.",
    );
    tc.ok("index.sync", json!({ "projectId": project }));
    let hit = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": "quantified outcome" }),
    );
    let passage_id = hit["hits"][0]["passageId"].as_str().unwrap().to_string();
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    let material_src = tc.dir().join("fig.md");
    fs::write(&material_src, "# Data\n\nFigure source material.").unwrap();
    let material = tc.ok(
        "materials.import",
        json!({
            "projectId": project,
            "format": "md",
            "sourcePath": material_src.to_string_lossy(),
            "title": "图表资料"
        }),
    );
    let material_id = material["material"]["id"].as_str().unwrap().to_string();

    let saved = tc.ok(
        "figure.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "figureKey": "fig-2",
            "title": "Figure 2",
            "kind": "chart",
            "sourceData": "Table S2 rows 1-20",
            "evidenceCardIds": [card_id],
            "materialId": material_id,
            "parameters": { "x": "dose", "y": "response", "bins": 10 },
            "colors": ["#000000", "#767676"],
            "notes": "Generated from source data"
        }),
    );
    let figure = &saved["figure"];
    let figure_id = figure["id"].as_str().unwrap().to_string();
    assert_eq!(figure["projectId"], project.as_str());
    assert_eq!(figure["draftId"], draft.as_str());
    assert_eq!(figure["figureKey"], "fig-2");
    assert_eq!(figure["title"], "Figure 2");
    assert_eq!(figure["kind"], "chart");
    assert_eq!(figure["sourceData"], "Table S2 rows 1-20");
    assert_eq!(figure["evidenceCardIds"], json!([card_id]));
    assert_eq!(figure["materialId"], material_id.as_str());
    assert_eq!(figure["parameters"]["x"], "dose");
    assert_eq!(figure["colors"], json!(["#000000", "#767676"]));
    let created_at = figure["createdAt"].as_str().unwrap().to_string();
    assert_eq!(figure["updatedAt"], created_at.as_str());
    assert_eq!(figure["contrast"]["schema"], "sciark-colors@1");
    assert_eq!(figure["contrast"]["summary"]["aa"], 2);
    assert_eq!(figure["contrast"]["background"], "#ffffff");

    // Upsert the same key: same id, createdAt preserved.
    let updated = tc.ok(
        "figure.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "figureKey": "fig-2",
            "colors": ["#000000"],
            "title": "Figure 2 revised"
        }),
    );
    assert_eq!(updated["figure"]["id"], figure_id.as_str());
    assert_eq!(updated["figure"]["createdAt"], created_at.as_str());
    assert_eq!(updated["figure"]["title"], "Figure 2 revised");
    assert_eq!(
        updated["figure"]["kind"], "figure",
        "default kind on update"
    );
    assert_eq!(updated["figure"]["evidenceCardIds"], json!([]));
    assert_eq!(updated["figure"]["colors"], json!(["#000000"]));
    assert_eq!(updated["figure"]["contrast"]["summary"]["total"], 1);

    // A second key sorts after fig-2.
    let second = tc.ok(
        "figure.save",
        json!({
            "projectId": project,
            "draftId": draft,
            "figureKey": "fig-1",
            "kind": "table",
            "colors": ["#fff", "#000"]
        }),
    );
    assert_eq!(second["figure"]["kind"], "table");
    assert_eq!(second["figure"]["title"], "fig-1");
    assert_eq!(second["figure"]["colors"], json!(["#ffffff", "#000000"]));

    let listed = tc.ok(
        "figure.list",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(listed["schema"], "sciark-figures@1");
    assert_eq!(listed["draftId"], draft.as_str());
    let keys: Vec<&str> = listed["figures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["figureKey"].as_str().unwrap())
        .collect();
    assert_eq!(keys, vec!["fig-1", "fig-2"]);
    assert_eq!(listed["figures"][1]["id"], figure_id.as_str());

    let fetched = tc.ok(
        "figure.get",
        json!({ "projectId": project, "id": figure_id }),
    );
    assert_eq!(fetched["figure"]["figureKey"], "fig-2");
    assert_eq!(fetched["figure"]["contrast"]["summary"]["aa"], 1);
    assert_eq!(
        tc.err(
            "figure.get",
            json!({ "projectId": project, "id": "missing" })
        ),
        "not_found"
    );

    // Validation.
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "  " }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k".repeat(81) }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "kind": "diagram" }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "title": "t".repeat(201) }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "parameters": [1, 2] }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "colors": ["nope"] }),
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "evidenceCardIds": ["missing-card"] }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": draft, "figureKey": "k", "materialId": "missing-material" }),
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "figure.save",
            json!({ "projectId": project, "draftId": "missing-draft", "figureKey": "k" }),
        ),
        "not_found"
    );

    let deleted = tc.ok(
        "figure.delete",
        json!({ "projectId": project, "id": figure_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "figure.delete",
            json!({ "projectId": project, "id": figure_id })
        ),
        "not_found"
    );
    let after = tc.ok(
        "figure.list",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(after["figures"].as_array().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// PDF preflight
// ---------------------------------------------------------------------------

#[test]
fn papers_preflight_checks_synthetic_pdfs_metadata_fonts_links_and_corrupt_bytes() {
    let tc = TestCore::new();
    let project = new_project(&tc, "PDF 预检");

    // Letter page, linked annotation, no metadata, Helvetica not embedded -> warning.
    let source = tc.dir().join("letter.pdf");
    write_pdf(
        &source,
        PdfOptions {
            link: true,
            ..PdfOptions::default()
        },
    );
    let paper = import_pdf(&tc, &project, &source, "Letter paper");
    let preflight = tc.ok(
        "papers.preflight",
        json!({ "projectId": project, "paperId": paper }),
    );
    assert_eq!(preflight["schema"], "sciark-pdf-preflight@1");
    assert_eq!(preflight["projectId"], project.as_str());
    assert_eq!(preflight["paperId"], paper.as_str());
    assert!(preflight["fileName"].as_str().unwrap().ends_with(".pdf"));
    assert!(preflight["bytes"].as_u64().unwrap() > 0);
    assert_eq!(preflight["pages"], 1);
    assert_eq!(preflight["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(preflight["status"], "warning");
    let check_status = |id: &str| -> String {
        preflight["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["id"] == id)
            .unwrap_or_else(|| panic!("missing check {id}"))["status"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let check_detail = |id: &str| -> String {
        preflight["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["id"] == id)
            .unwrap()["detail"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(check_status("pdf_loadable"), "pass");
    assert_eq!(check_status("page_count"), "pass");
    assert_eq!(check_status("page_size"), "pass");
    // Synthetic fixture has no FontDescriptor, so Helvetica is reported as not embedded.
    assert_eq!(check_status("embedded_fonts"), "warn");
    assert!(check_detail("embedded_fonts").contains("Helvetica"));
    assert!(check_detail("embedded_fonts").contains("未嵌入"));
    assert_eq!(check_status("links"), "pass");
    assert!(check_detail("links").contains("1 个链接"));
    assert_eq!(check_status("metadata_title"), "warn");
    assert_eq!(check_status("metadata_author"), "warn");
    assert_eq!(check_status("encrypted"), "pass");
    assert_eq!(preflight["metadata"]["title"], "");
    assert!(preflight["boundary"].as_str().unwrap().contains("不替代"));

    // With title/author metadata and a common size, only the font warning remains.
    let titled = tc.dir().join("titled.pdf");
    write_pdf(
        &titled,
        PdfOptions {
            metadata: true,
            ..PdfOptions::default()
        },
    );
    let titled_paper = import_pdf(&tc, &project, &titled, "Titled paper");
    let titled_result = tc.ok(
        "papers.preflight",
        json!({ "projectId": project, "paperId": titled_paper }),
    );
    assert_eq!(titled_result["status"], "warning");
    assert_eq!(titled_result["metadata"]["title"], "Preflight Title");
    assert_eq!(titled_result["metadata"]["author"], "Preflight Author");
    let titled_check = |id: &str| -> String {
        titled_result["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["id"] == id)
            .unwrap()["status"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(titled_check("metadata_title"), "pass");
    assert_eq!(titled_check("metadata_author"), "pass");
    assert_eq!(titled_check("embedded_fonts"), "warn");
    assert_eq!(titled_check("links"), "pass");
    assert!(titled_result["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == "links")
        .unwrap()["detail"]
        .as_str()
        .unwrap()
        .contains("未发现外部链接"));

    // Custom page size -> page_size warning.
    let odd = tc.dir().join("odd.pdf");
    write_pdf(
        &odd,
        PdfOptions {
            width: 300,
            height: 200,
            metadata: true,
            link: false,
        },
    );
    let odd_paper = import_pdf(&tc, &project, &odd, "Odd size");
    let odd_result = tc.ok(
        "papers.preflight",
        json!({ "projectId": project, "paperId": odd_paper }),
    );
    let odd_page_size = odd_result["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == "page_size")
        .unwrap();
    assert_eq!(odd_page_size["status"], "warn");
    assert!(odd_page_size["detail"]
        .as_str()
        .unwrap()
        .contains("300×200"));

    // Corrupt PDF bytes attached through papers.importPdf -> failed envelope, not an error.
    let corrupt_src = tc.dir().join("corrupt.pdf");
    fs::write(&corrupt_src, b"this is not a pdf at all").unwrap();
    let corrupt_paper = import_pdf(&tc, &project, &corrupt_src, "Corrupt paper");
    let corrupt = tc.ok(
        "papers.preflight",
        json!({ "projectId": project, "paperId": corrupt_paper }),
    );
    assert_eq!(corrupt["status"], "failed");
    assert_eq!(corrupt["pages"], 0);
    let corrupt_checks = corrupt["checks"].as_array().unwrap();
    assert_eq!(corrupt_checks.len(), 1);
    assert_eq!(corrupt_checks[0]["id"], "pdf_loadable");
    assert_eq!(corrupt_checks[0]["status"], "fail");
    assert_eq!(corrupt["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(corrupt["boundary"], preflight["boundary"]);

    // Paper without a PDF -> not_found; unknown/missing ids.
    let no_pdf = import_paper(&tc, &project, "No PDF", "Abstract only.");
    assert_eq!(
        tc.err(
            "papers.preflight",
            json!({ "projectId": project, "paperId": no_pdf })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.preflight",
            json!({ "projectId": project, "paperId": "missing" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "papers.preflight",
            json!({ "projectId": project, "paperId": "  " })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "papers.preflight",
            json!({ "projectId": "missing-project", "paperId": paper })
        ),
        "not_found"
    );
}
