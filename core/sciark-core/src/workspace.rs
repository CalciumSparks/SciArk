//! Workspace v2 foundation: versioned migrations with backup, optimistic document
//! revisions, section patches and editable project metadata.
//!
//! The old `drafts.*` API remains a v1 compatibility surface. New clients use
//! `document.*` and `revisions.*`, which require an explicit `baseRevision` so two
//! windows or a stale editor cannot silently overwrite each other.

use std::fs;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::drafts::{self, DraftSaveInput, DraftSectionInput, DraftSummary, SaveDraftParams};
use crate::error::{CoreError, ErrorCode};
use crate::model::{ProjectSummary, ResearchType, Stage};
use crate::store::now_iso8601;
use crate::Store;

/// Incremental migrations. Never edit an applied migration; append a new id instead.
const MIGRATIONS: &[(&str, &str)] = &[(
    "001_workspace_revisions_evidence",
    "CREATE TABLE IF NOT EXISTS document_meta (
    draft_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0,
    head_revision_id TEXT,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_document_meta_project ON document_meta(project_id);
CREATE TABLE IF NOT EXISTS revisions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    parent_id TEXT,
    kind TEXT NOT NULL DEFAULT 'edit',
    label TEXT NOT NULL DEFAULT '',
    snapshot TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_revisions_draft_revision ON revisions(draft_id, revision);
CREATE INDEX IF NOT EXISTS idx_revisions_project_created ON revisions(project_id, created_at DESC);
CREATE TABLE IF NOT EXISTS passages (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    paper_id TEXT NOT NULL DEFAULT '',
    ordinal INTEGER NOT NULL,
    locator_json TEXT NOT NULL DEFAULT '{}',
    text TEXT NOT NULL,
    text_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(source_type, source_id, ordinal)
);
CREATE INDEX IF NOT EXISTS idx_passages_project ON passages(project_id, paper_id);
CREATE TABLE IF NOT EXISTS passage_vectors (
    passage_id TEXT NOT NULL REFERENCES passages(id) ON DELETE CASCADE,
    model_id TEXT NOT NULL,
    dim INTEGER NOT NULL,
    data BLOB NOT NULL,
    text_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (passage_id, model_id)
);
CREATE TABLE IF NOT EXISTS evidence_cards (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    paper_id TEXT NOT NULL DEFAULT '',
    passage_id TEXT NOT NULL,
    quote TEXT NOT NULL,
    quote_hash TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'active',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_evidence_project ON evidence_cards(project_id, status);
CREATE TABLE IF NOT EXISTS claim_links (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL,
    section_key TEXT NOT NULL,
    block_index INTEGER NOT NULL,
    claim_text TEXT NOT NULL,
    claim_hash TEXT NOT NULL,
    passage_id TEXT NOT NULL,
    evidence_card_id TEXT,
    relation TEXT NOT NULL DEFAULT 'mention',
    score REAL NOT NULL DEFAULT 0,
    model_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'proposed',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_claim_links_draft ON claim_links(project_id, draft_id, section_key, block_index);
",
    ),
    (
        "002_ai_usage",
        "CREATE TABLE IF NOT EXISTS ai_usage (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL DEFAULT '',
    task_id TEXT NOT NULL DEFAULT '',
    version TEXT NOT NULL DEFAULT '',
    model_id TEXT NOT NULL DEFAULT '',
    prompt_tokens INTEGER NOT NULL DEFAULT 0,
    completion_tokens INTEGER NOT NULL DEFAULT 0,
    total_tokens INTEGER NOT NULL DEFAULT 0,
    elapsed_ms INTEGER NOT NULL DEFAULT 0,
    outcome TEXT NOT NULL DEFAULT 'ok',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ai_usage_created ON ai_usage(created_at);
CREATE INDEX IF NOT EXISTS idx_ai_usage_project_created ON ai_usage(project_id, created_at);
",
    ),
    (
        "003_review_decisions",
        "CREATE TABLE IF NOT EXISTS review_decisions (
    project_id TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    disposition TEXT NOT NULL DEFAULT 'pending',
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project_id, fingerprint)
);
CREATE INDEX IF NOT EXISTS idx_review_decisions_project ON review_decisions(project_id, disposition);
",
    ),
    (
        "004_discovery_reports",
        "CREATE TABLE IF NOT EXISTS discovery_reports (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    query TEXT NOT NULL DEFAULT '',
    payload TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_discovery_reports_project_created ON discovery_reports(project_id, created_at);
",
    ),
    (
        "005_knowledge_archive",
        "CREATE TABLE IF NOT EXISTS materials (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    paper_id TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    file_name TEXT NOT NULL DEFAULT '',
    mime TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    stored_path TEXT NOT NULL DEFAULT '',
    sha256 TEXT NOT NULL DEFAULT '',
    bytes INTEGER NOT NULL DEFAULT 0,
    parser_version TEXT NOT NULL DEFAULT 'sciark-ingest@1',
    status TEXT NOT NULL DEFAULT 'parsed',
    error_code TEXT NOT NULL DEFAULT '',
    error_message TEXT NOT NULL DEFAULT '',
    page_count INTEGER NOT NULL DEFAULT 0,
    char_count INTEGER NOT NULL DEFAULT 0,
    ingested_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_materials_project_ingested ON materials(project_id, ingested_at DESC);
CREATE INDEX IF NOT EXISTS idx_materials_project_paper ON materials(project_id, paper_id);
CREATE TABLE IF NOT EXISTS material_texts (
    material_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    text TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS material_snapshots (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    material_id TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT '',
    sha256 TEXT NOT NULL DEFAULT '',
    parser_version TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    passage_count INTEGER NOT NULL,
    passages_json TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_material_snapshots_project_material ON material_snapshots(project_id, material_id, captured_at DESC);
CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'note',
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    folder TEXT NOT NULL DEFAULT '',
    paper_id TEXT NOT NULL DEFAULT '',
    evidence_card_id TEXT NOT NULL DEFAULT '',
    file_name TEXT NOT NULL DEFAULT '',
    stored_path TEXT NOT NULL DEFAULT '',
    sha256 TEXT NOT NULL DEFAULT '',
    bytes INTEGER NOT NULL DEFAULT 0,
    mime TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_notes_project_updated ON notes(project_id, updated_at DESC);
CREATE TABLE IF NOT EXISTS note_links (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    note_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(note_id, target_type, target_id)
);
CREATE INDEX IF NOT EXISTS idx_note_links_project_target ON note_links(project_id, target_type, target_id);
CREATE TABLE IF NOT EXISTS glossary_terms (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    term TEXT NOT NULL,
    normalized_term TEXT NOT NULL,
    definition TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    source_paper_id TEXT NOT NULL DEFAULT '',
    source_passage_id TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, normalized_term)
);
CREATE TABLE IF NOT EXISTS explain_history (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    paper_id TEXT NOT NULL DEFAULT '',
    passage_id TEXT NOT NULL DEFAULT '',
    source_type TEXT NOT NULL DEFAULT '',
    source_id TEXT NOT NULL DEFAULT '',
    sentence TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'sentence',
    context TEXT NOT NULL DEFAULT '',
    background TEXT NOT NULL DEFAULT '',
    answer TEXT NOT NULL,
    model_id TEXT NOT NULL DEFAULT '',
    verified INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_explain_history_project_created ON explain_history(project_id, created_at DESC);
",
    ),
    (
        "006_research_maps",
        "CREATE TABLE IF NOT EXISTS research_maps (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    draft_id TEXT NOT NULL DEFAULT '',
    revision INTEGER NOT NULL DEFAULT 0,
    payload TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_research_maps_project_created ON research_maps(project_id, created_at DESC, id DESC);
",
    ),
    (
        "007_writing_guard",
        "CREATE TABLE IF NOT EXISTS editor_applications (
    suggestion_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL,
    section_key TEXT NOT NULL,
    block_index INTEGER NOT NULL,
    original_text TEXT NOT NULL,
    applied_text TEXT NOT NULL,
    applied_hash TEXT NOT NULL,
    hunks_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_editor_applications_draft ON editor_applications(project_id, draft_id);
CREATE TABLE IF NOT EXISTS bilingual_paragraphs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL,
    section_key TEXT NOT NULL,
    block_index INTEGER NOT NULL,
    lang TEXT NOT NULL,
    text TEXT NOT NULL,
    text_hash TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(draft_id, section_key, block_index, lang)
);
CREATE INDEX IF NOT EXISTS idx_bilingual_paragraphs_draft ON bilingual_paragraphs(project_id, draft_id);
",
    ),
    (
        "008_review_reports",
        "CREATE TABLE IF NOT EXISTS review_reports (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    format TEXT NOT NULL,
    payload TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    rule_version TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_review_reports_project_created ON review_reports(project_id, created_at DESC, id DESC);
CREATE TABLE IF NOT EXISTS figure_provenance (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    draft_id TEXT NOT NULL DEFAULT '',
    figure_key TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT 'figure',
    source_data TEXT NOT NULL DEFAULT '',
    evidence_card_ids_json TEXT NOT NULL DEFAULT '[]',
    material_id TEXT NOT NULL DEFAULT '',
    parameters_json TEXT NOT NULL DEFAULT '{}',
    colors_json TEXT NOT NULL DEFAULT '[]',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, draft_id, figure_key)
);
",
    ),
    (
        "009_memory",
        "CREATE TABLE IF NOT EXISTS memory_entries (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    layer TEXT NOT NULL,
    surface TEXT NOT NULL,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    source_refs_json TEXT NOT NULL DEFAULT '[]',
    fingerprint TEXT NOT NULL DEFAULT '',
    pinned INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_memory_entries_project_layer ON memory_entries(project_id, layer, surface);
CREATE UNIQUE INDEX IF NOT EXISTS idx_memory_entries_l1_unique ON memory_entries(project_id, surface) WHERE layer = 'L1';
CREATE TABLE IF NOT EXISTS memory_links (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    from_memory_id TEXT NOT NULL,
    to_memory_id TEXT NOT NULL DEFAULT '',
    relation TEXT NOT NULL DEFAULT 'references',
    target_type TEXT NOT NULL DEFAULT '',
    target_id TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_memory_links_project_from ON memory_links(project_id, from_memory_id);
",
    ),
    (
        "010_workflow_runs",
        "CREATE TABLE IF NOT EXISTS checkpoint_workflow_runs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    template_id TEXT NOT NULL,
    params_json TEXT NOT NULL DEFAULT '{}',
    status TEXT NOT NULL,
    current_step INTEGER NOT NULL DEFAULT 0,
    steps_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_checkpoint_workflow_runs_project_updated ON checkpoint_workflow_runs(project_id, updated_at DESC, id DESC);
",
    ),
    (
        "011_plan_items",
        "CREATE TABLE IF NOT EXISTS plan_items (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    due_at TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open',
    linked_target TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_plan_items_project_status_due ON plan_items(project_id, status, due_at);
",
    ),
    (
        "012_figure_revisions",
        "CREATE TABLE IF NOT EXISTS figure_revisions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    figure_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    item TEXT NOT NULL,
    anchor TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_figure_revisions_project_fig ON figure_revisions(project_id, figure_id, version DESC);
CREATE TABLE IF NOT EXISTS figure_pack_meta (
    figure_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    script TEXT NOT NULL DEFAULT '',
    environment TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);
",
    ),
    (
        "013_screening",
        "CREATE TABLE IF NOT EXISTS screening_decisions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    paper_key TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    authors TEXT NOT NULL DEFAULT '',
    year TEXT NOT NULL DEFAULT '',
    doi TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    stage TEXT NOT NULL,
    decision TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, paper_key, stage)
);
CREATE INDEX IF NOT EXISTS idx_screening_project_stage ON screening_decisions(project_id, stage, decision);
",
    ),
    (
        "014_practice",
        "CREATE TABLE IF NOT EXISTS practice_cards (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    front TEXT NOT NULL,
    back TEXT NOT NULL,
    due_at TEXT NOT NULL,
    interval_days INTEGER NOT NULL DEFAULT 1,
    ease REAL NOT NULL DEFAULT 2.5,
    lapses INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, source_type, source_id)
);
CREATE INDEX IF NOT EXISTS idx_practice_cards_project_due ON practice_cards(project_id, due_at);
CREATE TABLE IF NOT EXISTS practice_attempts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    card_id TEXT NOT NULL,
    mode TEXT NOT NULL DEFAULT 'self_assess',
    rating TEXT NOT NULL DEFAULT '',
    score REAL,
    feedback TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_practice_attempts_project ON practice_attempts(project_id, created_at DESC);
CREATE TABLE IF NOT EXISTS note_block_suggestions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    note_id TEXT NOT NULL,
    block_index INTEGER NOT NULL,
    original_text TEXT NOT NULL,
    original_hash TEXT NOT NULL,
    suggested_text TEXT NOT NULL,
    instruction TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_note_block_suggestions_note ON note_block_suggestions(project_id, note_id, status);
",
    ),
    (
        "015_chat_sessions",
        "CREATE TABLE IF NOT EXISTS chat_sessions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    mode TEXT NOT NULL DEFAULT 'answer',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chat_sessions_project ON chat_sessions(project_id, updated_at DESC);
CREATE TABLE IF NOT EXISTS chat_messages (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    citations_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chat_messages_session ON chat_messages(session_id, created_at ASC);
CREATE TABLE IF NOT EXISTS redaction_rules (
    term TEXT PRIMARY KEY,
    created_at TEXT NOT NULL
);
",
    ),
    (
        "016_shares",
        "CREATE TABLE IF NOT EXISTS local_shares (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    scope TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    revoked_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_local_shares_project ON local_shares(project_id, created_at DESC);
CREATE TABLE IF NOT EXISTS share_audit_log (
    id TEXT PRIMARY KEY,
    share_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    scope TEXT NOT NULL,
    read_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_share_audit_share ON share_audit_log(share_id, read_at DESC);
",
    ),
    (
        "017_bbox_anchors",
        "CREATE TABLE IF NOT EXISTS passage_bboxes (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    paper_id TEXT NOT NULL,
    passage_id TEXT NOT NULL,
    parser_id TEXT NOT NULL,
    block_kind TEXT NOT NULL DEFAULT 'paragraph',
    page INTEGER NOT NULL,
    bbox_json TEXT NOT NULL,
    text_preview TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(project_id, passage_id)
);
CREATE INDEX IF NOT EXISTS idx_passage_bboxes_paper ON passage_bboxes(project_id, paper_id, page);
CREATE TABLE IF NOT EXISTS clipper_tokens (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    token_hash TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    revoked_at TEXT
);
",
    ),
    (
        "018_extraction_tables",
        "CREATE TABLE IF NOT EXISTS extraction_tables (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    columns_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS extraction_cells (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    table_id TEXT NOT NULL,
    paper_id TEXT NOT NULL,
    column_name TEXT NOT NULL,
    value TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'extracted',
    passage_id TEXT NOT NULL DEFAULT '',
    exact_quote TEXT NOT NULL DEFAULT '',
    verified INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    UNIQUE(table_id, paper_id, column_name)
);
CREATE TABLE IF NOT EXISTS citation_edges (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    from_paper_key TEXT NOT NULL,
    to_paper_key TEXT NOT NULL,
    relation TEXT NOT NULL DEFAULT 'cites',
    created_at TEXT NOT NULL,
    UNIQUE(project_id, from_paper_key, to_paper_key)
);
CREATE INDEX IF NOT EXISTS idx_citation_edges_project ON citation_edges(project_id, from_paper_key);
",
    ),
    (
        "019_sync_ledger",
        "CREATE TABLE IF NOT EXISTS sync_oplog (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    hlc INTEGER NOT NULL,
    payload_hash TEXT NOT NULL,
    ciphertext_b64 TEXT NOT NULL,
    peer_id TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sync_oplog_project_hlc ON sync_oplog(project_id, hlc);
CREATE TABLE IF NOT EXISTS sync_peers (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    last_sync_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    local_hash TEXT NOT NULL,
    remote_hash TEXT NOT NULL,
    peer_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open',
    created_at TEXT NOT NULL
);
",
    ),
    (
        "020_data_bindings",
        "CREATE TABLE IF NOT EXISTS data_bindings (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    target_anchor TEXT NOT NULL,
    artifact_path TEXT NOT NULL,
    artifact_kind TEXT NOT NULL DEFAULT 'csv',
    bound_hash TEXT NOT NULL,
    bound_value TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'fresh',
    created_at TEXT NOT NULL,
    checked_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_data_bindings_project ON data_bindings(project_id, status);
",
    ),
    (
        "021_mcp_clients",
        "CREATE TABLE IF NOT EXISTS mcp_clients (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    scopes_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'approved',
    approved_at TEXT NOT NULL,
    revoked_at TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_mcp_clients_status ON mcp_clients(status);
",
    ),
];

/// Ensure the migration ledger exists. Returns the ids already applied.
fn applied_migrations(conn: &Connection) -> Result<Vec<String>, CoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _sciark_migrations (id TEXT PRIMARY KEY, applied_at TEXT NOT NULL);",
    )
    .map_err(|err| CoreError::storage(format!("cannot create migration ledger: {err}")))?;
    let mut stmt = conn
        .prepare("SELECT id FROM _sciark_migrations ORDER BY id")
        .map_err(|err| CoreError::storage(format!("cannot read migration ledger: {err}")))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|err| CoreError::storage(format!("cannot read migration ledger: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read migration row: {err}")))
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, CoreError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .map_err(|err| CoreError::storage(format!("cannot inspect sqlite schema: {err}")))
}

fn backup_before_migration(
    conn: &Connection,
    data_dir: &Path,
    target: &str,
) -> Result<(), CoreError> {
    let dir = data_dir.join("backups");
    fs::create_dir_all(&dir)
        .map_err(|err| CoreError::storage(format!("cannot create backup directory: {err}")))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let unique = &uuid::Uuid::new_v4().to_string()[..8];
    let path = dir.join(format!("sciark-pre-{target}-{stamp}-{unique}.db"));
    let path_text = path.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", params![path_text])
        .map_err(|err| {
            CoreError::storage(format!("cannot back up database before migration: {err}"))
        })?;
    if !path.exists() {
        return Err(CoreError::storage(format!(
            "database backup was not created: {}",
            path.display()
        )));
    }
    Ok(())
}

/// Apply pending additive migrations. A pre-existing database is backed up with
/// SQLite `VACUUM INTO` before the first pending migration is applied.
pub fn ensure_schema(data_dir: &Path, conn: &Connection) -> Result<(), CoreError> {
    let applied = applied_migrations(conn)?;
    let pending: Vec<&(&str, &str)> = MIGRATIONS
        .iter()
        .filter(|(id, _)| !applied.iter().any(|done| done == id))
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let has_user_data = table_exists(conn, "projects")?;
    if has_user_data {
        backup_before_migration(
            conn,
            data_dir,
            pending.first().map(|item| item.0).unwrap_or("migration"),
        )?;
    }
    // Serialize migration across concurrent FFI callers. A deferred transaction can read
    // the ledger before another caller commits and then fail with SQLITE_BUSY_SNAPSHOT; an
    // immediate transaction waits for the busy timeout and re-checks the ledger inside.
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|err| CoreError::storage(format!("cannot begin migration: {err}")))?;
    let result = (|| -> Result<(), CoreError> {
        let applied_now = applied_migrations(conn)?;
        for (id, sql) in MIGRATIONS {
            if applied_now.iter().any(|done| done == id) {
                continue;
            }
            conn.execute_batch(sql)
                .map_err(|err| CoreError::storage(format!("migration {id} failed: {err}")))?;
            conn.execute(
                "INSERT INTO _sciark_migrations(id, applied_at) VALUES (?1, ?2)",
                params![id, now_iso8601()],
            )
            .map_err(|err| CoreError::storage(format!("cannot record migration {id}: {err}")))?;
        }
        conn.execute_batch("COMMIT")
            .map_err(|err| CoreError::storage(format!("cannot commit migration: {err}")))
    })();
    if result.is_err() {
        let _ = conn.execute_batch("ROLLBACK");
    }
    result
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct SnapshotSection {
    key: String,
    title: String,
    content: String,
    word_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct RevisionSnapshot {
    title: String,
    sections: Vec<SnapshotSection>,
    latex_source: String,
    template_id: Option<String>,
}

fn snapshot_of(document: &drafts::DraftDocument) -> RevisionSnapshot {
    RevisionSnapshot {
        title: document.title.clone(),
        sections: document
            .sections
            .iter()
            .map(|section| SnapshotSection {
                key: section.key.clone(),
                title: section.title.clone(),
                content: section.content.clone(),
                word_count: section.word_count,
            })
            .collect(),
        latex_source: document.latex_source.clone(),
        template_id: document.template_id.clone(),
    }
}

fn snapshot_hash(snapshot: &RevisionSnapshot) -> Result<String, CoreError> {
    let encoded = serde_json::to_string(snapshot)
        .map_err(|err| CoreError::internal(format!("cannot encode revision snapshot: {err}")))?;
    Ok(sha256_hex(&encoded))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentEnvelope {
    #[serde(flatten)]
    pub draft: drafts::DraftDocument,
    pub revision: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_revision_id: Option<String>,
    pub mode: String,
}

fn document_mode(document: &drafts::DraftDocument) -> String {
    let has_sections = document
        .sections
        .iter()
        .any(|section| !section.content.trim().is_empty())
        || document.sections.len() > 1;
    let has_latex = !document.latex_source.trim().is_empty();
    if has_latex && !has_sections {
        "raw-latex".to_string()
    } else {
        "structured".to_string()
    }
}

pub(crate) fn read_meta(
    conn: &Connection,
    draft_id: &str,
) -> Result<(i64, Option<String>), CoreError> {
    conn.query_row(
        "SELECT revision, head_revision_id FROM document_meta WHERE draft_id = ?1",
        [draft_id],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)),
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read document meta: {err}")))
    .map(|row| row.unwrap_or((0, None)))
}

fn envelope(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<DocumentEnvelope, CoreError> {
    let draft = drafts::get_draft(conn, project_id, draft_id)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let (revision, head_revision_id) = read_meta(conn, &draft.id)?;
    let mode = document_mode(&draft);
    Ok(DocumentEnvelope {
        draft,
        revision,
        head_revision_id,
        mode,
    })
}

/// `document.get`: read a draft with its current optimistic revision.
pub fn get_document(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<DocumentEnvelope, CoreError> {
    envelope(conn, project_id, draft_id)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentApplyParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub sections: Option<Vec<DraftSectionInput>>,
    #[serde(default)]
    pub latex_source: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    pub base_revision: i64,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

fn check_kind(kind: Option<&str>) -> Result<String, CoreError> {
    let value = kind.unwrap_or("edit").trim();
    let value = if value.is_empty() { "edit" } else { value };
    if !["edit", "manual", "accept", "restore", "import", "auto"].contains(&value) {
        return Err(CoreError::invalid_params(
            "kind must be edit, manual, accept, restore, import or auto",
        ));
    }
    Ok(value.to_string())
}

pub(crate) fn check_label(label: Option<&str>) -> Result<String, CoreError> {
    let value = label.unwrap_or("").trim();
    if value.chars().count() > 200 {
        return Err(CoreError::invalid_params(
            "label must be at most 200 characters",
        ));
    }
    Ok(value.to_string())
}

fn append_revision(
    tx: &Connection,
    project_id: &str,
    draft: &drafts::DraftDocument,
    current_revision: i64,
    current_head: Option<&str>,
    kind: &str,
    label: &str,
) -> Result<(i64, String), CoreError> {
    let snapshot = snapshot_of(draft);
    let hash = snapshot_hash(&snapshot)?;
    let encoded = serde_json::to_string(&snapshot)
        .map_err(|err| CoreError::internal(format!("cannot encode revision snapshot: {err}")))?;
    let next_revision = current_revision + 1;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    tx.execute(
        "INSERT INTO revisions(id, project_id, draft_id, revision, parent_id, kind, label, snapshot, content_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            project_id,
            draft.id,
            next_revision,
            current_head,
            kind,
            label,
            encoded,
            hash,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot write revision: {err}")))?;
    tx.execute(
        "INSERT INTO document_meta(draft_id, project_id, revision, head_revision_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(draft_id) DO UPDATE SET revision=excluded.revision,
             head_revision_id=excluded.head_revision_id, project_id=excluded.project_id, updated_at=excluded.updated_at",
        params![draft.id, project_id, next_revision, id, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot update document meta: {err}")))?;
    Ok((next_revision, id))
}

fn check_current_revision(
    conn: &Connection,
    draft_id: Option<&str>,
    base_revision: i64,
) -> Result<(i64, Option<String>), CoreError> {
    let current = match draft_id {
        Some(id) => read_meta(conn, id)?,
        None => (0, None),
    };
    if current.0 != base_revision {
        return Err(CoreError::new(
            ErrorCode::Conflict,
            format!(
                "document revision conflict: expected {base_revision}, current is {}",
                current.0
            ),
        )
        .with_data(json!({ "currentRevision": current.0, "headRevisionId": current.1 })));
    }
    Ok(current)
}

fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// `document.apply`: CAS full-document save (or create when draftId is omitted and baseRevision is 0).
pub fn apply_document(
    conn: &Connection,
    params: DocumentApplyParams,
) -> Result<DocumentEnvelope, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let kind = check_kind(params.kind.as_deref())?;
    let label = check_label(params.label.as_deref())?;
    let existing = match params.draft_id.as_deref() {
        Some(id) if !id.trim().is_empty() => Some(
            drafts::get_draft(conn, &project_id, Some(id.trim()))?
                .ok_or_else(|| CoreError::not_found("draft not found in this project"))?,
        ),
        _ => None,
    };
    let (current_revision, current_head) = check_current_revision(
        conn,
        existing.as_ref().map(|d| d.id.as_str()),
        params.base_revision,
    )?;
    let input = DraftSaveInput {
        id: existing.as_ref().map(|doc| doc.id.clone()),
        title: params
            .title
            .or_else(|| existing.as_ref().map(|doc| doc.title.clone())),
        sections: Some(
            params
                .sections
                .unwrap_or_default()
                .into_iter()
                .map(|mut section| {
                    section.content = normalize_line_endings(&section.content);
                    section
                })
                .collect(),
        ),
        latex_source: Some(
            params
                .latex_source
                .or_else(|| existing.as_ref().map(|doc| doc.latex_source.clone()))
                .map(|source| normalize_line_endings(&source))
                .unwrap_or_default(),
        ),
        template_id: params
            .template_id
            .or_else(|| existing.as_ref().and_then(|doc| doc.template_id.clone())),
    };
    let (_, validated) = drafts::validate_save(SaveDraftParams {
        project_id: project_id.clone(),
        draft: Some(input),
    })?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin document save: {err}")))?;
    // Re-check inside the write transaction so two racing saves cannot both pass.
    let current_now = check_current_revision(
        &tx,
        existing.as_ref().map(|d| d.id.as_str()),
        params.base_revision,
    )?;
    let saved = drafts::save_draft(&tx, &project_id, validated)?;
    let (revision, _) = append_revision(
        &tx,
        &project_id,
        &saved,
        current_now.0,
        current_now.1.as_deref(),
        &kind,
        &label,
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit document save: {err}")))?;
    let _ = (current_revision, current_head);
    let mut result = envelope(conn, &project_id, Some(&saved.id))?;
    result.revision = revision;
    Ok(result)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PatchSectionParams {
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub base_revision: i64,
    #[serde(default)]
    pub title: Option<String>,
    pub content: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

/// `document.patchSection`: CAS update of exactly one section. Use this for autosave.
pub fn patch_section(
    conn: &Connection,
    params: PatchSectionParams,
) -> Result<DocumentEnvelope, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = params.draft_id.trim();
    if draft_id.is_empty() {
        return Err(CoreError::invalid_params(
            "draftId must be a non-empty string",
        ));
    }
    let section_key = params.section_key.trim();
    if section_key.is_empty() {
        return Err(CoreError::invalid_params(
            "sectionKey must be a non-empty string",
        ));
    }
    let existing = drafts::get_draft(conn, &project_id, Some(draft_id))?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    if !existing
        .sections
        .iter()
        .any(|section| section.key == section_key)
    {
        return Err(CoreError::not_found(format!(
            "section not found: {section_key}"
        )));
    }
    let title = params
        .title
        .or_else(|| {
            existing
                .sections
                .iter()
                .find(|section| section.key == section_key)
                .map(|section| section.title.clone())
        })
        .unwrap_or_default();
    let sections = existing
        .sections
        .iter()
        .map(|section| DraftSectionInput {
            key: section.key.clone(),
            title: if section.key == section_key {
                title.clone()
            } else {
                section.title.clone()
            },
            content: if section.key == section_key {
                params.content.clone()
            } else {
                section.content.clone()
            },
            word_count: None,
        })
        .collect();
    apply_document(
        conn,
        DocumentApplyParams {
            project_id,
            draft_id: Some(draft_id.to_string()),
            title: None,
            sections: Some(sections),
            latex_source: None,
            template_id: None,
            base_revision: params.base_revision,
            kind: params.kind,
            label: params.label,
        },
    )
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionSummary {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub revision: i64,
    pub parent_id: Option<String>,
    pub kind: String,
    pub label: String,
    pub content_hash: String,
    pub created_at: String,
}

/// `document.history` / `revisions.list`: newest-first revision timeline.
pub fn list_revisions(conn: &Connection, params: HistoryParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = match params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(id) => {
            if drafts::get_draft(conn, &project_id, Some(id))?.is_none() {
                return Err(CoreError::not_found("draft not found in this project"));
            }
            Some(id.to_string())
        }
        None => None,
    };
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, draft_id, revision, parent_id, kind, label, content_hash, created_at
             FROM revisions WHERE project_id = ?1 AND (?2 IS NULL OR draft_id = ?2)
             ORDER BY created_at DESC, revision DESC LIMIT ?3",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare revision history: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft_id, limit], |row| {
            Ok(RevisionSummary {
                id: row.get(0)?,
                project_id: row.get(1)?,
                draft_id: row.get(2)?,
                revision: row.get(3)?,
                parent_id: row.get(4)?,
                kind: row.get(5)?,
                label: row.get(6)?,
                content_hash: row.get(7)?,
                created_at: row.get(8)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query revisions: {err}")))?;
    let revisions: Vec<RevisionSummary> = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read revision: {err}")))?;
    let (revision, head_revision_id) = match draft_id.as_deref() {
        Some(id) => read_meta(conn, id)?,
        None => (0, None),
    };
    Ok(json!({ "revisions": revisions, "revision": revision, "headRevisionId": head_revision_id }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRevisionParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    pub revision_id: String,
    pub base_revision: i64,
    #[serde(default)]
    pub label: Option<String>,
}

/// `document.restore` / `revisions.restore`: append a new revision from an older snapshot.
/// The previous state remains in history; restore is never destructive.
pub fn restore_revision(
    conn: &Connection,
    params: RestoreRevisionParams,
) -> Result<DocumentEnvelope, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let revision_id = params.revision_id.trim();
    if revision_id.is_empty() {
        return Err(CoreError::invalid_params(
            "revisionId must be a non-empty string",
        ));
    }
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT project_id, draft_id, snapshot FROM revisions WHERE id = ?1",
            [revision_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read revision: {err}")))?;
    let Some((rev_project, rev_draft, snapshot_json)) = row else {
        return Err(CoreError::not_found("revision not found"));
    };
    if rev_project != project_id {
        return Err(CoreError::not_found("revision not found in this project"));
    }
    if let Some(draft_id) = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        if draft_id != rev_draft {
            return Err(CoreError::not_found("revision not found for this draft"));
        }
    }
    let snapshot: RevisionSnapshot = serde_json::from_str(&snapshot_json).map_err(|err| {
        CoreError::storage(format!("stored revision snapshot is unreadable: {err}"))
    })?;
    let existing = drafts::get_draft(conn, &project_id, Some(&rev_draft))?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let sections = snapshot
        .sections
        .into_iter()
        .map(|section| DraftSectionInput {
            key: section.key,
            title: section.title,
            content: section.content,
            word_count: Some(section.word_count),
        })
        .collect();
    let label = params.label.unwrap_or_else(|| {
        format!(
            "恢复到修订 {}",
            revision_id.chars().take(8).collect::<String>()
        )
    });
    let input = DraftSaveInput {
        id: Some(existing.id.clone()),
        title: Some(snapshot.title),
        sections: Some(sections),
        latex_source: Some(snapshot.latex_source),
        template_id: snapshot.template_id,
    };
    let (_, validated) = drafts::validate_save(SaveDraftParams {
        project_id: project_id.clone(),
        draft: Some(input),
    })?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin restore: {err}")))?;
    let current = check_current_revision(&tx, Some(&rev_draft), params.base_revision)?;
    let saved = drafts::save_draft(&tx, &project_id, validated)?;
    append_revision(
        &tx,
        &project_id,
        &saved,
        current.0,
        current.1.as_deref(),
        "restore",
        &label,
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit restore: {err}")))?;
    envelope(conn, &project_id, Some(&saved.id))
}

/// Record a revision after a legacy module (editor acceptance, legacy drafts.save) mutated a
/// draft outside document.apply. New code should prefer document.apply for atomic history.
pub fn note_external_change(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    kind: &str,
    label: &str,
) -> Result<(), CoreError> {
    let Some(doc) = drafts::get_draft(conn, project_id, Some(draft_id))? else {
        return Ok(());
    };
    let (revision, head) = read_meta(conn, draft_id)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin revision note: {err}")))?;
    append_revision(
        &tx,
        project_id,
        &doc,
        revision,
        head.as_deref(),
        kind,
        label,
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit revision note: {err}")))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateProjectParams {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub research_type: Option<String>,
    #[serde(default)]
    pub stage: Option<String>,
    /// Optional new project workspace directory (absolute path). An empty string clears it
    /// back to the default `<dataDir>/projects/<id>`. Existing exported files are not moved.
    #[serde(default)]
    pub workspace_dir: Option<String>,
}

/// `projects.update`: edit the project question/metadata instead of leaving the home page read-only.
pub fn update_project(
    store: &Store,
    conn: &Connection,
    params: UpdateProjectParams,
) -> Result<ProjectSummary, CoreError> {
    let id = params
        .id
        .or(params.project_id)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| CoreError::invalid_params("params.id is required"))?;
    let current = store.get_project(conn, &id)?.ok_or_else(|| {
        CoreError::not_found(format!("project not found in the native database: {id}"))
    })?;
    let title = params.title.unwrap_or(current.title).trim().to_string();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(CoreError::invalid_params(
            "title must be 1..=200 characters",
        ));
    }
    let field = params.field.unwrap_or(current.field).trim().to_string();
    let question = params
        .question
        .unwrap_or(current.question)
        .trim()
        .to_string();
    let summary = params.summary.unwrap_or(current.summary).trim().to_string();
    for (name, value, max) in [
        ("field", &field, 120usize),
        ("question", &question, 2000),
        ("summary", &summary, 4000),
    ] {
        if value.chars().count() > max {
            return Err(CoreError::invalid_params(format!(
                "{name} must be at most {max} characters"
            )));
        }
    }
    let research_type = match params.research_type {
        None => current.research_type,
        Some(value) => match value.trim().to_ascii_lowercase().as_str() {
            "empirical" => ResearchType::Empirical,
            "review" => ResearchType::Review,
            "theoretical" => ResearchType::Theoretical,
            "secondary" => ResearchType::Secondary,
            "case" => ResearchType::Case,
            _ => {
                return Err(CoreError::invalid_params(
                    "researchType is not a valid research type",
                ))
            }
        },
    };
    let stage = match params.stage {
        None => current.stage,
        Some(value) => match value.trim().to_ascii_lowercase().as_str() {
            "question" => Stage::Question,
            "literature" => Stage::Literature,
            "design" => Stage::Design,
            "data" => Stage::Data,
            "writing" => Stage::Writing,
            "done" => Stage::Done,
            _ => return Err(CoreError::invalid_params("stage is not a valid stage")),
        },
    };
    let now = now_iso8601();
    let new_workspace = match params.workspace_dir {
        None => None,
        Some(raw) => {
            let cleaned = crate::store::validate_workspace_dir(Some(&raw))?;
            if let Some(directory) = cleaned.as_deref() {
                crate::store::ensure_workspace_dir(directory).map_err(CoreError::storage)?;
            }
            Some(cleaned)
        }
    };
    conn.execute(
        "UPDATE projects SET title=?1, field=?2, question=?3, summary=?4, research_type=?5, stage=?6, updated_at=?7 WHERE id=?8",
        params![title, field, question, summary, research_type.as_str(), stage.as_str(), now, id],
    )
    .map_err(|err| CoreError::storage(format!("cannot update project: {err}")))?;
    if let Some(workspace_dir) = new_workspace {
        let recorded = workspace_dir.as_deref().unwrap_or("");
        conn.execute(
            "UPDATE projects SET file_path=?1 WHERE id=?2",
            params![recorded, id],
        )
        .map_err(|err| CoreError::storage(format!("cannot update project folder: {err}")))?;
    }
    store
        .get_project(conn, &id)?
        .ok_or_else(|| CoreError::internal("project disappeared after update".to_string()))
}

/// Legacy `drafts.save` wrapper that also records a revision when the draft already had a
/// document history. Fresh legacy saves simply create/update the draft as before.
pub fn save_legacy_draft(
    conn: &Connection,
    project_id: &str,
    draft: drafts::ValidatedDraft,
) -> Result<drafts::DraftDocument, CoreError> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot begin legacy draft save: {err}")))?;
    let existing_id = draft.id.clone();
    let had_history = match existing_id.as_deref() {
        Some(id) => {
            conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM document_meta WHERE draft_id=?1)",
                [id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot inspect document meta: {err}")))?
            .unwrap_or(0)
                != 0
        }
        None => false,
    };
    let saved = drafts::save_draft(&tx, project_id, draft)?;
    if had_history {
        let (revision, head) = read_meta(&tx, &saved.id)?;
        append_revision(
            &tx,
            project_id,
            &saved,
            revision,
            head.as_deref(),
            "edit",
            "legacy drafts.save",
        )?;
    }
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit legacy draft save: {err}")))?;
    Ok(saved)
}

/// Helper kept public for tests/clients that need a compact list of project drafts with revisions.
pub fn list_documents_with_revisions(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(DraftSummary, i64)>, CoreError> {
    let drafts = drafts::list_drafts(conn, project_id)?.drafts;
    let mut result = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let (revision, _) = read_meta(conn, &draft.id)?;
        result.push((draft, revision));
    }
    Ok(result)
}

/// `discover.report.save` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveReportParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub payload: Value,
}

/// `discover.reports.list` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListReportsParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `discover.report.save`: persist one exportable discovery report (search, campus or AI rank).
/// A non-empty `projectId` must reference an existing project, else `not_found`.
pub fn save_report(conn: &Connection, params: SaveReportParams) -> Result<Value, CoreError> {
    let (project_id, kind, query, encoded) = crate::discover::validate_report_fields(
        params.project_id.as_deref(),
        &params.kind,
        &params.query,
        &params.payload,
    )?;
    if !project_id.is_empty() {
        let exists = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
                [&project_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|err| CoreError::storage(format!("cannot inspect project: {err}")))?
            != 0;
        if !exists {
            return Err(CoreError::not_found(format!(
                "project not found in the native database: {project_id}"
            )));
        }
    }
    let report = crate::discover::DiscoveryReport {
        id: uuid::Uuid::new_v4().to_string(),
        project_id,
        kind,
        query,
        payload: params.payload,
        created_at: now_iso8601(),
    };
    conn.execute(
        "INSERT INTO discovery_reports(id, project_id, kind, query, payload, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            report.id,
            report.project_id,
            report.kind,
            report.query,
            encoded,
            report.created_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot save discovery report: {err}")))?;
    Ok(json!({ "report": report }))
}

/// `discover.reports.list`: newest-first saved reports, optionally filtered by project.
/// A blank project id is treated as "all projects"; `limit` defaults to 20 and is clamped
/// to `1..=100`.
pub fn list_reports(
    conn: &Connection,
    project_id: Option<String>,
    limit: Option<i64>,
) -> Result<Value, CoreError> {
    let project_filter = crate::discover::normalize_project_id(project_id.as_deref());
    let limit = crate::discover::normalize_limit(limit);
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, kind, query, payload, created_at
             FROM discovery_reports
             WHERE (?1 IS NULL OR project_id = ?1)
             ORDER BY created_at DESC, rowid DESC
             LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare discovery reports: {err}")))?;
    let rows = stmt
        .query_map(params![project_filter, limit], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(|err| CoreError::storage(format!("cannot query discovery reports: {err}")))?;
    let mut reports = Vec::new();
    for row in rows {
        let (id, project_id, kind, query, payload, created_at) =
            row.map_err(|err| CoreError::storage(format!("cannot read discovery report: {err}")))?;
        let payload: Value = serde_json::from_str(&payload).map_err(|err| {
            CoreError::storage(format!(
                "stored discovery report payload is unreadable: {err}"
            ))
        })?;
        reports.push(crate::discover::DiscoveryReport {
            id,
            project_id,
            kind,
            query,
            payload,
            created_at,
        });
    }
    Ok(json!({ "reports": reports }))
}
