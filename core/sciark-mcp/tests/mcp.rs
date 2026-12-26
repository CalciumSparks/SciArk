//! End-to-end MCP protocol tests against a throwaway SciArk database.
//!
//! Every test builds its own `McpServer` over a temporary `Core` path, or spawns the
//! built `sciark-mcp` binary with an explicit `--data-dir`. No test touches the user's
//! real database or the network.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::thread;

use sciark_core::{Core, CorePaths, VERSION};
use sciark_mcp::{
    handle_http_request, render_http_reply, serve_http, HttpReply, McpServer, INVALID_PARAMS,
    LATEST_PROTOCOL_VERSION, METHOD_NOT_FOUND, PARSE_ERROR, RESOURCE_NOT_FOUND, SERVER_NAME,
    SUPPORTED_PROTOCOL_VERSIONS,
};
use serde_json::{json, Value};
use tempfile::TempDir;

struct TestServer {
    dir: TempDir,
    server: McpServer,
}

impl TestServer {
    fn new() -> Self {
        Self::with_read_only(false)
    }

    fn read_only() -> Self {
        Self::with_read_only(true)
    }

    fn with_read_only(read_only: bool) -> Self {
        let dir = tempfile::tempdir().expect("create temp dir");
        let core = Core::new(CorePaths::new(dir.path(), dir.path().join("sciark.db")));
        Self {
            dir,
            server: McpServer::new(core, read_only),
        }
    }

    fn dir(&self) -> &std::path::Path {
        self.dir.path()
    }

    fn request(&self, method: &str, params: Value) -> Value {
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        self.server
            .handle_message(&message)
            .unwrap_or_else(|| panic!("{method} unexpectedly produced no response"))
    }

    fn result(&self, method: &str, params: Value) -> Value {
        let response = self.request(method, params);
        assert!(
            response.get("error").is_none(),
            "{method} returned error: {response}"
        );
        response["result"].clone()
    }

    /// Call a tool via `tools/call` and return the MCP tool result object.
    fn call_tool(&self, name: &str, arguments: Value) -> Value {
        self.result(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
    }

    /// Call a tool and require `isError: false`, returning both the text JSON and the
    /// `structuredContent` object.
    fn tool_ok(&self, name: &str, arguments: Value) -> Value {
        let result = self.call_tool(name, arguments);
        assert_eq!(result["isError"], false, "{name} failed: {result}");
        let text = result["content"][0]["text"].as_str().expect("text content");
        let parsed: Value = serde_json::from_str(text).expect("tool text is valid JSON");
        if parsed.is_object() && text.len() <= sciark_mcp::MAX_STRUCTURED_BYTES {
            assert_eq!(
                result["structuredContent"], parsed,
                "structuredContent matches text"
            );
        } else {
            assert!(
                result.get("structuredContent").is_none(),
                "non-object results must omit structuredContent"
            );
        }
        parsed
    }

    /// Call a tool and expect a tool execution error; returns the textual error payload.
    fn tool_err(&self, name: &str, arguments: Value) -> String {
        let result = self.call_tool(name, arguments);
        assert_eq!(
            result["isError"], true,
            "{name} unexpectedly succeeded: {result}"
        );
        assert!(result.get("structuredContent").is_none());
        result["content"][0]["text"]
            .as_str()
            .expect("text content")
            .to_string()
    }

    fn tool_err_json(&self, name: &str, arguments: Value) -> Value {
        let text = self.tool_err(name, arguments);
        let json_part = text.split("\n\n提示：").next().unwrap_or(&text);
        serde_json::from_str(json_part).unwrap_or_else(|err| panic!("not JSON ({err}): {text}"))
    }
}

fn initialize(server: &McpServer, version: Option<&str>) -> Value {
    let params = match version {
        Some(version) => json!({
            "protocolVersion": version,
            "capabilities": {},
            "clientInfo": { "name": "test-client", "version": "0.1" }
        }),
        None => {
            json!({ "capabilities": {}, "clientInfo": { "name": "test-client", "version": "0.1" } })
        }
    };
    let message =
        json!({ "jsonrpc": "2.0", "id": "init-1", "method": "initialize", "params": params });
    server
        .handle_message(&message)
        .expect("initialize responds")
}

#[test]
fn initialize_negotiates_protocol_and_advertises_capabilities() {
    let tc = TestServer::new();
    for version in SUPPORTED_PROTOCOL_VERSIONS {
        let response = initialize(&tc.server, Some(version));
        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["id"], "init-1");
        let result = &response["result"];
        assert_eq!(result["protocolVersion"], version);
        assert_eq!(result["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(result["serverInfo"]["version"], VERSION);
        assert_eq!(result["capabilities"]["tools"]["listChanged"], false);
        assert_eq!(result["capabilities"]["resources"]["subscribe"], false);
        assert_eq!(result["capabilities"]["resources"]["listChanged"], false);
        assert_eq!(result["capabilities"]["prompts"]["listChanged"], false);
        assert_eq!(result["capabilities"]["logging"], json!({}));
        assert!(result["instructions"]
            .as_str()
            .is_some_and(|text| !text.is_empty()));
    }
    // Unknown or missing versions fall back to the latest supported version.
    let unknown = initialize(&tc.server, Some("1999-01-01"));
    assert_eq!(
        unknown["result"]["protocolVersion"],
        LATEST_PROTOCOL_VERSION
    );
    let missing = initialize(&tc.server, None);
    assert_eq!(
        missing["result"]["protocolVersion"],
        LATEST_PROTOCOL_VERSION
    );
}

#[test]
fn notifications_and_ping_behave_per_spec() {
    let tc = TestServer::new();
    let ping = tc.request("ping", json!({}));
    assert_eq!(ping["result"], json!({}));

    for method in [
        "notifications/initialized",
        "notifications/cancelled",
        "notifications/roots/list_changed",
        "notifications/anything/else",
    ] {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": {} });
        assert!(
            tc.server.handle_message(&message).is_none(),
            "{method} must not respond"
        );
    }
    assert!(tc
        .server
        .handle_line("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}")
        .is_none());
    assert!(tc.server.handle_line("   ").is_none());
    assert!(tc.server.handle_line("").is_none());

    // logging/setLevel is accepted (empty result); unknown requests get -32601.
    assert_eq!(
        tc.request("logging/setLevel", json!({ "level": "info" }))["result"],
        json!({})
    );
    let unknown = tc.request("does/not/exist", json!({}));
    assert_eq!(unknown["error"]["code"], METHOD_NOT_FOUND);
}

#[test]
fn invalid_json_and_invalid_requests_map_to_jsonrpc_errors() {
    let tc = TestServer::new();
    let line = tc
        .server
        .handle_line("{not json")
        .expect("parse error response");
    let value: Value = serde_json::from_str(&line).expect("json line");
    assert_eq!(value["jsonrpc"], "2.0");
    assert_eq!(value["id"], Value::Null);
    assert_eq!(value["error"]["code"], PARSE_ERROR);

    let missing_method = tc
        .server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 7 }))
        .unwrap();
    assert_eq!(missing_method["error"]["code"], -32600);
    assert_eq!(missing_method["id"], 7);

    let wrong_version = tc
        .server
        .handle_message(&json!({ "jsonrpc": "1.0", "id": "x", "method": "ping" }))
        .unwrap();
    assert_eq!(wrong_version["error"]["code"], -32600);

    let non_object = tc.server.handle_message(&json!([1, 2, 3])).unwrap();
    assert_eq!(non_object["error"]["code"], -32600);

    let bad_params = tc
        .server
        .handle_message(&json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": [] }))
        .unwrap();
    assert_eq!(bad_params["error"]["code"], INVALID_PARAMS);

    // String, numeric and null ids are preserved verbatim.
    for id in [json!("abc"), json!(42), json!(null)] {
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": "ping" });
        let response = tc.server.handle_message(&message).unwrap();
        assert_eq!(response["id"], id);
    }
}

#[test]
fn tools_list_exposes_annotations_and_schemas() {
    let tc = TestServer::new();
    let listed = tc.result("tools/list", json!({}));
    assert!(listed.get("nextCursor").is_none());
    let tools = listed["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();

    for expected in [
        "sciark_status",
        "list_projects",
        "get_project",
        "list_papers",
        "search_literature",
        "list_sources",
        "fulltext_capabilities",
        "campus_calibration",
        "search_passages",
        "list_evidence",
        "list_claims",
        "get_draft",
        "list_drafts",
        "review_run",
        "ai_tasks_list",
        "ai_task_prepare",
        "ai_task_verify",
        "connector_registry",
        "trace_timeline",
        "check_update",
        "discover_reports_list",
        "analysis_list",
        "get_analysis",
        "analysis_coverage",
        "index_status",
        "editor_diagnostics",
        "longform_status",
        "create_project",
        "update_project",
        "import_papers",
        "save_discover_report",
        "create_evidence",
        "update_evidence",
        "create_claim",
        "decide_claim",
        "review_decide",
        "apply_document",
        "editor_create_suggestion",
        "editor_decide",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }
    // No duplicate names.
    let unique: std::collections::BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), names.len());
    for expected in [
        "plan_list",
        "plan_upcoming",
        "trace_replay",
        "deliverable_list",
        "workflow_list",
        "memory_list",
        "screening_list",
        "practice_stats",
    ] {
        assert!(names.contains(&expected), "missing v2 tool {expected}");
    }

    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert!(tool["title"].as_str().is_some(), "{name} missing title");
        assert!(
            tool["description"].as_str().is_some_and(|d| !d.is_empty()),
            "{name} description"
        );
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{name} schema type");
        assert!(schema["properties"].is_object(), "{name} properties");
        assert_eq!(
            schema["additionalProperties"], false,
            "{name} additionalProperties"
        );
        assert!(schema["required"].is_array(), "{name} required array");
        let annotations = &tool["annotations"];
        assert!(
            annotations["readOnlyHint"].is_boolean(),
            "{name} readOnlyHint"
        );
        assert!(
            annotations["destructiveHint"].is_boolean(),
            "{name} destructiveHint"
        );
        assert!(
            annotations["idempotentHint"].is_boolean(),
            "{name} idempotentHint"
        );
        assert!(
            annotations["openWorldHint"].is_boolean(),
            "{name} openWorldHint"
        );
    }

    let by_name = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .expect("tool")
            .clone()
    };
    assert_eq!(
        by_name("list_projects")["annotations"]["readOnlyHint"],
        true
    );
    assert_eq!(
        by_name("search_literature")["annotations"]["openWorldHint"],
        true
    );
    assert_eq!(
        by_name("check_update")["annotations"]["openWorldHint"],
        true
    );
    assert_eq!(
        by_name("create_project")["annotations"]["readOnlyHint"],
        false
    );
    assert_eq!(
        by_name("decide_claim")["annotations"]["destructiveHint"],
        true
    );
    assert_eq!(
        by_name("apply_document")["annotations"]["destructiveHint"],
        true
    );
    assert_eq!(
        by_name("editor_decide")["annotations"]["destructiveHint"],
        true
    );
    assert_eq!(
        by_name("create_evidence")["annotations"]["destructiveHint"],
        false
    );
    // Write-tool descriptions carry the user-confirmation reminder.
    assert!(by_name("create_project")["description"]
        .as_str()
        .unwrap()
        .contains("用户"));
    // Schema constraints: range checks and enums are present.
    let list_papers = &by_name("list_papers")["inputSchema"];
    assert_eq!(list_papers["properties"]["limit"]["maximum"], 200);
    assert_eq!(list_papers["properties"]["limit"]["minimum"], 1);
    assert_eq!(list_papers["required"], json!(["projectId"]));
    let apply = &by_name("apply_document")["inputSchema"];
    assert!(apply["required"]
        .as_array()
        .unwrap()
        .contains(&json!("baseRevision")));
}

#[test]
fn read_only_mode_hides_and_refuses_write_tools() {
    let tc = TestServer::read_only();
    let listed = tc.result("tools/list", json!({}));
    let names: Vec<&str> = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for write_tool in [
        "create_project",
        "update_project",
        "import_papers",
        "create_evidence",
        "decide_claim",
        "apply_document",
        "editor_create_suggestion",
        "editor_decide",
    ] {
        assert!(
            !names.contains(&write_tool),
            "read-only mode must hide {write_tool}"
        );
    }
    assert!(names.contains(&"list_projects"));
    assert!(names.contains(&"review_run"));

    let refused = tc.request(
        "tools/call",
        json!({ "name": "create_project", "arguments": { "title": "Nope" } }),
    );
    assert_eq!(refused["error"]["code"], INVALID_PARAMS);
    assert!(refused["error"]["message"]
        .as_str()
        .unwrap()
        .contains("read-only"));

    // The project list is still empty: nothing was written.
    assert_eq!(tc.tool_ok("list_projects", json!({})), json!([]));
}

#[test]
fn workspace_round_trip_through_tools() {
    let tc = TestServer::new();

    // Status + initial project list.
    let status = tc.tool_ok("sciark_status", json!({}));
    assert_eq!(status["name"], SERVER_NAME);
    assert_eq!(status["version"], VERSION);
    assert_eq!(status["contract"], 1);
    assert_eq!(status["readOnly"], false);
    assert_eq!(status["projectCount"], 0);
    assert_eq!(status["dataDir"], tc.dir().display().to_string());
    assert!(status["toolCount"].as_u64().unwrap() >= 39);
    assert_eq!(tc.tool_ok("list_projects", json!({})), json!([]));

    // create_project (write) then list_projects.
    let project = tc.tool_ok(
        "create_project",
        json!({
            "title": "MCP 演示课题",
            "field": "信息科学",
            "question": "智能体如何安全使用本地科研库？",
            "researchType": "empirical",
            "stage": "literature",
            "workspaceDir": "/tmp/ignored-by-core"
        }),
    );
    let project_id = project["id"].as_str().expect("project id").to_string();
    assert_eq!(project["title"], "MCP 演示课题");
    let projects = tc.tool_ok("list_projects", json!({}));
    assert_eq!(projects.as_array().unwrap().len(), 1);

    // update_project.
    let updated = tc.tool_ok(
        "update_project",
        json!({ "id": project_id, "summary": "只通过核心写入", "stage": "design" }),
    );
    assert_eq!(updated["summary"], "只通过核心写入");
    assert_eq!(updated["stage"], "design");

    // import_papers (dedupe is left to the core) + list_papers.
    let abstract_text = "Microplastics in urban rivers reduce sedimentation through coagulation and change turbidity. Removal depends on dosage and flocculation time.";
    let imported = tc.tool_ok(
        "import_papers",
        json!({
            "projectId": project_id,
            "records": [
                {
                    "title": "Microplastic sedimentation in urban rivers",
                    "authors": ["A. River"],
                    "year": 2024,
                    "venue": "Water",
                    "doi": "10.1000/mcp",
                    "abstract": abstract_text,
                    "source": "manual"
                },
                {
                    "title": "微塑料与河流沉积",
                    "authors": ["王舟"],
                    "year": 2025,
                    "venue": "环境学报",
                    "abstract": "微塑料会降低河流沉积速率，并与絮凝时间相关。",
                    "source": "manual"
                }
            ]
        }),
    );
    assert_eq!(imported["imported"], 2);
    assert_eq!(imported["duplicates"], 0);
    let repeat = tc.tool_ok(
        "import_papers",
        json!({
            "projectId": project_id,
            "records": [{ "title": "Microplastic sedimentation in urban rivers", "doi": "10.1000/mcp" }]
        }),
    );
    assert_eq!(repeat["imported"], 0);
    assert_eq!(repeat["duplicates"], 1);
    let papers = tc.tool_ok(
        "list_papers",
        json!({ "projectId": project_id, "limit": 1, "offset": 0 }),
    );
    assert_eq!(papers["total"], 2);
    assert_eq!(papers["papers"].as_array().unwrap().len(), 1);
    let all_papers = tc.tool_ok("list_papers", json!({ "projectId": project_id }));
    assert_eq!(all_papers["papers"].as_array().unwrap().len(), 2);

    // apply_document creates the first revision; then patch through a second apply.
    let sections = json!([
        { "key": "intro", "title": "引言", "content": "微塑料会降低河流沉积速率。" },
        { "key": "methods", "title": "方法", "content": "我们检索了 2024 年的数据并复核了剂量。" }
    ]);
    let doc = tc.tool_ok(
        "apply_document",
        json!({
            "projectId": project_id,
            "baseRevision": 0,
            "title": "MCP 样稿",
            "sections": sections,
            "latexSource": ""
        }),
    );
    let draft_id = doc["id"].as_str().expect("draft id").to_string();
    assert_eq!(doc["revision"], 1);
    assert_eq!(doc["mode"], "structured");

    // get_draft returns the revision envelope; list_drafts lists the summary.
    let fetched = tc.tool_ok(
        "get_draft",
        json!({ "projectId": project_id, "draftId": draft_id }),
    );
    assert_eq!(fetched["revision"], 1);
    let drafts = tc.tool_ok("list_drafts", json!({ "projectId": project_id }));
    assert_eq!(drafts["drafts"].as_array().unwrap().len(), 1);

    // Second CAS save succeeds and advances the revision to 2.
    let saved = tc.tool_ok(
        "apply_document",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "baseRevision": 1,
            "title": "MCP 样稿",
            "sections": [
                { "key": "intro", "title": "引言", "content": "综上所述，本研究首次完全证明微塑料会降低河流沉积速率[P1]。" },
                { "key": "methods", "title": "方法", "content": "我们复核了 2024 年的数据。" }
            ],
            "kind": "edit",
            "label": "改写引言"
        }),
    );
    assert_eq!(saved["revision"], 2);

    // Stale baseRevision is a conflict tool error with currentRevision in error.data.
    let conflict_text = tc.tool_err(
        "apply_document",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "baseRevision": 1,
            "title": "过期写入",
            "sections": []
        }),
    );
    assert!(
        conflict_text.contains("\"code\": \"conflict\""),
        "{conflict_text}"
    );
    assert!(conflict_text.contains("currentRevision"), "{conflict_text}");
    assert!(
        conflict_text.contains("提示：文档已被更新"),
        "{conflict_text}"
    );
    let conflict = tc.tool_err_json(
        "apply_document",
        json!({ "projectId": project_id, "draftId": draft_id, "baseRevision": 1, "sections": [] }),
    );
    assert_eq!(conflict["ok"], false);
    assert_eq!(conflict["error"]["code"], "conflict");
    assert_eq!(conflict["error"]["data"]["currentRevision"], 2);

    // search_passages returns passages over the indexed abstracts.
    let hits = tc.tool_ok(
        "search_passages",
        json!({ "projectId": project_id, "query": "flocculation turbidity", "limit": 5 }),
    );
    let hit = &hits["hits"][0];
    assert_eq!(hit["sourceType"], "abstract");
    let passage_id = hit["passageId"].as_str().expect("passage id").to_string();
    let chinese_hits = tc.tool_ok(
        "search_passages",
        json!({ "projectId": project_id, "query": "微塑料 沉积", "sourceType": "abstract" }),
    );
    assert!(!chinese_hits["hits"].as_array().unwrap().is_empty());

    // create_evidence rejects a quote that is not a literal substring...
    let rejected = tc.tool_err_json(
        "create_evidence",
        json!({
            "projectId": project_id,
            "passageId": passage_id,
            "quote": "this sentence is not in the source"
        }),
    );
    assert_eq!(rejected["ok"], false);
    assert_eq!(rejected["error"]["code"], "invalid_params");
    // ...and accepts an exact quote.
    let quote = "Removal depends on dosage and flocculation time.";
    let card = tc.tool_ok(
        "create_evidence",
        json!({
            "projectId": project_id,
            "passageId": passage_id,
            "quote": quote,
            "note": "dose-dependent",
            "tags": ["coagulation"]
        }),
    );
    assert_eq!(card["status"], "active");
    assert_eq!(card["quote"], quote);
    let card_id = card["id"].as_str().unwrap().to_string();
    let updated_card = tc.tool_ok(
        "update_evidence",
        json!({ "projectId": project_id, "id": card_id, "note": "revised note", "tags": ["dose"] }),
    );
    assert_eq!(updated_card["note"], "revised note");
    let cards = tc.tool_ok(
        "list_evidence",
        json!({ "projectId": project_id, "status": "active" }),
    );
    assert_eq!(cards["cards"].as_array().unwrap().len(), 1);

    // create_claim anchors literal text in a draft block; decide_claim accepts it.
    let claim = tc.tool_ok(
        "create_claim",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "微塑料会降低河流沉积速率",
            "passageId": passage_id,
            "evidenceCardId": card_id,
            "relation": "support",
            "score": 0.8,
            "modelId": "agent-test"
        }),
    );
    assert_eq!(claim["status"], "proposed");
    let claim_id = claim["id"].as_str().unwrap().to_string();
    let bad_claim = tc.tool_err_json(
        "create_claim",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "claimText": "这句话不在段落里",
            "passageId": passage_id
        }),
    );
    assert_eq!(bad_claim["error"]["code"], "invalid_params");
    let claims = tc.tool_ok(
        "list_claims",
        json!({ "projectId": project_id, "status": "proposed" }),
    );
    assert_eq!(claims["claims"].as_array().unwrap().len(), 1);
    let accepted = tc.tool_ok(
        "decide_claim",
        json!({ "projectId": project_id, "id": claim_id, "decision": "accept" }),
    );
    assert_eq!(accepted["status"], "accepted");

    // review_run runs deterministic checks (overclaim wording yields a finding).
    let review = tc.tool_ok(
        "review_run",
        json!({ "projectId": project_id, "draftId": draft_id }),
    );
    assert_eq!(review["schema"], "sciark-review@1");
    let findings = review["findings"].as_array().expect("findings");
    assert!(!findings.is_empty());
    assert!(findings
        .iter()
        .all(|finding| finding["observation"].is_string()
            && finding["alternative"].is_string()
            && finding["question"].is_string()));
    let language = findings
        .iter()
        .find(|finding| finding["category"] == "language")
        .expect("overclaim finding");
    let fingerprint = language["fingerprint"].as_str().unwrap().to_string();
    let decision = tc.tool_ok(
        "review_decide",
        json!({
            "projectId": project_id,
            "fingerprint": fingerprint,
            "disposition": "resolved",
            "note": "已改写为中性表述"
        }),
    );
    assert_eq!(decision["disposition"], "resolved");

    // get_project combines metadata, papers, drafts and index status.
    let overview = tc.tool_ok("get_project", json!({ "projectId": project_id }));
    assert_eq!(overview["project"]["id"], project_id.as_str());
    assert_eq!(overview["papers"]["total"], 2);
    assert_eq!(overview["papers"]["items"].as_array().unwrap().len(), 2);
    assert_eq!(overview["drafts"].as_array().unwrap().len(), 1);
    assert!(overview["index"]["passages"].as_i64().unwrap() >= 2);

    // editor diagnostics, analysis and longform status.
    let diagnostics = tc.tool_ok(
        "editor_diagnostics",
        json!({ "projectId": project_id, "draftId": draft_id, "sectionKey": "intro" }),
    );
    assert_eq!(diagnostics["schema"], "sciark-editor@1");
    assert!(diagnostics["flaggedCount"].as_i64().unwrap() >= 1);

    let paper_id = all_papers["papers"][0]["id"].as_str().unwrap().to_string();
    let analysis = tc.tool_ok(
        "get_analysis",
        json!({ "projectId": project_id, "paperId": paper_id }),
    );
    assert_eq!(analysis["analysis"], Value::Null);
    let analysis_list = tc.tool_ok("analysis_list", json!({ "projectId": project_id }));
    assert_eq!(analysis_list["total"], 0);
    let coverage = tc.tool_ok("analysis_coverage", json!({ "projectId": project_id }));
    assert_eq!(coverage["totalPapers"], 2);

    let longform = tc.tool_ok("longform_status", json!({ "projectId": project_id }));
    assert_eq!(longform["blueprint"], Value::Null);
    assert_eq!(longform["progress"]["built"], false);

    let index = tc.tool_ok("index_status", json!({ "projectId": project_id }));
    assert!(index["passages"].as_i64().unwrap() >= 2);

    let timeline = tc.tool_ok("trace_timeline", json!({ "projectId": project_id }));
    assert!(timeline["entries"].is_array());

    let registry = tc.tool_ok("connector_registry", json!({}));
    assert_eq!(registry["schema"], "sciark-connectors@1");

    let calibration = tc.tool_ok("campus_calibration", json!({}));
    assert_eq!(calibration["schema"], "sciark-campus-calibration@1");
    assert!(calibration["platforms"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["calibrated"] == false));

    let capabilities = tc.tool_ok("fulltext_capabilities", json!({}));
    assert!(capabilities["sources"].as_array().is_some());

    let sources = tc.tool_ok("list_sources", json!({}));
    assert_eq!(sources["sources"].as_array().unwrap().len(), 12);
    assert_eq!(sources["campusSources"].as_array().unwrap().len(), 33);
}

#[test]
fn editor_suggestion_inbox_and_fidelity_guard() {
    let tc = TestServer::new();
    let project_id = tc.tool_ok("create_project", json!({ "title": "建议流程" }))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let doc = tc.tool_ok(
        "apply_document",
        json!({
            "projectId": project_id,
            "baseRevision": 0,
            "title": "建议样稿",
            "sections": [{
                "key": "intro",
                "title": "引言",
                "content": "综上所述，样本量为 42，结论仍需验证。"
            }],
            "latexSource": ""
        }),
    );
    let draft_id = doc["id"].as_str().unwrap().to_string();

    // source:"ai" (and the default when omitted) runs the core fidelity guard: dropping
    // the numeric token 42 is rejected as a tool error.
    let violation = tc.tool_err_json(
        "editor_create_suggestion",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "proposedText": "样本量较小，结论仍需验证。",
            "rationale": "删除套话",
            "source": "ai"
        }),
    );
    assert_eq!(violation["error"]["code"], "invalid_params");
    assert!(violation["error"]["message"]
        .as_str()
        .unwrap()
        .contains("fidelity guard"));

    // Default source is ai for MCP callers, and a faithful rewrite is accepted as pending.
    let suggestion = tc.tool_ok(
        "editor_create_suggestion",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": "综上所述，样本量为 42，结论仍需验证。",
            "proposedText": "样本量为 42，结论仍需验证。",
            "rationale": "删除模板腔"
        }),
    );
    assert_eq!(suggestion["source"], "ai");
    assert_eq!(suggestion["status"], "pending");
    let suggestion_id = suggestion["id"].as_str().unwrap().to_string();

    let decided = tc.tool_ok(
        "editor_decide",
        json!({
            "projectId": project_id,
            "draftId": draft_id,
            "suggestionId": suggestion_id,
            "decision": "accept"
        }),
    );
    assert_eq!(decided["applied"], true);
    let draft = tc.tool_ok(
        "get_draft",
        json!({ "projectId": project_id, "draftId": draft_id }),
    );
    assert_eq!(
        draft["sections"][0]["content"],
        "样本量为 42，结论仍需验证。"
    );
}

#[test]
fn ai_task_prepare_and_verify_round_trip() {
    let tc = TestServer::new();
    let tasks = tc.tool_ok("ai_tasks_list", json!({}));
    assert_eq!(tasks["schema"], "sciark-ai-tasks@1");
    let ids: Vec<&str> = tasks["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|task| task["id"].as_str())
        .collect();
    assert!(ids.contains(&"copilot.answer"));

    let prepared = tc.tool_ok(
        "ai_task_prepare",
        json!({
            "taskId": "copilot.answer",
            "inputs": {
                "question": "微塑料如何影响河流沉积？",
                "researchQuestion": "城市河流中的微塑料",
                "evidence": [{
                    "passageId": "p1",
                    "paperId": "paper-1",
                    "source": "abstract",
                    "text": "Microplastics reduce sedimentation through coagulation."
                }]
            }
        }),
    );
    assert_eq!(prepared["taskId"], "copilot.answer");
    assert_eq!(prepared["messages"].as_array().unwrap().len(), 2);
    assert_eq!(prepared["messages"][0]["role"], "system");
    assert!(prepared["egress"]["totalChars"].as_u64().unwrap() > 0);
    assert_eq!(prepared["egress"]["evidenceCount"], 1);
    assert_eq!(prepared["egress"]["hasFulltext"], false);
    assert_eq!(prepared["egress"]["passageIds"], json!(["p1"]));

    let good = tc.tool_ok(
        "ai_task_verify",
        json!({
            "taskId": "copilot.answer",
            "payload": {
                "answer": "微塑料通过混凝降低沉积速率[P1]。",
                "evidenceIds": ["p1"]
            }
        }),
    );
    assert_eq!(good["ok"], true);
    assert_eq!(good["citations"], json!([1]));

    let bad = tc.tool_ok(
        "ai_task_verify",
        json!({
            "taskId": "copilot.answer",
            "payload": { "answer": "没有引用证据的结论。", "evidenceIds": ["p1"] }
        }),
    );
    assert_eq!(bad["ok"], false);
    assert!(bad["violations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["code"] == "missing_citation"));

    // Unknown task ids and missing inputs are corrective tool parameter errors.
    let missing = tc.tool_err("ai_task_prepare", json!({ "taskId": "copilot.answer" }));
    assert!(missing.starts_with("参数错误："), "{missing}");
    let wrong_task = tc.tool_err("ai_task_prepare", json!({ "taskId": "nope", "inputs": {} }));
    assert!(wrong_task.contains("taskId"), "{wrong_task}");

    // literature.expand prepare/verify also works without any network or model.
    let expand = tc.tool_ok(
        "ai_task_prepare",
        json!({ "taskId": "literature.expand", "inputs": { "query": "微塑料 河流 沉积" } }),
    );
    assert!(expand["messages"].is_array());
    let expanded_ok = tc.tool_ok(
        "ai_task_verify",
        json!({
            "taskId": "literature.expand",
            "payload": { "reply": "{\"english\":\"microplastics river sedimentation\",\"chinese\":\"微塑料 河流 沉积\",\"concepts\":[\"microplastics\"]}" }
        }),
    );
    assert_eq!(expanded_ok["ok"], true);
}

#[test]
fn discover_reports_and_update_check_work_offline() {
    let tc = TestServer::new();
    let project_id = tc.tool_ok("create_project", json!({ "title": "报告" }))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let saved = tc.tool_ok(
        "save_discover_report",
        json!({
            "projectId": project_id,
            "kind": "search",
            "query": "microplastics",
            "payload": { "totalUnique": 2, "results": [] }
        }),
    );
    assert_eq!(saved["report"]["kind"], "search");
    let listed = tc.tool_ok("discover_reports_list", json!({ "projectId": project_id }));
    assert_eq!(listed["reports"].as_array().unwrap().len(), 1);

    let manifest_path = tc.dir().join("manifest.json");
    let manifest = json!({
        "schema": "sciark-release@1",
        "version": "99.0.0",
        "channel": "stable",
        "notes": "test manifest",
        "assets": {
            "windows": {
                "file": "SciArk-99.0.0-win-x64.zip",
                "bytes": 123,
                "sha256": "a".repeat(64)
            }
        }
    });
    std::fs::write(&manifest_path, manifest.to_string()).expect("write manifest");
    let checked = tc.tool_ok(
        "check_update",
        json!({
            "manifestUrl": manifest_path.display().to_string(),
            "source": "manifest",
            "platform": "windows"
        }),
    );
    assert_eq!(checked["latest"], "99.0.0");
    assert_eq!(checked["available"], true);
    assert_eq!(checked["asset"]["file"], "SciArk-99.0.0-win-x64.zip");

    let invalid_url = tc.tool_err_json(
        "check_update",
        json!({ "manifestUrl": "not-a-url-or-path", "source": "manifest" }),
    );
    assert_eq!(invalid_url["error"]["code"], "invalid_params");
}

#[test]
fn tool_call_validation_errors_are_corrective_and_unknown_tools_are_protocol_errors() {
    let tc = TestServer::new();

    // Unknown tool → JSON-RPC -32602.
    let unknown = tc.request(
        "tools/call",
        json!({ "name": "no_such_tool", "arguments": {} }),
    );
    assert_eq!(unknown["error"]["code"], INVALID_PARAMS);
    assert_eq!(unknown["error"]["message"], "Unknown tool: no_such_tool");

    // Non-object arguments → JSON-RPC -32602.
    let bad_args = tc.request(
        "tools/call",
        json!({ "name": "list_projects", "arguments": [] }),
    );
    assert_eq!(bad_args["error"]["code"], INVALID_PARAMS);

    // Missing tool name → -32602.
    let no_name = tc.request("tools/call", json!({ "arguments": {} }));
    assert_eq!(no_name["error"]["code"], INVALID_PARAMS);

    // Missing required argument → isError tool result with corrective text.
    let missing = tc.tool_err("list_papers", json!({}));
    assert!(missing.starts_with("参数错误："), "{missing}");
    assert!(missing.contains("projectId"), "{missing}");

    // Out-of-range integer and wrong type.
    let out_of_range = tc.tool_err("list_papers", json!({ "projectId": "p", "limit": 500 }));
    assert!(out_of_range.starts_with("参数错误："), "{out_of_range}");
    assert!(out_of_range.contains("limit"), "{out_of_range}");
    let wrong_type = tc.tool_err("list_papers", json!({ "projectId": 7 }));
    assert!(wrong_type.starts_with("参数错误："), "{wrong_type}");

    // Unknown argument is rejected rather than silently ignored.
    let unknown_arg = tc.tool_err("list_papers", json!({ "projectId": "p", "limt": 5 }));
    assert!(unknown_arg.contains("limt"), "{unknown_arg}");

    // Enum violation.
    let bad_enum = tc.tool_err(
        "ai_task_prepare",
        json!({ "taskId": "not-a-task", "inputs": {} }),
    );
    assert!(bad_enum.contains("taskId"), "{bad_enum}");
    assert!(bad_enum.contains("copilot.answer"), "{bad_enum}");

    // Enum violation inside records array includes the index path.
    let bad_record = tc.tool_err(
        "import_papers",
        json!({
            "projectId": "p",
            "records": [{ "title": "ok" }, { "title": "bad year", "year": 9999 }]
        }),
    );
    assert!(bad_record.contains("records[1].year"), "{bad_record}");

    // A valid call with an unknown project surfaces the core error as a tool error.
    let core_err = tc.tool_err_json("get_draft", json!({ "projectId": "missing-project" }));
    assert_eq!(core_err["ok"], false);
    assert_eq!(core_err["error"]["code"], "not_found");
    assert!(core_err["error"]["message"].as_str().is_some());
}

#[test]
fn resources_list_and_read() {
    let tc = TestServer::new();
    let project_id = tc.tool_ok("create_project", json!({ "title": "资源课题" }))["id"]
        .as_str()
        .unwrap()
        .to_string();

    let listed = tc.result("resources/list", json!({}));
    let resources = listed["resources"].as_array().unwrap();
    let uris: Vec<&str> = resources.iter().filter_map(|r| r["uri"].as_str()).collect();
    assert_eq!(
        uris,
        vec![
            "sciark://core/status",
            "sciark://projects",
            "sciark://guide",
            "sciark://deliverables",
            "sciark://plan",
            "sciark://timeline",
            "sciark://memory",
        ]
    );
    let deliverables = tc.result("resources/read", json!({ "uri": "sciark://deliverables" }));
    let deliv_text = deliverables["contents"][0]["text"].as_str().unwrap();
    assert!(deliv_text.contains("submission-pack"));
    for resource in resources {
        assert!(resource["name"].as_str().is_some());
        assert!(resource["description"].as_str().is_some());
        assert!(resource["mimeType"].as_str().is_some());
    }

    let status = tc.result("resources/read", json!({ "uri": "sciark://core/status" }));
    let content = &status["contents"][0];
    assert_eq!(content["uri"], "sciark://core/status");
    assert_eq!(content["mimeType"], "application/json");
    let status_json: Value = serde_json::from_str(content["text"].as_str().unwrap()).unwrap();
    assert_eq!(status_json["version"], VERSION);
    assert_eq!(status_json["contract"], 1);
    assert_eq!(status_json["dataDir"], tc.dir().display().to_string());
    assert_eq!(status_json["readOnly"], false);
    assert_eq!(status_json["projectCount"], 1);
    assert!(status_json["dbPath"].as_str().is_some());

    let projects = tc.result("resources/read", json!({ "uri": "sciark://projects" }));
    let projects_json: Value =
        serde_json::from_str(projects["contents"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(projects_json[0]["id"], project_id.as_str());

    let guide = tc.result("resources/read", json!({ "uri": "sciark://guide" }));
    let content = &guide["contents"][0];
    assert_eq!(content["mimeType"], "text/markdown");
    let markdown = content["text"].as_str().unwrap();
    assert!(markdown.contains("SQLite"));
    assert!(markdown.contains("校园"));

    // Unknown URI → -32002.
    let missing = tc.request("resources/read", json!({ "uri": "sciark://nope" }));
    assert_eq!(missing["error"]["code"], RESOURCE_NOT_FOUND);
    // Missing uri param → -32602.
    let bad = tc.request("resources/read", json!({}));
    assert_eq!(bad["error"]["code"], INVALID_PARAMS);

    let prompts = tc.result("prompts/list", json!({}));
    assert_eq!(prompts["prompts"], json!([]));
}

#[test]
fn batch_messages_and_http_surface() {
    let tc = TestServer::new();
    let batch = json!([
        { "jsonrpc": "2.0", "id": 1, "method": "ping" },
        { "jsonrpc": "2.0", "method": "notifications/initialized" },
        { "jsonrpc": "2.0", "id": "b", "method": "tools/list" }
    ]);
    let response = tc.server.handle_value(&batch).expect("batch response");
    let items = response.as_array().expect("batch array");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], 1);
    assert_eq!(items[1]["id"], "b");
    assert!(items[1]["result"]["tools"].is_array());

    // A batch of notifications only produces no response.
    let only_notifications = json!([
        { "jsonrpc": "2.0", "method": "notifications/initialized" },
        { "jsonrpc": "2.0", "method": "notifications/cancelled" }
    ]);
    assert!(tc.server.handle_value(&only_notifications).is_none());

    // Empty batch is an invalid request.
    let empty = tc.server.handle_value(&json!([])).unwrap();
    assert_eq!(empty["error"]["code"], -32600);

    // HTTP: health, MCP POST, notifications, CORS preflight, 404/405/413.
    let health = handle_http_request(&tc.server, "GET", "/health", b"");
    assert_eq!(health.status, 200);
    assert_eq!(health.content_type, "application/json");
    let health_json: Value = serde_json::from_slice(&health.body).unwrap();
    assert_eq!(health_json["status"], "ok");
    assert_eq!(health_json["server"], SERVER_NAME);
    assert_eq!(health_json["version"], VERSION);

    let post = json!({ "jsonrpc": "2.0", "id": 5, "method": "initialize", "params": {} });
    let reply = handle_http_request(&tc.server, "POST", "/mcp", post.to_string().as_bytes());
    assert_eq!(reply.status, 200);
    let reply_json: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply_json["id"], 5);
    assert_eq!(reply_json["result"]["serverInfo"]["name"], SERVER_NAME);

    // Root path also accepts POST, and query strings are ignored for routing.
    let root = handle_http_request(&tc.server, "POST", "/?x=1", post.to_string().as_bytes());
    assert_eq!(root.status, 200);
    let queried = handle_http_request(
        &tc.server,
        "POST",
        "/mcp?session=1",
        post.to_string().as_bytes(),
    );
    assert_eq!(queried.status, 200);

    let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let accepted = handle_http_request(
        &tc.server,
        "POST",
        "/mcp",
        notification.to_string().as_bytes(),
    );
    assert_eq!(accepted.status, 202);
    assert!(accepted.body.is_empty());

    let batch_reply = handle_http_request(&tc.server, "POST", "/mcp", batch.to_string().as_bytes());
    assert_eq!(batch_reply.status, 200);
    let batch_json: Value = serde_json::from_slice(&batch_reply.body).unwrap();
    assert_eq!(batch_json.as_array().unwrap().len(), 2);

    let invalid = handle_http_request(&tc.server, "POST", "/mcp", b"{oops");
    assert_eq!(invalid.status, 200);
    let invalid_json: Value = serde_json::from_slice(&invalid.body).unwrap();
    assert_eq!(invalid_json["error"]["code"], PARSE_ERROR);

    let preflight = handle_http_request(&tc.server, "OPTIONS", "/mcp", b"");
    assert_eq!(preflight.status, 204);
    let rendered = String::from_utf8(render_http_reply(&preflight)).unwrap();
    assert!(rendered.starts_with("HTTP/1.1 204 No Content\r\n"));
    assert!(rendered.contains("Access-Control-Allow-Origin: *"));
    assert!(rendered.contains("Access-Control-Allow-Headers: content-type,mcp-protocol-version"));
    assert!(rendered.contains("Connection: close"));

    let missing = handle_http_request(&tc.server, "GET", "/nope", b"");
    assert_eq!(missing.status, 404);
    let wrong_method = handle_http_request(&tc.server, "GET", "/mcp", b"");
    assert_eq!(wrong_method.status, 405);
    let wrong_health = handle_http_request(&tc.server, "POST", "/health", b"{}");
    assert_eq!(wrong_health.status, 405);

    let too_large = vec![b' '; sciark_mcp::MAX_HTTP_BODY_BYTES + 1];
    let large = handle_http_request(&tc.server, "POST", "/mcp", &too_large);
    assert_eq!(large.status, 413);
    let rendered_large = String::from_utf8(render_http_reply(&large)).unwrap();
    assert!(rendered_large.starts_with("HTTP/1.1 413 Payload Too Large\r\n"));
}

#[test]
fn http_listener_serves_health_and_mcp_over_tcp() {
    let tc = TestServer::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().unwrap();
    let server = tc.server.clone();
    let handle = thread::spawn(move || {
        // Serve one health request, then return so the test can join the thread.
        for stream in listener.incoming().take(1) {
            let stream = stream.expect("accept");
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut request_line = String::new();
            reader.read_line(&mut request_line).expect("read line");
            let mut content_length = 0usize;
            let mut header = String::new();
            loop {
                header.clear();
                reader.read_line(&mut header).expect("read header");
                if header.trim().is_empty() {
                    break;
                }
                if let Some(value) = header.to_lowercase().strip_prefix("content-length:") {
                    content_length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; content_length];
            if content_length > 0 {
                std::io::Read::read_exact(&mut reader, &mut body).expect("body");
            }
            let mut parts = request_line.split_whitespace();
            let method = parts.next().unwrap_or("");
            let target = parts.next().unwrap_or("/");
            let reply = handle_http_request(&server, method, target, &body);
            let mut stream = stream;
            stream.write_all(&render_http_reply(&reply)).expect("write");
        }
    });

    let mut stream = TcpStream::connect(addr).expect("connect");
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\n\r\n")
        .expect("write health");
    let mut response = String::new();
    std::io::Read::read_to_string(&mut stream, &mut response).expect("read health");
    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
    assert!(response.contains("\"status\":\"ok\""), "{response}");
    assert!(response.contains("Connection: close"), "{response}");
    handle.join().expect("health thread");

    // Use the library's own serve_http on a fresh listener for one POST request.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().unwrap();
    let server = tc.server.clone();
    thread::spawn(move || {
        let _ = serve_http(&server, listener);
    });
    let body = json!({
        "jsonrpc": "2.0",
        "id": 9,
        "method": "tools/call",
        "params": { "name": "list_projects", "arguments": {} }
    })
    .to_string();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let mut stream = TcpStream::connect(addr).expect("connect");
    stream.write_all(request.as_bytes()).expect("write post");
    let mut response = String::new();
    std::io::Read::read_to_string(&mut stream, &mut response).expect("read post");
    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
    assert!(
        response.contains("Content-Type: application/json"),
        "{response}"
    );
    assert!(
        response.contains("Access-Control-Allow-Origin: *"),
        "{response}"
    );
    let (_, body) = response.split_once("\r\n\r\n").expect("body separator");
    let value: Value = serde_json::from_str(body).expect("json body");
    assert_eq!(value["id"], 9);
    assert_eq!(value["result"]["isError"], false);
}

#[test]
fn binary_stdio_smoke() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sciark-mcp"))
        .arg("--data-dir")
        .arg(dir.path())
        .arg("--read-only")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn sciark-mcp");

    {
        let stdin = child.stdin.as_mut().expect("stdin");
        let lines = [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "smoke", "version": "0" } } }).to_string(),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
            String::new(),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }).to_string(),
            "{not json".to_string(),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "list_projects", "arguments": {} } }).to_string(),
        ];
        for line in lines {
            stdin.write_all(line.as_bytes()).expect("write stdin");
            stdin.write_all(b"\n").expect("write nl");
        }
        stdin.flush().expect("flush");
    }
    let output = child.wait_with_output().expect("wait binary");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let lines: Vec<&str> = stdout.lines().collect();
    // initialize, tools/list, parse error, list_projects → 4 responses; notification and
    // blank line produce none.
    assert_eq!(lines.len(), 4, "stdout was: {stdout}");
    let values: Vec<Value> = lines
        .iter()
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|err| panic!("bad line {line}: {err}"))
        })
        .collect();
    assert_eq!(values[0]["id"], 1);
    assert_eq!(
        values[0]["result"]["protocolVersion"],
        LATEST_PROTOCOL_VERSION
    );
    assert_eq!(values[1]["id"], 2);
    let names: Vec<&str> = values[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(
        !names.contains(&"create_project"),
        "--read-only must hide write tools"
    );
    assert_eq!(values[2]["id"], Value::Null);
    assert_eq!(values[2]["error"]["code"], PARSE_ERROR);
    assert_eq!(values[3]["id"], 3);
    assert_eq!(values[3]["result"]["isError"], false);
    assert_eq!(values[3]["result"]["content"][0]["text"], "[]");
    assert!(values[3]["result"].get("structuredContent").is_none());
}

#[test]
fn binary_help_and_version() {
    let help = Command::new(env!("CARGO_BIN_EXE_sciark-mcp"))
        .arg("--help")
        .output()
        .expect("run --help");
    assert!(help.status.success());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("--data-dir"));
    assert!(text.contains("--db"));
    assert!(text.contains("--http"));
    assert!(text.contains("--read-only"));

    let version = Command::new(env!("CARGO_BIN_EXE_sciark-mcp"))
        .arg("--version")
        .output()
        .expect("run --version");
    assert!(version.status.success());
    let text = String::from_utf8_lossy(&version.stdout);
    assert!(text.contains(SERVER_NAME));
    assert!(text.contains(VERSION));

    let bad = Command::new(env!("CARGO_BIN_EXE_sciark-mcp"))
        .arg("--bogus")
        .output()
        .expect("run bogus");
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown option"));
}

/// A helper reused by the stdio smoke test: drive `run_stdio` in memory.
#[test]
fn run_stdio_in_memory_handles_notifications_and_notifications_do_not_respond() {
    let tc = TestServer::new();
    let input = format!(
        "{}\n{}\n{}\n",
        json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": "b", "method": "resources/list" })
    );
    let mut output = Vec::new();
    sciark_mcp::run_stdio(&tc.server, input.as_bytes(), &mut output).expect("run stdio");
    let text = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(serde_json::from_str::<Value>(lines[0]).unwrap()["id"], "a");
    assert_eq!(serde_json::from_str::<Value>(lines[1]).unwrap()["id"], "b");
}

/// Keep `HttpReply` import used for a direct structural assertion.
#[test]
fn http_reply_helpers_are_consistent() {
    let reply = HttpReply {
        status: 200,
        content_type: "application/json",
        body: b"{}".to_vec(),
    };
    let rendered = String::from_utf8(render_http_reply(&reply)).unwrap();
    assert!(rendered.ends_with("\r\n\r\n{}"));
}

#[test]
fn http_listener_handles_chunked_body_and_expect_continue() {
    let tc = TestServer::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().unwrap();
    let server = tc.server.clone();
    thread::spawn(move || {
        let _ = serve_http(&server, listener);
    });
    let body = json!({ "jsonrpc": "2.0", "id": "chunk-1", "method": "ping" }).to_string();
    let split = body.len() / 2;
    let chunked = format!(
        "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
        split,
        &body[..split],
        body.len() - split,
        &body[split..]
    );
    let mut stream = TcpStream::connect(addr).expect("connect");
    stream.write_all(chunked.as_bytes()).expect("write chunked");
    let mut response = String::new();
    std::io::Read::read_to_string(&mut stream, &mut response).expect("read response");
    assert!(response.contains("HTTP/1.1 100 Continue"), "{response}");
    assert!(response.contains("HTTP/1.1 200 OK"), "{response}");
    let (_, body) = response
        .split_once("\r\n\r\n")
        .and_then(|(_, rest)| rest.split_once("\r\n\r\n"))
        .expect("body separator after 100 Continue");
    let value: Value = serde_json::from_str(body).expect("json body");
    assert_eq!(value["id"], "chunk-1");
}
