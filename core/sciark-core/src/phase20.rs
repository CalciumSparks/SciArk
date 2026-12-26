//! Phase 20 (0.44.0): zero-knowledge E2EE sync delta ledger (migration `019_sync_ledger`)
//! and live artifact data grounding (migration `020_data_bindings`).
//!
//! Encryption keys live strictly in client OS keystores (DPAPI / Android Keystore); the core
//! handles deterministic logical-clock deltas, SHA-256 integrity checks, conflict preservation
//! (never silent Last-Write-Wins overwrite), and upstream data hash monitoring.

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn has_parent_dir(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

// ---------------------------------------------------------------------------
// 1. E2EE Sync Delta Ledger (conflict-preserving)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOp {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub hlc: i64,
    pub payload_hash: String,
    pub ciphertext_b64: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportDeltaParams {
    pub project_id: String,
    #[serde(default)]
    pub since_hlc: Option<i64>,
}

pub fn export_delta(conn: &Connection, input: ExportDeltaParams) -> Result<Value, CoreError> {
    let since = input.since_hlc.unwrap_or(0);
    let mut stmt = conn
        .prepare(
            "SELECT id, entity_type, entity_id, hlc, payload_hash, ciphertext_b64
             FROM sync_oplog WHERE project_id=?1 AND hlc > ?2 ORDER BY hlc ASC, id ASC",
        )
        .map_err(|err| CoreError::storage(format!("query sync_oplog: {err}")))?;
    let ops: Vec<SyncOp> = stmt
        .query_map(params![input.project_id.trim(), since], |r| {
            Ok(SyncOp {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                hlc: r.get(3)?,
                payload_hash: r.get(4)?,
                ciphertext_b64: r.get(5)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("map sync_oplog: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read sync_oplog: {err}")))?;
    let digest_bytes = serde_json::to_vec(&ops).unwrap_or_default();
    Ok(json!({
        "schema": "sciark-sync-delta@1",
        "projectId": input.project_id.trim(),
        "sinceHlc": since,
        "count": ops.len(),
        "bundleSha256": sha256_hex(&digest_bytes),
        "ops": ops,
        "containsPlaintext": false,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyDeltaParams {
    pub project_id: String,
    pub peer_id: String,
    pub ops: Vec<SyncOp>,
}

pub fn apply_delta(conn: &Connection, input: ApplyDeltaParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let now = now_iso();
    let mut applied = 0usize;
    let mut conflicts = 0usize;

    for op in input.ops {
        let computed = sha256_hex(op.ciphertext_b64.as_bytes());
        if computed != op.payload_hash {
            return Err(CoreError::invalid_params(format!(
                "sync integrity check failed for op {}",
                op.id
            )));
        }
        // Check whether a different payload already exists at the same or newer HLC for this entity.
        let existing: Option<(String, i64)> = conn
            .query_row(
                "SELECT payload_hash, hlc FROM sync_oplog
                 WHERE project_id=?1 AND entity_type=?2 AND entity_id=?3
                 ORDER BY hlc DESC LIMIT 1",
                params![pid, op.entity_type, op.entity_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("check existing op: {err}")))?;

        if let Some((local_hash, local_hlc)) = existing {
            if local_hash != op.payload_hash && local_hlc >= op.hlc {
                let cid = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO sync_conflicts (id, project_id, entity_type, entity_id, local_hash, remote_hash, peer_id, status, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'open', ?8)",
                    params![cid, pid, op.entity_type, op.entity_id, local_hash, op.payload_hash, input.peer_id.trim(), now],
                )
                .map_err(|err| CoreError::storage(format!("record sync conflict: {err}")))?;
                conflicts += 1;
                continue;
            }
        }
        conn.execute(
            "INSERT OR IGNORE INTO sync_oplog (id, project_id, entity_type, entity_id, hlc, payload_hash, ciphertext_b64, peer_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                op.id,
                pid,
                op.entity_type,
                op.entity_id,
                op.hlc,
                op.payload_hash,
                op.ciphertext_b64,
                input.peer_id.trim(),
                now
            ],
        )
        .map_err(|err| CoreError::storage(format!("insert sync op: {err}")))?;
        applied += 1;
    }

    conn.execute(
        "INSERT INTO sync_peers (id, project_id, last_sync_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET last_sync_at=excluded.last_sync_at",
        params![input.peer_id.trim(), pid, now],
    )
    .ok();

    Ok(json!({ "applied": applied, "conflicts": conflicts }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

pub fn list_conflicts(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, entity_type, entity_id, local_hash, remote_hash, peer_id, status, created_at
             FROM sync_conflicts WHERE project_id=?1 ORDER BY created_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("list sync conflicts: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "entityType": r.get::<_, String>(1)?,
                "entityId": r.get::<_, String>(2)?,
                "localHash": r.get::<_, String>(3)?,
                "remoteHash": r.get::<_, String>(4)?,
                "peerId": r.get::<_, String>(5)?,
                "status": r.get::<_, String>(6)?,
                "createdAt": r.get::<_, String>(7)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map sync conflicts: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read sync conflicts: {err}")))?;
    Ok(json!({ "conflicts": rows }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolveConflictParams {
    pub project_id: String,
    pub conflict_id: String,
    pub choice: String,
}

pub fn resolve_conflict(
    conn: &Connection,
    input: ResolveConflictParams,
) -> Result<Value, CoreError> {
    let choice = input.choice.trim().to_ascii_lowercase();
    if !matches!(
        choice.as_str(),
        "keep_local" | "accept_remote" | "keep_both"
    ) {
        return Err(CoreError::invalid_params(
            "choice must be keep_local, accept_remote or keep_both",
        ));
    }
    let updated = conn
        .execute(
            "UPDATE sync_conflicts SET status=?1 WHERE id=?2 AND project_id=?3",
            params![
                format!("resolved:{choice}"),
                input.conflict_id.trim(),
                input.project_id.trim()
            ],
        )
        .map_err(|err| CoreError::storage(format!("resolve sync conflict: {err}")))?;
    if updated == 0 {
        return Err(CoreError::not_found("sync conflict not found"));
    }
    Ok(json!({ "resolved": true, "conflictId": input.conflict_id.trim(), "choice": choice }))
}

// ---------------------------------------------------------------------------
// 2. Live Artifact Data Grounding (CSV / JSON / Marimo / Quarto hash watch)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataBindParams {
    pub project_id: String,
    pub target_anchor: String,
    pub artifact_path: String,
    #[serde(default)]
    pub artifact_kind: Option<String>,
    #[serde(default)]
    pub bound_value: Option<String>,
}

pub fn data_bind(conn: &Connection, input: DataBindParams) -> Result<Value, CoreError> {
    let path = Path::new(input.artifact_path.trim());
    if has_parent_dir(path) || !path.is_file() {
        return Err(CoreError::invalid_params(
            "artifactPath must be an existing safe file path",
        ));
    }
    let bytes = fs::read(path)
        .map_err(|err| CoreError::invalid_params(format!("cannot read artifact: {err}")))?;
    let hash = sha256_hex(&bytes);
    let kind = input
        .artifact_kind
        .unwrap_or_else(|| "csv".to_string())
        .trim()
        .to_ascii_lowercase();
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO data_bindings (id, project_id, target_anchor, artifact_path, artifact_kind, bound_hash, bound_value, status, created_at, checked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'fresh', ?8, ?8)",
        params![
            id,
            input.project_id.trim(),
            input.target_anchor.trim(),
            input.artifact_path.trim(),
            kind,
            hash,
            input.bound_value.unwrap_or_default(),
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("insert data binding: {err}")))?;
    Ok(json!({
        "id": id,
        "targetAnchor": input.target_anchor.trim(),
        "boundHash": hash,
        "status": "fresh",
    }))
}

pub fn data_list(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, target_anchor, artifact_path, artifact_kind, bound_hash, bound_value, status, checked_at
             FROM data_bindings WHERE project_id=?1 ORDER BY created_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("list data bindings: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "targetAnchor": r.get::<_, String>(1)?,
                "artifactPath": r.get::<_, String>(2)?,
                "artifactKind": r.get::<_, String>(3)?,
                "boundHash": r.get::<_, String>(4)?,
                "boundValue": r.get::<_, String>(5)?,
                "status": r.get::<_, String>(6)?,
                "checkedAt": r.get::<_, String>(7)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map data bindings: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read data bindings: {err}")))?;
    Ok(json!({ "bindings": rows }))
}

pub fn data_check(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, target_anchor, artifact_path, bound_hash FROM data_bindings WHERE project_id=?1",
        )
        .map_err(|err| CoreError::storage(format!("query data bindings: {err}")))?;
    let rows: Vec<(String, String, String, String)> = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(|err| CoreError::storage(format!("map check bindings: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read check bindings: {err}")))?;

    let now = now_iso();
    let mut stale = 0usize;
    let mut fresh = 0usize;
    let mut details = Vec::new();
    for (id, anchor, path_str, old_hash) in rows {
        let p = Path::new(&path_str);
        let status = match fs::read(p) {
            Ok(bytes) if sha256_hex(&bytes) == old_hash => {
                fresh += 1;
                "fresh"
            }
            Ok(_) => {
                stale += 1;
                "stale"
            }
            Err(_) => {
                stale += 1;
                "missing"
            }
        };
        conn.execute(
            "UPDATE data_bindings SET status=?1, checked_at=?2 WHERE id=?3",
            params![status, now, id],
        )
        .ok();
        details.push(json!({ "id": id, "targetAnchor": anchor, "status": status }));
    }
    Ok(json!({ "fresh": fresh, "stale": stale, "items": details }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileParams {
    pub project_id: String,
    pub binding_id: String,
    #[serde(default)]
    pub new_value: Option<String>,
}

pub fn data_reconcile(conn: &Connection, input: ReconcileParams) -> Result<Value, CoreError> {
    let path_str: String = conn
        .query_row(
            "SELECT artifact_path FROM data_bindings WHERE id=?1 AND project_id=?2",
            params![input.binding_id.trim(), input.project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("data binding not found"))?;
    let bytes = fs::read(Path::new(&path_str))
        .map_err(|err| CoreError::invalid_params(format!("cannot read artifact: {err}")))?;
    let new_hash = sha256_hex(&bytes);
    let now = now_iso();
    conn.execute(
        "UPDATE data_bindings SET bound_hash=?1, bound_value=COALESCE(?2, bound_value), status='fresh', checked_at=?3 WHERE id=?4",
        params![new_hash, input.new_value, now, input.binding_id.trim()],
    )
    .map_err(|err| CoreError::storage(format!("reconcile binding: {err}")))?;
    Ok(
        json!({ "reconciled": true, "bindingId": input.binding_id.trim(), "newHash": new_hash, "status": "fresh" }),
    )
}
