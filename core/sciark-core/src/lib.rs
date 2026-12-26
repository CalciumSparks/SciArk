//! Shared SciArk core.
//!
//! One implementation of the native-core contract v1 for the Windows (WinUI 3),
//! Android (JNI) and Linux (GTK 4) clients:
//!
//! - [`Core`] dispatches JSON requests (`core.version`, `app.bootstrap`,
//!   `projects.list/open/create`, `settings.get`, `literature.sources/campusSources/search`,
//!   `papers.import/importRis/list/importPdf/pdf/bibtex/annotations/saveAnnotation/
//!   deleteAnnotation/annotatedPdf`,
//!   `drafts.list/get/save/templates/versions/snapshot/restore/citations/saveCitation/
//!   deleteCitation`, `latex.status/compile`, `ai.settings/saveSettings`) against a local
//!   SQLite database.
//! - [`ffi`] exposes the C ABI (`sciark_core_invoke`, `sciark_core_free`,
//!   `sciark_core_version`) used by the WinUI 3 client.
//! - [`store`] owns the only database writer; migrations are additive.
//!
//! The examples in `tests/` are the executable form of `protocol/native-core-v1.md`.

pub mod ai;
pub mod ai_usage;
pub mod analysis;
pub mod annotated_pdf;
pub mod annotations;
pub mod archive;
pub mod audit;
pub mod bibtex;
pub mod bilingual;
pub mod campus;
pub mod citations;
pub mod connectors;
pub mod deliverables;
pub mod discover;
pub mod dispatch;
pub mod drafts;
pub mod editor;
pub mod error;
pub mod evidence;
pub mod ffi;
pub mod figure;
pub mod fulltext;
pub mod index;
pub mod ingest;
pub mod jobs;
pub mod lan;
pub mod latex;
pub mod literature;
pub mod longform;
pub mod memory;
pub mod model;
pub mod model_profiles;
pub mod papers;
pub mod paths;
pub mod phase13;
pub mod phase14;
pub mod phase15;
pub mod phase16;
pub mod phase17;
pub mod phase18;
pub mod phase19;
pub mod phase20;
pub mod phase21;
pub mod plan;
pub mod practice;
pub mod reference;
pub mod references;
pub mod researchmap;
pub mod review;
pub mod screening;
pub mod settings;
pub mod skills;
pub mod statcheck;
pub mod storage;
pub mod store;
pub mod synthesis;
pub mod templates;
pub mod trace_v2;
pub mod update;
pub mod vcs;
pub mod versions;
pub mod workflow;
pub mod workspace;

pub use annotated_pdf::{
    write_annotated_pdf, AnnotatedPdfOptions, AnnotatedPdfParams, AnnotatedPdfResult, PageGeometry,
};
pub use annotations::{
    AnnotationsParams, AnnotationsResult, DeleteAnnotationParams, DeleteAnnotationResult,
    NormPoint, NormRect, PaperAnnotation, SaveAnnotationParams, SaveAnnotationResult,
};
pub use bibtex::{BibtexEntry, BibtexParams, BibtexResult};
pub use campus::{Access, Carsi, Platform, SchoolSummary, Stats, Unsupported, Vpn};
pub use citations::{
    CitationNode, CitationsParams, CitationsResult, DeleteCitationParams, DeleteCitationResult,
    SaveCitationParams, SaveCitationResult,
};
pub use connectors::{ConnectorSpec, RegistryResult};
pub use dispatch::{invoke, Core, DispatchOutcome, VERSION};
pub use drafts::{
    DraftDocument, DraftSection, DraftSummary, GetDraftParams, ListDraftsParams, ListDraftsResult,
    SaveDraftParams,
};
pub use error::{CoreError, ErrorCode};
pub use fulltext::{
    CapabilitiesResult, FullTextAttempt, FullTextRecord, SourceCapability, CAPABILITIES_SCHEMA,
};
pub use index::{merge_with_database, projects_from_index};
pub use jobs::{
    ClearJobsParams, ClearJobsResult, ComputeJob, CreateJobParams, GetJobParams, JobArtifact,
    JobEnvelope, JobKind, JobPatch, JobStatus, ListJobsParams, ListJobsResult,
    ReconcileInterruptedParams, ReconcileInterruptedResult, UpdateJobParams,
};
pub use lan::{
    AuditParams, AuditResult, ClearAccountResult, CreateInviteParams, CreateInviteResult,
    GrantsParams, GrantsResult, IdentityResult, ImportGrantParams, ImportGrantResult,
    ImportedGrantInput, LanAccount, LanAuditEvent, LanDevice, LanGrant, LanInvite,
    PeerAccountInput, PeerAccountLabel, PeerDeviceInput, RedeemInviteParams, RedeemInviteResult,
    RevokeGrantParams, RevokeGrantResult, SaveAccountParams, SaveAccountResult, SaveIdentityParams,
    SaveIdentityResult, TransferOwnershipParams, TransferOwnershipResult,
};
pub use latex::{LatexCompileError, LatexCompileResult, LatexParams, LatexStatus};
pub use literature::sources as literature_sources;
pub use literature::{
    campus_sources as literature_campus_sources, CampusSource, CampusSourcesResult, SearchRecord,
    SourcesResult,
};
pub use model::{
    AiSettings, Bootstrap, CampusSchoolSelection, CampusSettings, CreateProjectParams,
    ProjectSummary, ResearchType, Settings, Stage, Theme, AI_PROVIDERS, CONTRACT_VERSION,
    DEFAULT_AI_BASE_URL, DEFAULT_AI_MAX_TOKENS, DEFAULT_AI_MODEL, DEFAULT_AI_PROVIDER,
    DEFAULT_AI_TEMPERATURE, MAX_AI_BASE_URL_LEN, MAX_AI_MAX_TOKENS, MAX_AI_MODEL_LEN,
    MIN_AI_MAX_TOKENS,
};
pub use papers::{
    ImportPapersParams, ImportPdfParams, ImportPdfResult, ImportRecord, ImportResult,
    ImportRisParams, ListPage, ListPapersParams, ListPapersResult, PaperPdf, PaperPdfParams,
    PaperRecord, PaperSummary, ValidatedPdfImport, ValidatedRisImport,
};
pub use paths::CorePaths;
pub use references::{
    BibliographyEntry, BibliographyParams, BibliographyResult, RenumberMapping, RenumberParams,
    RenumberResult,
};
pub use settings::{
    load_ai_settings, load_settings, save_ai_settings, validate_ai_settings,
    validate_save_ai_settings, SaveAiSettingsParams,
};
pub use storage::{probe_writable, StorageKind};
pub use store::{
    ensure_workspace_dir, project_workspace_dir, validate_workspace_dir, Store,
    MAX_WORKSPACE_DIR_CHARS,
};
pub use templates::{DraftTemplate, TemplatesResult};
pub use update::{
    check_update, effective_github_repo, github_download_url, github_manifest_url,
    github_release_url, load_update_settings, parse_manifest, resolve_update_source,
    save_update_settings, validate_github_repo, validate_manifest_url,
    validate_save_update_settings, validate_source, CheckUpdateParams, CheckUpdateResult,
    ReleaseManifest, ReleaseVersion, ResolvedUpdateSource, SaveUpdateSettingsParams, UpdateAsset,
    UpdateSettings, ValidatedUpdateSettings, ASSET_PLATFORMS, CURRENT_VERSION, DEFAULT_GITHUB_REPO,
    MANIFEST_SCHEMA, MANIFEST_TIMEOUT, MAX_ASSET_BYTES, MAX_ASSET_FILE_CHARS,
    MAX_GITHUB_REPO_CHARS, MAX_MANIFEST_BYTES, MAX_MANIFEST_URL_CHARS, MAX_NOTES_CHARS,
};
pub use versions::{
    DraftVersionSummary, ListVersionsParams, ListVersionsResult, RestoreParams, RestoreResult,
    SnapshotParams, SnapshotResult,
};

/// Contract version implemented by this crate (also reported by `core.version`).
pub const CONTRACT: u32 = CONTRACT_VERSION;
