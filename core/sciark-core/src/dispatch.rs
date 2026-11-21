//! JSON request dispatcher.
//!
//! Every request is a self-contained JSON object; the dispatcher owns the transport
//! envelope and the method table from `protocol/native-core-v1.md`.

use serde_json::{json, Map, Value};

use crate::error::{CoreError, ErrorCode};
use crate::model::{Bootstrap, CreateProjectParams, ProjectSummary, Settings, CONTRACT_VERSION};
use crate::paths::{display_path, CorePaths};
use crate::settings::load_settings;
use crate::store::Store;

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
                let conn = self.open_store()?;
                let projects = self.store.list_projects(&conn)?;
                to_value(&projects, "project list")
            }
            "projects.open" => {
                let id = required_id(&params)?;
                let conn = self.open_store()?;
                match self.store.get_project(&conn, &id)? {
                    Some(project) => to_value(&project, "project"),
                    None => Err(CoreError::not_found(format!("project not found: {id}"))),
                }
            }
            "projects.create" => {
                let input: CreateProjectParams = serde_json::from_value(params).map_err(|err| {
                    CoreError::invalid_params(format!("invalid projects.create params: {err}"))
                })?;
                let conn = self.open_store()?;
                let project: ProjectSummary = self.store.create_project(&conn, input)?;
                to_value(&project, "project")
            }
            "settings.get" => {
                let settings: Settings = load_settings(&self.paths.data_dir);
                to_value(&settings, "settings")
            }
            _ => Err(CoreError::unknown_method(format!(
                "unknown method: {method}"
            ))),
        }
    }

    fn bootstrap(&self) -> Result<Bootstrap, CoreError> {
        let conn = self.open_store()?;
        let projects = self.store.list_projects(&conn)?;
        Ok(Bootstrap {
            projects,
            settings: load_settings(&self.paths.data_dir),
            data_dir: display_path(&self.paths.data_dir),
        })
    }

    fn open_store(&self) -> Result<rusqlite::Connection, CoreError> {
        let conn = self.store.connection()?;
        self.store.ensure_schema(&conn)?;
        Ok(conn)
    }
}

/// Dispatch one request against environment-resolved paths.
pub fn invoke(request: &str) -> DispatchOutcome {
    Core::from_env().dispatch(request)
}

/// Error body for a request that never reached a method (also used by the C ABI).
pub fn error_body(id: Value, error: &CoreError) -> String {
    json!({
        "id": id,
        "ok": false,
        "error": {
            "code": error.code().as_str(),
            "message": error.message(),
        },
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

fn to_value<T: serde::Serialize>(value: &T, what: &str) -> Result<Value, CoreError> {
    serde_json::to_value(value)
        .map_err(|err| CoreError::internal(format!("cannot serialize {what}: {err}")))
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
