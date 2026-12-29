//! Single generic Tauri command forwarding JSON-RPC requests straight into
//! the statically linked `sciark-core` crate (zero P/Invoke overhead).

use sciark_core::Core;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::State;

#[derive(Clone)]
pub struct CoreState {
    pub core: Arc<Core>,
}

impl CoreState {
    pub fn from_env() -> Self {
        Self {
            core: Arc::new(Core::from_env()),
        }
    }
}

/// Dispatch any `native-core-v1` method on a blocking thread so synchronous
/// SQLite queries and HTTP calls never stall the Tauri async runtime.
#[tauri::command]
pub async fn core_invoke(
    state: State<'_, CoreState>,
    method: String,
    params: Option<Value>,
) -> Result<Value, String> {
    let trimmed = method.trim().to_string();
    if trimmed.is_empty() {
        return Err("invalid_request: method must not be empty".to_string());
    }
    let req_params = params.unwrap_or_else(|| json!({}));
    let request = json!({
        "id": "tauri-ipc",
        "method": trimmed,
        "params": req_params,
    })
    .to_string();

    let core = Arc::clone(&state.core);
    let outcome = tokio::task::spawn_blocking(move || core.dispatch(&request))
        .await
        .map_err(|e| format!("internal_error: core task join failed: {e}"))?;

    let envelope: Value = serde_json::from_str(&outcome.body)
        .map_err(|e| format!("internal_error: invalid core response JSON: {e}"))?;

    if envelope.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(envelope.get("result").cloned().unwrap_or(Value::Null))
    } else {
        let code = envelope
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("internal_error");
        let message = envelope
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("unknown core error");
        Err(format!("{code}: {message}"))
    }
}

/// Helper for Rust backend modules (e.g., campus extraction/schema proposal)
/// to call `sciark-core` directly without bouncing through the frontend.
pub fn call_core_sync(core: &Core, method: &str, params: Value) -> Result<Value, String> {
    let request = json!({
        "id": "tauri-internal",
        "method": method,
        "params": params,
    })
    .to_string();
    let outcome = core.dispatch(&request);
    let envelope: Value = serde_json::from_str(&outcome.body)
        .map_err(|e| format!("internal_error: invalid core response JSON: {e}"))?;
    if envelope.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(envelope.get("result").cloned().unwrap_or(Value::Null))
    } else {
        let code = envelope
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("internal_error");
        let message = envelope
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("unknown core error");
        Err(format!("{code}: {message}"))
    }
}
