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
//!   deleteCitation`, `latex.status/compile`) against a local SQLite database.
//! - [`ffi`] exposes the C ABI (`sciark_core_invoke`, `sciark_core_free`,
//!   `sciark_core_version`) used by the WinUI 3 client.
//! - [`store`] owns the only database writer; migrations are additive.
//!
//! The examples in `tests/` are the executable form of `protocol/native-core-v1.md`.

pub mod annotated_pdf;
pub mod annotations;
pub mod bibtex;
pub mod campus;
pub mod citations;
pub mod dispatch;
pub mod drafts;
pub mod error;
pub mod ffi;
pub mod index;
pub mod latex;
pub mod literature;
pub mod model;
pub mod papers;
pub mod paths;
pub mod references;
pub mod settings;
pub mod storage;
pub mod store;
pub mod templates;
pub mod versions;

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
pub use dispatch::{invoke, Core, DispatchOutcome, VERSION};
pub use drafts::{
    DraftDocument, DraftSection, DraftSummary, GetDraftParams, ListDraftsParams, ListDraftsResult,
    SaveDraftParams,
};
pub use error::{CoreError, ErrorCode};
pub use index::{merge_with_database, projects_from_index};
pub use latex::{LatexCompileError, LatexCompileResult, LatexParams, LatexStatus};
pub use literature::sources as literature_sources;
pub use literature::{
    campus_sources as literature_campus_sources, CampusSource, CampusSourcesResult, SearchRecord,
    SourcesResult,
};
pub use model::{
    Bootstrap, CampusSchoolSelection, CampusSettings, CreateProjectParams, ProjectSummary,
    ResearchType, Settings, Stage, Theme, CONTRACT_VERSION,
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
pub use settings::load_settings;
pub use storage::{probe_writable, StorageKind};
pub use store::Store;
pub use templates::{DraftTemplate, TemplatesResult};
pub use versions::{
    DraftVersionSummary, ListVersionsParams, ListVersionsResult, RestoreParams, RestoreResult,
    SnapshotParams, SnapshotResult,
};

/// Contract version implemented by this crate (also reported by `core.version`).
pub const CONTRACT: u32 = CONTRACT_VERSION;
