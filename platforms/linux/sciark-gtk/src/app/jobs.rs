//! M4.2 计算任务页：在本机运行项目内的 Python / R / Shell 脚本。
//!
//! 分工：core 只负责任务账本（`jobs.*`），运行时探测、进程启动、日志流、
//! 超时终止与产物扫描都在客户端完成。
//!
//! GIO 的 `Subprocess` / `InputStream` 不是 `Send`，因此进程放在 GTK 主线程
//! 启动，合并后的 stdout/stderr 通过 `read_async` 回调读取；日志每 250 ms
//! 批量写回 `jobs.update.logChunk`（≤4 Hz）。运行时探测与 core 无关，放在
//! 普通线程里执行，再用 mpsc + `glib::timeout_add_local` 取回结果。

use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use serde::{Deserialize, Serialize};

use super::AppState;
use crate::backend::{
    ComputeJob, JobArtifact, JobInput, JobPatch, ProjectSummary, JOB_DEFAULT_TIMEOUT_SECONDS,
    JOB_KIND_PYTHON, JOB_KIND_R, JOB_KIND_SHELL, JOB_LOG_CHUNK_LIMIT, JOB_LOG_TAIL_LIMIT,
};

// ---------------------------------------------------------------------------
// 纯逻辑：设置、参数、脚本解析、时间与产物（可单测）
// ---------------------------------------------------------------------------

/// 计算运行时设置。契约没有 `settings.compute` RPC，GTK 先在数据目录里
/// 保存一份本地设置（与 legacy desktop 的 `settings.compute` 同名字段）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComputeSettings {
    #[serde(default)]
    pub python_path: String,
    #[serde(default)]
    pub r_path: String,
}

pub(crate) fn compute_settings_path(data_dir: &str) -> PathBuf {
    Path::new(data_dir).join("compute-settings.json")
}

pub(crate) fn load_compute_settings(data_dir: &str) -> ComputeSettings {
    std::fs::read_to_string(compute_settings_path(data_dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn save_compute_settings(
    data_dir: &str,
    settings: &ComputeSettings,
) -> Result<(), String> {
    let path = compute_settings_path(data_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("无法创建设置目录 {}：{err}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(settings)
        .map_err(|err| format!("无法序列化计算设置：{err}"))?;
    std::fs::write(&path, text).map_err(|err| format!("无法写入 {}：{err}", path.display()))
}

/// 按空白拆分参数，支持单引号与双引号；不支持的转义按字面处理。
pub(crate) fn parse_args(text: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut started = false;

    for ch in text.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            started = true;
            continue;
        }
        match quote {
            Some(q) if ch == '\\' && q == '"' => escaped = true,
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true;
            }
            None if ch == '\\' => {
                escaped = true;
                started = true;
            }
            None if ch.is_whitespace() => {
                if started || !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None => {
                current.push(ch);
                started = true;
            }
        }
    }

    if escaped {
        current.push('\\');
    }
    if let Some(q) = quote {
        let name = if q == '\'' { "单引号" } else { "双引号" };
        return Err(format!("参数里的{name}没有闭合。"));
    }
    if started || !current.is_empty() {
        args.push(current);
    }

    if args.len() > 20 {
        return Err("参数最多 20 个。".into());
    }
    for arg in &args {
        if arg.chars().count() > 300 {
            return Err("单个参数不能超过 300 个字符。".into());
        }
    }
    Ok(args)
}

/// 校验脚本扩展名是否匹配任务类型。返回 true 表示允许执行。
pub(crate) fn script_extension_allowed(kind: &str, path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match kind {
        JOB_KIND_PYTHON => matches!(ext.as_deref(), Some("py") | Some("pyw")),
        JOB_KIND_R => ext.as_deref() == Some("r"),
        JOB_KIND_SHELL => {
            ext.is_none()
                || matches!(
                    ext.as_deref(),
                    Some("sh") | Some("ps1") | Some("bat") | Some("cmd")
                )
        }
        _ => false,
    }
}

/// 解析并校验脚本路径：必须存在、类型匹配，且位于项目目录内。
///
/// 返回（绝对路径，写入 `jobs.create.scriptPath` 的项目内相对路径）。
pub(crate) fn resolve_script(
    project_dir: &Path,
    input: &str,
    kind: &str,
) -> Result<(PathBuf, String), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("请填写脚本路径，或点「选择…」挑选项目内的脚本。".into());
    }
    let raw = Path::new(trimmed);
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        project_dir.join(raw)
    };
    if !script_extension_allowed(kind, &candidate) {
        let expected = match kind {
            JOB_KIND_PYTHON => ".py / .pyw",
            JOB_KIND_R => ".r / .R",
            _ => ".sh / .ps1 / .bat / .cmd 或无扩展名",
        };
        return Err(format!("脚本类型不匹配：{kind} 任务需要 {expected}。"));
    }
    let project = project_dir
        .canonicalize()
        .map_err(|err| format!("项目目录不存在或无法读取：{}（{err}）", project_dir.display()))?;
    let script = candidate
        .canonicalize()
        .map_err(|_| format!("脚本不存在或无法读取：{}", candidate.display()))?;
    if !script.starts_with(&project) {
        return Err("脚本必须位于项目目录内。".into());
    }
    let relative = script
        .strip_prefix(&project)
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| trimmed.to_string());
    if relative.is_empty() || relative.chars().count() > 1000 {
        return Err("脚本相对路径长度必须在 1–1000 字符之间。".into());
    }
    Ok((script, relative))
}

/// 项目目录：优先使用 `.sciarkproj` 所在目录；native core 创建的课题没有
/// `filePath`，与 core 的 `project_directory()` 一样回落到
/// `<dataDir>/projects/<projectId>`。
pub(crate) fn project_dir(project: &ProjectSummary, data_dir: &str) -> PathBuf {
    if let Some(recorded) = project
        .file_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let path = PathBuf::from(recorded);
        if path.is_dir() {
            return path;
        }
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            return parent.to_path_buf();
        }
    }
    let data = PathBuf::from(data_dir);
    let data = if data.is_absolute() {
        data
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(data)
    };
    data.join("projects").join(&project.id)
}

/// 递归扫描产物目录，返回相对文件名与字节数（最多 200 项，按文件名排序）。
pub(crate) fn scan_artifacts(dir: &Path) -> Vec<JobArtifact> {
    let mut artifacts = Vec::new();
    walk_artifacts(dir, dir, &mut artifacts);
    artifacts.sort_by(|a, b| a.name.cmp(&b.name));
    artifacts.truncate(200);
    artifacts
}

fn walk_artifacts(dir: &Path, base: &Path, out: &mut Vec<JobArtifact>) {
    if out.len() >= 200 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= 200 {
            return;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk_artifacts(&path, base, out);
        } else if meta.is_file() {
            let name = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(JobArtifact {
                name,
                bytes: meta.len().min(i64::MAX as u64) as i64,
            });
        }
    }
}

/// 从日志缓冲里取出不超过 `limit` 个字符的一块，剩余的留在缓冲里。
pub(crate) fn take_log_chunk(buffer: &mut String, limit: usize) -> Option<String> {
    if buffer.is_empty() || limit == 0 {
        return None;
    }
    let split = buffer
        .char_indices()
        .nth(limit)
        .map(|(index, _)| index)
        .unwrap_or(buffer.len());
    let rest = buffer.split_off(split);
    Some(std::mem::replace(buffer, rest))
}

/// 界面日志只保留最后 `JOB_LOG_TAIL_LIMIT` 个字符，并加一行截断标记。
pub(crate) fn clamp_log_display(text: &str) -> String {
    let count = text.chars().count();
    if count <= JOB_LOG_TAIL_LIMIT {
        return text.to_string();
    }
    let skip = count - JOB_LOG_TAIL_LIMIT;
    let tail: String = text.chars().skip(skip).collect();
    format!("[日志已截断，仅保留最后 {JOB_LOG_TAIL_LIMIT} 字符]\n{tail}")
}

pub(crate) fn status_text(status: &str) -> &'static str {
    match status {
        "queued" => "排队中",
        "running" => "运行中",
        "succeeded" => "已完成",
        "failed" => "失败",
        "cancelled" => "已取消",
        "interrupted" => "已中断",
        _ => "未知",
    }
}

pub(crate) fn kind_label(kind: &str) -> &str {
    match kind {
        JOB_KIND_PYTHON => "Python",
        JOB_KIND_R => "R",
        JOB_KIND_SHELL => "Shell",
        _ => kind,
    }
}

pub(crate) fn format_bytes(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes < 1024.0 {
        format!("{} B", bytes as i64)
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else if bytes < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

pub(crate) fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

pub(crate) fn iso8601_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    iso8601_from_unix(seconds)
}

/// 秒级 UNIX 时间转 UTC ISO 8601（不引入 chrono）。
pub(crate) fn iso8601_from_unix(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

// ---------------------------------------------------------------------------
// 运行时检测
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeInfo {
    pub kind: &'static str,
    pub label: &'static str,
    pub available: bool,
    pub command: String,
    pub version: String,
    pub manual: bool,
    pub hint: String,
}

pub(crate) fn probe_version(program: &str) -> Result<String, String> {
    let program = program.trim();
    if program.is_empty() {
        return Err("路径为空。".into());
    }
    let output = std::process::Command::new(program)
        .arg("--version")
        .output()
        .map_err(|err| format!("无法执行 {program}：{err}"))?;
    let mut text = String::new();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let first = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string();
    if output.status.success() {
        Ok(if first.is_empty() {
            "版本未知".to_string()
        } else {
            first
        })
    } else if first.is_empty() {
        Err(format!("{program} --version 退出码 {}", output.status))
    } else {
        Err(first)
    }
}

fn detect_one(
    kind: &'static str,
    label: &'static str,
    manual_path: &str,
    candidates: &[&str],
) -> RuntimeInfo {
    let manual_path = manual_path.trim();
    if !manual_path.is_empty() {
        return match probe_version(manual_path) {
            Ok(version) => RuntimeInfo {
                kind,
                label,
                available: true,
                command: manual_path.to_string(),
                version,
                manual: true,
                hint: format!("使用手动指定的 {label}；脚本在任务产物目录内运行。"),
            },
            Err(error) => RuntimeInfo {
                kind,
                label,
                available: false,
                command: manual_path.to_string(),
                version: String::new(),
                manual: true,
                hint: format!("手动指定的 {label} 无法执行：{error}"),
            },
        };
    }
    let mut last_error = String::new();
    for candidate in candidates {
        match probe_version(candidate) {
            Ok(version) => {
                return RuntimeInfo {
                    kind,
                    label,
                    available: true,
                    command: (*candidate).to_string(),
                    version,
                    manual: false,
                    hint: String::new(),
                };
            }
            Err(error) => last_error = error,
        }
    }
    RuntimeInfo {
        kind,
        label,
        available: false,
        command: String::new(),
        version: String::new(),
        manual: false,
        hint: format!("未找到 {label}：{last_error}"),
    }
}

pub(crate) fn detect_runtimes(settings: &ComputeSettings) -> Vec<RuntimeInfo> {
    vec![
        detect_one(
            JOB_KIND_PYTHON,
            "Python",
            &settings.python_path,
            &["python3", "python"],
        ),
        detect_one(JOB_KIND_R, "R", &settings.r_path, &["Rscript"]),
    ]
}

fn runtime_line(runtimes: &[RuntimeInfo]) -> String {
    if runtimes.is_empty() {
        return "尚未检测运行时。".to_string();
    }
    runtimes
        .iter()
        .map(|runtime| {
            if runtime.available {
                format!(
                    "{} {}（{}，{}）",
                    runtime.label,
                    runtime.version,
                    runtime.command,
                    if runtime.manual { "手动路径" } else { "自动检测" }
                )
            } else {
                format!("{} 不可用", runtime.label)
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn runtime_hint(runtimes: &[RuntimeInfo]) -> String {
    let hints: Vec<String> = runtimes
        .iter()
        .filter(|runtime| !runtime.available)
        .map(|runtime| runtime.hint.clone())
        .collect();
    if hints.is_empty() {
        "运行时已就绪。".to_string()
    } else {
        hints.join("\n")
    }
}

// ---------------------------------------------------------------------------
// 页面
// ---------------------------------------------------------------------------

struct Runner {
    job_id: String,
    subprocess: gio::Subprocess,
    buffer: Rc<RefCell<String>>,
    display: Rc<RefCell<String>>,
    eof: Rc<Cell<bool>>,
    exited: Rc<Cell<bool>>,
    started: Instant,
    timeout_seconds: u32,
    artifacts_dir: PathBuf,
    cancel_requested: Cell<bool>,
    timeout_killed: Cell<bool>,
    term_sent: Cell<bool>,
    forced: Cell<bool>,
    term_at: Cell<Option<Instant>>,
    exited_at: Cell<Option<Instant>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FinishKind {
    Exited,
    Cancelled,
    TimedOut,
}

struct JobsPage {
    state: Rc<AppState>,
    project: ProjectSummary,
    project_dir: PathBuf,
    window: gtk::ApplicationWindow,
    kind: gtk::DropDown,
    title: gtk::Entry,
    script: gtk::Entry,
    args: gtk::Entry,
    timeout: gtk::SpinButton,
    start_button: gtk::Button,
    cancel_button: gtk::Button,
    refresh_button: gtk::Button,
    clear_button: gtk::Button,
    choose_button: gtk::Button,
    python_entry: gtk::Entry,
    r_entry: gtk::Entry,
    save_paths_button: gtk::Button,
    detect_button: gtk::Button,
    runtime_label: gtk::Label,
    list: gtk::ListBox,
    count_label: gtk::Label,
    status: gtk::Label,
    detail_title: gtk::Label,
    detail_meta: gtk::Label,
    artifacts_label: gtk::Label,
    log_view: gtk::TextView,
    runtimes: RefCell<Vec<RuntimeInfo>>,
    jobs: RefCell<Vec<ComputeJob>>,
    selected: RefCell<Option<String>>,
    runner: RefCell<Option<Runner>>,
    closed: Cell<bool>,
}

pub fn build(
    state: &Rc<AppState>,
    project: &ProjectSummary,
    window: &gtk::ApplicationWindow,
    parent: &gtk::Box,
) {
    let project_dir = project_dir(project, &state.data_dir);
    if let Err(error) = std::fs::create_dir_all(&project_dir) {
        eprintln!(
            "计算任务页：无法创建项目目录 {}：{error}",
            project_dir.display()
        );
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_widget_name("jobs-page");
    root.set_hexpand(true);

    let intro = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let intro_text = gtk::Label::new(Some(
        "在项目目录内运行 Python / R / Shell 脚本；日志实时写回 core，结束时扫描产物。",
    ));
    intro_text.add_css_class("muted");
    intro_text.set_xalign(0.0);
    intro_text.set_wrap(true);
    intro_text.set_hexpand(true);
    intro.append(&intro_text);
    let active_chip = gtk::Label::new(Some("M4.2 · 本机执行"));
    active_chip.add_css_class("chip");
    active_chip.set_widget_name("jobs-active-chip");
    intro.append(&active_chip);
    root.append(&intro);

    // ---- 顶部：运行时状态 + 手动路径 -------------------------------------
    let runtime_panel = gtk::Box::new(gtk::Orientation::Vertical, 6);
    runtime_panel.add_css_class("panel");
    runtime_panel.set_margin_top(2);
    runtime_panel.set_margin_bottom(2);
    runtime_panel.set_margin_start(14);
    runtime_panel.set_margin_end(14);

    let runtime_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let runtime_title = gtk::Label::new(Some("运行时"));
    runtime_title.add_css_class("card-title");
    runtime_title.set_xalign(0.0);
    runtime_head.append(&runtime_title);
    let runtime_label = gtk::Label::new(Some("正在检测…"));
    runtime_label.add_css_class("muted");
    runtime_label.set_xalign(0.0);
    runtime_label.set_hexpand(true);
    runtime_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    runtime_label.set_widget_name("jobs-runtime-status");
    runtime_head.append(&runtime_label);
    let detect_button = gtk::Button::with_label("重新检测");
    detect_button.add_css_class("quiet");
    detect_button.set_widget_name("jobs-detect");
    runtime_head.append(&detect_button);
    runtime_panel.append(&runtime_head);

    let path_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let python_entry = gtk::Entry::new();
    python_entry.set_widget_name("jobs-python-path");
    python_entry.set_placeholder_text(Some("Python 手动路径（留空自动检测 python3 / python）"));
    python_entry.set_hexpand(true);
    let r_entry = gtk::Entry::new();
    r_entry.set_widget_name("jobs-r-path");
    r_entry.set_placeholder_text(Some("R 手动路径（留空自动检测 Rscript）"));
    r_entry.set_hexpand(true);
    let save_paths_button = gtk::Button::with_label("保存路径");
    save_paths_button.add_css_class("quiet");
    save_paths_button.set_widget_name("jobs-save-paths");
    path_row.append(&python_entry);
    path_row.append(&r_entry);
    path_row.append(&save_paths_button);
    runtime_panel.append(&path_row);
    root.append(&runtime_panel);

    // ---- 主体：左表单 / 右任务记录与日志 ---------------------------------
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    body.set_vexpand(true);

    let form = gtk::Box::new(gtk::Orientation::Vertical, 8);
    form.add_css_class("panel");
    form.set_width_request(392);
    form.set_valign(gtk::Align::Start);
    form.set_margin_start(14);
    form.set_margin_end(14);
    form.set_margin_top(12);
    form.set_margin_bottom(12);

    let form_title = gtk::Label::new(Some("新建任务"));
    form_title.add_css_class("card-title");
    form_title.set_xalign(0.0);
    form.append(&form_title);

    form.append(&field_label("脚本类型"));
    let kind = gtk::DropDown::from_strings(&["Python", "R", "Shell"]);
    kind.set_widget_name("jobs-kind");
    kind.set_selected(0);
    form.append(&kind);

    form.append(&field_label("任务标题"));
    let title = gtk::Entry::new();
    title.set_widget_name("jobs-title");
    title.set_placeholder_text(Some("例如：回归模型拟合"));
    title.set_max_length(120);
    form.append(&title);

    form.append(&field_label("脚本路径（项目内）"));
    let script_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let script = gtk::Entry::new();
    script.set_widget_name("jobs-script");
    script.set_placeholder_text(Some("scripts/analysis.py"));
    script.set_hexpand(true);
    let choose_button = gtk::Button::with_label("选择…");
    choose_button.add_css_class("quiet");
    choose_button.set_widget_name("jobs-choose-script");
    script_row.append(&script);
    script_row.append(&choose_button);
    form.append(&script_row);

    form.append(&field_label("参数（按空白拆分，可用引号）"));
    let args = gtk::Entry::new();
    args.set_widget_name("jobs-args");
    args.set_placeholder_text(Some("--fast \"数据 文件.csv\""));
    form.append(&args);

    form.append(&field_label("超时（秒，1–86400）"));
    let timeout = gtk::SpinButton::with_range(1.0, 86_400.0, 1.0);
    timeout.set_widget_name("jobs-timeout");
    timeout.set_digits(0);
    timeout.set_numeric(true);
    timeout.set_value(f64::from(JOB_DEFAULT_TIMEOUT_SECONDS));
    form.append(&timeout);

    let button_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let start_button = gtk::Button::with_label("开始运行");
    start_button.add_css_class("primary");
    start_button.set_widget_name("jobs-start");
    let cancel_button = gtk::Button::with_label("取消任务");
    cancel_button.add_css_class("quiet");
    cancel_button.set_widget_name("jobs-cancel");
    button_row.append(&start_button);
    button_row.append(&cancel_button);
    form.append(&button_row);

    let note = gtk::Label::new(Some(
        "脚本必须位于项目目录内；任务以产物目录为工作目录，产物会随任务记录归档。",
    ));
    note.add_css_class("faint");
    note.set_xalign(0.0);
    note.set_wrap(true);
    form.append(&note);
    body.append(&form);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 12);
    right.set_hexpand(true);
    right.set_vexpand(true);

    let list_panel = gtk::Box::new(gtk::Orientation::Vertical, 6);
    list_panel.add_css_class("panel");
    list_panel.set_margin_start(14);
    list_panel.set_margin_end(14);
    list_panel.set_margin_top(12);
    list_panel.set_margin_bottom(12);

    let list_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let list_title = gtk::Label::new(Some("任务记录"));
    list_title.add_css_class("card-title");
    list_title.set_xalign(0.0);
    list_head.append(&list_title);
    let count_label = gtk::Label::new(Some("0 条"));
    count_label.add_css_class("chip");
    count_label.set_widget_name("jobs-count");
    list_head.append(&count_label);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    list_head.append(&spacer);
    let refresh_button = gtk::Button::with_label("刷新");
    refresh_button.add_css_class("quiet");
    refresh_button.set_widget_name("jobs-refresh");
    list_head.append(&refresh_button);
    let clear_button = gtk::Button::with_label("清理终态");
    clear_button.add_css_class("quiet");
    clear_button.set_widget_name("jobs-clear");
    list_head.append(&clear_button);
    list_panel.append(&list_head);

    let list = gtk::ListBox::new();
    list.set_widget_name("jobs-list");
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("boxed-list");
    let list_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(170)
        .vexpand(true)
        .child(&list)
        .build();
    list_scroll.set_has_frame(false);
    list_panel.append(&list_scroll);
    right.append(&list_panel);

    let detail_panel = gtk::Box::new(gtk::Orientation::Vertical, 5);
    detail_panel.add_css_class("panel");
    detail_panel.set_margin_start(14);
    detail_panel.set_margin_end(14);
    detail_panel.set_margin_top(12);
    detail_panel.set_margin_bottom(12);
    detail_panel.set_vexpand(true);

    let detail_title = gtk::Label::new(Some("尚未选择任务"));
    detail_title.add_css_class("card-title");
    detail_title.set_xalign(0.0);
    detail_title.set_wrap(true);
    detail_title.set_widget_name("jobs-detail-title");
    detail_panel.append(&detail_title);

    let detail_meta = gtk::Label::new(Some(
        "创建任务后，实时日志、退出码与产物会显示在这里。",
    ));
    detail_meta.add_css_class("muted");
    detail_meta.set_xalign(0.0);
    detail_meta.set_wrap(true);
    detail_meta.set_widget_name("jobs-detail-meta");
    detail_panel.append(&detail_meta);

    let artifacts_label = gtk::Label::new(Some("产物：—"));
    artifacts_label.add_css_class("faint");
    artifacts_label.set_xalign(0.0);
    artifacts_label.set_wrap(true);
    artifacts_label.set_selectable(true);
    artifacts_label.set_widget_name("jobs-artifacts");
    detail_panel.append(&artifacts_label);

    let log_label = gtk::Label::new(Some("日志"));
    log_label.add_css_class("muted");
    log_label.set_xalign(0.0);
    detail_panel.append(&log_label);

    let log_view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .build();
    log_view.set_widget_name("jobs-log");
    log_view.add_css_class("monospace");
    log_view.set_monospace(true);
    let log_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(240)
        .vexpand(true)
        .child(&log_view)
        .build();
    log_scroll.set_has_frame(true);
    detail_panel.append(&log_scroll);
    right.append(&detail_panel);

    body.append(&right);
    root.append(&body);

    let status = gtk::Label::new(Some("正在读取任务记录…"));
    status.add_css_class("muted");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_selectable(true);
    status.set_widget_name("jobs-status");
    root.append(&status);

    parent.append(&root);

    let page = Rc::new(JobsPage {
        state: state.clone(),
        project: project.clone(),
        project_dir,
        window: window.clone(),
        kind,
        title,
        script,
        args,
        timeout,
        start_button: start_button.clone(),
        cancel_button: cancel_button.clone(),
        refresh_button: refresh_button.clone(),
        clear_button: clear_button.clone(),
        choose_button: choose_button.clone(),
        python_entry: python_entry.clone(),
        r_entry: r_entry.clone(),
        save_paths_button: save_paths_button.clone(),
        detect_button: detect_button.clone(),
        runtime_label,
        list,
        count_label,
        status,
        detail_title,
        detail_meta,
        artifacts_label,
        log_view,
        runtimes: RefCell::new(Vec::new()),
        jobs: RefCell::new(Vec::new()),
        selected: RefCell::new(None),
        runner: RefCell::new(None),
        closed: Cell::new(false),
    });

    let settings = load_compute_settings(&state.data_dir);
    page.python_entry.set_text(&settings.python_path);
    page.r_entry.set_text(&settings.r_path);
    page.apply_runtimes(&detect_runtimes(&settings));
    page.set_status("正在核对上次退出时的任务…");

    match state.client.jobs_reconcile_interrupted(&project.id) {
        Ok(0) => {}
        Ok(count) => page.set_status(&format!(
            "已把上次退出时遗留的 {count} 个任务标记为「已中断」。"
        )),
        Err(error) => page.set_status(&format!(
            "核对中断任务失败：{}",
            error.user_message()
        )),
    }
    page.refresh_jobs();
    page.update_detail();

    // 事件绑定
    let page_kind = page.clone();
    page.kind.connect_selected_notify(move |_| {
        page_kind.update_kind_hint();
    });

    let page_choose = page.clone();
    page.choose_button.connect_clicked(move |_| {
        page_choose.choose_script();
    });
    let page_start = page.clone();
    page.start_button.connect_clicked(move |_| {
        page_start.start_job();
    });
    let page_cancel = page.clone();
    page.cancel_button.connect_clicked(move |_| {
        page_cancel.cancel_job();
    });
    let page_refresh = page.clone();
    page.refresh_button.connect_clicked(move |_| {
        page_refresh.refresh_jobs();
        page_refresh.set_status("任务记录已刷新。");
    });
    let page_clear = page.clone();
    page.clear_button.connect_clicked(move |_| {
        page_clear.clear_jobs();
    });
    let page_save = page.clone();
    page.save_paths_button.connect_clicked(move |_| {
        page_save.save_paths();
    });
    let page_detect = page.clone();
    page.detect_button.connect_clicked(move |_| {
        page_detect.detect_in_thread();
    });

    let page_select = page.clone();
    page.list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            let id = row.widget_name().to_string();
            page_select.select_job(&id);
        }
    });

    let page_tick = page.clone();
    page.cancel_button.set_sensitive(false);
    glib::timeout_add_local(Duration::from_millis(250), move || {
        page_tick.tick()
    });

    let page_close = page.clone();
    window.connect_close_request(move |_| {
        page_close.closed.set(true);
        if let Some(runner) = page_close.runner.borrow().as_ref() {
            let _ = runner.subprocess.send_signal(15);
            runner.subprocess.force_exit();
        }
        glib::Propagation::Proceed
    });
}

fn field_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label
}

impl JobsPage {
    fn set_status(&self, text: &str) {
        self.status.set_text(text);
    }

    fn update_kind_hint(&self) {
        let kind = self.current_kind();
        let hint = match kind {
            JOB_KIND_PYTHON => "Python 任务只接受 .py / .pyw。",
            JOB_KIND_R => "R 任务只接受 .r / .R。",
            _ => "Shell 任务接受 .sh / .ps1 / .bat / .cmd 或无扩展名脚本。",
        };
        self.set_status(hint);
    }

    fn current_kind(&self) -> &'static str {
        match self.kind.selected() {
            0 => JOB_KIND_PYTHON,
            1 => JOB_KIND_R,
            2 => JOB_KIND_SHELL,
            _ => JOB_KIND_PYTHON,
        }
    }

    fn apply_runtimes(&self, runtimes: &[RuntimeInfo]) {
        *self.runtimes.borrow_mut() = runtimes.to_vec();
        self.runtime_label.set_text(&runtime_line(runtimes));
        self.runtime_label.set_tooltip_text(Some(&runtime_hint(runtimes)));
    }

    fn runtime_for(&self, kind: &str) -> Option<RuntimeInfo> {
        self.runtimes
            .borrow()
            .iter()
            .find(|runtime| runtime.kind == kind)
            .cloned()
    }

    fn detect_in_thread(&self) {
        self.set_status("正在检测本机运行时…");
        let settings = ComputeSettings {
            python_path: self.python_entry.text().to_string(),
            r_path: self.r_entry.text().to_string(),
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(detect_runtimes(&settings));
        });
        let status = self.status.clone();
        let runtimes_cell = self.runtimes.clone();
        let runtime_label = self.runtime_label.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            match receiver.try_recv() {
                Ok(runtimes) => {
                    *runtimes_cell.borrow_mut() = runtimes.clone();
                    runtime_label.set_text(&runtime_line(&runtimes));
                    runtime_label.set_tooltip_text(Some(&runtime_hint(&runtimes)));
                    status.set_text("运行时检测完成。");
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    status.set_text("运行时检测失败：后台线程意外结束。");
                    glib::ControlFlow::Break
                }
            }
        });
    }

    fn save_paths(&self) {
        let settings = ComputeSettings {
            python_path: self.python_entry.text().to_string(),
            r_path: self.r_entry.text().to_string(),
        };
        if let Err(error) = save_compute_settings(&self.state.data_dir, &settings) {
            self.set_status(&format!("保存运行时路径失败：{error}"));
            return;
        }
        let runtimes = detect_runtimes(&settings);
        self.apply_runtimes(&runtimes);
        self.set_status("运行时路径已保存，并已重新检测。");
    }

    fn refresh_jobs(&self) {
        match self.state.client.jobs_list(&self.project.id, Some(50)) {
            Ok(jobs) => {
                let count = jobs.len();
                *self.jobs.borrow_mut() = jobs.clone();
                self.render_list(&jobs);
                self.count_label.set_text(&format!("{count} 条"));
                if self.selected.borrow().is_none() {
                    if let Some(first) = jobs.first() {
                        self.select_job(&first.id);
                    }
                }
                self.update_detail();
            }
            Err(error) => {
                self.set_status(&format!("读取任务记录失败：{}", error.user_message()));
            }
        }
    }

    fn render_list(&self, jobs: &[ComputeJob]) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        if jobs.is_empty() {
            let empty = gtk::ListBoxRow::new();
            empty.set_selectable(false);
            empty.set_activatable(false);
            let label = gtk::Label::new(Some("还没有任务。填写左侧表单后点「开始运行」。"));
            label.add_css_class("faint");
            label.set_margin_top(10);
            label.set_margin_bottom(10);
            empty.set_child(Some(&label));
            self.list.append(&empty);
            return;
        }
        for job in jobs {
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(&job.id);
            let content = gtk::Box::new(gtk::Orientation::Vertical, 3);
            content.set_margin_top(7);
            content.set_margin_bottom(7);
            content.set_margin_start(10);
            content.set_margin_end(10);
            let state_label = if job.is_terminal() { "已结束" } else { "进行中" };
            row.set_tooltip_text(Some(&format!(
                "{state_label} · {} · 创建于 {}",
                kind_label(&job.kind),
                job.created_at
            )));

            let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let chip = gtk::Label::new(Some(status_text(&job.status)));
            chip.add_css_class("chip");
            if job.is_active() {
                chip.add_css_class("chip-live");
            }
            head.append(&chip);
            let title = gtk::Label::new(Some(&job.title));
            title.add_css_class("card-title");
            title.set_xalign(0.0);
            title.set_hexpand(true);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            head.append(&title);
            let kind = gtk::Label::new(Some(kind_label(&job.kind)));
            kind.add_css_class("muted");
            head.append(&kind);
            content.append(&head);

            let meta = gtk::Label::new(Some(&format!(
                "{} · {} · 超时 {} 秒",
                job.script_path,
                if job.args.is_empty() {
                    "无参数".to_string()
                } else {
                    job.args.join(" ")
                },
                job.timeout_seconds
            )));
            meta.add_css_class("faint");
            meta.set_xalign(0.0);
            meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
            content.append(&meta);

            row.set_child(Some(&content));
            self.list.append(&row);
        }
    }

    fn selected_job(&self) -> Option<ComputeJob> {
        let id = self.selected.borrow().clone()?;
        self.jobs
            .borrow()
            .iter()
            .find(|job| job.id == id)
            .cloned()
    }

    fn select_job(&self, id: &str) {
        *self.selected.borrow_mut() = Some(id.to_string());
        // 详情以核心的最新记录为准，避免只依赖列表快照。
        if let Ok(job) = self.state.client.jobs_get(&self.project.id, id) {
            if let Some(slot) = self.jobs.borrow_mut().iter_mut().find(|job| job.id == id) {
                *slot = job;
            }
        }
        self.update_detail();
    }

    fn active_job_id(&self) -> Option<String> {
        self.runner
            .borrow()
            .as_ref()
            .map(|runner| runner.job_id.clone())
    }

    fn update_detail(&self) {
        let Some(job) = self.selected_job().or_else(|| self.jobs.borrow().first().cloned()) else {
            self.detail_title.set_text("尚未选择任务");
            self.detail_meta
                .set_text("创建任务后，实时日志、退出码与产物会显示在这里。");
            self.artifacts_label.set_text("产物：—");
            self.log_view.buffer().set_text("");
            return;
        };

        let active_local = self.active_job_id().as_deref() == Some(job.id.as_str());
        self.detail_title
            .set_text(&format!("{} · {}", job.title, status_text(&job.status)));

        let mut meta = vec![
            kind_label(&job.kind).to_string(),
            format!("脚本 {}", job.script_path),
            format!("超时 {} 秒", job.timeout_seconds),
        ];
        if !job.args.is_empty() {
            meta.push(format!("参数 {}", job.args.join(" ")));
        }
        if let Some(code) = job.exit_code {
            meta.push(format!("退出码 {code}"));
        }
        meta.push(format!(
            "日志 {}",
            format_bytes(job.log_bytes.min(i64::MAX as u64) as i64)
        ));
        if let Some(started) = job.started_at.as_deref().filter(|text| !text.is_empty()) {
            meta.push(format!("开始 {started}"));
        } else if !job.created_at.is_empty() {
            meta.push(format!("创建 {}", job.created_at));
        }
        if active_local {
            if let Some(runner) = self.runner.borrow().as_ref() {
                meta.push(format!(
                    "已运行 {} 秒",
                    runner.started.elapsed().as_secs()
                ));
            }
        }
        if !job.message.is_empty() {
            meta.push(job.message.clone());
        }
        self.detail_meta.set_text(&meta.join(" · "));

        if job.artifacts.is_empty() {
            self.artifacts_label
                .set_text("产物：暂无（任务结束后扫描产物目录）");
        } else {
            let mut parts: Vec<String> = job
                .artifacts
                .iter()
                .take(8)
                .map(|artifact| format!("{}（{}）", artifact.name, format_bytes(artifact.bytes)))
                .collect();
            if job.artifacts.len() > 8 {
                parts.push(format!("等 {} 项", job.artifacts.len()));
            }
            self.artifacts_label
                .set_text(&format!("产物：{}", parts.join("；")));
        }

        let log_text = if active_local {
            let display = self
                .runner
                .borrow()
                .as_ref()
                .map(|runner| clamp_log_display(&runner.display.borrow()))
                .unwrap_or_default();
            if display.is_empty() {
                "正在等待脚本输出…".to_string()
            } else {
                display
            }
        } else if !job.log_tail.is_empty() {
            job.log_tail.clone()
        } else if !job.message.is_empty() {
            job.message.clone()
        } else {
            "暂无日志。".to_string()
        };
        self.log_view.buffer().set_text(&log_text);

        let active = job.is_active();
        self.cancel_button.set_sensitive(active);
    }

    // ---- 选择脚本 ---------------------------------------------------------
    fn choose_script(&self) {
        let dialog = gtk::FileDialog::builder()
            .title("选择项目内的脚本")
            .modal(true)
            .build();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(match self.current_kind() {
            JOB_KIND_PYTHON => "Python 脚本",
            JOB_KIND_R => "R 脚本",
            _ => "Shell 脚本",
        }));
        match self.current_kind() {
            JOB_KIND_PYTHON => {
                filter.add_pattern("*.py");
                filter.add_pattern("*.pyw");
            }
            JOB_KIND_R => {
                filter.add_pattern("*.r");
                filter.add_pattern("*.R");
            }
            _ => {
                filter.add_pattern("*.sh");
                filter.add_pattern("*.ps1");
                filter.add_pattern("*.bat");
                filter.add_pattern("*.cmd");
            }
        }
        let store = gio::ListStore::new::<gtk::FileFilter>();
        store.append(&filter);
        dialog.set_filters(Some(&store));
        dialog.set_default_filter(Some(&filter));
        if self.project_dir.is_dir() {
            dialog.set_initial_folder(Some(&gio::File::for_path(&self.project_dir)));
        }

        let window = self.window.clone();
        let project_dir = self.project_dir.clone();
        let entry = self.script.clone();
        let status = self.status.clone();
        dialog.open(
            Some(&window),
            None::<&gio::Cancellable>,
            move |result| match result {
                Ok(file) => {
                    if let Some(path) = file.path() {
                        let text = path
                            .strip_prefix(&project_dir)
                            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|_| path.to_string_lossy().into_owned());
                        entry.set_text(&text);
                        status.set_text("已选择脚本；每次运行前仍会校验它位于项目目录内。");
                    }
                }
                Err(_) => {
                    status.set_text("已取消选择脚本。");
                }
            },
        );
    }

    // ---- 启动任务 ---------------------------------------------------------
    fn start_job(&self) {
        if self.runner.borrow().is_some() {
            self.set_status("当前项目已有任务在运行，请先等待或取消。");
            return;
        }
        if self.jobs.borrow().iter().any(|job| job.is_active()) {
            self.set_status("项目里已有排队或运行中的任务；同一项目同一时间只跑一个。");
            return;
        }

        let kind = self.current_kind();
        if self.runtimes.borrow().is_empty() {
            let settings = load_compute_settings(&self.state.data_dir);
            self.apply_runtimes(&detect_runtimes(&settings));
        }

        let (command, runtime_name) = if kind == JOB_KIND_SHELL {
            ("sh".to_string(), "Shell".to_string())
        } else {
            let Some(runtime) = self.runtime_for(kind) else {
                self.set_status("运行时尚未检测，请点「重新检测」。");
                return;
            };
            if !runtime.available {
                self.set_status(&format!(
                    "{}不可用：{}",
                    runtime.label,
                    runtime.hint
                ));
                return;
            }
            (
                runtime.command.clone(),
                format!("{} {}", runtime.label, runtime.version),
            )
        };

        let title = self.title.text().trim().to_string();
        if title.is_empty() {
            self.set_status("请填写任务标题。");
            return;
        }
        if title.chars().count() > 120 {
            self.set_status("任务标题不能超过 120 个字符。");
            return;
        }

        let (script_abs, script_rel) = match resolve_script(
            &self.project_dir,
            &self.script.text(),
            kind,
        ) {
            Ok(value) => value,
            Err(message) => {
                self.set_status(&message);
                return;
            }
        };
        let args = match parse_args(&self.args.text()) {
            Ok(args) => args,
            Err(message) => {
                self.set_status(&message);
                return;
            }
        };
        let timeout_seconds = self.timeout.value() as u32;
        if !(1..=86_400).contains(&timeout_seconds) {
            self.set_status("超时必须在 1–86400 秒之间。");
            return;
        }

        let artifacts_rel = format!("jobs/{}", unix_millis());
        let artifacts_abs = self.project_dir.join(&artifacts_rel);
        if let Err(error) = std::fs::create_dir_all(&artifacts_abs) {
            self.set_status(&format!(
                "无法创建产物目录 {}：{error}",
                artifacts_abs.display()
            ));
            return;
        }

        let input = JobInput {
            kind: kind.to_string(),
            title: title.clone(),
            script_path: script_rel,
            args: args.clone(),
            timeout_seconds,
            artifacts_dir: Some(artifacts_rel),
        };
        let created = match self.state.client.jobs_create(&self.project.id, &input) {
            Ok(job) => job,
            Err(error) => {
                let _ = std::fs::remove_dir_all(&artifacts_abs);
                self.set_status(&format!("创建任务失败：{}", error.user_message()));
                return;
            }
        };

        let mut argv: Vec<OsString> = vec![
            OsString::from(command.as_str()),
            script_abs.as_os_str().to_os_string(),
        ];
        argv.extend(args.iter().map(|arg| OsString::from(arg.as_str())));
        let argv_refs: Vec<&OsStr> = argv.iter().map(|value| value.as_os_str()).collect();

        let launcher = gio::SubprocessLauncher::new(
            gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE,
        );
        launcher.set_cwd(&artifacts_abs);
        launcher.setenv("PYTHONUNBUFFERED", "1", true);
        launcher.setenv("PYTHONIOENCODING", "utf-8", true);
        let subprocess = match launcher.spawn(&argv_refs) {
            Ok(subprocess) => subprocess,
            Err(error) => {
                let patch = JobPatch {
                    status: Some("failed".into()),
                    message: Some(format!("启动进程失败：{error}")),
                    finished_at: Some(iso8601_now()),
                    ..JobPatch::default()
                };
                let _ = self
                    .state
                    .client
                    .jobs_update(&self.project.id, &created.id, &patch);
                self.set_status(&format!("启动进程失败：{error}"));
                self.refresh_jobs();
                return;
            }
        };

        let started_patch = JobPatch {
            status: Some("running".into()),
            started_at: Some(iso8601_now()),
            message: Some(format!("由 {runtime_name} 启动；工作目录为产物目录。")),
            ..JobPatch::default()
        };
        if let Err(error) = self.state.client.jobs_update(
            &self.project.id,
            &created.id,
            &started_patch,
        ) {
            subprocess.force_exit();
            self.set_status(&format!("任务已启动，但写回运行状态失败：{}", error.user_message()));
            self.refresh_jobs();
            return;
        }

        let buffer = Rc::new(RefCell::new(String::new()));
        let display = Rc::new(RefCell::new(String::new()));
        let pipe = subprocess.stdout_pipe();
        let eof = Rc::new(Cell::new(pipe.is_none()));
        if let Some(pipe) = pipe {
            pump_pipe(pipe, buffer.clone(), eof.clone());
        }

        // `has_exited` / `exit_status` 只有在 wait 完成后才合法；用 wait_async
        // 记录退出，避免每 250ms 轮询触发 GLib 的 pid==0 断言。
        let exited = Rc::new(Cell::new(false));
        let exited_flag = exited.clone();
        subprocess.wait_async(None::<&gio::Cancellable>, move |result| {
            if result.is_ok() {
                exited_flag.set(true);
            }
        });

        *self.runner.borrow_mut() = Some(Runner {
            job_id: created.id.clone(),
            subprocess,
            buffer,
            display,
            eof,
            exited,
            started: Instant::now(),
            timeout_seconds,
            artifacts_dir: artifacts_abs,
            cancel_requested: Cell::new(false),
            timeout_killed: Cell::new(false),
            term_sent: Cell::new(false),
            forced: Cell::new(false),
            term_at: Cell::new(None),
            exited_at: Cell::new(None),
        });

        self.start_button.set_sensitive(false);
        self.cancel_button.set_sensitive(true);
        self.refresh_jobs();
        self.select_job(&created.id);
        self.set_status(&format!(
            "任务运行中：{title}（{runtime_name}，超时 {timeout_seconds} 秒）"
        ));
    }

    fn flush_one_log(&self, job_id: &str, buffer: &RefCell<String>, display: &RefCell<String>) -> bool {
        let chunk = take_log_chunk(&mut buffer.borrow_mut(), JOB_LOG_CHUNK_LIMIT);
        let Some(chunk) = chunk else {
            return false;
        };
        let patch = JobPatch {
            log_chunk: Some(chunk.clone()),
            ..JobPatch::default()
        };
        if let Err(error) = self
            .state
            .client
            .jobs_update(&self.project.id, job_id, &patch)
        {
            self.set_status(&format!("日志写入 core 失败：{}", error.user_message()));
        }
        let mut text = display.borrow_mut();
        text.push_str(&chunk);
        if text.chars().count() > JOB_LOG_TAIL_LIMIT * 2 {
            *text = clamp_log_display(&text);
        }
        true
    }

    fn tick(&self) -> glib::ControlFlow {
        if self.closed.get() {
            return glib::ControlFlow::Break;
        }

        let runner = self.runner.borrow().as_ref().map(|runner| {
            (
                runner.job_id.clone(),
                runner.buffer.clone(),
                runner.display.clone(),
                runner.eof.clone(),
            )
        });
        if let Some((job_id, buffer, display, _eof)) = runner {
            let _ = self.flush_one_log(&job_id, &buffer, &display);
        }

        // 超时：先发 SIGTERM，宽限期后再 force_exit。
        let mut send_term = false;
        let mut force_now = false;
        if let Some(runner) = self.runner.borrow().as_ref() {
            if runner.exited.get() {
                if runner.exited_at.get().is_none() {
                    runner.exited_at.set(Some(Instant::now()));
                }
            } else if runner.started.elapsed().as_secs() >= u64::from(runner.timeout_seconds)
                && !runner.term_sent.get()
            {
                runner.term_sent.set(true);
                runner.term_at.set(Some(Instant::now()));
                runner.timeout_killed.set(true);
                send_term = true;
            }
            if let Some(at) = runner.term_at.get() {
                let grace = if runner.cancel_requested.get() { 3 } else { 5 };
                if at.elapsed() >= Duration::from_secs(grace) && !runner.forced.get() {
                    runner.forced.set(true);
                    force_now = true;
                }
            }
            if send_term {
                // borrow ends below; signal after this block
            }
        }

        if let Some(runner) = self.runner.borrow().as_ref() {
            if send_term {
                let _ = runner.subprocess.send_signal(15);
            }
            if force_now {
                runner.subprocess.force_exit();
            }
        }

        if send_term {
            self.set_status("任务超时，已发送 SIGTERM；5 秒后仍未退出将强制结束。");
        }

        // 进程结束后等待日志管道 EOF（最多 1.2 秒），再写回终态。
        let mut finish = None;
        if let Some(runner) = self.runner.borrow().as_ref() {
            let exited = runner.exited.get();
            if exited {
                let waited = runner
                    .exited_at
                    .get()
                    .map(|at| at.elapsed() >= Duration::from_millis(1_200))
                    .unwrap_or(false);
                if runner.eof.get() || waited {
                    finish = Some(if runner.cancel_requested.get() {
                        FinishKind::Cancelled
                    } else if runner.timeout_killed.get() {
                        FinishKind::TimedOut
                    } else {
                        FinishKind::Exited
                    });
                }
            }
        }
        if let Some(kind) = finish {
            self.finish_runner(kind);
            return glib::ControlFlow::Continue;
        }

        if self.runner.borrow().is_some() {
            self.update_detail();
        }
        glib::ControlFlow::Continue
    }

    fn finish_runner(&self, kind: FinishKind) {
        let Some(runner) = self.runner.borrow_mut().take() else {
            return;
        };
        while self.flush_one_log(&runner.job_id, &runner.buffer, &runner.display) {}

        let exit_code = if runner.subprocess.has_exited() {
            let code = runner.subprocess.exit_status();
            if code < 0 {
                -1
            } else {
                code as i64
            }
        } else {
            -1
        };
        let (status, message) = match kind {
            FinishKind::Cancelled => ("cancelled", "任务已取消。".to_string()),
            FinishKind::TimedOut => (
                "failed",
                format!(
                    "任务超过 {} 秒未结束，已终止。",
                    runner.timeout_seconds
                ),
            ),
            FinishKind::Exited => {
                if exit_code == 0 {
                    ("succeeded", "脚本执行完成。".to_string())
                } else if runner.subprocess.has_signaled() {
                    (
                        "failed",
                        format!(
                            "脚本被信号 {} 终止。",
                            runner.subprocess.term_sig()
                        ),
                    )
                } else {
                    ("failed", format!("脚本退出码 {exit_code}。"))
                }
            }
        };
        let artifacts = scan_artifacts(&runner.artifacts_dir);
        let patch = JobPatch {
            status: Some(status.to_string()),
            exit_code: Some(exit_code),
            message: Some(message.clone()),
            finished_at: Some(iso8601_now()),
            artifacts: Some(artifacts),
            ..JobPatch::default()
        };
        match self
            .state
            .client
            .jobs_update(&self.project.id, &runner.job_id, &patch)
        {
            Ok(_) => self.set_status(&format!("{message}任务已写入记录。")),
            Err(error) => self.set_status(&format!(
                "{message}但写回 core 失败：{}",
                error.user_message()
            )),
        }

        self.start_button.set_sensitive(true);
        self.cancel_button.set_sensitive(false);
        self.refresh_jobs();
        self.select_job(&runner.job_id);
    }

    fn cancel_job(&self) {
        let has_runner = self.runner.borrow().is_some();
        if has_runner {
            self.set_status("正在取消任务：已发送 SIGTERM。");
            let send_ok = {
                let runner = self.runner.borrow();
                if let Some(runner) = runner.as_ref() {
                    runner.cancel_requested.set(true);
                    runner.term_sent.set(true);
                    runner.term_at.set(Some(Instant::now()));
                    runner.subprocess.send_signal(15);
                    true
                } else {
                    false
                }
            };
            if !send_ok {
                if let Some(runner) = self.runner.borrow().as_ref() {
                    runner.subprocess.force_exit();
                }
            }
            return;
        }
        let Some(job) = self.selected_job() else {
            self.set_status("没有可取消的任务。");
            return;
        };
        if !job.is_active() {
            self.set_status("选中的任务已经结束，不能取消。");
            return;
        }
        let patch = JobPatch {
            status: Some("cancelled".into()),
            message: Some("任务在排队阶段被取消。".into()),
            finished_at: Some(iso8601_now()),
            ..JobPatch::default()
        };
        match self
            .state
            .client
            .jobs_update(&self.project.id, &job.id, &patch)
        {
            Ok(_) => {
                self.set_status("任务已取消。");
                self.refresh_jobs();
            }
            Err(error) => self.set_status(&format!("取消失败：{}", error.user_message())),
        }
    }

    fn clear_jobs(&self) {
        match self.state.client.jobs_clear(&self.project.id, None) {
            Ok(0) => self.set_status("没有可清理的终态任务。"),
            Ok(removed) => {
                self.set_status(&format!("已清理 {removed} 条终态任务记录。"));
                *self.selected.borrow_mut() = None;
                self.refresh_jobs();
            }
            Err(error) => self.set_status(&format!("清理失败：{}", error.user_message())),
        }
    }
}

fn pump_pipe(pipe: gio::InputStream, buffer: Rc<RefCell<String>>, eof: Rc<Cell<bool>>) {
    let pipe_next = pipe.clone();
    let buffer_next = buffer.clone();
    let eof_next = eof.clone();
    pipe.read_async(
        vec![0u8; 8192],
        glib::Priority::DEFAULT,
        None::<&gio::Cancellable>,
        move |result| match result {
            Ok((bytes, read)) if read > 0 => {
                buffer_next
                    .borrow_mut()
                    .push_str(&String::from_utf8_lossy(&bytes[..read]));
                pump_pipe(pipe_next, buffer_next.clone(), eof_next.clone());
            }
            _ => eof_next.set(true),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sciark-gtk-jobs-{}-{}-{}",
            std::process::id(),
            label,
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("应能创建临时目录");
        dir
    }

    #[test]
    fn parse_args_splits_whitespace_and_quotes() {
        assert_eq!(
            parse_args("--fast \"数据 文件.csv\" 'a b'").expect("应解析参数"),
            vec!["--fast", "数据 文件.csv", "a b"]
        );
        assert!(parse_args("   ").expect("空参数").is_empty());
        assert_eq!(parse_args("").expect("空串"), Vec::<String>::new());
        assert_eq!(
            parse_args("a\\ b").expect("反斜杠转义空白"),
            vec!["a b"]
        );
        assert_eq!(
            parse_args("\"a\\\"b\"").expect("双引号内转义引号"),
            vec!["a\"b"]
        );
    }

    #[test]
    fn parse_args_reports_unclosed_quotes_and_limits() {
        let error = parse_args("\"未闭合").expect_err("缺引号应报错");
        assert!(error.contains("没有闭合"), "{error}");
        let many = vec!["a"; 21].join(" ");
        assert!(parse_args(&many).expect_err("超过 20 个应报错").contains("20"));
        let long = "字".repeat(301);
        assert!(parse_args(&long).expect_err("超长参数应报错").contains("300"));
    }

    #[test]
    fn resolve_script_accepts_project_files_and_rejects_escape() {
        let dir = temp_dir("resolve");
        let project = dir.join("project");
        std::fs::create_dir_all(project.join("scripts")).unwrap();
        std::fs::write(project.join("scripts/run.py"), "print('hi')\n").unwrap();
        std::fs::write(dir.join("outside.py"), "print('no')\n").unwrap();

        let (abs, relative) =
            resolve_script(&project, "scripts/run.py", JOB_KIND_PYTHON).expect("项目内脚本应通过");
        assert!(abs.ends_with("scripts/run.py"));
        assert_eq!(relative, "scripts/run.py");

        let error = resolve_script(&project, "../outside.py", JOB_KIND_PYTHON)
            .expect_err("目录外脚本应拒绝");
        assert!(error.contains("项目目录内"), "{error}");

        let error = resolve_script(&project, "scripts/run.py", JOB_KIND_R)
            .expect_err("扩展名不匹配应拒绝");
        assert!(error.contains("脚本类型不匹配"), "{error}");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn scan_artifacts_walks_nested_files_with_relative_names() {
        let dir = temp_dir("artifacts");
        std::fs::create_dir_all(dir.join("plots")).unwrap();
        std::fs::write(dir.join("summary.csv"), "a,b\n1,2\n").unwrap();
        std::fs::write(dir.join("plots/fig.png"), [0u8; 16]).unwrap();
        let artifacts = scan_artifacts(&dir);
        assert_eq!(artifacts.len(), 2);
        assert_eq!(artifacts[0].name, "plots/fig.png");
        assert_eq!(artifacts[1].name, "summary.csv");
        assert_eq!(artifacts[1].bytes, 8);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn take_log_chunk_cuts_at_char_boundaries() {
        let mut buffer = "中文日志abc".to_string();
        let chunk = take_log_chunk(&mut buffer, 2).expect("应有日志块");
        assert_eq!(chunk, "中文");
        assert_eq!(buffer, "日志abc");
        assert_eq!(take_log_chunk(&mut buffer, 100).as_deref(), Some("日志abc"));
        assert!(take_log_chunk(&mut buffer, 100).is_none());
    }

    #[test]
    fn clamp_log_display_keeps_tail_and_marker() {
        let text = "a".repeat(JOB_LOG_TAIL_LIMIT + 5);
        let clamped = clamp_log_display(&text);
        assert!(clamped.starts_with("[日志已截断"));
        assert_eq!(clamped.lines().last().map(str::len), Some(JOB_LOG_TAIL_LIMIT));
        assert_eq!(
            clamp_log_display("短日志"),
            "短日志".to_string()
        );
    }

    #[test]
    fn iso8601_formats_known_epochs() {
        assert_eq!(iso8601_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso8601_from_unix(1_702_022_400), "2023-12-08T08:00:00Z");
    }

    #[test]
    fn format_bytes_and_status_text_are_chinese() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(status_text("running"), "运行中");
        assert_eq!(status_text("succeeded"), "已完成");
        assert_eq!(status_text("interrupted"), "已中断");
        assert_eq!(kind_label(JOB_KIND_SHELL), "Shell");
    }

    #[test]
    fn project_dir_mirrors_core_fallback() {
        let project = ProjectSummary {
            id: "p-1".into(),
            title: "t".into(),
            field: String::new(),
            question: String::new(),
            summary: String::new(),
            research_type: "empirical".into(),
            stage: "question".into(),
            file_path: None,
            updated_at: String::new(),
        };
        let dir = project_dir(&project, "/tmp/sciark-data");
        assert_eq!(dir, PathBuf::from("/tmp/sciark-data/projects/p-1"));
    }

    #[test]
    fn runtime_probe_reports_missing_binary() {
        let error = probe_version("sciark-definitely-missing-runtime").expect_err("应报错");
        assert!(error.contains("无法执行"), "{error}");
    }
}
