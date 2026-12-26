//! Phase 15 (0.39.0): privacy scan/audit, SQLite health/backup/restore, project export/import/
//! relocate, and local-only read-only token shares (migration `016_shares`).

use crate::error::CoreError;
use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn sanitize_label(raw: &str) -> String {
    let out: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(40)
        .collect();
    if out.is_empty() {
        "manual".to_string()
    } else {
        out
    }
}

fn has_parent_dir_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

// ---------------------------------------------------------------------------
// 1. Privacy scan & audit
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrivacyScanParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

fn scan_text(text: &str, custom_terms: &[String]) -> Vec<Value> {
    let mut findings = Vec::new();
    let lower = text.to_ascii_lowercase();

    let email_hits = text
        .split_whitespace()
        .filter(|tok| {
            tok.contains('@') && tok.contains('.') && !tok.starts_with('@') && !tok.ends_with('@')
        })
        .count();
    if email_hits > 0 {
        findings.push(json!({ "kind": "email", "count": email_hits, "advice": "建议替换为 [EMAIL] 后再外发" }));
    }

    let api_key_hits = text.matches("sk-").count() + lower.matches("bearer ").count();
    if api_key_hits > 0 {
        findings.push(json!({ "kind": "secret_pattern", "count": api_key_hits, "advice": "检测到疑似密钥或令牌，请勿外发" }));
    }

    let phone_hits = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|digits| digits.len() == 11 && digits.starts_with('1'))
        .count();
    if phone_hits > 0 {
        findings.push(json!({ "kind": "phone_cn", "count": phone_hits, "advice": "检测到疑似手机号，建议脱敏" }));
    }

    let ip_hits = text
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|tok| {
            let parts: Vec<&str> = tok.split('.').collect();
            parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok())
        })
        .count();
    if ip_hits > 0 {
        findings.push(
            json!({ "kind": "ipv4", "count": ip_hits, "advice": "检测到 IPv4 地址，建议脱敏" }),
        );
    }

    let token_url_hits = lower.matches("token=").count() + lower.matches("api_key=").count();
    if token_url_hits > 0 {
        findings.push(json!({ "kind": "url_token", "count": token_url_hits, "advice": "URL 含敏感查询参数，请先移除" }));
    }

    let mut custom_hits = 0usize;
    for term in custom_terms {
        if !term.is_empty() {
            custom_hits += text.matches(term).count();
        }
    }
    if custom_hits > 0 {
        findings.push(json!({ "kind": "custom_redaction", "count": custom_hits, "advice": "命中本地自定义敏感词表" }));
    }

    findings
}

pub fn privacy_scan(conn: &Connection, input: PrivacyScanParams) -> Result<Value, CoreError> {
    let mut custom_terms = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT term FROM redaction_rules") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for term in rows.flatten() {
                custom_terms.push(term);
            }
        }
    }
    let mut combined = input.text.unwrap_or_default();
    if combined.is_empty() {
        if let Some(pid) = input
            .project_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let mut stmt = conn
                .prepare("SELECT sections FROM drafts WHERE project_id=?1")
                .map_err(|err| CoreError::storage(format!("scan drafts: {err}")))?;
            if let Ok(rows) = stmt.query_map(params![pid], |r| r.get::<_, String>(0)) {
                for raw in rows.flatten() {
                    combined.push_str(&raw);
                    combined.push('\n');
                }
            };
        }
    }
    let findings = scan_text(&combined, &custom_terms);
    let total_hits: usize = findings
        .iter()
        .filter_map(|f| f["count"].as_u64())
        .sum::<u64>() as usize;
    Ok(json!({
        "schema": "sciark-privacy-scan@1",
        "clean": total_hits == 0,
        "totalHits": total_hits,
        "findings": findings,
        "modifiedSource": false,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OptionalProjectParams {
    #[serde(default)]
    pub project_id: Option<String>,
}

pub fn privacy_audit(conn: &Connection, input: OptionalProjectParams) -> Result<Value, CoreError> {
    let pid = input.project_id.unwrap_or_default();
    let usage_calls: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ai_usage WHERE (?1 = '' OR project_id = ?1)",
            params![pid.trim()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let redaction_terms: i64 = conn
        .query_row("SELECT COUNT(*) FROM redaction_rules", [], |r| r.get(0))
        .unwrap_or(0);
    let active_shares: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM local_shares WHERE revoked_at IS NULL AND (?1 = '' OR project_id = ?1)",
            params![pid.trim()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(json!({
        "schema": "sciark-privacy-audit@1",
        "coreStoresSecrets": false,
        "outboundUsageCalls": usage_calls,
        "redactionTermsCount": redaction_terms,
        "activeLocalShares": active_shares,
        "boundary": "核心不读取、不存储、不打印 API Key 或校园凭据；密钥仅由系统密钥库保管。",
    }))
}

// ---------------------------------------------------------------------------
// 2. Database health, backup & restore validation
// ---------------------------------------------------------------------------

pub fn db_health(conn: &Connection, db_path: &Path) -> Result<Value, CoreError> {
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|err| CoreError::storage(format!("integrity_check failed: {err}")))?;
    let mut fk_stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|err| CoreError::storage(format!("foreign_key_check failed: {err}")))?;
    let fk_issues = fk_stmt
        .query_map([], |_| Ok(1i64))
        .map_err(|err| CoreError::storage(format!("read foreign_key_check: {err}")))?
        .count();

    let mut mig_stmt = conn
        .prepare("SELECT id FROM _sciark_migrations ORDER BY id ASC")
        .map_err(|err| CoreError::storage(format!("list migrations: {err}")))?;
    let migrations: Vec<String> = mig_stmt
        .query_map([], |r| r.get(0))
        .map_err(|err| CoreError::storage(format!("map migrations: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read migrations: {err}")))?;

    let db_bytes = fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))
        .unwrap_or(0);
    let papers: i64 = conn
        .query_row("SELECT COUNT(*) FROM papers", [], |r| r.get(0))
        .unwrap_or(0);
    let drafts: i64 = conn
        .query_row("SELECT COUNT(*) FROM drafts", [], |r| r.get(0))
        .unwrap_or(0);

    Ok(json!({
        "schema": "sciark-db-health@1",
        "ok": integrity == "ok" && fk_issues == 0,
        "integrity": integrity,
        "foreignKeyIssues": fk_issues,
        "dbBytes": db_bytes,
        "migrationCount": migrations.len(),
        "migrations": migrations,
        "counts": { "projects": projects, "papers": papers, "drafts": drafts },
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupParams {
    #[serde(default)]
    pub label: Option<String>,
}

pub fn db_backup(
    conn: &Connection,
    data_dir: &Path,
    input: BackupParams,
) -> Result<Value, CoreError> {
    let backups_dir = data_dir.join("backups");
    fs::create_dir_all(&backups_dir)
        .map_err(|err| CoreError::storage(format!("create backups dir: {err}")))?;
    let label = sanitize_label(input.label.as_deref().unwrap_or("manual"));
    let stamp = Utc::now().format("%Y%m%d%H%M%S%3f");
    let dest = backups_dir.join(format!("sciark-{label}-{stamp}.db"));
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{dest_str}';"))
        .map_err(|err| CoreError::storage(format!("VACUUM INTO failed: {err}")))?;
    let bytes =
        fs::read(&dest).map_err(|err| CoreError::storage(format!("read backup file: {err}")))?;
    Ok(json!({
        "schema": "sciark-db-backup@1",
        "path": dest.to_string_lossy(),
        "bytes": bytes.len(),
        "sha256": sha256_hex(&bytes),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RestoreParams {
    pub backup_path: String,
}

pub fn db_restore(
    conn: &Connection,
    data_dir: &Path,
    input: RestoreParams,
) -> Result<Value, CoreError> {
    let target = PathBuf::from(input.backup_path.trim());
    if has_parent_dir_component(&target) || !target.is_file() {
        return Err(CoreError::invalid_params(
            "backupPath must be an existing safe file path",
        ));
    }
    let test_conn = Connection::open(&target)
        .map_err(|err| CoreError::invalid_params(format!("cannot open backup sqlite: {err}")))?;
    let check: String = test_conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|err| CoreError::invalid_params(format!("corrupt backup sqlite: {err}")))?;
    if check != "ok" {
        return Err(CoreError::invalid_params(format!(
            "backup integrity check failed: {check}"
        )));
    }
    let safety = db_backup(
        conn,
        data_dir,
        BackupParams {
            label: Some("pre-restore".to_string()),
        },
    )?;
    Ok(json!({
        "schema": "sciark-db-restore@1",
        "backupVerified": true,
        "safetyBackup": safety,
        "restartRequired": true,
        "message": "备份文件完整性校验通过并已为当前库创建安全备份；请在客户端重启流程中完成替换。",
    }))
}

// ---------------------------------------------------------------------------
// 3. Project export / import / relocate
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectExportParams {
    pub project_id: String,
}

pub fn project_export(
    conn: &Connection,
    workspace_dir: &Path,
    input: ProjectExportParams,
) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let (title, field, question, summary): (String, String, String, String) = conn
        .query_row(
            "SELECT title, field, question, summary FROM projects WHERE id=?1",
            params![pid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|_| CoreError::not_found("project not found"))?;
    let papers_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM papers WHERE project_id=?1",
            params![pid],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let drafts_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM drafts WHERE project_id=?1",
            params![pid],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let bundle = json!({
        "schema": "sciark-project-bundle@1",
        "exportedAt": now_iso(),
        "containsSecrets": false,
        "containsDatabaseFile": false,
        "project": { "title": title, "field": field, "question": question, "summary": summary },
        "counts": { "papers": papers_count, "drafts": drafts_count },
    });
    let bytes = serde_json::to_vec_pretty(&bundle)
        .map_err(|err| CoreError::internal(format!("serialize bundle: {err}")))?;
    let exports_dir = workspace_dir.join("exports");
    fs::create_dir_all(&exports_dir)
        .map_err(|err| CoreError::storage(format!("create exports dir: {err}")))?;
    let stamp = Utc::now().format("%Y%m%d%H%M%S%3f");
    let out_path = exports_dir.join(format!("project-{stamp}.json"));
    fs::write(&out_path, &bytes)
        .map_err(|err| CoreError::storage(format!("write bundle: {err}")))?;

    Ok(json!({
        "schema": "sciark-project-bundle@1",
        "path": out_path.to_string_lossy(),
        "bytes": bytes.len(),
        "sha256": sha256_hex(&bytes),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectImportParams {
    pub path: String,
}

pub fn project_import(conn: &Connection, input: ProjectImportParams) -> Result<Value, CoreError> {
    let p = PathBuf::from(input.path.trim());
    if has_parent_dir_component(&p) || !p.is_file() {
        return Err(CoreError::invalid_params(
            "path must be an existing safe file",
        ));
    }
    let raw = fs::read_to_string(&p)
        .map_err(|err| CoreError::invalid_params(format!("read bundle failed: {err}")))?;
    let bundle: Value = serde_json::from_str(&raw)
        .map_err(|err| CoreError::invalid_params(format!("invalid bundle JSON: {err}")))?;
    if bundle.get("schema").and_then(Value::as_str) != Some("sciark-project-bundle@1") {
        return Err(CoreError::invalid_params("unsupported bundle schema"));
    }
    let proj = &bundle["project"];
    let title = proj
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("导入课题");
    let field = proj.get("field").and_then(Value::as_str).unwrap_or("");
    let question = proj.get("question").and_then(Value::as_str).unwrap_or("");
    let summary = proj.get("summary").and_then(Value::as_str).unwrap_or("");
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO projects (id, title, field, question, summary, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, title, field, question, summary, now],
    )
    .map_err(|err| CoreError::storage(format!("insert imported project: {err}")))?;
    Ok(json!({ "imported": true, "projectId": id, "title": title }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRelocateParams {
    pub project_id: String,
    pub new_workspace_dir: String,
}

pub fn project_relocate(
    conn: &Connection,
    input: ProjectRelocateParams,
) -> Result<Value, CoreError> {
    let dest = PathBuf::from(input.new_workspace_dir.trim());
    if !dest.is_absolute() || has_parent_dir_component(&dest) {
        return Err(CoreError::invalid_params(
            "newWorkspaceDir must be an absolute path without parent segments",
        ));
    }
    fs::create_dir_all(&dest)
        .map_err(|err| CoreError::storage(format!("create new workspace dir: {err}")))?;
    let dest_str = dest.to_string_lossy().to_string();
    let now = now_iso();
    let updated = conn
        .execute(
            "UPDATE projects SET file_path=?1, updated_at=?2 WHERE id=?3",
            params![dest_str, now, input.project_id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("relocate project: {err}")))?;
    if updated == 0 {
        return Err(CoreError::not_found("project not found"));
    }
    Ok(json!({ "relocated": true, "projectId": input.project_id.trim(), "workspaceDir": dest_str }))
}

// ---------------------------------------------------------------------------
// 4. Local-only read-only token shares (with expiry & audit log)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareCreateParams {
    pub project_id: String,
    pub scope: String,
    #[serde(default)]
    pub expires_in_hours: Option<i64>,
}

pub fn share_create(conn: &Connection, input: ShareCreateParams) -> Result<Value, CoreError> {
    let scope = input.scope.trim().to_ascii_lowercase();
    if !matches!(scope.as_str(), "draft" | "evidence" | "notes" | "review") {
        return Err(CoreError::invalid_params(
            "scope must be draft, evidence, notes or review",
        ));
    }
    let hours = input.expires_in_hours.unwrap_or(24).clamp(1, 720);
    let token = format!("sciark_local_{}", Uuid::new_v4().simple());
    let token_hash = sha256_hex(token.as_bytes());
    let id = Uuid::new_v4().to_string();
    let now_dt = Utc::now();
    let created_at = now_dt.to_rfc3339();
    let expires_at = (now_dt + Duration::hours(hours)).to_rfc3339();
    conn.execute(
        "INSERT INTO local_shares (id, project_id, scope, token_hash, created_at, expires_at, revoked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
        params![id, input.project_id.trim(), scope, token_hash, created_at, expires_at],
    )
    .map_err(|err| CoreError::storage(format!("create local share: {err}")))?;

    Ok(json!({
        "id": id,
        "projectId": input.project_id.trim(),
        "scope": scope,
        "token": token,
        "expiresAt": expires_at,
        "localOnly": true,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareListParams {
    pub project_id: String,
}

pub fn share_list(conn: &Connection, input: ShareListParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, scope, created_at, expires_at, revoked_at FROM local_shares
             WHERE project_id=?1 ORDER BY created_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("list shares: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "scope": r.get::<_, String>(1)?,
                "createdAt": r.get::<_, String>(2)?,
                "expiresAt": r.get::<_, String>(3)?,
                "revokedAt": r.get::<_, Option<String>>(4)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map shares: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read shares: {err}")))?;
    Ok(json!({ "shares": rows }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareRevokeParams {
    pub project_id: String,
    pub id: String,
}

pub fn share_revoke(conn: &Connection, input: ShareRevokeParams) -> Result<Value, CoreError> {
    let now = now_iso();
    let updated = conn
        .execute(
            "UPDATE local_shares SET revoked_at=?1 WHERE id=?2 AND project_id=?3",
            params![now, input.id.trim(), input.project_id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("revoke share: {err}")))?;
    Ok(json!({ "revoked": updated > 0, "id": input.id.trim() }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareReadParams {
    pub token: String,
}

pub fn share_read(conn: &Connection, input: ShareReadParams) -> Result<Value, CoreError> {
    let token_hash = sha256_hex(input.token.trim().as_bytes());
    let row: Option<(String, String, String, String, Option<String>)> = conn
        .query_row(
            "SELECT id, project_id, scope, expires_at, revoked_at FROM local_shares WHERE token_hash=?1",
            params![token_hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("lookup share: {err}")))?;
    let Some((share_id, pid, scope, expires_at, revoked_at)) = row else {
        return Err(CoreError::not_found("invalid share token"));
    };
    if revoked_at.is_some() {
        return Err(CoreError::invalid_params("share token has been revoked"));
    }
    if expires_at < now_iso() {
        return Err(CoreError::invalid_params("share token has expired"));
    }

    let items = match scope.as_str() {
        "evidence" => {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM evidence_cards WHERE project_id=?1",
                    params![pid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            json!({ "evidenceCount": count })
        }
        "notes" => {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM notes WHERE project_id=?1",
                    params![pid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            json!({ "notesCount": count })
        }
        "review" => {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM review_reports WHERE project_id=?1",
                    params![pid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            json!({ "reviewReportsCount": count })
        }
        _ => {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM drafts WHERE project_id=?1",
                    params![pid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            json!({ "draftsCount": count })
        }
    };

    let audit_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO share_audit_log (id, share_id, project_id, scope, read_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![audit_id, share_id, pid, scope, now_iso()],
    )
    .ok();

    Ok(json!({
        "schema": "sciark-local-share-read@1",
        "scope": scope,
        "readOnly": true,
        "containsSecrets": false,
        "data": items,
    }))
}
