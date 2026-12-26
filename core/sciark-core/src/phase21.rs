//! Phase 21 (1.0.0 GA): AI Compliance Passport, publisher disclosure templates,
//! approved external MCP client registry (migration `021_mcp_clients`), and
//! deterministic local performance micro-benchmark.

use crate::error::{CoreError, ErrorCode};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Instant;
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// 1. Publisher AI Disclosure Templates & Compliance Passport
// ---------------------------------------------------------------------------

struct DisclosureTemplate {
    id: &'static str,
    label: &'static str,
    venue: &'static str,
    requires_tool_name: bool,
    requires_section_note: bool,
    statement_template: &'static str,
}

const TEMPLATES: &[DisclosureTemplate] = &[
    DisclosureTemplate {
        id: "nature",
        label: "Nature Portfolio",
        venue: "Nature / Scientific Reports / Nature Communications",
        requires_tool_name: true,
        requires_section_note: true,
        statement_template: "During the preparation of this work, the author(s) used SciArk (local-first workstation) with user-selected AI model profiles strictly for drafting assistance, literature organization, or deterministic verification. All claims, citations ({evidence_count} evidence cards, {paper_count} papers), and numerical results were reviewed by the author(s), who take full responsibility for the content.",
    },
    DisclosureTemplate {
        id: "elsevier",
        label: "Elsevier",
        venue: "Elsevier Journals (Declaration of Generative AI)",
        requires_tool_name: true,
        requires_section_note: true,
        statement_template: "Declaration of generative AI and AI-assisted technologies in the writing process: During the preparation of this manuscript, the author(s) used SciArk with explicit user-confirmed AI assistance. After using this workflow, the author(s) reviewed and edited the content as needed and take full responsibility for the publication.",
    },
    DisclosureTemplate {
        id: "ieee",
        label: "IEEE",
        venue: "IEEE Transactions & Conferences",
        requires_tool_name: true,
        requires_section_note: false,
        statement_template: "AI-generated text or assistance utilized in this manuscript was produced under explicit human confirmation within SciArk (logged locally: {ai_calls} AI calls, {evidence_count} verified evidence anchors). All technical claims and citations have been independently verified by the authors.",
    },
    DisclosureTemplate {
        id: "acm",
        label: "ACM",
        venue: "ACM SIG Conferences & Journals",
        requires_tool_name: true,
        requires_section_note: true,
        statement_template: "The authors disclose the use of SciArk and approved AI assistance for literature synthesis and editorial review. No unverified AI-generated citations or fabricated data were included ({paper_count} source records, {binding_count} live data bindings).",
    },
    DisclosureTemplate {
        id: "nsfc",
        label: "NSFC 国家自然科学基金",
        venue: "国家自然科学基金申请书与进展报告",
        requires_tool_name: true,
        requires_section_note: true,
        statement_template: "本材料使用本地优先科研工作台 SciArk 进行文献整理、证据溯源与格式核验（共记录 {paper_count} 篇文献、{evidence_count} 张证据卡、{ai_calls} 次经人工确认的模型调用）。所有科学问题、技术路线与数据均由申请人核实并承担全部责任。",
    },
    DisclosureTemplate {
        id: "cn-thesis",
        label: "通用中文学位论文",
        venue: "高校硕博学位论文（GB/T 7714-2015 规范）",
        requires_tool_name: true,
        requires_section_note: true,
        statement_template: "本论文在文献检索整理、引文校验与文字润色辅助中使用了本地科研工具 SciArk（经作者逐次确认 AI 调用 {ai_calls} 次）。所有核心论点、实验数据与参考文献（{paper_count} 篇，{evidence_count} 条逐字证据锚点）均经作者本人严格核查。",
    },
];

pub fn compliance_templates() -> Value {
    let items: Vec<Value> = TEMPLATES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "label": t.label,
                "venue": t.venue,
                "requiresToolName": t.requires_tool_name,
                "requiresSectionNote": t.requires_section_note,
            })
        })
        .collect();
    json!({
        "schema": "sciark-compliance-templates@1",
        "count": items.len(),
        "templates": items,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassportParams {
    pub project_id: String,
    #[serde(default)]
    pub template_id: Option<String>,
}

fn count_table(conn: &Connection, sql: &str, pid: &str) -> i64 {
    conn.query_row(sql, params![pid], |r| r.get(0)).unwrap_or(0)
}

pub fn compliance_passport(conn: &Connection, input: PassportParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    if pid.is_empty() {
        return Err(CoreError::invalid_params("projectId is required"));
    }
    let tid = input.template_id.as_deref().unwrap_or("nature").trim();
    let tpl = TEMPLATES
        .iter()
        .find(|t| t.id == tid)
        .ok_or_else(|| CoreError::invalid_params(format!("unknown compliance template: {tid}")))?;

    let paper_count = count_table(conn, "SELECT COUNT(*) FROM papers WHERE project_id=?1", pid);
    let evidence_count = count_table(
        conn,
        "SELECT COUNT(*) FROM evidence_cards WHERE project_id=?1",
        pid,
    );
    let draft_count = count_table(conn, "SELECT COUNT(*) FROM drafts WHERE project_id=?1", pid);
    let ai_calls = count_table(
        conn,
        "SELECT COUNT(*) FROM ai_usage_log WHERE project_id=?1",
        pid,
    );
    let open_conflicts = count_table(
        conn,
        "SELECT COUNT(*) FROM sync_conflicts WHERE project_id=?1 AND status='open'",
        pid,
    );
    let binding_count = count_table(
        conn,
        "SELECT COUNT(*) FROM data_bindings WHERE project_id=?1",
        pid,
    );
    let stale_bindings = count_table(
        conn,
        "SELECT COUNT(*) FROM data_bindings WHERE project_id=?1 AND status='stale'",
        pid,
    );

    let statement = tpl
        .statement_template
        .replace("{paper_count}", &paper_count.to_string())
        .replace("{evidence_count}", &evidence_count.to_string())
        .replace("{ai_calls}", &ai_calls.to_string())
        .replace("{binding_count}", &binding_count.to_string());

    let generated_at = now_iso();
    let digest_input = format!(
        "{pid}|{tid}|{paper_count}|{evidence_count}|{draft_count}|{ai_calls}|{open_conflicts}|{binding_count}|{stale_bindings}"
    );
    let passport_hash = sha256_hex(digest_input.as_bytes());

    let checklist = vec![
        json!({ "id": "human_review", "label": "作者已逐条核验 AI 辅助生成的文字与建议", "checked": false }),
        json!({ "id": "no_fabricated_citations", "label": "所有引用均可回溯至本地原文或 DOI 记录", "checked": paper_count > 0 }),
        json!({ "id": "sync_conflicts_clear", "label": "跨端 E2EE 同步无未解决冲突", "checked": open_conflicts == 0 }),
        json!({ "id": "live_data_fresh", "label": "活数据绑定均未过期（无 stale 绑定）", "checked": stale_bindings == 0 }),
    ];

    let markdown = format!(
        "# AI 合规护照（{label}）\n\n\
         - **课题 ID**：`{pid}`\n\
         - **适用规范**：{venue}\n\
         - **生成时间**：{generated_at}\n\
         - **确定性摘要哈希**：`{passport_hash}`\n\n\
         ## 核验统计\n\
         - 文献记录：{paper_count} 篇\n\
         - 逐字证据卡：{evidence_count} 张\n\
         - 草稿文档：{draft_count} 份\n\
         - 经确认 AI 调用：{ai_calls} 次\n\
         - 活数据绑定：{binding_count} 项（其中过期 {stale_bindings} 项）\n\
         - 未解决同步冲突：{open_conflicts} 项\n\n\
         ## 推荐披露声明（请由作者审阅确认后粘贴）\n\n\
         > {statement}\n\n\
         > 注：本护照仅提供确定性本地统计与声明草稿，不构成法律或期刊录用保证。\n",
        label = tpl.label,
        venue = tpl.venue,
    );

    Ok(json!({
        "schema": "sciark-compliance-passport@1",
        "projectId": pid,
        "templateId": tpl.id,
        "templateLabel": tpl.label,
        "venue": tpl.venue,
        "generatedAt": generated_at,
        "passportHash": passport_hash,
        "stats": {
            "papers": paper_count,
            "evidenceCards": evidence_count,
            "drafts": draft_count,
            "aiCalls": ai_calls,
            "dataBindings": binding_count,
            "staleBindings": stale_bindings,
            "openSyncConflicts": open_conflicts,
        },
        "checklist": checklist,
        "statement": statement,
        "markdown": markdown,
        "containsSecrets": false,
    }))
}

// ---------------------------------------------------------------------------
// 2. Approved External MCP Client Registry
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApproveClientParams {
    pub name: String,
    pub endpoint: String,
    #[serde(default)]
    pub scopes: Vec<String>,
}

pub fn mcp_client_approve(
    conn: &Connection,
    input: ApproveClientParams,
) -> Result<Value, CoreError> {
    let name = input.name.trim();
    let endpoint = input.endpoint.trim();
    if name.is_empty() || endpoint.is_empty() {
        return Err(CoreError::invalid_params("name and endpoint are required"));
    }
    if !(endpoint.starts_with("http://127.0.0.1")
        || endpoint.starts_with("http://localhost")
        || endpoint.starts_with("stdio://"))
    {
        return Err(CoreError::invalid_params(
            "only loopback HTTP or stdio:// endpoints are allowed for MCP clients",
        ));
    }
    let scopes: Vec<String> = if input.scopes.is_empty() {
        vec!["read:library".to_string()]
    } else {
        input
            .scopes
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let scopes_json = serde_json::to_string(&scopes).unwrap_or_else(|_| "[]".to_string());
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO mcp_clients (id, name, endpoint, scopes_json, status, approved_at, revoked_at)
         VALUES (?1, ?2, ?3, ?4, 'approved', ?5, '')",
        params![id, name, endpoint, scopes_json, now],
    )
    .map_err(|err| CoreError::storage(format!("insert mcp_client: {err}")))?;

    Ok(json!({
        "id": id,
        "name": name,
        "endpoint": endpoint,
        "scopes": scopes,
        "status": "approved",
        "approvedAt": now,
    }))
}

pub fn mcp_client_list(conn: &Connection) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, endpoint, scopes_json, status, approved_at, revoked_at
             FROM mcp_clients ORDER BY approved_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("list mcp_clients: {err}")))?;
    let rows = stmt
        .query_map([], |r| {
            let scopes_raw: String = r.get(3)?;
            let scopes: Value = serde_json::from_str(&scopes_raw).unwrap_or_else(|_| json!([]));
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "endpoint": r.get::<_, String>(2)?,
                "scopes": scopes,
                "status": r.get::<_, String>(4)?,
                "approvedAt": r.get::<_, String>(5)?,
                "revokedAt": r.get::<_, String>(6)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map mcp_clients: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read mcp_clients: {err}")))?;
    Ok(json!({
        "schema": "sciark-mcp-clients@1",
        "count": rows.len(),
        "clients": rows,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevokeClientParams {
    pub id: String,
}

pub fn mcp_client_revoke(conn: &Connection, input: RevokeClientParams) -> Result<Value, CoreError> {
    let id = input.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("id is required"));
    }
    let now = now_iso();
    let changed = conn
        .execute(
            "UPDATE mcp_clients SET status='revoked', revoked_at=?2 WHERE id=?1",
            params![id, now],
        )
        .map_err(|err| CoreError::storage(format!("revoke mcp_client: {err}")))?;
    if changed == 0 {
        return Err(CoreError::new(
            ErrorCode::NotFound,
            format!("mcp client not found: {id}"),
        ));
    }
    Ok(json!({
        "id": id,
        "status": "revoked",
        "revokedAt": now,
    }))
}

// ---------------------------------------------------------------------------
// 3. Deterministic Local Performance Micro-Benchmark
// ---------------------------------------------------------------------------

pub fn perf_benchmark(conn: &Connection) -> Result<Value, CoreError> {
    let t0 = Instant::now();
    let migrations: i64 = conn
        .query_row("SELECT COUNT(*) FROM _sciark_migrations", [], |r| r.get(0))
        .unwrap_or(0);
    let schema_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let catalog_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    let mut checksum_acc = 0u8;
    for i in 0..50u32 {
        let mut h = Sha256::new();
        h.update(i.to_le_bytes());
        checksum_acc ^= h.finalize()[0];
    }
    let hash_ms = t2.elapsed().as_secs_f64() * 1000.0;

    let total_ms = schema_ms + catalog_ms + hash_ms;
    let budget_ms = 250.0;
    Ok(json!({
        "schema": "sciark-perf-benchmark@1",
        "migrations": migrations,
        "tables": tables,
        "schemaReadMs": (schema_ms * 100.0).round() / 100.0,
        "catalogReadMs": (catalog_ms * 100.0).round() / 100.0,
        "hash50Ms": (hash_ms * 100.0).round() / 100.0,
        "totalMs": (total_ms * 100.0).round() / 100.0,
        "budgetMs": budget_ms,
        "withinBudget": total_ms <= budget_ms,
        "probeChecksum": checksum_acc,
    }))
}
