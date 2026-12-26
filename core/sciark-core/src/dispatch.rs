//! JSON request dispatcher.
//!
//! Every request is a self-contained JSON object; the dispatcher owns the transport
//! envelope and the method table from `protocol/native-core-v1.md`.

use serde_json::{json, Map, Value};

use std::path::PathBuf;

use crate::ai;
use crate::ai_usage;
use crate::analysis;
use crate::annotated_pdf;
use crate::annotations::{
    self, AnnotationsParams, AnnotationsResult, DeleteAnnotationParams, DeleteAnnotationResult,
    SaveAnnotationParams,
};
use crate::archive;
use crate::audit;
use crate::bibtex::{self, BibtexParams, BibtexResult};
use crate::bilingual;
use crate::campus;
use crate::citations::{
    self, CitationsParams, CitationsResult, DeleteCitationParams, DeleteCitationResult,
    SaveCitationParams,
};
use crate::connectors;
use crate::deliverables;
use crate::drafts::{self, GetDraftParams, ListDraftsParams, SaveDraftParams};
use crate::editor;
use crate::error::{CoreError, ErrorCode};
use crate::evidence;
use crate::figure;
use crate::fulltext;
use crate::index::{merge_with_database, projects_from_index};
use crate::ingest;
use crate::jobs::{
    self, ClearJobsParams, ClearJobsResult, CreateJobParams, GetJobParams, JobEnvelope,
    ListJobsParams, ListJobsResult, ReconcileInterruptedParams, ReconcileInterruptedResult,
    UpdateJobParams,
};
use crate::lan;
use crate::latex::{self, LatexParams};
use crate::literature::{self, parse_search_params};
use crate::longform;
use crate::memory;
use crate::model::{Bootstrap, CreateProjectParams, ProjectSummary, Settings, CONTRACT_VERSION};
use crate::model_profiles;
use crate::papers::{self, ImportPapersParams};
use crate::paths::{display_path, CorePaths};
use crate::phase13;
use crate::phase14;
use crate::phase15;
use crate::phase16;
use crate::phase17;
use crate::phase18;
use crate::phase19;
use crate::phase20;
use crate::phase21;
use crate::plan;
use crate::practice;
use crate::reference;
use crate::references;
use crate::researchmap;
use crate::review;
use crate::screening;
use crate::settings::{
    load_ai_settings, load_campus_school, load_settings, save_ai_settings, save_campus_selection,
    validate_save_ai_settings, SaveAiSettingsParams,
};
use crate::skills;
use crate::statcheck;
use crate::storage::attach_storage_data;
use crate::store::Store;
use crate::synthesis;
use crate::templates;
use crate::trace_v2;
use crate::update;
use crate::vcs;
use crate::versions::{self, ListVersionsParams, RestoreParams, SnapshotParams};
use crate::workflow;
use crate::workspace;

/// Crate version reported by `core.version` and `sciark_core_version()`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Result of decoding and dispatching one request.
///
/// `status` is the C ABI return value: `0` when a contract-shaped JSON response was
/// produced (including `ok: false` method errors), `1` when the envelope could not be
/// decoded. `2` (panic) is only produced by the C ABI layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOutcome {
    pub status: i32,
    pub body: String,
}

/// The shared core. Cheap to construct; each database call opens its own connection.
#[derive(Debug, Clone)]
pub struct Core {
    paths: CorePaths,
    store: Store,
}

impl Core {
    /// Resolve data directory and database from the process environment.
    pub fn from_env() -> Self {
        Self::new(CorePaths::from_env())
    }

    /// Build a core for explicit paths (tests, embedders, CLI overrides).
    pub fn new(paths: CorePaths) -> Self {
        let store = Store::new(paths.db_path.clone());
        Self { paths, store }
    }

    pub fn paths(&self) -> &CorePaths {
        &self.paths
    }

    /// Decode and dispatch one JSON request. Never panics for well-formed input and
    /// never returns a Rust error: contract errors are transported in the body.
    pub fn dispatch(&self, request: &str) -> DispatchOutcome {
        let root: Value = match serde_json::from_str(request) {
            Ok(value) => value,
            Err(err) => {
                return DispatchOutcome {
                    status: 1,
                    body: error_body(
                        Value::Null,
                        &CoreError::invalid_request(format!("request is not valid JSON: {err}")),
                    ),
                };
            }
        };

        let Value::Object(object) = root else {
            return DispatchOutcome {
                status: 1,
                body: error_body(
                    Value::Null,
                    &CoreError::invalid_request("request must be a JSON object"),
                ),
            };
        };

        let id = object.get("id").cloned().unwrap_or(Value::Null);
        let method = match object.get("method") {
            Some(Value::String(method)) if !method.trim().is_empty() => method.clone(),
            Some(Value::String(_)) => {
                return DispatchOutcome {
                    status: 1,
                    body: error_body(id, &CoreError::invalid_request("method must not be empty")),
                };
            }
            Some(_) => {
                return DispatchOutcome {
                    status: 1,
                    body: error_body(id, &CoreError::invalid_request("method must be a string")),
                };
            }
            None => {
                return DispatchOutcome {
                    status: 1,
                    body: error_body(id, &CoreError::invalid_request("missing method")),
                };
            }
        };

        // Contract methods take an object; be lenient with an omitted/null `params`.
        let params = match object.get("params") {
            Some(value) if !value.is_null() => value.clone(),
            _ => Value::Object(Map::new()),
        };

        match self.call(&method, params) {
            Ok(result) => DispatchOutcome {
                status: 0,
                body: ok_body(id, result),
            },
            Err(err) => DispatchOutcome {
                status: 0,
                body: error_body(id, &err),
            },
        }
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, CoreError> {
        match method {
            "core.version" => Ok(json!({
                "version": VERSION,
                "contract": CONTRACT_VERSION,
            })),
            "app.bootstrap" => {
                let bootstrap = self.bootstrap()?;
                to_value(&bootstrap, "bootstrap")
            }
            "projects.list" => {
                let projects = self.list_projects()?;
                to_value(&projects, "project list")
            }
            "projects.open" => {
                let id = required_id(&params)?;
                let project = self.open_project(&id)?;
                to_value(&project, "project")
            }
            "projects.create" => {
                let input: CreateProjectParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid projects.create params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                let project: ProjectSummary = self.store.create_project(&conn, input)?;
                let project = self.with_workspace_dir(project);
                to_value(&project, "project")
            }
            "projects.update" => {
                let input: workspace::UpdateProjectParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid projects.update params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                let project = workspace::update_project(&self.store, &conn, input)?;
                let project = self.with_workspace_dir(project);
                to_value(&project, "project")
            }
            "models.profiles.get" => {
                let result = model_profiles::load_profiles(&self.paths.data_dir);
                to_value(&result, "model profiles")
            }
            "models.profiles.save" => {
                let input: model_profiles::SaveProfileParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid models.profiles.save params: {err}"
                        ))
                    })?;
                let profile = model_profiles::save_profile(&self.paths.data_dir, input)?;
                Ok(json!({ "profile": profile }))
            }
            "models.profiles.delete" => {
                let input: model_profiles::DeleteProfileParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid models.profiles.delete params: {err}"
                        ))
                    })?;
                model_profiles::delete_profile(&self.paths.data_dir, input)
            }
            "document.get" => {
                let input: GetDraftParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid document.get params: {err}"))
                })?;
                let (project_id, draft_id) = drafts::validate_get(input)?;
                let conn = self.open_store_with_index()?;
                let result = workspace::get_document(&conn, &project_id, draft_id.as_deref())?;
                to_value(&result, "document")
            }
            "document.apply" => {
                let input: workspace::DocumentApplyParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid document.apply params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = workspace::apply_document(&conn, input)?;
                to_value(&result, "document")
            }
            "document.patchSection" => {
                let input: workspace::PatchSectionParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid document.patchSection params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = workspace::patch_section(&conn, input)?;
                to_value(&result, "document")
            }
            "document.history" | "revisions.list" => {
                let input: workspace::HistoryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid document.history params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                workspace::list_revisions(&conn, input)
            }
            "document.restore" | "revisions.restore" => {
                let input: workspace::RestoreRevisionParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid document.restore params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = workspace::restore_revision(&conn, input)?;
                to_value(&result, "document")
            }
            "index.sync" => {
                let input: evidence::StatusParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid index.sync params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = evidence::sync_passages(&conn, input.project_id.trim())?;
                to_value(&result, "index sync")
            }
            "index.status" => {
                let input: evidence::StatusParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid index.status params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::index_status(&conn, input)
            }
            "index.pending" => {
                let input: evidence::PendingVectorsParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid index.pending params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::pending_vectors(&conn, input)
            }
            "index.putVectors" => {
                let input: evidence::PutVectorsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid index.putVectors params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::put_vectors(&conn, input)
            }
            "search.query" => {
                let input: evidence::SearchParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid search.query params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::search(&conn, input)
            }
            "evidence.create" => {
                let input: evidence::CreateEvidenceParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid evidence.create params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let card = evidence::create_evidence(&conn, input)?;
                to_value(&card, "evidence card")
            }
            "evidence.list" => {
                let input: evidence::ListEvidenceParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid evidence.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::list_evidence(&conn, input)
            }
            "evidence.update" => {
                let input: evidence::UpdateEvidenceParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid evidence.update params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let card = evidence::update_evidence(&conn, input)?;
                to_value(&card, "evidence card")
            }
            "evidence.delete" => {
                let input: evidence::DeleteEvidenceParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid evidence.delete params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::delete_evidence(&conn, input)
            }
            "evidence.revalidate" => {
                let input: evidence::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid evidence.revalidate params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let card = evidence::revalidate_evidence(&conn, input)?;
                to_value(&card, "evidence card")
            }
            "claims.create" => {
                let input: evidence::CreateClaimParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid claims.create params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let link = evidence::create_claim(&conn, input)?;
                to_value(&link, "claim link")
            }
            "claims.list" => {
                let input: evidence::ListClaimsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid claims.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::list_claims(&conn, input)
            }
            "claims.decide" => {
                let input: evidence::DecideClaimParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid claims.decide params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let link = evidence::decide_claim(&conn, input)?;
                to_value(&link, "claim link")
            }
            "review.run" => {
                let input: review::ReviewRunParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid review.run params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = review::run_review(&conn, input)?;
                to_value(&result, "review")
            }
            "review.decide" => {
                let input: review::ReviewDecideParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid review.decide params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = review::decide(&conn, input)?;
                to_value(&result, "review decision")
            }
            "review.report" => {
                let input: audit::ReportParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid review.report params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = audit::report(&conn, input)?;
                to_value(&result, "review report")
            }
            "review.reports" => {
                let input: audit::ReportListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid review.reports params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = audit::list_reports(&conn, input)?;
                to_value(&result, "review report list")
            }
            "review.reportGet" => {
                let input: audit::ReportIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid review.reportGet params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = audit::get_report(&conn, input)?;
                to_value(&result, "review report")
            }
            "review.reportDelete" => {
                let input: audit::ReportIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid review.reportDelete params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = audit::delete_report(&conn, input)?;
                to_value(&result, "review report deletion")
            }
            "statcheck.run" => {
                let input: statcheck::RunParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid statcheck.run params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = statcheck::run(&conn, input)?;
                to_value(&result, "statcheck")
            }
            "integrity.report" => {
                let input: audit::IntegrityParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid integrity.report params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = audit::integrity_report(&conn, &self.paths.data_dir, input)?;
                to_value(&result, "integrity report")
            }
            "figure.save" => {
                let input: figure::SaveParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid figure.save params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = figure::save(&conn, input)?;
                to_value(&result, "figure")
            }
            "figure.list" => {
                let input: figure::ListParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid figure.list params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = figure::list(&conn, input)?;
                to_value(&result, "figure list")
            }
            "figure.get" => {
                let input: figure::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid figure.get params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = figure::get(&conn, input)?;
                to_value(&result, "figure")
            }
            "figure.delete" => {
                let input: figure::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid figure.delete params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = figure::delete(&conn, input)?;
                to_value(&result, "figure deletion")
            }
            "figure.revision.add" => {
                let input: figure::RevisionAddParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid figure.revision.add params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                figure::revision_add(&conn, input)
            }
            "figure.revision.list" => {
                let input: figure::RevisionListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid figure.revision.list params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                figure::revision_list(&conn, input)
            }
            "figure.revision.resolve" => {
                let input: figure::RevisionResolveParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid figure.revision.resolve params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                figure::revision_resolve(&conn, input)
            }
            "figure.exportPack" => {
                let input: figure::ExportPackParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid figure.exportPack params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                figure::export_pack(&conn, input)
            }
            "plan.list" => {
                let input: plan::ListParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.list params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::list(&conn, input)
            }
            "plan.create" => {
                let input: plan::CreateParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.create params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::create(&conn, input)
            }
            "plan.update" => {
                let input: plan::UpdateParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.update params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::update(&conn, input)
            }
            "plan.complete" => {
                let input: plan::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.complete params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::complete(&conn, input)
            }
            "plan.delete" => {
                let input: plan::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.delete params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::delete(&conn, input)
            }
            "plan.upcoming" => {
                let input: plan::UpcomingParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid plan.upcoming params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::upcoming(&conn, input)
            }
            "plan.exportIcs" => {
                let input: plan::ProjectParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid plan.exportIcs params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                plan::export_ics(&conn, input)
            }
            "trace.replay" => {
                let input: trace_v2::ReplayParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid trace.replay params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                trace_v2::replay(&conn, input)
            }
            "trace.export" => {
                let input: trace_v2::ExportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid trace.export params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                trace_v2::export(&conn, input)
            }
            "screening.set" => {
                let input: screening::SetParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid screening.set params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                screening::set(&conn, input)
            }
            "screening.get" => {
                let input: screening::GetParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid screening.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                screening::get(&conn, input)
            }
            "screening.list" => {
                let input: screening::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid screening.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                screening::list(&conn, input)
            }
            "screening.prisma" => {
                let input: screening::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid screening.prisma params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                screening::prisma(&conn, input)
            }
            "screening.exportCsv" => {
                let input: screening::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid screening.exportCsv params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                screening::export_csv(&conn, input)
            }
            "deliverable.list" => Ok(deliverables::list_templates()),
            "deliverable.build" => {
                let input: deliverables::BuildParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid deliverable.build params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                deliverables::build(&conn, input)
            }
            "deliverable.export" => {
                let input: deliverables::ExportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid deliverable.export params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let ws_dir = self.project_directory_for(&conn, &input.project_id)?;
                deliverables::export_to_workspace(&conn, &ws_dir, input)
            }
            "latex.lint" => {
                let input: deliverables::LintParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid latex.lint params: {err}"))
                    })?;
                deliverables::latex_lint(input)
            }
            "practice.deck.generate" => {
                let input: practice::GenerateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid practice.deck.generate params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::generate_deck(&conn, input)
            }
            "practice.due" => {
                let input: practice::DueParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid practice.due params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::list_due(&conn, input)
            }
            "practice.attempt" => {
                let input: practice::AttemptParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid practice.attempt params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::record_attempt(&conn, input)
            }
            "practice.stats" => {
                let input: practice::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid practice.stats params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::stats(&conn, input)
            }
            "notes.suggestEdit" => {
                let input: practice::SuggestNoteEditParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid notes.suggestEdit params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::suggest_note_edit(&conn, input)
            }
            "notes.applyBlockSuggestion" => {
                let input: practice::ApplyNoteSuggestionParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid notes.applyBlockSuggestion params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                practice::apply_note_suggestion(&conn, input)
            }
            "chat.session.create" => {
                let input: phase13::SessionCreateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid chat.session.create params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::session_create(&conn, input)
            }
            "chat.session.list" => {
                let input: phase13::SessionProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid chat.session.list params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::session_list(&conn, input)
            }
            "chat.session.get" => {
                let input: phase13::SessionIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid chat.session.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::session_get(&conn, input)
            }
            "chat.session.append" => {
                let input: phase13::SessionAppendParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid chat.session.append params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::session_append(&conn, input)
            }
            "chat.session.delete" => {
                let input: phase13::SessionIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid chat.session.delete params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::session_delete(&conn, input)
            }
            "papers.update" => {
                let input: phase13::PaperUpdateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.update params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::paper_update(&conn, input)
            }
            "papers.merge" => {
                let input: phase13::PaperMergeParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.merge params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::paper_merge(&conn, input)
            }
            "materials.importBatch" => {
                let input: phase13::BatchImportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid materials.importBatch params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let project_dir = self.project_directory_for(&conn, &input.project_id)?;
                phase13::import_batch(&conn, &self.paths.data_dir, &project_dir, input)
            }
            "redaction.get" => {
                let conn = self.open_store_with_index()?;
                phase13::redaction_get(&conn)
            }
            "redaction.save" => {
                let input: phase13::RedactionSaveParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid redaction.save params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase13::redaction_save(&conn, input)
            }
            "drafts.exportPrintHtml" => {
                let input: phase13::PrintHtmlParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.exportPrintHtml params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase13::export_print_html(&conn, input)
            }
            "reference.styles" => Ok(phase14::list_styles()),
            "reference.render" => {
                let input: phase14::RenderRefsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid reference.render params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::render_references(&conn, input)
            }
            "editor.suggestScope" => {
                let input: phase14::SuggestScopeParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.suggestScope params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::suggest_scope(&conn, input)
            }
            "editor.batchApply" => {
                let input: phase14::BatchApplyParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.batchApply params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::batch_apply(&conn, input)
            }
            "drafts.export" => {
                let input: phase14::ExportDraftParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid drafts.export params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let ws_dir = self.project_directory_for(&conn, &input.project_id)?;
                phase14::export_draft(&conn, &ws_dir, input)
            }
            "letter.draft" => {
                let input: phase14::LetterParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid letter.draft params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::letter_draft(&conn, input)
            }
            "figure.library" => {
                let input: phase14::FigureLibraryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid figure.library params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::figure_library(&conn, input)
            }
            "figure.evaluate" => {
                let input: phase14::FigureEvalParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid figure.evaluate params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase14::figure_evaluate(&conn, input)
            }
            "privacy.scan" => {
                let input: phase15::PrivacyScanParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid privacy.scan params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::privacy_scan(&conn, input)
            }
            "privacy.audit" => {
                let input: phase15::OptionalProjectParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid privacy.audit params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::privacy_audit(&conn, input)
            }
            "db.health" => {
                let conn = self.open_store_with_index()?;
                phase15::db_health(&conn, &self.paths.db_path)
            }
            "db.backup" => {
                let input: phase15::BackupParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid db.backup params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::db_backup(&conn, &self.paths.data_dir, input)
            }
            "db.restore" => {
                let input: phase15::RestoreParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid db.restore params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::db_restore(&conn, &self.paths.data_dir, input)
            }
            "project.export" => {
                let input: phase15::ProjectExportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid project.export params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let ws_dir = self.project_directory_for(&conn, &input.project_id)?;
                phase15::project_export(&conn, &ws_dir, input)
            }
            "project.import" => {
                let input: phase15::ProjectImportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid project.import params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::project_import(&conn, input)
            }
            "project.relocate" => {
                let input: phase15::ProjectRelocateParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid project.relocate params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::project_relocate(&conn, input)
            }
            "share.create" => {
                let input: phase15::ShareCreateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid share.create params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase15::share_create(&conn, input)
            }
            "share.list" => {
                let input: phase15::ShareListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid share.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase15::share_list(&conn, input)
            }
            "share.revoke" => {
                let input: phase15::ShareRevokeParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid share.revoke params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase15::share_revoke(&conn, input)
            }
            "share.read" => {
                let input: phase15::ShareReadParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid share.read params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase15::share_read(&conn, input)
            }
            "sandbox.seedDemo" => {
                let input: phase16::SeedDemoParams = if params.is_null() {
                    phase16::SeedDemoParams::default()
                } else {
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid sandbox.seedDemo params: {err}"))
                    })?
                };
                let conn = self.open_store_with_index()?;
                phase16::seed_demo(&conn, input)
            }
            "pdf.parsers" => Ok(phase17::list_parsers()),
            "pdf.ingestStructured" => {
                let input: phase17::IngestStructuredParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid pdf.ingestStructured params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase17::ingest_structured(&conn, input)
            }
            "evidence.locateBbox" => {
                let input: phase17::LocateBboxParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid evidence.locateBbox params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase17::locate_bbox(&conn, input)
            }
            "clipper.pair" => {
                let input: phase17::ClipperPairParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid clipper.pair params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase17::clipper_pair(&conn, input)
            }
            "clipper.ingest" => {
                let input: phase17::ClipperIngestParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid clipper.ingest params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                phase17::clipper_ingest(&conn, input)
            }
            "extract.table.create" => {
                let input: phase18::CreateTableParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.create params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::create_table(&conn, input)
            }
            "extract.table.list" => {
                let input: phase18::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.list params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::list_tables(&conn, input)
            }
            "extract.table.get" => {
                let input: phase18::TableIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.get params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::get_table(&conn, input)
            }
            "extract.table.setCell" => {
                let input: phase18::SetCellParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.setCell params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::set_cell(&conn, input)
            }
            "extract.table.verify" => {
                let input: phase18::TableIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.verify params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::verify_table(&conn, input)
            }
            "extract.table.exportCsv" => {
                let input: phase18::TableIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid extract.table.exportCsv params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::export_table_csv(&conn, input)
            }
            "citations.graph.upsert" => {
                let input: phase18::UpsertEdgeParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid citations.graph.upsert params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::upsert_citation_edge(&conn, input)
            }
            "citations.graph.traverse" => {
                let input: phase18::TraverseParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid citations.graph.traverse params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::traverse_citations(&conn, input)
            }
            "citations.graph.consensus" => {
                let input: phase18::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid citations.graph.consensus params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase18::consensus_meter(&conn, input)
            }
            "rerank.status" => Ok(phase18::rerank_status()),
            "rerank.score" => {
                let input: phase18::RerankScoreParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid rerank.score params: {err}"))
                    })?;
                phase18::rerank_score(input)
            }
            "csl.styles" => Ok(phase19::csl_styles()),
            "csl.validate" => {
                let input: phase19::CslValidateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid csl.validate params: {err}"))
                    })?;
                phase19::csl_validate(input)
            }
            "csl.render" => {
                let input: phase19::CslRenderParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid csl.render params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase19::csl_render(&conn, input)
            }
            "migrate.zotero" => {
                let input: phase19::MigrateZoteroParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid migrate.zotero params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase19::migrate_zotero(&conn, input)
            }
            "migrate.noteexpress" => {
                let input: phase19::MigrateNoteExpressParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid migrate.noteexpress params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase19::migrate_noteexpress(&conn, input)
            }
            "drafts.exportTypst" => {
                let input: phase19::DraftExportIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.exportTypst params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase19::export_typst(&conn, input)
            }
            "drafts.exportDocx" => {
                let input: phase19::DraftExportIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.exportDocx params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let ws_dir = self.project_directory_for(&conn, &input.project_id)?;
                phase19::export_docx_zip(&conn, &ws_dir, input)
            }
            "obsidian.exportVault" => {
                let input: phase19::ObsidianExportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid obsidian.exportVault params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let ws_dir = self.project_directory_for(&conn, &input.project_id)?;
                phase19::obsidian_export_vault(&conn, &ws_dir, input)
            }
            "obsidian.diffImport" => {
                let input: phase19::ObsidianDiffParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid obsidian.diffImport params: {err}"
                        ))
                    })?;
                phase19::obsidian_diff_import(input)
            }
            "sync.exportDelta" => {
                let input: phase20::ExportDeltaParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid sync.exportDelta params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::export_delta(&conn, input)
            }
            "sync.applyDelta" => {
                let input: phase20::ApplyDeltaParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid sync.applyDelta params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::apply_delta(&conn, input)
            }
            "sync.conflicts" => {
                let input: phase20::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid sync.conflicts params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::list_conflicts(&conn, input)
            }
            "sync.resolveConflict" => {
                let input: phase20::ResolveConflictParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid sync.resolveConflict params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::resolve_conflict(&conn, input)
            }
            "data.bind" => {
                let input: phase20::DataBindParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid data.bind params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::data_bind(&conn, input)
            }
            "data.list" => {
                let input: phase20::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid data.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::data_list(&conn, input)
            }
            "data.check" => {
                let input: phase20::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid data.check params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::data_check(&conn, input)
            }
            "data.reconcile" => {
                let input: phase20::ReconcileParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid data.reconcile params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase20::data_reconcile(&conn, input)
            }
            "compliance.templates" => Ok(phase21::compliance_templates()),
            "compliance.passport" => {
                let input: phase21::PassportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid compliance.passport params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                phase21::compliance_passport(&conn, input)
            }
            "mcp.client.approve" => {
                let input: phase21::ApproveClientParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid mcp.client.approve params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                phase21::mcp_client_approve(&conn, input)
            }
            "mcp.client.list" => {
                let conn = self.open_store_with_index()?;
                phase21::mcp_client_list(&conn)
            }
            "mcp.client.revoke" => {
                let input: phase21::RevokeClientParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid mcp.client.revoke params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                phase21::mcp_client_revoke(&conn, input)
            }
            "perf.benchmark" => {
                let conn = self.open_store_with_index()?;
                phase21::perf_benchmark(&conn)
            }
            "figure.colorCheck" => {
                let input: figure::ColorCheckParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid figure.colorCheck params: {err}"
                        ))
                    })?;
                let result = figure::color_check(input)?;
                to_value(&result, "color check")
            }
            "papers.preflight" => {
                let input: annotated_pdf::PreflightParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.preflight params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = annotated_pdf::preflight(&conn, &self.paths.data_dir, input)?;
                to_value(&result, "PDF preflight")
            }
            "synthesis.matrix" => {
                let input: synthesis::SynthesisParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid synthesis.matrix params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = synthesis::matrix(&conn, input)?;
                to_value(&result, "synthesis matrix")
            }
            "synthesis.graph" => {
                let input: synthesis::SynthesisParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid synthesis.graph params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = synthesis::graph(&conn, input)?;
                to_value(&result, "synthesis graph")
            }
            "synthesis.conflicts" => {
                let input: synthesis::SynthesisParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid synthesis.conflicts params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = synthesis::conflicts(&conn, input)?;
                to_value(&result, "synthesis conflicts")
            }
            "synthesis.recompute" => {
                let input: synthesis::RecomputeParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid synthesis.recompute params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = synthesis::recompute(&conn, input)?;
                to_value(&result, "synthesis recompute")
            }
            "researchmap.generate" => {
                let input: researchmap::GenerateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid researchmap.generate params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                researchmap::generate_result(&conn, input)
            }
            "researchmap.save" => {
                let input: researchmap::GenerateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid researchmap.save params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                researchmap::save(&conn, input)
            }
            "researchmap.list" => {
                let input: researchmap::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid researchmap.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                researchmap::list(&conn, input)
            }
            "researchmap.get" => {
                let input: researchmap::IdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid researchmap.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                researchmap::get(&conn, input)
            }
            "researchmap.delete" => {
                let input: researchmap::IdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid researchmap.delete params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                researchmap::delete(&conn, input)
            }
            "researchmap.diff" => {
                let input: researchmap::DiffParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid researchmap.diff params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let result = researchmap::diff(&conn, input)?;
                to_value(&result, "research map diff")
            }
            "settings.get" => {
                let settings: Settings = load_settings(&self.paths.data_dir);
                to_value(&settings, "settings")
            }
            "ai.settings" => {
                let settings = load_ai_settings(&self.paths.data_dir);
                Ok(json!({ "settings": settings }))
            }
            "ai.saveSettings" => {
                let input: SaveAiSettingsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid ai.saveSettings params: {err}"))
                    })?;
                let settings = validate_save_ai_settings(input)?;
                let saved = save_ai_settings(&self.paths.data_dir, &settings)?;
                Ok(json!({ "settings": saved }))
            }
            "ai.tasks.list" => Ok(ai::list_tasks()),
            "ai.context.estimate" => ai::estimate_context(params),
            "memory.list" => {
                let input: memory::ListParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid memory.list params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::list(&conn, input)
            }
            "memory.refresh" => {
                let input: memory::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid memory.refresh params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::refresh(&conn, input)
            }
            "memory.update" => {
                let input: memory::UpdateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid memory.update params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::update(&conn, input)
            }
            "memory.delete" => {
                let input: memory::DeleteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid memory.delete params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::delete(&conn, input)
            }
            "memory.graph" => {
                let input: memory::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid memory.graph params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::graph(&conn, input)
            }
            "memory.export" => {
                let input: memory::ExportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid memory.export params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                memory::export(&conn, input)
            }
            "skills.list" => skills::list(&self.paths.data_dir),
            "skills.get" => {
                let input: skills::NameParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid skills.get params: {err}"))
                })?;
                skills::get(&self.paths.data_dir, input)
            }
            "skills.save" => {
                let input: skills::SaveParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid skills.save params: {err}"))
                })?;
                skills::save(&self.paths.data_dir, input)
            }
            "skills.delete" => {
                let input: skills::NameParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid skills.delete params: {err}"))
                })?;
                skills::delete(&self.paths.data_dir, input)
            }
            "skills.validate" => skills::validate(params),
            "workflow.templates" => Ok(workflow::templates()),
            "workflow.create" => {
                let input: workflow::CreateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid workflow.create params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::create(&conn, input)
            }
            "workflow.list" => {
                let input: workflow::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid workflow.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::list(&conn, input)
            }
            "workflow.get" => {
                let input: workflow::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid workflow.get params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::get(&conn, input)
            }
            "workflow.updateCheckpoint" => {
                let input: workflow::CheckpointParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid workflow.updateCheckpoint params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::update_checkpoint(&conn, input)
            }
            "workflow.rerunStep" => {
                let input: workflow::StepParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid workflow.rerunStep params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::rerun_step(&conn, input)
            }
            "workflow.cancel" => {
                let input: workflow::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid workflow.cancel params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::cancel(&conn, input)
            }
            "workflow.stepArtifact" => {
                let input: workflow::StepParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid workflow.stepArtifact params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                workflow::step_artifact(&conn, input)
            }
            "ai.tasks.prepare" => {
                let input: ai::PrepareParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid ai.tasks.prepare params: {err}"))
                })?;
                ai::prepare(input)
            }
            "ai.verify" => ai::verify(params),
            "ai.usage.record" => {
                let input: ai_usage::RecordUsageParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid ai.usage.record params: {err}"))
                    })?;
                let project_id = input
                    .project_id
                    .clone()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let conn = self.open_store_with_index()?;
                if !project_id.is_empty() {
                    require_project(self, &conn, &project_id)?;
                }
                ai_usage::record_usage(&conn, input)
            }
            "ai.usage.summary" => {
                let input: ai_usage::SummaryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid ai.usage.summary params: {err}"))
                    })?;
                let project_id = input
                    .project_id
                    .clone()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let conn = self.open_store_with_index()?;
                if !project_id.is_empty() {
                    require_project(self, &conn, &project_id)?;
                }
                ai_usage::summarize(&conn, &self.paths.data_dir, input)
            }
            "ai.budget.get" => Ok(ai_usage::get_budget(&self.paths.data_dir)),
            "ai.budget.set" => {
                let input: ai_usage::SetBudgetParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid ai.budget.set params: {err}"))
                    })?;
                ai_usage::set_budget(&self.paths.data_dir, input)
            }
            "app.updateSettings" => {
                let settings = update::load_update_settings(&self.paths.data_dir);
                Ok(json!({ "settings": settings }))
            }
            "app.saveUpdateSettings" => {
                let input: update::SaveUpdateSettingsParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid app.saveUpdateSettings params: {err}"
                        ))
                    })?;
                let current = update::load_update_settings(&self.paths.data_dir);
                let settings = update::validate_save_update_settings(&current, input)?;
                let saved = update::save_update_settings(&self.paths.data_dir, &settings)?;
                Ok(json!({ "settings": saved }))
            }
            "app.checkUpdate" => {
                let input: update::CheckUpdateParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid app.checkUpdate params: {err}"))
                    })?;
                let result = update::check_update(&self.paths.data_dir, input)?;
                to_value(&result, "update check result")
            }
            "latex.status" => {
                let status = latex::status(&self.paths.data_dir);
                to_value(&status, "latex status")
            }
            "latex.compile" => {
                let params: LatexParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid latex.compile params: {err}"))
                })?;
                let source = latex::validate(params)?;
                let status = latex::status(&self.paths.data_dir);
                let result = latex::compile(&status, &source)?;
                to_value(&result, "latex compile result")
            }
            "literature.sources" => to_value(&literature::sources(), "literature sources"),
            "literature.campusSources" => to_value(&literature::campus_sources(), "campus sources"),
            "campus.registry" => campus::registry_result(),
            "campus.searchSchools" => campus::search_schools(params),
            "campus.school" => campus::school_detail(params),
            "campus.deriveEntry" => campus::derive_entry(params),
            "campus.selectedSchool" => {
                let school = load_campus_school(&self.paths.data_dir);
                Ok(json!({ "school": school }))
            }
            "campus.applySchool" => {
                let selection = campus::selection_from_params(params)?;
                let settings = save_campus_selection(&self.paths.data_dir, &selection)?;
                Ok(json!({ "school": selection, "settings": settings }))
            }
            "campus.pageSchemaContract" => Ok(campus::page_schema_contract()),
            "campus.proposePageSchema" => campus::page_schema::propose(&params),
            "campus.pageSchemas" => campus::page_schema::list(&self.paths.data_dir),
            "campus.savePageSchema" => campus::page_schema::save(&self.paths.data_dir, &params),
            "campus.deletePageSchema" => campus::page_schema::delete(&self.paths.data_dir, &params),
            "campus.calibration" => campus::calibration_result(),
            "discover.report.save" => {
                let input: workspace::SaveReportParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid discover.report.save params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                workspace::save_report(&conn, input)
            }
            "discover.reports.list" => {
                let input: workspace::ListReportsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid discover.reports.list params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                workspace::list_reports(&conn, input.project_id, input.limit)
            }
            "literature.search" => {
                let params = parse_search_params(&params)?;
                let result = literature::search(&params)?;
                to_value(&result, "literature search result")
            }
            "papers.import" => {
                let input: ImportPapersParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid papers.import params: {err}"))
                })?;
                let (project_id, records) = papers::validate_import(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {project_id}"
                    )));
                }
                let result = papers::import_papers(&conn, &project_id, &records)?;
                to_value(&result, "papers import result")
            }
            "papers.importRis" => {
                let input: papers::ImportRisParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.importRis params: {err}"))
                    })?;
                let input = papers::validate_import_ris(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &input.project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {}",
                        input.project_id
                    )));
                }
                let result = papers::import_ris(&conn, &input.project_id, &input.records)?;
                to_value(&result, "papers import RIS result")
            }
            "papers.importPdf" => {
                let input: papers::ImportPdfParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.importPdf params: {err}"))
                    })?;
                let input = papers::validate_import_pdf(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &input.project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {}",
                        input.project_id
                    )));
                }
                let result = papers::import_pdf(&conn, &self.paths.data_dir, &input)?;
                to_value(&result, "papers import PDF result")
            }
            "papers.pdf" => {
                let input: papers::PaperPdfParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.pdf params: {err}"))
                    })?;
                let (project_id, paper_id) = papers::validate_pdf_params(input)?;
                if !self.paths.db_path.exists() {
                    return Err(CoreError::not_found(format!(
                        "paper not found in the native database: {paper_id}"
                    )));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = papers::paper_pdf(&conn, &self.paths.data_dir, &project_id, &paper_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "paper PDF")
            }
            "papers.list" => {
                let input: papers::ListPapersParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid papers.list params: {err}"))
                    })?;
                let (project_id, page) = papers::validate_list(input)?;
                if !self.paths.db_path.exists() {
                    // Pure read of a profile that never imported a paper: do not create a
                    // database as a side effect of listing.
                    return to_value(&papers::ListPapersResult::default(), "papers list");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = papers::list_papers(&conn, &project_id, page)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "papers list")
            }
            "drafts.list" => {
                let input: ListDraftsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.list params: {err}"))
                })?;
                let project_id = drafts::validate_list(input)?;
                if !self.paths.db_path.exists() {
                    // A profile that never saved a draft has no database; listing must not
                    // create one as a side effect.
                    return to_value(&drafts::ListDraftsResult::default(), "draft list");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = drafts::list_drafts(&conn, &project_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "draft list")
            }
            "drafts.get" => {
                let input: GetDraftParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.get params: {err}"))
                })?;
                let (project_id, draft_id) = drafts::validate_get(input)?;
                if !self.paths.db_path.exists() {
                    return Err(draft_not_found(&project_id, draft_id.as_deref()));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let draft = drafts::get_draft(&conn, &project_id, draft_id.as_deref())
                    .map_err(|err| self.with_index_storage_data(err))?;
                match draft {
                    Some(draft) => to_value(&draft, "draft"),
                    None => Err(draft_not_found(&project_id, draft_id.as_deref())),
                }
            }
            "drafts.save" => {
                let input: SaveDraftParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.save params: {err}"))
                })?;
                let (project_id, draft) = drafts::validate_save(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {project_id}"
                    )));
                }
                let saved = workspace::save_legacy_draft(&conn, &project_id, draft)?;
                to_value(&saved, "draft")
            }
            "drafts.templates" => to_value(&templates::templates(), "draft templates"),
            "drafts.versions" => {
                let input: ListVersionsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.versions params: {err}"))
                })?;
                let (project_id, draft_id) = versions::validate_list(input)?;
                if !self.paths.db_path.exists() {
                    return Err(CoreError::not_found(format!("draft not found: {draft_id}")));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = versions::list_versions(&conn, &project_id, &draft_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "draft versions")
            }
            "drafts.snapshot" => {
                let input: SnapshotParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.snapshot params: {err}"))
                })?;
                let (project_id, draft_id, label) = versions::validate_snapshot(input)?;
                let conn = self.open_store_with_index()?;
                let result = versions::snapshot(&conn, &project_id, &draft_id, &label)?;
                to_value(&result, "draft snapshot")
            }
            "drafts.restore" => {
                let input: RestoreParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.restore params: {err}"))
                })?;
                let (project_id, draft_id, version_id) = versions::validate_restore(input)?;
                let conn = self.open_store_with_index()?;
                let result = versions::restore(&conn, &project_id, &draft_id, &version_id)?;
                to_value(&result, "restored draft")
            }
            "papers.bibtex" => {
                let input: BibtexParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid papers.bibtex params: {err}"))
                })?;
                let (project_id, ids) = bibtex::validate(input)?;
                if !self.paths.db_path.exists() {
                    if ids.is_empty() {
                        return to_value(&BibtexResult::default(), "bibtex result");
                    }
                    return Err(CoreError::not_found(format!(
                        "paper not found in the native database: {}",
                        ids[0]
                    )));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = bibtex::bibtex(&conn, &project_id, &ids)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "bibtex result")
            }
            "papers.annotations" => {
                let input: AnnotationsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid papers.annotations params: {err}"))
                })?;
                let (project_id, paper_id) = annotations::validate_annotations(input)?;
                if !self.paths.db_path.exists() {
                    // Pure read of a profile without an annotation layer: no migration.
                    return to_value(&AnnotationsResult::default(), "paper annotations");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let list = annotations::list_annotations(&conn, &project_id, &paper_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(
                    &AnnotationsResult { annotations: list },
                    "paper annotations",
                )
            }
            "papers.saveAnnotation" => {
                let input: SaveAnnotationParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid papers.saveAnnotation params: {err}"
                        ))
                    })?;
                let (project_id, paper_id, annotation) = annotations::validate_save(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {project_id}"
                    )));
                }
                let saved =
                    annotations::save_annotation(&conn, &project_id, &paper_id, annotation)?;
                to_value(&saved, "saved paper annotation")
            }
            "papers.deleteAnnotation" => {
                let input: DeleteAnnotationParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid papers.deleteAnnotation params: {err}"
                        ))
                    })?;
                let (project_id, paper_id, id) = annotations::validate_delete(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(
                        &DeleteAnnotationResult::default(),
                        "deleted paper annotation",
                    );
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let deleted = annotations::delete_annotation(&conn, &project_id, &paper_id, &id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&deleted, "deleted paper annotation")
            }
            "papers.annotatedPdf" => {
                let input: annotated_pdf::AnnotatedPdfParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid papers.annotatedPdf params: {err}"
                        ))
                    })?;
                let (project_id, paper_id) =
                    annotations::validate_paper_params(&input.project_id, &input.paper_id)?;
                let options = annotated_pdf::AnnotatedPdfOptions {
                    pages: input.pages,
                    include_notes: input.include_notes.unwrap_or(true),
                };
                if !self.paths.db_path.exists() {
                    return Err(CoreError::not_found(format!(
                        "paper not found in the native database: {paper_id}"
                    )));
                }
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &project_id)?;
                let Some(project) = existing else {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {project_id}"
                    )));
                };
                let pdf_path =
                    papers::paper_pdf_path(&conn, &self.paths.data_dir, &project_id, &paper_id)?;
                let list = annotations::list_annotations(&conn, &project_id, &paper_id)?;
                let directory = self.project_directory(&project)?;
                let exported = annotated_pdf::write_annotated_pdf(
                    &pdf_path, &directory, &paper_id, &list, &options,
                )?;
                to_value(&exported, "annotated PDF")
            }
            "drafts.citations" => {
                let input: CitationsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.citations params: {err}"))
                })?;
                let (project_id, draft_id) = citations::validate_citations(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&CitationsResult::default(), "draft citations");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let list = citations::list_citations(&conn, &project_id, &draft_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&CitationsResult { citations: list }, "draft citations")
            }
            "drafts.bibliography" => {
                let input: references::BibliographyParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.bibliography params: {err}"
                        ))
                    })?;
                let (project_id, draft_id) =
                    citations::validate_draft_params(&input.project_id, &input.draft_id)?;
                if !self.paths.db_path.exists() {
                    return Err(draft_not_found(&project_id, Some(&draft_id)));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = references::bibliography(&conn, &project_id, &draft_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "bibliography")
            }
            "drafts.renumberCitations" => {
                let input: references::RenumberParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.renumberCitations params: {err}"
                        ))
                    })?;
                let (_project_id, _draft_id) =
                    citations::validate_draft_params(&input.project_id, &input.draft_id)?;
                if !self.paths.db_path.exists() {
                    // Without a ledger every marker is an orphan and the text is unchanged.
                    return to_value(
                        &references::renumber(&[], &input.text),
                        "renumbered draft text",
                    );
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let nodes = citations::list_citations(&conn, &_project_id, &_draft_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = references::renumber(&nodes, &input.text);
                to_value(&result, "renumbered draft text")
            }
            "drafts.saveCitation" => {
                let input: SaveCitationParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid drafts.saveCitation params: {err}"))
                })?;
                let (project_id, draft_id, citation) = citations::validate_save(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {project_id}"
                    )));
                }
                let saved = citations::save_citation(&conn, &project_id, &draft_id, citation)?;
                to_value(&saved, "saved citation")
            }
            "drafts.deleteCitation" => {
                let input: DeleteCitationParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid drafts.deleteCitation params: {err}"
                        ))
                    })?;
                let (project_id, draft_id, id) = citations::validate_delete(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&DeleteCitationResult::default(), "deleted citation");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let deleted = citations::delete_citation(&conn, &project_id, &draft_id, &id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&deleted, "deleted citation")
            }
            "jobs.create" => {
                let input: CreateJobParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid jobs.create params: {err}"))
                })?;
                let (project_id, job) = jobs::validate_create(input)?;
                let conn = self.open_store_with_index()?;
                let job = jobs::create_job(&conn, &project_id, job)?;
                to_value(&JobEnvelope { job }, "compute job")
            }
            "jobs.list" => {
                let input: ListJobsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid jobs.list params: {err}"))
                })?;
                let (project_id, limit) = jobs::validate_list(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&ListJobsResult::default(), "compute jobs");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let jobs = jobs::list_jobs(&conn, &project_id, limit)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&ListJobsResult { jobs }, "compute jobs")
            }
            "jobs.get" => {
                let input: GetJobParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid jobs.get params: {err}"))
                })?;
                let (project_id, job_id) = jobs::validate_get(input)?;
                if !self.paths.db_path.exists() {
                    return Err(CoreError::not_found(format!("job not found: {job_id}")));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let job = jobs::get_job(&conn, &project_id, &job_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                match job {
                    Some(job) => to_value(&JobEnvelope { job }, "compute job"),
                    None => Err(CoreError::not_found(format!("job not found: {job_id}"))),
                }
            }
            "jobs.update" => {
                let input: UpdateJobParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid jobs.update params: {err}"))
                })?;
                let (project_id, job_id, patch) = jobs::validate_update(input)?;
                if !self.paths.db_path.exists() {
                    return Err(CoreError::not_found(format!("job not found: {job_id}")));
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let job = jobs::update_job(&conn, &project_id, &job_id, patch)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&JobEnvelope { job }, "compute job")
            }
            "jobs.clear" => {
                let input: ClearJobsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid jobs.clear params: {err}"))
                })?;
                let (project_id, job_ids) = jobs::validate_clear(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&ClearJobsResult::default(), "cleared compute jobs");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let removed = jobs::clear_jobs(&conn, &project_id, job_ids.as_deref())
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&ClearJobsResult { removed }, "cleared compute jobs")
            }
            "jobs.reconcileInterrupted" => {
                let input: ReconcileInterruptedParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid jobs.reconcileInterrupted params: {err}"
                        ))
                    })?;
                let project_id = jobs::validate_reconcile(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(
                        &ReconcileInterruptedResult::default(),
                        "reconciled compute jobs",
                    );
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let interrupted = jobs::reconcile_interrupted(&conn, &project_id)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(
                    &ReconcileInterruptedResult { interrupted },
                    "reconciled compute jobs",
                )
            }
            "connector.registry" => {
                let result = connectors::registry();
                to_value(&result, "connector registry")
            }
            "connector.record" => {
                let input: connectors::RecordConnectorParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid connector.record params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let event = connectors::record(&conn, input)?;
                let result = connectors::RecordConnectorResult { event };
                to_value(&result, "recorded connector event")
            }
            "connector.events" => {
                let input: connectors::ConnectorEventsParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid connector.events params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = connectors::events(&conn, input)?;
                to_value(&result, "connector events")
            }
            "run.start" => {
                let input: connectors::StartRunParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid run.start params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let run = connectors::start(&conn, input)?;
                let result = connectors::StartRunResult { run };
                to_value(&result, "started workflow run")
            }
            "run.frame" => {
                let input: connectors::AppendFrameParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid run.frame params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let frame = connectors::frame(&conn, input)?;
                let result = connectors::AppendFrameResult { frame };
                to_value(&result, "appended run frame")
            }
            "run.finish" => {
                let input: connectors::FinishRunParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid run.finish params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let run = connectors::finish(&conn, input)?;
                let result = connectors::FinishRunResult { run };
                to_value(&result, "finished workflow run")
            }
            "run.list" => {
                let input: connectors::ListRunsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid run.list params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = connectors::list(&conn, input)?;
                to_value(&result, "workflow runs")
            }
            "run.frames" => {
                let input: connectors::FramesParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid run.frames params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = connectors::frames(&conn, input)?;
                to_value(&result, "workflow run frames")
            }
            "trace.timeline" => {
                let input: connectors::TimelineParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid trace.timeline params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = connectors::timeline(&conn, input)?;
                to_value(&result, "project trace timeline")
            }
            "fulltext.capabilities" => {
                let result = fulltext::capabilities();
                to_value(&result, "full-text capabilities")
            }
            "fulltext.get" => {
                let input: fulltext::PaperParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid fulltext.get params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::get(&conn, input)?;
                to_value(&result, "full-text record")
            }
            "fulltext.read" => {
                let input: fulltext::PaperParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid fulltext.read params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::read(&conn, input)?;
                to_value(&result, "full-text record and text")
            }
            "fulltext.list" => {
                let input: fulltext::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid fulltext.list params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::list(&conn, input)?;
                to_value(&result, "full-text records")
            }
            "fulltext.begin" => {
                let input: fulltext::BeginParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid fulltext.begin params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::begin(&conn, input)?;
                to_value(&result, "started full-text fetch")
            }
            "fulltext.finish" => {
                let input: fulltext::FinishParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid fulltext.finish params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::finish(&conn, input)?;
                to_value(&result, "finished full-text fetch")
            }
            "fulltext.attempts" => {
                let input: fulltext::AttemptsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid fulltext.attempts params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = fulltext::attempts(&conn, input)?;
                to_value(&result, "full-text attempts")
            }
            "analysis.get" => {
                let input: analysis::PaperParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid analysis.get params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = analysis::get(&conn, input)?;
                to_value(&result, "paper analysis")
            }
            "analysis.run" => {
                let input: analysis::PaperParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid analysis.run params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = analysis::run(&conn, input)?;
                to_value(&result, "stored paper analysis")
            }
            "analysis.save" => {
                let input: analysis::PaperParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid analysis.save params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = analysis::save(&conn, input)?;
                to_value(&result, "stored paper analysis")
            }
            "analysis.list" => {
                let input: analysis::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid analysis.list params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = analysis::list(&conn, input)?;
                to_value(&result, "paper analyses")
            }
            "analysis.coverage" => {
                let input: analysis::CoverageParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid analysis.coverage params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = analysis::coverage(&conn, &project_id)?;
                to_value(&result, "topic coverage")
            }
            "editor.diagnostics" => {
                let input: editor::SectionParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.diagnostics params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::diagnostics(&conn, input)?;
                to_value(&result, "paragraph diagnostics")
            }
            "editor.suggest" => {
                let input: editor::SectionParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid editor.suggest params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::suggest(&conn, input)?;
                to_value(&result, "rule suggestions")
            }
            "editor.createSuggestion" => {
                let input: editor::CreateSuggestionParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.createSuggestion params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::create_suggestion(&conn, input)?;
                to_value(&result, "suggestion")
            }
            "editor.listSuggestions" => {
                let input: editor::ListSuggestionsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.listSuggestions params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::list_suggestions(&conn, input)?;
                to_value(&result, "suggestions")
            }
            "editor.decide" => {
                let input: editor::DecideParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid editor.decide params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::decide(&conn, input)?;
                if result.applied {
                    if let Some(draft) = result.draft.as_ref() {
                        workspace::note_external_change(
                            &conn,
                            &project_id,
                            &draft.id,
                            "accept",
                            "采纳建议",
                        )?;
                    }
                }
                to_value(&result, "suggestion decision")
            }
            "editor.provenance" => {
                let input: editor::DraftParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid editor.provenance params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::provenance(&conn, input)?;
                to_value(&result, "paragraph provenance")
            }
            "editor.events" => {
                let input: editor::EventsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid editor.events params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::events(&conn, input)?;
                to_value(&result, "editor events")
            }
            "editor.previewDiff" => {
                let input: editor::PreviewDiffParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.previewDiff params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::preview_diff(&conn, input)?;
                to_value(&result, "diff preview")
            }
            "editor.applyPartial" => {
                let input: editor::ApplyPartialParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid editor.applyPartial params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::apply_partial(&conn, input)?;
                if result.applied {
                    if let Some(draft) = result.draft.as_ref() {
                        workspace::note_external_change(
                            &conn,
                            &project_id,
                            &draft.id,
                            "accept",
                            "采纳建议",
                        )?;
                    }
                }
                to_value(&result, "partial suggestion decision")
            }
            "editor.revert" => {
                let input: editor::RevertParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid editor.revert params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = editor::revert(&conn, input)?;
                if result.reverted {
                    if let Some(draft) = result.draft.as_ref() {
                        workspace::note_external_change(
                            &conn,
                            &project_id,
                            &draft.id,
                            "restore",
                            "撤回已采纳建议",
                        )?;
                    }
                }
                to_value(&result, "suggestion revert")
            }
            "vcs.status" => {
                let input: vcs::ProjectParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.status params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::status(&conn, &self.paths().data_dir, &project_id)?;
                to_value(&result, "version status")
            }
            "vcs.init" => {
                let input: vcs::InitParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.init params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::init(
                    &conn,
                    &self.paths().data_dir,
                    &project_id,
                    input.author.as_deref(),
                )?;
                to_value(&result, "version status")
            }
            "vcs.commit" => {
                let input: vcs::CommitParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.commit params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::commit(
                    &conn,
                    &self.paths().data_dir,
                    &project_id,
                    &input.message,
                    input.author.as_deref(),
                )?;
                to_value(&result, "commit result")
            }
            "vcs.log" => {
                let input: vcs::LogParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.log params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::log(&conn, &self.paths().data_dir, &project_id, input.limit)?;
                to_value(&result, "commit history")
            }
            "vcs.diff" => {
                let input: vcs::DiffParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.diff params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::diff(&conn, &self.paths().data_dir, &project_id, &input.hash)?;
                to_value(&result, "version diff")
            }
            "vcs.restore" => {
                let input: vcs::RestoreParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.restore params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::restore(
                    &conn,
                    &self.paths().data_dir,
                    &project_id,
                    &input.hash,
                    input.confirm,
                    input.author.as_deref(),
                )?;
                to_value(&result, "restore result")
            }
            "vcs.events" => {
                let input: vcs::LogParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid vcs.events params: {err}"))
                })?;
                let project_id = input.project_id.trim().to_string();
                if project_id.is_empty() {
                    return Err(CoreError::invalid_params(
                        "params.projectId must be a non-empty string",
                    ));
                }
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = vcs::events(&conn, &project_id, input.limit)?;
                to_value(&result, "version events")
            }
            "longform.get" => {
                let input: longform::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.get params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::get(&conn, input)?;
                to_value(&result, "longform blueprint")
            }
            "longform.build" => {
                let input: longform::BuildParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.build params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::build(&conn, input)?;
                to_value(&result, "longform blueprint")
            }
            "longform.save" => {
                let input: longform::SaveParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.save params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::save(&conn, input)?;
                to_value(&result, "longform blueprint")
            }
            "longform.chapter" => {
                let input: longform::ChapterParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.chapter params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::chapter(&conn, input)?;
                to_value(&result, "longform chapter")
            }
            "longform.digest" => {
                let input: longform::DigestParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.digest params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::digest(&conn, input)?;
                to_value(&result, "longform digest")
            }
            "longform.digests" => {
                let input: longform::DigestsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.digests params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::digests(&conn, input)?;
                to_value(&result, "longform digests")
            }
            "longform.progress" => {
                let input: longform::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid longform.progress params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::progress(&conn, input)?;
                to_value(&result, "longform progress")
            }
            "longform.audit" => {
                let input: longform::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid longform.audit params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                let result = longform::audit(&conn, input)?;
                to_value(&result, "longform audit")
            }
            "bilingual.save" => {
                let input: bilingual::SaveParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid bilingual.save params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                bilingual::save(&conn, input)
            }
            "bilingual.list" => {
                let input: bilingual::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid bilingual.list params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                bilingual::list(&conn, input)
            }
            "bilingual.delete" => {
                let input: bilingual::DeleteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid bilingual.delete params: {err}"))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                bilingual::delete(&conn, input)
            }
            "bilingual.compare" => {
                let input: bilingual::ListParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid bilingual.compare params: {err}"
                        ))
                    })?;
                let project_id = input.project_id.trim().to_string();
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &project_id)?;
                bilingual::compare(&conn, input)
            }
            "reference.check" => {
                let input: reference::ReferenceCheckParams = serde_json::from_value(params)
                    .map_err(|err| {
                        CoreError::invalid_params(format!("invalid reference.check params: {err}"))
                    })?;
                let validated = reference::validate(&input)?;
                if validated.project_id.is_empty() {
                    reference::check(None, input)
                } else {
                    let conn = self.open_store_with_index()?;
                    require_project(self, &conn, &validated.project_id)?;
                    reference::check(Some(&conn), input)
                }
            }
            "materials.capabilities" => Ok(ingest::capabilities()),
            "materials.import" => {
                let input: ingest::ImportMaterialParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid materials.import params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let project_dir = self.project_directory_for(&conn, &input.project_id)?;
                let result =
                    ingest::import_material(&conn, &self.paths.data_dir, &project_dir, input)?;
                Ok(result)
            }
            "materials.list" => {
                let input: ingest::ListMaterialsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid materials.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::list_materials(&conn, input)
            }
            "materials.get" => {
                let input: ingest::MaterialIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid materials.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::get_material(&conn, input)
            }
            "materials.read" => {
                let input: ingest::MaterialIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid materials.read params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::read_material(&conn, input)
            }
            "materials.delete" => {
                let input: ingest::MaterialIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid materials.delete params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let project_dir = self.project_directory_for(&conn, &input.project_id)?;
                ingest::delete_material(&conn, &self.paths.data_dir, &project_dir, input)
            }
            "materials.snapshots" => {
                let input: ingest::SnapshotsParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid materials.snapshots params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::list_snapshots(&conn, input)
            }
            "materials.snapshot" => {
                let input: ingest::SnapshotParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid materials.snapshot params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::capture_snapshot(&conn, input)
            }
            "materials.diff" => {
                let input: ingest::DiffParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid materials.diff params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                ingest::diff_snapshots(&conn, input)
            }
            "evidence.summary" => {
                let input: evidence::SummaryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid evidence.summary params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::summary(&conn, input)
            }
            "evidence.revalidateAll" => {
                let input: evidence::SummaryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid evidence.revalidateAll params: {err}"
                        ))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::revalidate_all(&conn, input)
            }
            "evidence.diff" => {
                let input: evidence::IdParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid evidence.diff params: {err}"))
                })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                evidence::diff(&conn, input)
            }
            "notes.create" => {
                let input: archive::CreateNoteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.create params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let project_dir = self.project_directory_for(&conn, &input.project_id)?;
                archive::create_note(&conn, &project_dir, input)
            }
            "notes.update" => {
                let input: archive::UpdateNoteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.update params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::update_note(&conn, input)
            }
            "notes.delete" => {
                let input: archive::NoteIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.delete params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                let project_dir = self.project_directory_for(&conn, &input.project_id)?;
                archive::delete_note(&conn, &self.paths.data_dir, &project_dir, input)
            }
            "notes.get" => {
                let input: archive::NoteIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::get_note(&conn, input)
            }
            "notes.list" => {
                let input: archive::ListNotesParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::list_notes(&conn, input)
            }
            "notes.folders" => {
                let input: archive::ProjectParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.folders params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::note_folders(&conn, input)
            }
            "notes.link" => {
                let input: archive::NoteLinkParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.link params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::link_note(&conn, input)
            }
            "notes.unlink" => {
                let input: archive::NoteLinkParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid notes.unlink params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::unlink_note(&conn, input)
            }
            "glossary.add" => {
                let input: archive::AddGlossaryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid glossary.add params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::add_glossary_term(&conn, input)
            }
            "glossary.list" => {
                let input: archive::ListGlossaryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid glossary.list params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::list_glossary(&conn, input)
            }
            "glossary.delete" => {
                let input: archive::NoteIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid glossary.delete params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::delete_glossary_term(&conn, input)
            }
            "explain.record" => {
                let input: archive::RecordExplainParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid explain.record params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::record_explain(&conn, input)
            }
            "explain.history" => {
                let input: archive::ExplainHistoryParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid explain.history params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::explain_history(&conn, input)
            }
            "explain.get" => {
                let input: archive::NoteIdParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid explain.get params: {err}"))
                    })?;
                let conn = self.open_store_with_index()?;
                require_project(self, &conn, &input.project_id)?;
                archive::get_explain(&conn, input)
            }
            "lan.identity" => {
                let conn = self.open_store_with_index()?;
                let result = lan::identity(&conn)?;
                to_value(&result, "LAN identity")
            }
            "lan.saveIdentity" => {
                let input: lan::SaveIdentityParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.saveIdentity params: {err}"))
                    })?;
                let name = lan::validate_save_identity(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::save_identity(&conn, &name)?;
                to_value(&result, "LAN identity")
            }
            "lan.saveAccount" => {
                let input: lan::SaveAccountParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.saveAccount params: {err}"))
                    })?;
                let account = lan::validate_save_account(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::save_account(&conn, &account)?;
                to_value(&result, "LAN account")
            }
            "lan.clearAccount" => {
                let conn = self.open_store_with_index()?;
                let result = lan::clear_account(&conn)?;
                to_value(&result, "cleared LAN account")
            }
            "lan.createInvite" => {
                let input: lan::CreateInviteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.createInvite params: {err}"))
                    })?;
                let invite = lan::validate_create_invite(input)?;
                let conn = self.open_store_with_index()?;
                let existing = self.store.get_project(&conn, &invite.project_id)?;
                if existing.is_none() {
                    return Err(CoreError::not_found(format!(
                        "project not found in the native database: {}",
                        invite.project_id
                    )));
                }
                let result = lan::create_invite(&conn, &invite)?;
                to_value(&result, "LAN invite")
            }
            "lan.redeemInvite" => {
                let input: lan::RedeemInviteParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.redeemInvite params: {err}"))
                    })?;
                let redemption = lan::validate_redeem_invite(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::redeem_invite(&conn, &redemption)?;
                to_value(&result, "redeemed LAN invite")
            }
            "lan.importGrant" => {
                let input: lan::ImportGrantParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.importGrant params: {err}"))
                    })?;
                let import = lan::validate_import_grant(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::import_grant(&conn, &import)?;
                to_value(&result, "imported LAN grant")
            }
            "lan.grants" => {
                let input: lan::GrantsParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid lan.grants params: {err}"))
                })?;
                let project_id = lan::validate_grants(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&lan::GrantsResult::default(), "LAN grants");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = lan::list_grants(&conn, project_id.as_deref())
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "LAN grants")
            }
            "lan.revokeGrant" => {
                let input: lan::RevokeGrantParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!("invalid lan.revokeGrant params: {err}"))
                    })?;
                let (project_id, grant_id) = lan::validate_revoke(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::revoke_grant(&conn, &project_id, &grant_id)?;
                to_value(&result, "revoked LAN grant")
            }
            "lan.transferOwnership" => {
                let input: lan::TransferOwnershipParams =
                    serde_json::from_value(params).map_err(|err| {
                        CoreError::invalid_params(format!(
                            "invalid lan.transferOwnership params: {err}"
                        ))
                    })?;
                let transfer = lan::validate_transfer_ownership(input)?;
                let conn = self.open_store_with_index()?;
                let result = lan::transfer_ownership(&conn, &transfer)?;
                to_value(&result, "LAN ownership transfer")
            }
            "lan.audit" => {
                let input: lan::AuditParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid lan.audit params: {err}"))
                })?;
                let audit = lan::validate_audit(input)?;
                if !self.paths.db_path.exists() {
                    return to_value(&lan::AuditResult::default(), "LAN audit");
                }
                let conn = self
                    .store
                    .connection()
                    .map_err(|err| self.with_index_storage_data(err))?;
                let result = lan::list_audit(&conn, audit.project_id.as_deref(), audit.limit)
                    .map_err(|err| self.with_index_storage_data(err))?;
                to_value(&result, "LAN audit")
            }
            _ => Err(CoreError::unknown_method(format!(
                "unknown method: {method}"
            ))),
        }
    }

    /// Fill the computed `workspaceDir` on every project summary so clients can show the
    /// exact directory that owns the project's exports, attachments and jobs.
    fn with_workspace_dir(&self, mut project: ProjectSummary) -> ProjectSummary {
        project.workspace_dir = Some(crate::store::project_workspace_dir(
            &self.paths.data_dir,
            &project.id,
            project.file_path.as_deref(),
        ));
        project
    }

    /// Active projects for the launcher. The database is authoritative; the legacy desktop
    /// recent-projects index fills the list when the legacy database was renamed or has
    /// no rows. A database that exists but cannot be opened is a typed error, never a
    /// silent empty list.
    fn list_projects(&self) -> Result<Vec<ProjectSummary>, CoreError> {
        let index = self.index_projects();
        if !self.paths.db_path.exists() {
            // No side effects for a pure list of a legacy profile.
            return Ok(index
                .into_iter()
                .map(|project| self.with_workspace_dir(project))
                .collect());
        }
        let conn = self
            .open_store()
            .map_err(|err| self.with_storage_data(err, index.clone()))?;
        let database = self
            .store
            .list_projects(&conn)
            .map_err(|err| self.with_storage_data(err, index.clone()))?;
        Ok(merge_with_database(database, index)
            .into_iter()
            .map(|project| self.with_workspace_dir(project))
            .collect())
    }

    fn open_project(&self, id: &str) -> Result<ProjectSummary, CoreError> {
        let index = self.index_projects();
        if self.paths.db_path.exists() {
            let conn = self
                .open_store()
                .map_err(|err| self.with_storage_data(err, index.clone()))?;
            if let Some(project) = self
                .store
                .get_project(&conn, id)
                .map_err(|err| self.with_storage_data(err, index.clone()))?
            {
                return Ok(self.with_workspace_dir(project));
            }
        }
        index
            .into_iter()
            .find(|project| project.id.eq_ignore_ascii_case(id.trim()))
            .map(|project| self.with_workspace_dir(project))
            .ok_or_else(|| CoreError::not_found(format!("project not found: {id}")))
    }

    fn bootstrap(&self) -> Result<Bootstrap, CoreError> {
        let projects = self.list_projects()?;
        Ok(Bootstrap {
            projects,
            settings: load_settings(&self.paths.data_dir),
            data_dir: display_path(&self.paths.data_dir),
        })
    }

    fn index_projects(&self) -> Vec<ProjectSummary> {
        projects_from_index(&self.paths.data_dir)
    }

    /// Open the store for a write, attaching typed storage details (and the recoverable
    /// project list) when the database cannot be opened.
    fn open_store_with_index(&self) -> Result<rusqlite::Connection, CoreError> {
        let index = self.index_projects();
        self.open_store()
            .map_err(|err| self.with_storage_data(err, index))
    }

    fn with_storage_data(
        &self,
        error: CoreError,
        index_projects: Vec<ProjectSummary>,
    ) -> CoreError {
        attach_storage_data(error, &self.paths, index_projects)
    }

    /// Attach the recoverable project list to a read-path storage error.
    fn with_index_storage_data(&self, error: CoreError) -> CoreError {
        let index = self.index_projects();
        self.with_storage_data(error, index)
    }

    fn open_store(&self) -> Result<rusqlite::Connection, CoreError> {
        let conn = self.store.connection()?;
        self.store.ensure_schema(&conn)?;
        workspace::ensure_schema(&self.paths.data_dir, &conn)?;
        Ok(conn)
    }

    /// Resolve the project row and its workspace directory for file-storing calls.
    fn project_directory_for(
        &self,
        conn: &rusqlite::Connection,
        project_id: &str,
    ) -> Result<PathBuf, CoreError> {
        let project_id = project_id.trim();
        if project_id.is_empty() {
            return Err(CoreError::invalid_params("params.projectId is required"));
        }
        let project = self.store.get_project(conn, project_id)?.ok_or_else(|| {
            CoreError::not_found(format!(
                "project not found in the native database: {project_id}"
            ))
        })?;
        self.project_directory(&project)
    }

    /// The folder that owns one project's files (annotated exports live in
    /// `<project>/exports`).
    ///
    /// legacy desktop-created projects record the `.sciarkproj` file path, so the folder is its
    /// parent; projects created by the native core have no path and fall back to
    /// `<dataDir>/projects/<projectId>`.
    fn project_directory(&self, project: &ProjectSummary) -> Result<PathBuf, CoreError> {
        let recorded = project
            .file_path
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(recorded) = recorded {
            let path = PathBuf::from(recorded);
            if path.is_dir() {
                return Ok(path);
            }
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                return Ok(parent.to_path_buf());
            }
        }
        Ok(papers::absolute_data_dir(&self.paths.data_dir)?
            .join("projects")
            .join(&project.id))
    }
}

/// Dispatch one request against environment-resolved paths.
pub fn invoke(request: &str) -> DispatchOutcome {
    Core::from_env().dispatch(request)
}

/// Error body for a request that never reached a method (also used by the C ABI).
pub fn error_body(id: Value, error: &CoreError) -> String {
    let mut error_object = Map::new();
    error_object.insert("code".to_string(), json!(error.code().as_str()));
    error_object.insert("message".to_string(), json!(error.message()));
    if let Some(data) = error.data() {
        error_object.insert("data".to_string(), data.clone());
    }
    json!({
        "id": id,
        "ok": false,
        "error": Value::Object(error_object),
    })
    .to_string()
}

/// Error body carrying a raw code string (used only for panic reporting).
pub fn error_body_with_code(id: Value, code: ErrorCode, message: &str) -> String {
    error_body(id, &CoreError::new(code, message))
}

fn ok_body(id: Value, result: Value) -> String {
    json!({ "id": id, "ok": true, "result": result }).to_string()
}

fn require_project(
    core: &Core,
    conn: &rusqlite::Connection,
    project_id: &str,
) -> Result<(), CoreError> {
    if project_id.trim().is_empty() {
        return Err(CoreError::invalid_params("params.projectId is required"));
    }
    if core.store.get_project(conn, project_id)?.is_none() {
        return Err(CoreError::not_found(format!(
            "project not found in the native database: {project_id}"
        )));
    }
    Ok(())
}

fn to_value<T: serde::Serialize>(value: &T, what: &str) -> Result<Value, CoreError> {
    serde_json::to_value(value)
        .map_err(|err| CoreError::internal(format!("cannot serialize {what}: {err}")))
}

fn draft_not_found(project_id: &str, draft_id: Option<&str>) -> CoreError {
    match draft_id {
        Some(id) => CoreError::not_found(format!("draft not found: {id}")),
        None => CoreError::not_found(format!("no drafts found for project: {project_id}")),
    }
}

fn required_id(params: &Value) -> Result<String, CoreError> {
    match params.get("id").and_then(Value::as_str) {
        Some(id) if !id.trim().is_empty() => Ok(id.to_string()),
        Some(_) => Err(CoreError::invalid_params(
            "params.id must be a non-empty string",
        )),
        None => Err(CoreError::invalid_params("params.id is required")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> Core {
        let dir = std::env::temp_dir().join(format!("sciark-dispatch-{}", uuid::Uuid::new_v4()));
        Core::new(CorePaths::new(dir.clone(), dir.join("sciark.db")))
    }

    #[test]
    fn unknown_method_is_transported_error() {
        let outcome = core().dispatch(r#"{"id":"x","method":"nope","params":{}}"#);
        assert_eq!(outcome.status, 0);
        let value: Value = serde_json::from_str(&outcome.body).expect("json");
        assert_eq!(value["id"], "x");
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "unknown_method");
    }

    #[test]
    fn invalid_json_is_decode_failure() {
        let outcome = core().dispatch("{not json");
        assert_eq!(outcome.status, 1);
        let value: Value = serde_json::from_str(&outcome.body).expect("json");
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "invalid_request");
    }
}
