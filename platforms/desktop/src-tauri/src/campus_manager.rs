//! Lifecycle manager for the isolated `campus-browser` top-level window.
//!
//! Security guarantees:
//! - The `campus-browser` window is intentionally omitted from every Tauri capability file
//!   so third-party campus/publisher origins have ZERO IPC access.
//! - Top-level navigations and `target="_blank"` / `window.open` popups are gated by
//!   `CampusOriginAllowlist` in Rust; denied targets emit `campus:blocked` to `main`.
//! - Batch campus search stops immediately on `loginWall` or `captcha` and keeps the
//!   remaining queue so the user can sign in and click "继续自动检索".

use crate::campus_bridge::{
    clear_webview_profile_best_effort, execute_bridge, harden_campus_webview, js_string_literal,
    CampusAutoSearchPayload, CampusExtractPayload, ExtractedRecord,
};
use crate::core_bridge::{call_core_sync, CoreState};
use chrono::Utc;
use sciark_campus_core::campus_policy::{
    CampusLoginGate, CampusLoginGateResult, CampusOriginAllowlist, CampusProbeSummary,
    CampusSessionRecord, CampusSessionState, SchoolAllowlistInput,
};
use sciark_campus_core::campus_profile::{
    clear_reset_marker, clear_session, delete_all_profiles, has_pending_reset, load_session,
    profile_candidates, request_reset, save_session, select_writable_profile_dir,
    try_apply_pending_reset,
};
use sciark_desktop_runtime::window_sizing::{compute_adaptive_logical_size, WindowSizingSpec};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tokio::sync::oneshot;
use url::Url;

pub const CAMPUS_WINDOW_LABEL: &str = "campus-browser";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusStateEvent {
    pub open: bool,
    pub url: String,
    pub loading: bool,
    pub allowlist_summary: String,
    pub profile_dir: Option<String>,
    pub used_fallback_profile: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusBlockedEvent {
    pub url: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusBatchItem {
    pub source_id: String,
    pub label: String,
    pub url: String,
    #[serde(default)]
    pub embedded_query: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusBatchOutcome {
    pub status: String, // ok | paused | empty | error | cancelled
    pub current_index: usize,
    pub total: usize,
    pub active_source_id: Option<String>,
    pub message: String,
    pub imported: usize,
    pub duplicates: usize,
    pub extracted: usize,
}

#[derive(Default)]
struct BatchState {
    project_id: String,
    query: String,
    limit: usize,
    queue: Vec<CampusBatchItem>,
    next_index: usize,
    cancelled: bool,
}

fn normalize_input_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("://") || trimmed.eq_ignore_ascii_case("about:blank")
    {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

#[derive(Clone)]
pub struct CampusManager {
    allowlist: Arc<RwLock<CampusOriginAllowlist>>,
    session_trusted_origins: Arc<RwLock<Vec<String>>>,
    active_profile_dir: Arc<RwLock<Option<String>>>,
    used_fallback_profile: Arc<RwLock<bool>>,
    active_source_id: Arc<RwLock<Option<String>>>,
    pending_load: Arc<RwLock<Option<oneshot::Sender<bool>>>>,
    batch: Arc<RwLock<BatchState>>,
}

impl CampusManager {
    pub fn new() -> Self {
        Self {
            allowlist: Arc::new(RwLock::new(CampusOriginAllowlist::default())),
            session_trusted_origins: Arc::new(RwLock::new(Vec::new())),
            active_profile_dir: Arc::new(RwLock::new(None)),
            used_fallback_profile: Arc::new(RwLock::new(false)),
            active_source_id: Arc::new(RwLock::new(None)),
            pending_load: Arc::new(RwLock::new(None)),
            batch: Arc::new(RwLock::new(BatchState::default())),
        }
    }

    pub fn on_campus_window_destroyed(&self) {
        if let Ok(mut tx) = self.pending_load.write() {
            if let Some(sender) = tx.take() {
                let _ = sender.send(false);
            }
        }
        if let Ok(mut b) = self.batch.write() {
            b.cancelled = true;
        }
    }

    pub fn emit_closed_state(&self, app: &AppHandle) {
        self.emit_state(app, String::new(), false);
    }

    fn merge_session_trusted(&self, allowlist: &mut CampusOriginAllowlist) {
        if let Ok(trusted) = self.session_trusted_origins.read() {
            for origin in trusted.iter() {
                let _ = allowlist.add_session_origin(origin);
            }
        }
    }

    fn current_allowlist(&self) -> CampusOriginAllowlist {
        self.allowlist.read().map(|g| g.clone()).unwrap_or_default()
    }

    fn emit_state(&self, app: &AppHandle, url: String, loading: bool) {
        let open = app.get_webview_window(CAMPUS_WINDOW_LABEL).is_some();
        let event = CampusStateEvent {
            open,
            url,
            loading,
            allowlist_summary: self.current_allowlist().describe(),
            profile_dir: self.active_profile_dir.read().ok().and_then(|g| g.clone()),
            used_fallback_profile: self
                .used_fallback_profile
                .read()
                .map(|g| *g)
                .unwrap_or(false),
        };
        let _ = app.emit_to("main", "campus:state", event);
    }

    fn wait_for_load_slot(&self) -> oneshot::Receiver<bool> {
        let (tx, rx) = oneshot::channel();
        if let Ok(mut slot) = self.pending_load.write() {
            *slot = Some(tx);
        }
        rx
    }

    fn finish_load(&self, ok: bool) {
        if let Ok(mut slot) = self.pending_load.write() {
            if let Some(tx) = slot.take() {
                let _ = tx.send(ok);
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusOpenParams {
    pub url: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub source_urls: Vec<String>,
    #[serde(default)]
    pub school: Option<SchoolAllowlistInput>,
    #[serde(default)]
    pub extra_origins: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusOpenResult {
    pub url: String,
    pub profile_dir: String,
    pub used_fallback_profile: bool,
    pub allowlist_summary: String,
    pub reset_warning: Option<String>,
}

fn ensure_campus_window(
    app: &AppHandle,
    mgr: &CampusManager,
    core_data_dir: &std::path::Path,
    initial_url: &Url,
    title: &str,
) -> Result<(WebviewWindow, String, bool, Option<String>), String> {
    if let Some(existing) = app.get_webview_window(CAMPUS_WINDOW_LABEL) {
        let dir = mgr
            .active_profile_dir
            .read()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_default();
        let fallback = mgr
            .used_fallback_profile
            .read()
            .map(|g| *g)
            .unwrap_or(false);
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = existing.set_title(title);
        return Ok((existing, dir, fallback, None));
    }

    let reset_warning = if has_pending_reset(Some(core_data_dir)) {
        try_apply_pending_reset(Some(core_data_dir)).err()
    } else {
        None
    };

    let (profile_dir, used_fallback) = select_writable_profile_dir(Some(core_data_dir))?;
    let profile_dir_str = profile_dir.display().to_string();

    if let Ok(mut g) = mgr.active_profile_dir.write() {
        *g = Some(profile_dir_str.clone());
    }
    if let Ok(mut g) = mgr.used_fallback_profile.write() {
        *g = used_fallback;
    }

    let allow_nav = Arc::clone(&mgr.allowlist);
    let app_for_nav = app.clone();

    let allow_new = Arc::clone(&mgr.allowlist);
    let app_for_new = app.clone();

    let mgr_for_load = mgr.clone();
    let app_for_load = app.clone();

    let (campus_w, campus_h) = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .map(|mon| {
            let size = mon.size();
            let wa = mon.work_area();
            compute_adaptive_logical_size(
                size.width,
                size.height,
                wa.size.width,
                wa.size.height,
                mon.scale_factor(),
                WindowSizingSpec::campus_browser(),
            )
        })
        .unwrap_or((1160.0, 780.0));

    // IMPORTANT: `campus-browser` is NOT listed in any capability file, so it has zero IPC.
    let window = WebviewWindowBuilder::new(
        app,
        CAMPUS_WINDOW_LABEL,
        WebviewUrl::External(initial_url.clone()),
    )
    .title(title)
    .inner_size(campus_w, campus_h)
    .min_inner_size(720.0, 500.0)
    .center()
    .data_directory(profile_dir)
    .on_navigation(move |target| {
        let allowed = allow_nav
            .read()
            .map(|g| g.allows_url(target))
            .unwrap_or_else(|_| Err("白名单锁异常".to_string()));
        match allowed {
            Ok(()) => true,
            Err(reason) => {
                let _ = app_for_nav.emit_to(
                    "main",
                    "campus:blocked",
                    CampusBlockedEvent {
                        url: target.to_string(),
                        reason,
                    },
                );
                false
            }
        }
    })
    .on_new_window(move |target, _features| {
        let allowed = allow_new
            .read()
            .map(|g| g.allows_url(&target))
            .unwrap_or_else(|_| Err("白名单锁异常".to_string()));
        match allowed {
            Ok(()) => {
                if let Some(win) = app_for_new.get_webview_window(CAMPUS_WINDOW_LABEL) {
                    let _ = win.navigate(target);
                }
            }
            Err(reason) => {
                let _ = app_for_new.emit_to(
                    "main",
                    "campus:blocked",
                    CampusBlockedEvent {
                        url: target.to_string(),
                        reason,
                    },
                );
            }
        }
        // Always deny unmanaged popups so nothing escapes the isolated profile or allowlist.
        NewWindowResponse::Deny
    })
    .on_page_load(move |_webview, payload| {
        let url_str = payload.url().to_string();
        match payload.event() {
            PageLoadEvent::Started => mgr_for_load.emit_state(&app_for_load, url_str, true),
            PageLoadEvent::Finished => {
                mgr_for_load.emit_state(&app_for_load, url_str, false);
                mgr_for_load.finish_load(true);
            }
        }
    })
    .build()
    .map_err(|e| format!("创建隔离校园浏览器窗口失败：{e}"))?;

    harden_campus_webview(&window);
    Ok((window, profile_dir_str, used_fallback, reset_warning))
}

#[tauri::command]
pub async fn campus_open(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    mgr: State<'_, CampusManager>,
    params: CampusOpenParams,
) -> Result<CampusOpenResult, String> {
    let mut allowlist = CampusOriginAllowlist::build(&params.source_urls, params.school.as_ref())
        .with_academic_sso_defaults();
    // Allow explicit extra origins ONLY if they are loopback http origins (used for local PoC fixtures)
    for extra in &params.extra_origins {
        if let Ok(u) = Url::parse(extra.trim()) {
            if matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
                && matches!(u.scheme(), "http" | "https")
            {
                allowlist = allowlist.with_extra_origin(extra);
            }
        }
    }
    mgr.merge_session_trusted(&mut allowlist);
    let normalized_url = normalize_input_url(&params.url);
    if let Err(reason) = allowlist.allows(&normalized_url) {
        let _ = app.emit_to(
            "main",
            "campus:blocked",
            CampusBlockedEvent {
                url: normalized_url.clone(),
                reason: reason.clone(),
            },
        );
        return Err(format!("目标地址被校园白名单拦截：{reason}"));
    }

    let target_url = Url::parse(&normalized_url).map_err(|_| "目标 URL 无效。".to_string())?;
    let title = format!(
        "SciArk 隔离校园窗口 · {}",
        params.label.as_deref().unwrap_or("校园数据库")
    );

    if let Ok(mut g) = mgr.allowlist.write() {
        *g = allowlist.clone();
    }
    if let Ok(mut g) = mgr.active_source_id.write() {
        *g = params.source_id.clone();
    }

    let existed = app.get_webview_window(CAMPUS_WINDOW_LABEL).is_some();
    let (window, profile_dir, used_fallback, reset_warning) = ensure_campus_window(
        &app,
        &mgr,
        &core_state.core.paths().data_dir,
        &target_url,
        &title,
    )?;

    if existed {
        window
            .navigate(target_url.clone())
            .map_err(|e| format!("跳转失败：{e}"))?;
    }

    mgr.emit_state(&app, target_url.to_string(), true);

    Ok(CampusOpenResult {
        url: target_url.to_string(),
        profile_dir,
        used_fallback_profile: used_fallback,
        allowlist_summary: allowlist.describe(),
        reset_warning,
    })
}

#[tauri::command]
pub async fn campus_navigate(
    app: AppHandle,
    mgr: State<'_, CampusManager>,
    url: String,
) -> Result<String, String> {
    let normalized = normalize_input_url(&url);
    let allowlist = mgr.current_allowlist();
    if let Err(reason) = allowlist.allows(&normalized) {
        let _ = app.emit_to(
            "main",
            "campus:blocked",
            CampusBlockedEvent {
                url: normalized.clone(),
                reason: reason.clone(),
            },
        );
        return Err(format!("已拦截跳转：{reason}"));
    }
    let parsed = Url::parse(&normalized).map_err(|_| "地址无效。".to_string())?;
    let window = app
        .get_webview_window(CAMPUS_WINDOW_LABEL)
        .ok_or_else(|| "校园浏览器窗口尚未打开。".to_string())?;
    window
        .navigate(parsed.clone())
        .map_err(|e| format!("跳转失败：{e}"))?;
    mgr.emit_state(&app, parsed.to_string(), true);
    Ok(parsed.to_string())
}

#[tauri::command]
pub async fn campus_nav_action(
    app: AppHandle,
    mgr: State<'_, CampusManager>,
    action: String,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window(CAMPUS_WINDOW_LABEL) else {
        return Ok(());
    };
    match action.as_str() {
        "back" => {
            window.eval("history.back()").map_err(|e| e.to_string())?;
        }
        "forward" => {
            window
                .eval("history.forward()")
                .map_err(|e| e.to_string())?;
        }
        "reload" => {
            window
                .eval("location.reload()")
                .map_err(|e| e.to_string())?;
        }
        "close" => {
            mgr.on_campus_window_destroyed();
            let _ = window.close();
            mgr.emit_state(&app, String::new(), false);
        }
        other => return Err(format!("未知的导航操作：{other}")),
    }
    Ok(())
}

#[tauri::command]
pub async fn campus_open_external(url: String) -> Result<(), String> {
    let parsed = Url::parse(url.trim()).map_err(|_| "URL 无效。".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("只允许在系统浏览器中打开 http/https 地址。".to_string());
    }
    let target = parsed.to_string();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &target])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn()
            .map_err(|e| format!("无法拉起系统浏览器：{e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法拉起系统浏览器：{e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法拉起系统浏览器：{e}"))?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusExtractCommandResult {
    pub adapter: String,
    pub extraction: String,
    pub extracted: usize,
    pub imported: usize,
    pub duplicates: usize,
    pub warning: Option<String>,
    pub records: Vec<ExtractedRecord>,
}

#[tauri::command]
pub async fn campus_extract(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    project_id: Option<String>,
    limit: Option<usize>,
) -> Result<CampusExtractCommandResult, String> {
    let window = app
        .get_webview_window(CAMPUS_WINDOW_LABEL)
        .ok_or_else(|| "校园浏览器窗口尚未打开。".to_string())?;
    let safe_limit = limit.unwrap_or(50).clamp(1, 50);
    let raw = execute_bridge(&window, format!("sciarkCampus.extract({safe_limit})"))
        .await
        .map_err(|e| e.to_string())?;
    let parsed: CampusExtractPayload =
        serde_json::from_value(raw).map_err(|e| format!("无法解析页面提取结果：{e}"))?;
    let clean = parsed.sanitize(safe_limit);
    let extracted = clean.records.len();

    let mut imported = 0usize;
    let mut duplicates = 0usize;
    if let Some(pid) = project_id.filter(|s| !s.trim().is_empty()) {
        if !clean.records.is_empty() {
            let core_records: Vec<Value> = clean
                .records
                .iter()
                .map(|r| {
                    json!({
                        "title": r.title,
                        "authors": r.authors,
                        "year": if r.year > 0 { Value::from(r.year) } else { Value::Null },
                        "venue": r.venue,
                        "doi": if r.doi.is_empty() { Value::Null } else { Value::from(r.doi.clone()) },
                        "abstract": r.r#abstract,
                        "url": if r.url.is_empty() { Value::Null } else { Value::from(r.url.clone()) },
                        "source": "campus",
                    })
                })
                .collect();
            let core = Arc::clone(&core_state.core);
            let res = tokio::task::spawn_blocking(move || {
                call_core_sync(
                    &core,
                    "papers.import",
                    json!({ "projectId": pid, "records": core_records }),
                )
            })
            .await
            .map_err(|e| e.to_string())??;
            imported = res.get("imported").and_then(Value::as_u64).unwrap_or(0) as usize;
            duplicates = res.get("duplicates").and_then(Value::as_u64).unwrap_or(0) as usize;
        }
    }

    Ok(CampusExtractCommandResult {
        adapter: clean.adapter,
        extraction: clean.extraction,
        extracted,
        imported,
        duplicates,
        warning: clean.warning,
        records: clean.records,
    })
}

#[tauri::command]
pub async fn campus_probe(
    app: AppHandle,
    core_state: State<'_, CoreState>,
) -> Result<Value, String> {
    let window = app
        .get_webview_window(CAMPUS_WINDOW_LABEL)
        .ok_or_else(|| "校园浏览器窗口尚未打开。".to_string())?;
    let probe = execute_bridge(&window, "sciarkCampus.probe()".to_string())
        .await
        .map_err(|e| e.to_string())?;
    let core = Arc::clone(&core_state.core);
    let probe_clone = probe.clone();
    let proposal = tokio::task::spawn_blocking(move || {
        call_core_sync(
            &core,
            "campus.proposePageSchema",
            json!({ "probe": probe_clone }),
        )
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "probe": probe,
        "proposal": proposal.ok(),
    }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSessionStatusView {
    pub state: CampusSessionState,
    pub label: String,
    pub origin: String,
    pub source_id: Option<String>,
    pub last_checked_at: Option<String>,
    pub window_open: bool,
    pub warning: Option<String>,
}

#[tauri::command]
pub async fn campus_session_status(
    app: AppHandle,
    core_state: State<'_, CoreState>,
) -> Result<CampusSessionStatusView, String> {
    let (record, warning) = load_session(Some(&core_state.core.paths().data_dir));
    let evaluated = record.evaluate(Utc::now());
    Ok(CampusSessionStatusView {
        state: evaluated,
        label: evaluated.label().to_string(),
        origin: record.origin,
        source_id: record.source_id,
        last_checked_at: record.last_checked_at,
        window_open: app.get_webview_window(CAMPUS_WINDOW_LABEL).is_some(),
        warning,
    })
}

#[tauri::command]
pub async fn campus_confirm_signed_in(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    mgr: State<'_, CampusManager>,
    source_id: Option<String>,
) -> Result<CampusLoginGateResult, String> {
    let window = app
        .get_webview_window(CAMPUS_WINDOW_LABEL)
        .ok_or_else(|| "校园浏览器窗口尚未打开，无法确认登录。".to_string())?;
    // Authoritative URL comes straight from the native WebView2 instance, NEVER from JS.
    let native_url = window.url().ok().map(|u| u.to_string());
    let allowlist = mgr.current_allowlist();
    let probe: Option<CampusProbeSummary> =
        execute_bridge(&window, "sciarkCampus.probe()".to_string())
            .await
            .ok()
            .and_then(|v| serde_json::from_value(v).ok());

    let gate = CampusLoginGate::evaluate(native_url.as_deref(), &allowlist, probe.as_ref());
    let active_src = source_id.or_else(|| mgr.active_source_id.read().ok().and_then(|g| g.clone()));
    if gate.is_allowed {
        let rec = CampusSessionRecord {
            state: CampusSessionState::SignedIn,
            origin: gate.origin.clone().unwrap_or_default(),
            source_id: active_src,
            last_checked_at: Some(Utc::now().to_rfc3339()),
        };
        save_session(rec, Some(&core_state.core.paths().data_dir))?;
    } else if gate.is_blocked {
        let rec = CampusSessionRecord {
            state: CampusSessionState::Blocked,
            origin: gate.origin.clone().unwrap_or_default(),
            source_id: active_src,
            last_checked_at: Some(Utc::now().to_rfc3339()),
        };
        let _ = save_session(rec, Some(&core_state.core.paths().data_dir));
    }
    Ok(gate)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusLogoutResult {
    pub wiped: bool,
    pub session_cleared: bool,
    pub message: String,
    pub remaining_paths: Vec<String>,
}

#[tauri::command]
pub async fn campus_logout_and_wipe(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    mgr: State<'_, CampusManager>,
) -> Result<CampusLogoutResult, String> {
    mgr.on_campus_window_destroyed();
    if let Ok(mut trusted) = mgr.session_trusted_origins.write() {
        trusted.clear();
    }
    if let Some(window) = app.get_webview_window(CAMPUS_WINDOW_LABEL) {
        clear_webview_profile_best_effort(&window);
        let _ = window.destroy();
    }
    tokio::time::sleep(Duration::from_millis(250)).await;

    let data_dir = core_state.core.paths().data_dir.clone();
    let session_res = clear_session(Some(&data_dir));
    let candidates = profile_candidates(Some(&data_dir));
    let wipe_res = tokio::task::spawn_blocking(move || delete_all_profiles(&candidates))
        .await
        .map_err(|e| e.to_string())?;

    let (wiped, remaining_paths) = match wipe_res {
        Ok(()) => {
            clear_reset_marker(Some(&data_dir));
            (true, Vec::new())
        }
        Err(rem) => {
            request_reset(Some(&data_dir));
            (false, rem)
        }
    };
    let session_cleared = session_res.is_ok();

    let message = match (session_cleared, wiped) {
        (true, true) => "已退出并清除：本机登录记录与隔离 WebView2 配置目录均已删除。".to_string(),
        (true, false) => {
            "本机登录记录已清除，但部分配置目录仍被占用；已写入复位标记，下次打开时将重试清理。"
                .to_string()
        }
        (false, true) => format!(
            "配置目录已删除，但本机登录记录清除失败：{}",
            session_res.unwrap_err()
        ),
        (false, false) => format!(
            "清除未完成：{}；残留目录：{}",
            session_res.unwrap_err(),
            remaining_paths.join("；")
        ),
    };

    mgr.emit_state(&app, String::new(), false);
    Ok(CampusLogoutResult {
        wiped,
        session_cleared,
        message,
        remaining_paths,
    })
}

async fn run_batch_loop(
    app: &AppHandle,
    core: Arc<sciark_core::Core>,
    mgr: &CampusManager,
) -> Result<CampusBatchOutcome, String> {
    let (project_id, query, limit, queue, start_idx) = {
        let b = mgr.batch.read().map_err(|_| "批量状态锁异常".to_string())?;
        (
            b.project_id.clone(),
            b.query.clone(),
            b.limit,
            b.queue.clone(),
            b.next_index,
        )
    };
    let total = queue.len();
    let mut imported_total = 0usize;
    let mut dup_total = 0usize;
    let mut extracted_total = 0usize;

    for idx in start_idx..total {
        if mgr.batch.read().map(|b| b.cancelled).unwrap_or(true) {
            return Ok(CampusBatchOutcome {
                status: "cancelled".to_string(),
                current_index: idx,
                total,
                active_source_id: None,
                message: "批量校园检索已取消。".to_string(),
                imported: imported_total,
                duplicates: dup_total,
                extracted: extracted_total,
            });
        }
        let item = &queue[idx];
        if let Ok(mut b) = mgr.batch.write() {
            b.next_index = idx;
        }
        let Ok(url) = Url::parse(&item.url) else {
            continue;
        };
        if mgr.current_allowlist().allows_url(&url).is_err() {
            continue;
        }

        let load_rx = mgr.wait_for_load_slot();
        let existed = app.get_webview_window(CAMPUS_WINDOW_LABEL).is_some();
        let (window, _, _, _) = ensure_campus_window(
            app,
            mgr,
            &core.paths().data_dir,
            &url,
            &format!("SciArk 隔离校园窗口 · {}", item.label),
        )?;
        if existed {
            window.navigate(url).map_err(|e| e.to_string())?;
        }
        let _ = tokio::time::timeout(Duration::from_secs(30), load_rx).await;
        tokio::time::sleep(Duration::from_millis(900)).await;

        if !item.embedded_query {
            let mut submitted = false;
            for _ in 0..5 {
                if let Ok(val) = execute_bridge(&window, "sciarkCampus.probe()".to_string()).await {
                    if let Ok(p) = serde_json::from_value::<CampusProbeSummary>(val) {
                        if p.login_wall || p.captcha {
                            let _ = window.set_focus();
                            return Ok(CampusBatchOutcome {
                                status: "paused".to_string(),
                                current_index: idx,
                                total,
                                active_source_id: Some(item.source_id.clone()),
                                message: if p.captcha {
                                    format!("{} 出现验证码，已暂停。请在校园窗口手动完成后点「继续自动检索」。", item.label)
                                } else {
                                    format!("{} 停在登录页，已暂停。请在校园窗口完成登录后点「继续自动检索」。", item.label)
                                },
                                imported: imported_total,
                                duplicates: dup_total,
                                extracted: extracted_total,
                            });
                        }
                    }
                }
                let q_lit = js_string_literal(query.trim());
                if let Ok(val) =
                    execute_bridge(&window, format!("sciarkCampus.autoSearch({q_lit})")).await
                {
                    if let Ok(auto) = serde_json::from_value::<CampusAutoSearchPayload>(val) {
                        if auto.submitted {
                            submitted = true;
                            break;
                        }
                        if auto.reason == "login-wall" || auto.reason == "captcha" {
                            let _ = window.set_focus();
                            return Ok(CampusBatchOutcome {
                                status: "paused".to_string(),
                                current_index: idx,
                                total,
                                active_source_id: Some(item.source_id.clone()),
                                message: format!(
                                    "{} 需要人工操作（{}），已暂停。",
                                    item.label, auto.reason
                                ),
                                imported: imported_total,
                                duplicates: dup_total,
                                extracted: extracted_total,
                            });
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(800)).await;
            }
            if !submitted {
                continue;
            }
            tokio::time::sleep(Duration::from_millis(1600)).await;
        }

        let deadline =
            Instant::now() + Duration::from_secs(if item.embedded_query { 8 } else { 12 });
        while Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(700)).await;
            if let Ok(val) = execute_bridge(&window, format!("sciarkCampus.extract({limit})")).await
            {
                if let Ok(parsed) = serde_json::from_value::<CampusExtractPayload>(val) {
                    let clean = parsed.sanitize(limit);
                    if !clean.records.is_empty() {
                        extracted_total += clean.records.len();
                        if !project_id.trim().is_empty() {
                            let records_json: Vec<Value> = clean
                                .records
                                .iter()
                                .map(|r| {
                                    json!({
                                        "title": r.title,
                                        "authors": r.authors,
                                        "year": if r.year > 0 { Value::from(r.year) } else { Value::Null },
                                        "venue": r.venue,
                                        "doi": if r.doi.is_empty() { Value::Null } else { Value::from(r.doi.clone()) },
                                        "abstract": r.r#abstract,
                                        "url": if r.url.is_empty() { Value::Null } else { Value::from(r.url.clone()) },
                                        "source": item.source_id,
                                    })
                                })
                                .collect();
                            let core_c = Arc::clone(&core);
                            let pid_c = project_id.clone();
                            if let Ok(Ok(res)) = tokio::task::spawn_blocking(move || {
                                call_core_sync(
                                    &core_c,
                                    "papers.import",
                                    json!({ "projectId": pid_c, "records": records_json }),
                                )
                            })
                            .await
                            {
                                imported_total +=
                                    res.get("imported").and_then(Value::as_u64).unwrap_or(0)
                                        as usize;
                                dup_total +=
                                    res.get("duplicates").and_then(Value::as_u64).unwrap_or(0)
                                        as usize;
                            }
                        }
                        break;
                    }
                }
            }
        }
    }

    if let Ok(mut b) = mgr.batch.write() {
        b.next_index = total;
    }

    Ok(CampusBatchOutcome {
        status: if extracted_total > 0 { "ok" } else { "empty" }.to_string(),
        current_index: total,
        total,
        active_source_id: None,
        message: format!("已完成 {total} 个校园源检索：识别 {extracted_total} 条，新导入 {imported_total} 条，重复 {dup_total} 条。"),
        imported: imported_total,
        duplicates: dup_total,
        extracted: extracted_total,
    })
}

#[tauri::command]
pub async fn campus_batch_start(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    mgr: State<'_, CampusManager>,
    project_id: String,
    query: String,
    items: Vec<CampusBatchItem>,
    source_urls: Vec<String>,
    school: Option<SchoolAllowlistInput>,
    extra_origins: Option<Vec<String>>,
    limit: Option<usize>,
) -> Result<CampusBatchOutcome, String> {
    let mut allowlist =
        CampusOriginAllowlist::build(&source_urls, school.as_ref()).with_academic_sso_defaults();
    for extra in extra_origins.unwrap_or_default() {
        if let Ok(u) = Url::parse(extra.trim()) {
            if matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
                && matches!(u.scheme(), "http" | "https")
            {
                allowlist = allowlist.with_extra_origin(&extra);
            }
        }
    }
    mgr.merge_session_trusted(&mut allowlist);
    if let Ok(mut g) = mgr.allowlist.write() {
        *g = allowlist;
    }
    {
        let mut b = mgr
            .batch
            .write()
            .map_err(|_| "批量状态锁异常".to_string())?;
        *b = BatchState {
            project_id,
            query,
            limit: limit.unwrap_or(10).clamp(1, 50),
            queue: items,
            next_index: 0,
            cancelled: false,
        };
    }
    run_batch_loop(&app, Arc::clone(&core_state.core), &mgr).await
}

#[tauri::command]
pub async fn campus_batch_resume(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    mgr: State<'_, CampusManager>,
) -> Result<CampusBatchOutcome, String> {
    {
        let mut b = mgr
            .batch
            .write()
            .map_err(|_| "批量状态锁异常".to_string())?;
        b.cancelled = false;
    }
    run_batch_loop(&app, Arc::clone(&core_state.core), &mgr).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusTrustOriginResult {
    pub origin: String,
    pub allowlist_summary: String,
    pub window_open: bool,
}

#[tauri::command]
pub async fn campus_trust_origin(
    app: AppHandle,
    mgr: State<'_, CampusManager>,
    url: String,
) -> Result<CampusTrustOriginResult, String> {
    let normalized = normalize_input_url(&url);
    let (origin, summary) = {
        let mut guard = mgr
            .allowlist
            .write()
            .map_err(|_| "白名单锁异常".to_string())?;
        let origin = guard.add_session_origin(&normalized)?;
        (origin, guard.describe())
    };
    if let Ok(mut trusted) = mgr.session_trusted_origins.write() {
        if !trusted.iter().any(|o| o.eq_ignore_ascii_case(&origin)) {
            trusted.push(origin.clone());
        }
    }
    let window_open = if let (Ok(parsed), Some(window)) = (
        Url::parse(&normalized),
        app.get_webview_window(CAMPUS_WINDOW_LABEL),
    ) {
        let _ = window.navigate(parsed);
        mgr.emit_state(&app, normalized, true);
        true
    } else {
        false
    };
    Ok(CampusTrustOriginResult {
        origin,
        allowlist_summary: summary,
        window_open,
    })
}

#[tauri::command]
pub async fn campus_batch_cancel(mgr: State<'_, CampusManager>) -> Result<(), String> {
    if let Ok(mut b) = mgr.batch.write() {
        b.cancelled = true;
    }
    Ok(())
}
