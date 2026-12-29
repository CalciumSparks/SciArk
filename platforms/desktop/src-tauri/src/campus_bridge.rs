//! Host-driven pull bridge to the isolated campus WebView2 window.
//!
//! Uses `sciark_campus_core` for the embedded `platforms/shared/campus-page.js` script
//! and sanitization. On Windows, script evaluation calls `ICoreWebView2::ExecuteScript`
//! with strict timeout and payload caps; external pages have zero Tauri IPC access.

pub use sciark_campus_core::{
    js_string_literal, BridgeError, CampusAutoSearchPayload, CampusExtractPayload, ExtractedRecord,
    BRIDGE_VERSION, CAMPUS_BRIDGE_JS, MAX_BRIDGE_BYTES,
};

use serde_json::Value;
use std::time::Duration;

pub const BRIDGE_TIMEOUT: Duration = Duration::from_secs(5);

/// Harden the isolated WebView2 settings immediately after creation:
/// disable password autosave, general autofill, host objects, and release DevTools.
#[cfg(target_os = "windows")]
pub fn harden_campus_webview(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings4;
    use windows::core::Interface;

    let _ = window.with_webview(|platform_webview| unsafe {
        let controller = platform_webview.controller();
        if let Ok(core) = controller.CoreWebView2() {
            if let Ok(settings) = core.Settings() {
                let _ = settings.SetAreHostObjectsAllowed(false);
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetAreDevToolsEnabled(cfg!(debug_assertions));
                if let Ok(settings4) = settings.cast::<ICoreWebView2Settings4>() {
                    let _ = settings4.SetIsGeneralAutofillEnabled(false);
                    let _ = settings4.SetIsPasswordAutosaveEnabled(false);
                }
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn harden_campus_webview(_window: &tauri::WebviewWindow) {}

/// Best-effort clear/delete of the WebView2 profile before destroying the window.
#[cfg(target_os = "windows")]
pub fn clear_webview_profile_best_effort(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile8, ICoreWebView2_13};
    use windows::core::Interface;

    let _ = window.with_webview(|platform_webview| unsafe {
        let controller = platform_webview.controller();
        if let Ok(core) = controller.CoreWebView2() {
            if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
                if let Ok(profile) = core13.Profile() {
                    if let Ok(profile8) = profile.cast::<ICoreWebView2Profile8>() {
                        let _ = profile8.Delete();
                    }
                }
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn clear_webview_profile_best_effort(_window: &tauri::WebviewWindow) {}

/// Evaluate a JS expression inside the isolated campus window and return its parsed JSON value.
#[cfg(target_os = "windows")]
pub async fn eval_json(
    window: &tauri::WebviewWindow,
    js_expr: String,
    timeout: Duration,
) -> Result<Value, BridgeError> {
    use std::sync::{Arc, Mutex};
    use tokio::sync::oneshot;
    use webview2_com::ExecuteScriptCompletedHandler;
    use windows::core::PCWSTR;

    let (tx, rx) = oneshot::channel::<Result<String, BridgeError>>();
    let tx = Arc::new(Mutex::new(Some(tx)));

    window
        .with_webview(move |platform_webview| {
            let tx_cb = Arc::clone(&tx);
            let result = (|| -> Result<(), BridgeError> {
                let controller = platform_webview.controller();
                let core = unsafe { controller.CoreWebView2() }
                    .map_err(|e| BridgeError::Platform(e.to_string()))?;

                let wide: Vec<u16> = js_expr.encode_utf16().chain(std::iter::once(0)).collect();
                let handler =
                    ExecuteScriptCompletedHandler::create(Box::new(move |hr, raw_json| {
                        let payload = match hr {
                            Ok(()) if raw_json.len() > MAX_BRIDGE_BYTES => {
                                Err(BridgeError::PayloadTooLarge(raw_json.len()))
                            }
                            Ok(()) => Ok(raw_json),
                            Err(e) => Err(BridgeError::Platform(e.to_string())),
                        };
                        if let Some(sender) = tx_cb.lock().ok().and_then(|mut g| g.take()) {
                            let _ = sender.send(payload);
                        }
                        Ok(())
                    }));

                unsafe { core.ExecuteScript(PCWSTR(wide.as_ptr()), &handler) }
                    .map_err(|e| BridgeError::Platform(e.to_string()))?;
                Ok(())
            })();

            if let Err(err) = result {
                if let Some(sender) = tx.lock().ok().and_then(|mut g| g.take()) {
                    let _ = sender.send(Err(err));
                }
            }
        })
        .map_err(|e| BridgeError::Platform(e.to_string()))?;

    let raw = tokio::time::timeout(timeout, rx)
        .await
        .map_err(|_| BridgeError::Timeout(timeout.as_secs()))?
        .map_err(|_| BridgeError::WindowClosed)??;

    if raw.trim().is_empty() || raw.trim() == "null" {
        return Ok(Value::Null);
    }
    serde_json::from_str(&raw).map_err(|e| BridgeError::InvalidJson(e.to_string()))
}

#[cfg(not(target_os = "windows"))]
pub async fn eval_json(
    _window: &tauri::WebviewWindow,
    _js_expr: String,
    _timeout: Duration,
) -> Result<Value, BridgeError> {
    Err(BridgeError::UnsupportedPlatform)
}

/// Idempotently inject `platforms/shared/campus-page.js` and verify its version token.
pub async fn ensure_bridge(window: &tauri::WebviewWindow) -> Result<(), BridgeError> {
    let _ = eval_json(window, CAMPUS_BRIDGE_JS.to_string(), BRIDGE_TIMEOUT).await?;
    let version = eval_json(
        window,
        "window.sciarkCampus && window.sciarkCampus.version ? window.sciarkCampus.version : ''"
            .to_string(),
        BRIDGE_TIMEOUT,
    )
    .await?;
    let v = version.as_str().unwrap_or("");
    if v != BRIDGE_VERSION {
        return Err(BridgeError::BridgeUnavailable(v.to_string()));
    }
    Ok(())
}

/// Inject bridge if needed and execute an expression against `window.sciarkCampus`.
pub async fn execute_bridge(
    window: &tauri::WebviewWindow,
    expression: String,
) -> Result<Value, BridgeError> {
    ensure_bridge(window).await?;
    eval_json(window, expression, BRIDGE_TIMEOUT).await
}
