//! LAN collaboration records for `lan.*` (M4.3).
//!
//! The core owns the durable **non-secret** half of LAN collaboration: the local device
//! identity, the account label, invite hashes, grants and the audit trail. Discovery,
//! pairing transport, HMAC-signed reads and the pairing secrets live in each client;
//! nothing in this module ever sees a plaintext invite code after `lan.createInvite`
//! returns it, a pairing secret or an HMAC key.
//!
//! Invite codes are stored as SHA-256 hex only and compared in constant time, so a
//! database copy cannot be replayed without the code that was shown once. The five
//! tables are additive and created lazily by the write paths, matching `jobs.*` and
//! `papers.annotations`.

use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use sha2::{Digest, Sha256};

use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// Device name used when `lan.identity` creates the row on first call.
pub const DEFAULT_DEVICE_NAME: &str = "SciArk";
/// `name` cap in characters (`lan.saveIdentity`, peer and host names).
pub const MAX_NAME_CHARS: usize = 60;
/// `email` cap in characters.
pub const MAX_EMAIL_CHARS: usize = 200;
/// `displayName` cap in characters.
pub const MAX_DISPLAY_NAME_CHARS: usize = 60;
/// `projectTitle` cap used by `lan.importGrant`.
pub const MAX_PROJECT_TITLE_CHARS: usize = 200;
/// Invite codes are exactly eight characters.
pub const INVITE_CODE_LEN: usize = 8;
/// Unambiguous invite alphabet: no `I`, `O`, `0` or `1`.
pub const INVITE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// `ttlMinutes` used when `lan.createInvite` omits it.
pub const DEFAULT_INVITE_TTL_MINUTES: i64 = 10;
/// Smallest accepted `ttlMinutes`.
pub const MIN_INVITE_TTL_MINUTES: i64 = 5;
/// Largest accepted `ttlMinutes` (24 h).
pub const MAX_INVITE_TTL_MINUTES: i64 = 1440;
/// `lan.audit` page size when the client omits `limit`.
pub const DEFAULT_AUDIT_LIMIT: i64 = 50;
/// Smallest accepted `lan.audit` `limit`.
pub const MIN_AUDIT_LIMIT: i64 = 1;
/// Largest accepted `lan.audit` `limit`.
pub const MAX_AUDIT_LIMIT: i64 = 200;
/// Cap for identifiers carried by `lan.*` params.
pub const MAX_ID_CHARS: usize = 120;

/// The single owner role of the contract.
pub const ROLE_OWNER: &str = "owner";
/// The collaborator role issued by an invite.
pub const ROLE_PARTICIPANT: &str = "participant";

/// `invite.created` audit event.
pub const EVENT_INVITE_CREATED: &str = "invite.created";
/// `invite.redeemed` audit event.
pub const EVENT_INVITE_REDEEMED: &str = "invite.redeemed";
/// `grant.imported` audit event.
pub const EVENT_GRANT_IMPORTED: &str = "grant.imported";
/// `grant.revoked` audit event.
pub const EVENT_GRANT_REVOKED: &str = "grant.revoked";
/// `ownership.transferred` audit event.
pub const EVENT_OWNERSHIP_TRANSFERRED: &str = "ownership.transferred";
/// Every contract audit event, used to reject a corrupt stored row.
pub const EVENT_NAMES: [&str; 5] = [
    EVENT_INVITE_CREATED,
    EVENT_INVITE_REDEEMED,
    EVENT_GRANT_IMPORTED,
    EVENT_GRANT_REVOKED,
    EVENT_OWNERSHIP_TRANSFERRED,
];

const CREATE_LAN_IDENTITY_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS lan_identity (\n\
    device_id TEXT PRIMARY KEY NOT NULL,\n\
    name TEXT NOT NULL,\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL\n\
);";

const CREATE_LAN_ACCOUNT_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS lan_account (\n\
    email TEXT NOT NULL,\n\
    display_name TEXT,\n\
    updated_at TEXT NOT NULL\n\
);";

const CREATE_LAN_INVITES_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS lan_invites (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    role TEXT NOT NULL,\n\
    code_hash TEXT NOT NULL,\n\
    created_at TEXT NOT NULL,\n\
    expires_at TEXT NOT NULL,\n\
    used_at TEXT\n\
);";

const CREATE_LAN_GRANTS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS lan_grants (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    project_title TEXT NOT NULL,\n\
    role TEXT NOT NULL,\n\
    device_id TEXT NOT NULL,\n\
    device_name TEXT NOT NULL,\n\
    account_email TEXT,\n\
    created_at TEXT NOT NULL,\n\
    revoked_at TEXT,\n\
    last_seen_at TEXT\n\
);";

const CREATE_LAN_AUDIT_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS lan_audit (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    at TEXT NOT NULL,\n\
    event TEXT NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    device_id TEXT NOT NULL,\n\
    detail TEXT NOT NULL\n\
);";

const IDENTITY_COLUMNS: &[&str] = &["device_id", "name", "created_at", "updated_at"];
const ACCOUNT_COLUMNS: &[&str] = &["email", "display_name", "updated_at"];
const INVITE_COLUMNS: &[&str] = &[
    "id",
    "project_id",
    "role",
    "code_hash",
    "created_at",
    "expires_at",
    "used_at",
];
const GRANT_COLUMNS: &[&str] = &[
    "id",
    "project_id",
    "project_title",
    "role",
    "device_id",
    "device_name",
    "account_email",
    "created_at",
    "revoked_at",
    "last_seen_at",
];
const AUDIT_COLUMNS: &[&str] = &["id", "at", "event", "project_id", "device_id", "detail"];

const SELECT_GRANT_COLUMNS: &str = "SELECT id, project_id, project_title, role, device_id, \
     device_name, account_email, created_at, revoked_at, last_seen_at FROM lan_grants";
const SELECT_AUDIT_COLUMNS: &str = "SELECT id, at, event, project_id, device_id, detail FROM \
     lan_audit";

/// The local device row returned by `lan.identity` / `lan.saveIdentity`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanDevice {
    pub device_id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

/// The single account label returned by `lan.identity` / `lan.saveAccount`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanAccount {
    pub email: String,
    pub display_name: String,
    pub updated_at: String,
}

/// `lan.identity` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityResult {
    pub device: LanDevice,
    pub account: Option<LanAccount>,
}

/// `lan.saveIdentity` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveIdentityParams {
    #[serde(default)]
    pub name: String,
}

/// `lan.saveIdentity` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveIdentityResult {
    pub device: LanDevice,
}

/// `lan.saveAccount` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAccountParams {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

/// `lan.saveAccount` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAccountResult {
    pub account: LanAccount,
}

/// `lan.clearAccount` result: the account label is always cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearAccountResult {
    pub account: Option<LanAccount>,
}

/// The invite returned once by `lan.createInvite`. `code` is never stored.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanInvite {
    pub invite_id: String,
    pub project_id: String,
    pub role: String,
    pub code: String,
    pub expires_at: String,
}

/// `lan.createInvite` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInviteParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub ttl_minutes: Option<i64>,
}

/// `lan.createInvite` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInviteResult {
    pub invite: LanInvite,
}

/// `peer.account`: either a bare email string or `{ email, displayName }`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(untagged)]
pub enum PeerAccountInput {
    /// `"peer@example.org"`.
    Email(String),
    /// `{ "email": "...", "displayName": "..." }`.
    Label(PeerAccountLabel),
}

/// Object form of [`PeerAccountInput`].
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerAccountLabel {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: String,
}

/// The peer device presented to `lan.redeemInvite`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerDeviceInput {
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub account: Option<PeerAccountInput>,
}

/// `lan.redeemInvite` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedeemInviteParams {
    #[serde(default)]
    pub invite_id: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub peer: Option<PeerDeviceInput>,
}

/// A grant row, exactly as `lan.*` returns it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanGrant {
    pub grant_id: String,
    pub project_id: String,
    pub project_title: String,
    pub role: String,
    pub device_id: String,
    pub device_name: String,
    pub account_email: Option<String>,
    pub created_at: String,
    pub revoked_at: Option<String>,
    pub last_seen_at: Option<String>,
}

/// `lan.redeemInvite` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedeemInviteResult {
    pub grant: LanGrant,
    pub project_id: String,
    pub project_title: String,
}

/// The `grant` member of `lan.importGrant`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedGrantInput {
    #[serde(default)]
    pub grant_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub host_device_id: String,
    #[serde(default)]
    pub host_name: String,
    #[serde(default)]
    pub peer_email: Option<String>,
}

/// `lan.importGrant` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportGrantParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_title: String,
    #[serde(default)]
    pub grant: Option<ImportedGrantInput>,
}

/// `lan.importGrant` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportGrantResult {
    pub grant: LanGrant,
}

/// `lan.grants` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantsParams {
    #[serde(default)]
    pub project_id: Option<String>,
}

/// `lan.grants` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantsResult {
    pub grants: Vec<LanGrant>,
}

/// `lan.revokeGrant` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeGrantParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub grant_id: String,
}

/// `lan.revokeGrant` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeGrantResult {
    pub grant: LanGrant,
}

/// `lan.transferOwnership` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferOwnershipParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub to_grant_id: String,
    #[serde(default)]
    pub actor_device_id: String,
}

/// `lan.transferOwnership` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferOwnershipResult {
    pub owner_grant_id: String,
    pub previous_owner_grant_id: String,
}

/// `lan.audit` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// One audit row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanAuditEvent {
    pub event_id: String,
    pub at: String,
    pub event: String,
    pub project_id: String,
    pub device_id: String,
    pub detail: String,
}

/// `lan.audit` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditResult {
    pub events: Vec<LanAuditEvent>,
}

/// A validated `lan.saveAccount` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAccount {
    pub email: String,
    pub display_name: String,
}

/// A validated `lan.createInvite` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedInvite {
    pub project_id: String,
    pub role: String,
    pub ttl_minutes: i64,
}

/// A validated peer device for `lan.redeemInvite`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPeer {
    pub device_id: String,
    pub name: String,
    pub account_email: Option<String>,
}

/// A validated `lan.redeemInvite` input. The code is hashed during validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRedeem {
    pub invite_id: String,
    pub code_hash: String,
    pub peer: ValidatedPeer,
}

/// A validated `grant` member of `lan.importGrant`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedImportedGrant {
    pub grant_id: String,
    pub role: String,
    pub host_device_id: String,
    pub host_name: String,
    pub peer_email: Option<String>,
}

/// A validated `lan.importGrant` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedImport {
    pub project_id: String,
    pub project_title: String,
    pub grant: ValidatedImportedGrant,
}

/// A validated `lan.transferOwnership` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedTransfer {
    pub project_id: String,
    pub to_grant_id: String,
    pub actor_device_id: String,
}

/// A validated `lan.audit` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAudit {
    pub project_id: Option<String>,
    pub limit: i64,
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Validate `lan.saveIdentity`; returns the trimmed name.
pub fn validate_save_identity(params: SaveIdentityParams) -> Result<String, CoreError> {
    validate_name(&params.name, "name")
}

/// Validate `lan.saveAccount`.
pub fn validate_save_account(params: SaveAccountParams) -> Result<ValidatedAccount, CoreError> {
    let email = validate_email(&params.email, "email")?;
    let display_name = validate_display_name(params.display_name.as_deref(), "displayName")?;
    Ok(ValidatedAccount {
        email,
        display_name,
    })
}

/// Validate `lan.createInvite`.
pub fn validate_create_invite(params: CreateInviteParams) -> Result<ValidatedInvite, CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let role = params.role.trim().to_ascii_lowercase();
    if role != ROLE_PARTICIPANT {
        return Err(CoreError::invalid_params(
            "params.role must be \"participant\": one owner only",
        ));
    }
    let ttl_minutes = params.ttl_minutes.unwrap_or(DEFAULT_INVITE_TTL_MINUTES);
    if !(MIN_INVITE_TTL_MINUTES..=MAX_INVITE_TTL_MINUTES).contains(&ttl_minutes) {
        return Err(CoreError::invalid_params(format!(
            "params.ttlMinutes must be an integer between {MIN_INVITE_TTL_MINUTES} and \
             {MAX_INVITE_TTL_MINUTES}"
        )));
    }
    Ok(ValidatedInvite {
        project_id,
        role,
        ttl_minutes,
    })
}

/// Validate `lan.redeemInvite` and hash the code before it reaches the database.
pub fn validate_redeem_invite(params: RedeemInviteParams) -> Result<ValidatedRedeem, CoreError> {
    let invite_id = validate_id(&params.invite_id, "inviteId")?;
    let code = params.code.trim();
    if code.is_empty() {
        return Err(CoreError::invalid_params(
            "params.code must be a non-empty string",
        ));
    }
    let peer = params
        .peer
        .ok_or_else(|| CoreError::invalid_params("params.peer is required"))?;
    let device_id = validate_id(&peer.device_id, "peer.deviceId")?;
    let name = validate_name(&peer.name, "peer.name")?;
    let account_email = validate_peer_account(peer.account)?;
    Ok(ValidatedRedeem {
        invite_id,
        code_hash: hash_invite_code(code),
        peer: ValidatedPeer {
            device_id,
            name,
            account_email,
        },
    })
}

/// Validate `lan.importGrant`.
pub fn validate_import_grant(params: ImportGrantParams) -> Result<ValidatedImport, CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let project_title = validate_project_title(&params.project_title)?;
    let grant = params
        .grant
        .ok_or_else(|| CoreError::invalid_params("params.grant is required"))?;
    let grant_id = validate_id(&grant.grant_id, "grant.grantId")?;
    let grant_project = grant.project_id.trim();
    if !grant_project.is_empty() && grant_project != project_id {
        return Err(CoreError::invalid_params(
            "params.grant.projectId must match params.projectId",
        ));
    }
    // The contract only issues `participant` grants, but the host's own owner row can
    // only enter the ledger through `importGrant`, so both roles are accepted here.
    let role = grant.role.trim().to_ascii_lowercase();
    if role != ROLE_OWNER && role != ROLE_PARTICIPANT {
        return Err(CoreError::invalid_params(
            "params.grant.role must be participant or owner",
        ));
    }
    let host_device_id = validate_id(&grant.host_device_id, "grant.hostDeviceId")?;
    let host_name = validate_name(&grant.host_name, "grant.hostName")?;
    let peer_email = match grant.peer_email {
        None => None,
        Some(email) => {
            if email.trim().is_empty() {
                None
            } else {
                Some(validate_email(&email, "grant.peerEmail")?)
            }
        }
    };
    Ok(ValidatedImport {
        project_id,
        project_title,
        grant: ValidatedImportedGrant {
            grant_id,
            role,
            host_device_id,
            host_name,
            peer_email,
        },
    })
}

/// Validate `lan.grants`; blank/absent `projectId` means "every project".
pub fn validate_grants(params: GrantsParams) -> Result<Option<String>, CoreError> {
    let Some(project_id) = params.project_id else {
        return Ok(None);
    };
    let project_id = project_id.trim();
    if project_id.is_empty() {
        return Ok(None);
    }
    validate_id(project_id, "projectId").map(Some)
}

/// Validate `lan.revokeGrant`.
pub fn validate_revoke(params: RevokeGrantParams) -> Result<(String, String), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let grant_id = validate_id(&params.grant_id, "grantId")?;
    Ok((project_id, grant_id))
}

/// Validate `lan.transferOwnership`.
pub fn validate_transfer_ownership(
    params: TransferOwnershipParams,
) -> Result<ValidatedTransfer, CoreError> {
    Ok(ValidatedTransfer {
        project_id: crate::drafts::validate_project_id(&params.project_id)?,
        to_grant_id: validate_id(&params.to_grant_id, "toGrantId")?,
        actor_device_id: validate_id(&params.actor_device_id, "actorDeviceId")?,
    })
}

/// Validate `lan.audit`.
pub fn validate_audit(params: AuditParams) -> Result<ValidatedAudit, CoreError> {
    let project_id = match params.project_id {
        Some(value) if !value.trim().is_empty() => Some(validate_id(&value, "projectId")?),
        _ => None,
    };
    let limit = params.limit.unwrap_or(DEFAULT_AUDIT_LIMIT);
    if !(MIN_AUDIT_LIMIT..=MAX_AUDIT_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "params.limit must be an integer between {MIN_AUDIT_LIMIT} and {MAX_AUDIT_LIMIT}"
        )));
    }
    Ok(ValidatedAudit { project_id, limit })
}

fn validate_name(value: &str, label: &str) -> Result<String, CoreError> {
    let value = value.trim();
    let length = value.chars().count();
    if length == 0 || length > MAX_NAME_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.{label} must be 1..{MAX_NAME_CHARS} characters"
        )));
    }
    Ok(value.to_string())
}

fn validate_display_name(value: Option<&str>, label: &str) -> Result<String, CoreError> {
    let value = value.unwrap_or_default().trim();
    if value.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.{label} must be at most {MAX_DISPLAY_NAME_CHARS} characters"
        )));
    }
    Ok(value.to_string())
}

fn validate_project_title(value: &str) -> Result<String, CoreError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > MAX_PROJECT_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.projectTitle must be 1..{MAX_PROJECT_TITLE_CHARS} characters"
        )));
    }
    Ok(value.to_string())
}

fn validate_id(value: &str, label: &str) -> Result<String, CoreError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > MAX_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.{label} must be 1..{MAX_ID_CHARS} characters"
        )));
    }
    Ok(value.to_string())
}

fn validate_email(value: &str, label: &str) -> Result<String, CoreError> {
    let value = value.trim();
    if value.chars().count() > MAX_EMAIL_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.{label} must be at most {MAX_EMAIL_CHARS} characters"
        )));
    }
    if !email_is_valid(value) {
        return Err(CoreError::invalid_params(format!(
            "params.{label} must be a valid email address"
        )));
    }
    Ok(value.to_string())
}

fn validate_peer_account(account: Option<PeerAccountInput>) -> Result<Option<String>, CoreError> {
    match account {
        None => Ok(None),
        Some(PeerAccountInput::Email(email)) => Ok(Some(validate_email(&email, "peer.account")?)),
        Some(PeerAccountInput::Label(label)) => {
            if label.email.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(validate_email(&label.email, "peer.account.email")?))
            }
        }
    }
}

/// `^[^@\s]+@[^@\s]+\.[^@\s]+$`, expressed without a regex dependency.
fn email_is_valid(value: &str) -> bool {
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.contains('@') {
        return false;
    }
    match domain.rfind('.') {
        Some(index) => index > 0 && index + 1 < domain.len(),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Schema
// ---------------------------------------------------------------------------

/// Create the five LAN tables and their indexes. Idempotent; called by every write path.
pub fn ensure_lan_schema(conn: &Connection) -> Result<(), CoreError> {
    for (table, ddl) in [
        ("lan_identity", CREATE_LAN_IDENTITY_TABLE),
        ("lan_account", CREATE_LAN_ACCOUNT_TABLE),
        ("lan_invites", CREATE_LAN_INVITES_TABLE),
        ("lan_grants", CREATE_LAN_GRANTS_TABLE),
        ("lan_audit", CREATE_LAN_AUDIT_TABLE),
    ] {
        conn.execute_batch(ddl)
            .map_err(|err| CoreError::storage(format!("cannot create {table}: {err}")))?;
    }
    existing_columns(conn, "lan_identity", IDENTITY_COLUMNS)?;
    existing_columns(conn, "lan_account", ACCOUNT_COLUMNS)?;
    existing_columns(conn, "lan_invites", INVITE_COLUMNS)?;
    existing_columns(conn, "lan_grants", GRANT_COLUMNS)?;
    existing_columns(conn, "lan_audit", AUDIT_COLUMNS)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_lan_invites_project \
         ON lan_invites(project_id, created_at DESC);\n\
         CREATE INDEX IF NOT EXISTS idx_sciark_lan_grants_project \
         ON lan_grants(project_id, created_at DESC);\n\
         CREATE INDEX IF NOT EXISTS idx_sciark_lan_audit_project \
         ON lan_audit(project_id, at DESC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index LAN tables: {err}")))?;
    Ok(())
}

/// `Some(columns)` when the table exists with every required column; `None` when the
/// table is absent (a profile that never used LAN collaboration).
fn existing_columns(
    conn: &Connection,
    table: &str,
    required: &[&str],
) -> Result<Option<Vec<String>>, CoreError> {
    let columns = table_columns(conn, table)?;
    if columns.is_empty() {
        return Ok(None);
    }
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing {table} table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    Ok(Some(columns))
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

/// `lan.identity`: create the device row on first call, then read it plus the account.
pub fn identity(conn: &Connection) -> Result<IdentityResult, CoreError> {
    ensure_lan_schema(conn)?;
    let device = ensure_local_device(conn)?;
    let account = load_account(conn)?;
    Ok(IdentityResult { device, account })
}

/// `lan.saveIdentity`: rename the local device.
pub fn save_identity(conn: &Connection, name: &str) -> Result<SaveIdentityResult, CoreError> {
    ensure_lan_schema(conn)?;
    let current = ensure_local_device(conn)?;
    conn.execute(
        "UPDATE lan_identity SET name = ?1, updated_at = ?2 WHERE device_id = ?3",
        params![name, now_iso8601(), current.device_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot update LAN identity: {err}")))?;
    let device = load_local_device(conn)?.ok_or_else(|| {
        CoreError::internal("LAN identity was written but could not be read back".to_string())
    })?;
    Ok(SaveIdentityResult { device })
}

/// `lan.saveAccount`: replace the single account label.
pub fn save_account(
    conn: &Connection,
    account: &ValidatedAccount,
) -> Result<SaveAccountResult, CoreError> {
    ensure_lan_schema(conn)?;
    let updated_at = now_iso8601();
    let tx = begin(conn)?;
    tx.execute("DELETE FROM lan_account", [])
        .map_err(|err| CoreError::storage(format!("cannot replace LAN account: {err}")))?;
    tx.execute(
        "INSERT INTO lan_account (email, display_name, updated_at) VALUES (?1, ?2, ?3)",
        params![account.email, account.display_name, updated_at],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert LAN account: {err}")))?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit LAN account: {err}")))?;
    Ok(SaveAccountResult {
        account: LanAccount {
            email: account.email.clone(),
            display_name: account.display_name.clone(),
            updated_at,
        },
    })
}

/// `lan.clearAccount`: drop the account label (idempotent).
pub fn clear_account(conn: &Connection) -> Result<ClearAccountResult, CoreError> {
    ensure_lan_schema(conn)?;
    conn.execute("DELETE FROM lan_account", [])
        .map_err(|err| CoreError::storage(format!("cannot clear LAN account: {err}")))?;
    Ok(ClearAccountResult { account: None })
}

/// `lan.createInvite`: mint a code, store only its SHA-256 hex and audit the creation.
pub fn create_invite(
    conn: &Connection,
    invite: &ValidatedInvite,
) -> Result<CreateInviteResult, CoreError> {
    ensure_lan_schema(conn)?;
    let device = ensure_local_device(conn)?;
    let now = chrono::Utc::now();
    let created_at = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let expires_at = (now + chrono::Duration::minutes(invite.ttl_minutes))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let code = generate_invite_code();
    let invite_id = uuid::Uuid::new_v4().to_string();
    let code_hash = hash_invite_code(&code);

    let tx = begin(conn)?;
    tx.execute(
        "INSERT INTO lan_invites \
         (id, project_id, role, code_hash, created_at, expires_at, used_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
        params![
            invite_id,
            invite.project_id,
            invite.role,
            code_hash,
            created_at,
            expires_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert LAN invite: {err}")))?;
    record_audit(
        &tx,
        EVENT_INVITE_CREATED,
        &invite.project_id,
        &device.device_id,
        &format!("invite {invite_id} created with role {}", invite.role),
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit LAN invite: {err}")))?;

    Ok(CreateInviteResult {
        invite: LanInvite {
            invite_id,
            project_id: invite.project_id.clone(),
            role: invite.role.clone(),
            code,
            expires_at,
        },
    })
}

/// `lan.redeemInvite`: constant-time code check, then mark used and create the grant.
pub fn redeem_invite(
    conn: &Connection,
    redemption: &ValidatedRedeem,
) -> Result<RedeemInviteResult, CoreError> {
    ensure_lan_schema(conn)?;
    let Some(invite) = read_invite(conn, &redemption.invite_id)? else {
        return Err(CoreError::not_found(format!(
            "invite not found: {}",
            redemption.invite_id
        )));
    };
    if invite_expired(&invite)? {
        return Err(CoreError::invalid_params("invite code expired"));
    }
    if !constant_time_eq(&invite.code_hash, &redemption.code_hash) {
        return Err(CoreError::invalid_params("invite code does not match"));
    }
    if invite.used_at.is_some() {
        return Err(CoreError::invalid_params("invite code already used"));
    }
    let Some(project_title) = read_project_title(conn, &invite.project_id)? else {
        return Err(CoreError::not_found(format!(
            "project not found in the native database: {}",
            invite.project_id
        )));
    };

    let grant_id = uuid::Uuid::new_v4().to_string();
    let created_at = now_iso8601();
    let tx = begin(conn)?;
    let marked = tx
        .execute(
            "UPDATE lan_invites SET used_at = ?1 WHERE id = ?2 AND used_at IS NULL",
            params![created_at, invite.id],
        )
        .map_err(|err| CoreError::storage(format!("cannot mark LAN invite used: {err}")))?;
    if marked == 0 {
        // A concurrent redemption won the race between the read and the update.
        return Err(CoreError::invalid_params("invite code already used"));
    }
    tx.execute(
        "INSERT INTO lan_grants \
         (id, project_id, project_title, role, device_id, device_name, account_email, \
          created_at, revoked_at, last_seen_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL)",
        params![
            grant_id,
            invite.project_id,
            project_title,
            ROLE_PARTICIPANT,
            redemption.peer.device_id,
            redemption.peer.name,
            redemption.peer.account_email.as_deref(),
            created_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert LAN grant: {err}")))?;
    record_audit(
        &tx,
        EVENT_INVITE_REDEEMED,
        &invite.project_id,
        &redemption.peer.device_id,
        &format!(
            "invite {} redeemed by device {}",
            invite.id, redemption.peer.device_id
        ),
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit LAN redemption: {err}")))?;

    Ok(RedeemInviteResult {
        grant: LanGrant {
            grant_id,
            project_id: invite.project_id.clone(),
            project_title: project_title.clone(),
            role: ROLE_PARTICIPANT.to_string(),
            device_id: redemption.peer.device_id.clone(),
            device_name: redemption.peer.name.clone(),
            account_email: redemption.peer.account_email.clone(),
            created_at,
            revoked_at: None,
            last_seen_at: None,
        },
        project_id: invite.project_id,
        project_title,
    })
}

/// `lan.importGrant`: insert or refresh the guest's local copy of a grant.
pub fn import_grant(
    conn: &Connection,
    import: &ValidatedImport,
) -> Result<ImportGrantResult, CoreError> {
    ensure_lan_schema(conn)?;
    let device = ensure_local_device(conn)?;
    let tx = begin(conn)?;
    if read_grant(&tx, &import.grant.grant_id)?.is_some() {
        // Re-import keeps createdAt, revokedAt and lastSeenAt.
        tx.execute(
            "UPDATE lan_grants SET project_id = ?1, project_title = ?2, role = ?3, \
             device_id = ?4, device_name = ?5, account_email = ?6 WHERE id = ?7",
            params![
                import.project_id,
                import.project_title,
                import.grant.role,
                import.grant.host_device_id,
                import.grant.host_name,
                import.grant.peer_email.as_deref(),
                import.grant.grant_id
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot update LAN grant: {err}")))?;
    } else {
        tx.execute(
            "INSERT INTO lan_grants \
             (id, project_id, project_title, role, device_id, device_name, account_email, \
              created_at, revoked_at, last_seen_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL)",
            params![
                import.grant.grant_id,
                import.project_id,
                import.project_title,
                import.grant.role,
                import.grant.host_device_id,
                import.grant.host_name,
                import.grant.peer_email.as_deref(),
                now_iso8601()
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot insert LAN grant: {err}")))?;
    }
    let grant = read_grant(&tx, &import.grant.grant_id)?
        .ok_or_else(|| {
            CoreError::internal("LAN grant was written but could not be read back".to_string())
        })?
        .into_grant()?;
    record_audit(
        &tx,
        EVENT_GRANT_IMPORTED,
        &import.project_id,
        &device.device_id,
        &format!(
            "grant {} imported with role {}",
            import.grant.grant_id, import.grant.role
        ),
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit LAN grant import: {err}")))?;
    Ok(ImportGrantResult { grant })
}

/// `lan.grants`: newest first, optionally scoped to one project.
pub fn list_grants(conn: &Connection, project_id: Option<&str>) -> Result<GrantsResult, CoreError> {
    if existing_columns(conn, "lan_grants", GRANT_COLUMNS)?.is_none() {
        return Ok(GrantsResult::default());
    }
    let mut sql = String::from(SELECT_GRANT_COLUMNS);
    let mut values: Vec<SqlValue> = Vec::new();
    if let Some(project_id) = project_id {
        sql.push_str(" WHERE project_id = ?");
        values.push(SqlValue::Text(project_id.to_string()));
    }
    sql.push_str(" ORDER BY created_at DESC, rowid DESC");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query LAN grants: {err}")))?;
    let rows = stmt
        .query_map(params_from_iter(values), RawGrant::from_row)
        .map_err(|err| CoreError::storage(format!("cannot query LAN grants: {err}")))?;
    let raw = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read LAN grant row: {err}")))?;
    let grants = raw
        .into_iter()
        .map(RawGrant::into_grant)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(GrantsResult { grants })
}

/// `lan.revokeGrant`: stamp `revokedAt` once; a second call is a no-op.
pub fn revoke_grant(
    conn: &Connection,
    project_id: &str,
    grant_id: &str,
) -> Result<RevokeGrantResult, CoreError> {
    ensure_lan_schema(conn)?;
    let Some(mut grant) = read_grant_scoped(conn, project_id, grant_id)? else {
        return Err(CoreError::not_found(format!("grant not found: {grant_id}")));
    };
    if grant.revoked_at.is_none() {
        let device = ensure_local_device(conn)?;
        let revoked_at = now_iso8601();
        let tx = begin(conn)?;
        tx.execute(
            "UPDATE lan_grants SET revoked_at = ?1 WHERE id = ?2 AND project_id = ?3",
            params![revoked_at, grant_id, project_id],
        )
        .map_err(|err| CoreError::storage(format!("cannot revoke LAN grant: {err}")))?;
        record_audit(
            &tx,
            EVENT_GRANT_REVOKED,
            project_id,
            &device.device_id,
            &format!("grant {grant_id} revoked"),
        )?;
        tx.commit()
            .map_err(|err| CoreError::storage(format!("cannot commit LAN revoke: {err}")))?;
        grant.revoked_at = Some(revoked_at);
    }
    Ok(RevokeGrantResult {
        grant: grant.into_grant()?,
    })
}

/// `lan.transferOwnership`: the actor's owner row becomes `participant`, the target
/// becomes the only `owner` row in the project.
pub fn transfer_ownership(
    conn: &Connection,
    transfer: &ValidatedTransfer,
) -> Result<TransferOwnershipResult, CoreError> {
    ensure_lan_schema(conn)?;
    let Some(target) = read_grant_scoped(conn, &transfer.project_id, &transfer.to_grant_id)? else {
        return Err(CoreError::not_found(format!(
            "grant not found: {}",
            transfer.to_grant_id
        )));
    };
    let Some(owner) = find_owner_grant(conn, &transfer.project_id, &transfer.actor_device_id)?
    else {
        return Err(CoreError::invalid_params("actor is not the owner"));
    };
    if target.revoked_at.is_some() {
        return Err(CoreError::invalid_params("target grant is revoked"));
    }
    if owner.id == target.id {
        return Err(CoreError::invalid_params(
            "target grant is already the owner",
        ));
    }
    let device = ensure_local_device(conn)?;
    let tx = begin(conn)?;
    tx.execute(
        "UPDATE lan_grants SET role = ?1 WHERE id = ?2 AND project_id = ?3",
        params![ROLE_OWNER, target.id, transfer.project_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot promote LAN grant: {err}")))?;
    tx.execute(
        "UPDATE lan_grants SET role = ?1 WHERE project_id = ?2 AND role = ?3 AND id <> ?4",
        params![ROLE_PARTICIPANT, transfer.project_id, ROLE_OWNER, target.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot demote LAN grant: {err}")))?;
    record_audit(
        &tx,
        EVENT_OWNERSHIP_TRANSFERRED,
        &transfer.project_id,
        &device.device_id,
        &format!(
            "ownership transferred from grant {} to grant {}",
            owner.id, target.id
        ),
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit LAN transfer: {err}")))?;
    Ok(TransferOwnershipResult {
        owner_grant_id: target.id,
        previous_owner_grant_id: owner.id,
    })
}

/// `lan.audit`: newest first, capped by `limit`.
pub fn list_audit(
    conn: &Connection,
    project_id: Option<&str>,
    limit: i64,
) -> Result<AuditResult, CoreError> {
    if existing_columns(conn, "lan_audit", AUDIT_COLUMNS)?.is_none() {
        return Ok(AuditResult::default());
    }
    let mut sql = String::from(SELECT_AUDIT_COLUMNS);
    let mut values: Vec<SqlValue> = Vec::new();
    if let Some(project_id) = project_id {
        sql.push_str(" WHERE project_id = ?");
        values.push(SqlValue::Text(project_id.to_string()));
    }
    sql.push_str(" ORDER BY at DESC, rowid DESC LIMIT ?");
    values.push(SqlValue::Integer(limit));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query LAN audit: {err}")))?;
    let rows = stmt
        .query_map(params_from_iter(values), RawAudit::from_row)
        .map_err(|err| CoreError::storage(format!("cannot query LAN audit: {err}")))?;
    let raw = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read LAN audit row: {err}")))?;
    let events = raw
        .into_iter()
        .map(RawAudit::into_event)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(AuditResult { events })
}

// ---------------------------------------------------------------------------
// Internal reads and writes
// ---------------------------------------------------------------------------

fn begin(conn: &Connection) -> Result<rusqlite::Transaction<'_>, CoreError> {
    conn.unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot start LAN transaction: {err}")))
}

fn ensure_local_device(conn: &Connection) -> Result<LanDevice, CoreError> {
    if let Some(device) = load_local_device(conn)? {
        return Ok(device);
    }
    let now = now_iso8601();
    let device = LanDevice {
        device_id: uuid::Uuid::new_v4().to_string(),
        name: DEFAULT_DEVICE_NAME.to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    conn.execute(
        "INSERT INTO lan_identity (device_id, name, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4)",
        params![
            device.device_id,
            device.name,
            device.created_at,
            device.updated_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert LAN identity: {err}")))?;
    Ok(device)
}

fn load_local_device(conn: &Connection) -> Result<Option<LanDevice>, CoreError> {
    if existing_columns(conn, "lan_identity", IDENTITY_COLUMNS)?.is_none() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT device_id, name, created_at, updated_at FROM lan_identity \
         ORDER BY rowid ASC LIMIT 1",
        [],
        |row| {
            Ok(LanDevice {
                device_id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read LAN identity: {err}")))
}

fn load_account(conn: &Connection) -> Result<Option<LanAccount>, CoreError> {
    if existing_columns(conn, "lan_account", ACCOUNT_COLUMNS)?.is_none() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT email, COALESCE(display_name, ''), updated_at FROM lan_account \
         ORDER BY rowid DESC LIMIT 1",
        [],
        |row| {
            Ok(LanAccount {
                email: row.get(0)?,
                display_name: row.get(1)?,
                updated_at: row.get(2)?,
            })
        },
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read LAN account: {err}")))
}

fn read_invite(conn: &Connection, invite_id: &str) -> Result<Option<RawInvite>, CoreError> {
    if existing_columns(conn, "lan_invites", INVITE_COLUMNS)?.is_none() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT id, project_id, code_hash, expires_at, used_at FROM lan_invites WHERE id = ?1",
        params![invite_id],
        |row| {
            Ok(RawInvite {
                id: row.get(0)?,
                project_id: row.get(1)?,
                code_hash: row.get(2)?,
                expires_at: row.get(3)?,
                used_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read LAN invite: {err}")))
}

fn invite_expired(invite: &RawInvite) -> Result<bool, CoreError> {
    let expires_at = chrono::DateTime::parse_from_rfc3339(&invite.expires_at).map_err(|err| {
        CoreError::storage(format!(
            "LAN invite {} has invalid expiresAt '{}': {err}",
            invite.id, invite.expires_at
        ))
    })?;
    Ok(chrono::Utc::now() >= expires_at.with_timezone(&chrono::Utc))
}

fn read_project_title(conn: &Connection, project_id: &str) -> Result<Option<String>, CoreError> {
    conn.query_row(
        "SELECT title FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read project title: {err}")))
}

fn read_grant(conn: &Connection, grant_id: &str) -> Result<Option<RawGrant>, CoreError> {
    if existing_columns(conn, "lan_grants", GRANT_COLUMNS)?.is_none() {
        return Ok(None);
    }
    let sql = format!("{SELECT_GRANT_COLUMNS} WHERE id = ?1");
    conn.query_row(&sql, params![grant_id], RawGrant::from_row)
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read LAN grant: {err}")))
}

fn read_grant_scoped(
    conn: &Connection,
    project_id: &str,
    grant_id: &str,
) -> Result<Option<RawGrant>, CoreError> {
    if existing_columns(conn, "lan_grants", GRANT_COLUMNS)?.is_none() {
        return Ok(None);
    }
    let sql = format!("{SELECT_GRANT_COLUMNS} WHERE project_id = ?1 AND id = ?2");
    conn.query_row(&sql, params![project_id, grant_id], RawGrant::from_row)
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read LAN grant: {err}")))
}

fn find_owner_grant(
    conn: &Connection,
    project_id: &str,
    actor_device_id: &str,
) -> Result<Option<RawGrant>, CoreError> {
    if existing_columns(conn, "lan_grants", GRANT_COLUMNS)?.is_none() {
        return Ok(None);
    }
    let sql = format!(
        "{SELECT_GRANT_COLUMNS} WHERE project_id = ?1 AND role = ?2 AND revoked_at IS NULL \
         ORDER BY created_at DESC, rowid DESC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query LAN owner grant: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, ROLE_OWNER], RawGrant::from_row)
        .map_err(|err| CoreError::storage(format!("cannot query LAN owner grant: {err}")))?;
    for row in rows {
        let grant =
            row.map_err(|err| CoreError::storage(format!("cannot read LAN owner grant: {err}")))?;
        if grant.device_id == actor_device_id {
            return Ok(Some(grant));
        }
    }
    Ok(None)
}

fn record_audit(
    conn: &Connection,
    event: &str,
    project_id: &str,
    device_id: &str,
    detail: &str,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO lan_audit (id, at, event, project_id, device_id, detail) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            uuid::Uuid::new_v4().to_string(),
            now_iso8601(),
            event,
            project_id,
            device_id,
            detail
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert LAN audit event: {err}")))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Invite-code helpers
// ---------------------------------------------------------------------------

/// Upper-case and drop spaces/dashes; the contract's "normalisation".
pub fn normalize_invite_code(code: &str) -> String {
    let mut normalized = String::with_capacity(code.len());
    for character in code.chars() {
        if character == '-' || character.is_whitespace() {
            continue;
        }
        normalized.extend(character.to_uppercase());
    }
    normalized
}

/// SHA-256 hex of the normalised code. Only this value reaches SQLite.
pub fn hash_invite_code(code: &str) -> String {
    let digest = Sha256::digest(normalize_invite_code(code).as_bytes());
    hex_lower(digest.as_slice())
}

/// Byte-wise comparison whose duration does not depend on the matching prefix.
pub fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

/// Eight characters from the unbiased 32-symbol alphabet.
fn generate_invite_code() -> String {
    uuid::Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(INVITE_CODE_LEN)
        .map(|byte| INVITE_ALPHABET[(byte & 0x1f) as usize] as char)
        .collect()
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

// ---------------------------------------------------------------------------
// Raw rows
// ---------------------------------------------------------------------------

struct RawInvite {
    id: String,
    project_id: String,
    code_hash: String,
    expires_at: String,
    used_at: Option<String>,
}

struct RawGrant {
    id: String,
    project_id: String,
    project_title: String,
    role: String,
    device_id: String,
    device_name: String,
    account_email: Option<String>,
    created_at: String,
    revoked_at: Option<String>,
    last_seen_at: Option<String>,
}

impl RawGrant {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            project_id: row.get(1)?,
            project_title: row.get(2)?,
            role: row.get(3)?,
            device_id: row.get(4)?,
            device_name: row.get(5)?,
            account_email: row.get(6)?,
            created_at: row.get(7)?,
            revoked_at: row.get(8)?,
            last_seen_at: row.get(9)?,
        })
    }

    fn into_grant(self) -> Result<LanGrant, CoreError> {
        if self.role != ROLE_OWNER && self.role != ROLE_PARTICIPANT {
            return Err(CoreError::storage(format!(
                "LAN grant {} has unknown role: {}",
                self.id, self.role
            )));
        }
        Ok(LanGrant {
            grant_id: self.id,
            project_id: self.project_id,
            project_title: self.project_title,
            role: self.role,
            device_id: self.device_id,
            device_name: self.device_name,
            account_email: self.account_email,
            created_at: self.created_at,
            revoked_at: self.revoked_at,
            last_seen_at: self.last_seen_at,
        })
    }
}

struct RawAudit {
    id: String,
    at: String,
    event: String,
    project_id: String,
    device_id: String,
    detail: String,
}

impl RawAudit {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            at: row.get(1)?,
            event: row.get(2)?,
            project_id: row.get(3)?,
            device_id: row.get(4)?,
            detail: row.get(5)?,
        })
    }

    fn into_event(self) -> Result<LanAuditEvent, CoreError> {
        if !EVENT_NAMES.contains(&self.event.as_str()) {
            return Err(CoreError::storage(format!(
                "LAN audit event {} has unknown name: {}",
                self.id, self.event
            )));
        }
        Ok(LanAuditEvent {
            event_id: self.id,
            at: self.at,
            event: self.event,
            project_id: self.project_id,
            device_id: self.device_id,
            detail: self.detail,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_codes_use_the_contract_alphabet() {
        for _ in 0..200 {
            let code = generate_invite_code();
            assert_eq!(code.chars().count(), INVITE_CODE_LEN);
            assert!(
                code.bytes().all(|byte| INVITE_ALPHABET.contains(&byte)),
                "unexpected character in {code}"
            );
        }
    }

    #[test]
    fn normalisation_uppercases_and_strips_spaces_and_dashes() {
        assert_eq!(normalize_invite_code(" ab-c d "), "ABCD");
        assert_eq!(normalize_invite_code("abcd-efgh"), "ABCDEFGH");
        assert_eq!(normalize_invite_code("ABCD EFGH"), "ABCDEFGH");
    }

    #[test]
    fn hashes_are_sha256_hex_of_the_normalised_code() {
        let hash = hash_invite_code("abcd-efgh");
        assert_eq!(hash.len(), 64);
        assert!(hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(hash, hash_invite_code("ABCD EFGH"));
        assert_ne!(hash, hash_invite_code("ABCDEFGI"));
    }

    #[test]
    fn constant_time_comparison_matches_equality() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "ab"));
        assert!(!constant_time_eq("", "a"));
    }

    #[test]
    fn email_validation_follows_the_contract_pattern() {
        assert!(email_is_valid("a@b.co"));
        assert!(email_is_valid("first.last@sub.example.org"));
        assert!(!email_is_valid("a@b"));
        assert!(!email_is_valid("a b@c.de"));
        assert!(!email_is_valid("@b.de"));
        assert!(!email_is_valid("a@b."));
        assert!(!email_is_valid("a@@b.de"));
        assert!(!email_is_valid(""));
    }

    #[test]
    fn audit_events_cover_the_contract_set() {
        assert_eq!(EVENT_NAMES.len(), 5);
        for event in [
            EVENT_INVITE_CREATED,
            EVENT_INVITE_REDEEMED,
            EVENT_GRANT_IMPORTED,
            EVENT_GRANT_REVOKED,
            EVENT_OWNERSHIP_TRANSFERRED,
        ] {
            assert!(EVENT_NAMES.contains(&event));
        }
    }
}
