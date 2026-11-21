//! 存储恢复：core 返回 `storage_error`（数据库打不开 / 权限不足 / 结构缺失）时，
//! 不把用户丢进一个空列表，而是显示真实路径、失败类型，并允许另选一个可写数据目录。
//!
//! 选择结果写入用户配置目录（`~/.config/sciark-gtk/data-dir.txt`，或
//! `$XDG_CONFIG_HOME/sciark-gtk/data-dir.txt`），下次启动在构造 core 之前生效；
//! 显式的 `SCIARK_DATA_DIR` / `SCIARK_DB_PATH` 仍然优先。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::Value;

use super::window_controls;
use crate::backend::{CoreError, ProjectSummary};

/// 从 `error.data` 解出的存储失败详情（字段形状由 task-14 / core 0.2 定义）。
#[derive(Debug, Clone, Default)]
pub struct StorageFailure {
    pub message: String,
    pub data_dir: String,
    pub db_path: String,
    pub kind: String,
    pub writable: bool,
    pub db_exists: bool,
    pub projects: Vec<ProjectSummary>,
}

impl StorageFailure {
    pub fn from_error(error: &CoreError) -> Option<Self> {
        if !error.is_storage_error() {
            return None;
        }
        let detail = error.detail();
        let data = detail.and_then(|detail| detail.get("data"));
        let storage = data.and_then(|data| data.get("storage"));
        let mut failure = StorageFailure {
            message: error.user_message(),
            ..StorageFailure::default()
        };
        if let Some(data) = data {
            failure.data_dir = string_at(data, "dataDir").unwrap_or_default();
            failure.db_path = string_at(data, "dbPath").unwrap_or_default();
            if let Some(projects) = data.get("projects") {
                failure.projects = serde_json::from_value::<Vec<ProjectSummary>>(projects.clone())
                    .unwrap_or_default();
            }
        }
        if let Some(storage) = storage {
            failure.kind = string_at(storage, "kind").unwrap_or_default();
            failure.writable = storage
                .get("writable")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            failure.db_exists = storage
                .get("dbExists")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        }
        Some(failure)
    }

    fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            "open_failed" => "无法打开",
            "permission_denied" => "权限不足",
            "schema_missing" => "数据库结构缺失",
            "query_failed" => "查询失败",
            other if other.is_empty() => "未知",
            _ => "存储错误",
        }
    }
}

fn string_at(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

/// 存储恢复窗口。`retry` 在用户选定目录后调用，用于重新载入 core 并显示启动器。
pub fn present(
    app: &gtk::Application,
    error: &CoreError,
    retry: Rc<dyn Fn()>,
) -> gtk::ApplicationWindow {
    let failure = StorageFailure::from_error(error).unwrap_or_else(|| StorageFailure {
        message: error.user_message(),
        ..StorageFailure::default()
    });
    let dir_hint = env_data_dir();

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("智研方舟 SciArk — 存储不可用")
        .default_width(660)
        .default_height(520)
        .build();

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    let header_title = gtk::Label::new(Some("存储恢复"));
    header_title.add_css_class("header-title");
    header.set_title_widget(Some(&header_title));
    header.pack_end(&window_controls(window.upcast_ref()));
    window.set_titlebar(Some(&header));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
    root.set_margin_top(24);
    root.set_margin_bottom(22);
    root.set_margin_start(28);
    root.set_margin_end(28);

    let eyebrow = gtk::Label::new(Some("STORAGE / 存储"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    root.append(&eyebrow);

    let title = gtk::Label::new(Some("无法打开课题数据库"));
    title.add_css_class("workspace-title");
    title.set_xalign(0.0);
    root.append(&title);

    let message = gtk::Label::new(Some(&failure.message));
    message.add_css_class("muted");
    message.set_xalign(0.0);
    message.set_wrap(true);
    root.append(&message);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 9);
    panel.add_css_class("panel");
    panel.add_css_class("storage-panel");

    let kind = gtk::Label::new(Some(&format!(
        "{} · {}",
        failure.kind_label(),
        if failure.kind.is_empty() {
            "core 未给出 storage.kind".to_string()
        } else {
            failure.kind.clone()
        }
    )));
    kind.add_css_class("storage-warning");
    kind.set_xalign(0.0);
    kind.set_wrap(true);
    panel.append(&kind);

    detail_line(&panel, "数据目录", non_empty(&failure.data_dir));
    detail_line(&panel, "数据库文件", non_empty(&failure.db_path));
    detail_line(
        &panel,
        "可写 / 文件存在",
        &format!(
            "{} / {}",
            yes_no(failure.writable),
            yes_no(failure.db_exists)
        ),
    );
    detail_line(
        &panel,
        "可恢复课题",
        &format!("{} 个", failure.projects.len()),
    );
    if !failure.projects.is_empty() {
        let names = failure
            .projects
            .iter()
            .take(6)
            .map(|project| project.title.clone())
            .collect::<Vec<_>>()
            .join(" · ");
        detail_line(&panel, "最近课题索引", &names);
    }
    root.append(&panel);

    let notice = gtk::Label::new(Some(
        "选择一个可写目录作为新的数据目录后，SciArk 会立即重试打开数据库；\
         原目录与数据库文件不会被移动、覆盖或删除。此选择会记在用户配置目录，\
         下次启动自动生效（显式 SCIARK_DATA_DIR / SCIARK_DB_PATH 仍然优先）。",
    ));
    notice.add_css_class("faint");
    notice.set_xalign(0.0);
    notice.set_wrap(true);
    root.append(&notice);

    let status = gtk::Label::new(None);
    status.add_css_class("storage-status");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_visible(false);
    root.append(&status);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    actions.add_css_class("storage-actions");

    let choose = gtk::Button::with_label("选择可写数据目录…");
    choose.add_css_class("primary");
    let open = gtk::Button::with_label("打开数据目录");
    open.add_css_class("quiet");
    let quit = gtk::Button::with_label("退出");
    quit.add_css_class("quiet");
    actions.append(&choose);
    actions.append(&open);
    actions.append(&quit);
    root.append(&actions);

    window.set_child(Some(&root));

    quit.connect_clicked(|_| std::process::exit(1));

    open.connect_clicked({
        let dir = if failure.data_dir.trim().is_empty() {
            dir_hint.clone()
        } else {
            PathBuf::from(&failure.data_dir)
        };
        let status = status.clone();
        move |_| {
            let uri = gio::File::for_path(&dir).uri();
            match gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>) {
                Ok(()) => status.set_text(&format!("已请求文件管理器打开 {}", dir.display())),
                Err(error) => status.set_text(&format!(
                    "无法打开目录（{}）：{}",
                    dir.display(),
                    error.message()
                )),
            }
        }
    });

    choose.connect_clicked({
        let window = window.clone();
        let status = status.clone();
        let retry = retry.clone();
        move |_| {
            let dialog = gtk::FileDialog::new();
            dialog.set_title("选择 SciArk 数据目录");
            dialog.set_modal(true);
            let window_for_dialog = window.clone();
            let status_for_dialog = status.clone();
            let retry_for_dialog = retry.clone();
            dialog.select_folder(
                Some(&window),
                None::<&gio::Cancellable>,
                move |result| match result {
                    Ok(folder) => match folder.path() {
                        Some(path) => {
                            if let Err(error) = apply_data_dir(&path) {
                                status_for_dialog.set_visible(true);
                                status_for_dialog.set_text(&format!(
                                    "无法写入数据目录设置：{error}"
                                ));
                                return;
                            }
                            status_for_dialog.set_visible(true);
                            status_for_dialog.set_text(&format!(
                                "已切换到 {}，正在重新打开数据库…",
                                path.display()
                            ));
                            window_for_dialog.close();
                            let retry = retry_for_dialog.clone();
                            // 让关闭与重试错开一帧，避免旧窗口在重建时仍占着 active_window。
                            glib::timeout_add_local_once(
                                std::time::Duration::from_millis(120),
                                move || retry(),
                            );
                        }
                        None => {
                            status_for_dialog.set_visible(true);
                            status_for_dialog.set_text("所选目录没有本地路径，请重试。");
                        }
                    },
                    Err(error) => {
                        if error.matches(gtk::gio::IOErrorEnum::Cancelled) {
                            return;
                        }
                        status_for_dialog.set_visible(true);
                        status_for_dialog.set_text(&format!("目录选择失败：{}", error.message()));
                    }
                },
            );
        }
    });

    window.present();
    window
}

fn detail_line(parent: &gtk::Box, title: &str, value: &str) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("faint");
    label.set_xalign(0.0);
    label.set_width_chars(14);
    let value = gtk::Label::new(Some(value));
    value.add_css_class("storage-path");
    value.set_xalign(0.0);
    value.set_wrap(true);
    value.set_hexpand(true);
    row.append(&label);
    row.append(&value);
    parent.append(&row);
}

fn non_empty(value: &str) -> &str {
    if value.trim().is_empty() {
        "（core 未提供）"
    } else {
        value
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "是"
    } else {
        "否"
    }
}

fn env_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SCIARK_DATA_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    config_root().map(|base| base.join("SciArk")).unwrap_or_else(|| PathBuf::from("SciArk"))
}

fn config_root() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(xdg));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| Path::new(&home).join(".config"))
}

/// 本应用记住的数据目录设置文件。
fn settings_file() -> Option<PathBuf> {
    config_root().map(|base| base.join("sciark-gtk").join("data-dir.txt"))
}

/// 启动时恢复用户上次选择的目录；显式环境变量优先，不做覆盖。
pub fn restore_saved_data_dir() {
    if std::env::var_os("SCIARK_DB_PATH").is_some() || std::env::var_os("SCIARK_DATA_DIR").is_some()
    {
        return;
    }
    let Some(file) = settings_file() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&file) else {
        return;
    };
    let path = text.trim();
    if path.is_empty() || !Path::new(path).is_dir() {
        return;
    }
    std::env::set_var("SCIARK_DATA_DIR", path);
    eprintln!("沿用上次选择的 SciArk 数据目录：{path}");
}

/// 应用并持久化用户选定的目录。
pub fn apply_data_dir(dir: &Path) -> std::io::Result<()> {
    if let Some(file) = settings_file() {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&file, dir.display().to_string())?;
    }
    std::env::set_var("SCIARK_DATA_DIR", dir);
    std::env::remove_var("SCIARK_DB_PATH");
    Ok(())
}

/// 供启动器状态栏显示“数据目录”。
#[allow(dead_code)]
pub fn data_dir_hint() -> String {
    env_data_dir().display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::CoreError;
    use serde_json::json;

    #[test]
    fn parses_storage_error_detail() {
        let error = CoreError::Rejected {
            code: "storage_error".into(),
            message: "cannot open database".into(),
            detail: json!({
                "code": "storage_error",
                "message": "cannot open database",
                "data": {
                    "dataDir": "/tmp/sciark",
                    "dbPath": "/tmp/sciark/sciark.db",
                    "storage": {
                        "kind": "permission_denied",
                        "writable": false,
                        "dbExists": true
                    },
                    "projects": [
                        {
                            "id": "p1",
                            "title": "示例课题",
                            "field": "社会学",
                            "question": "",
                            "summary": "",
                            "researchType": "empirical",
                            "stage": "question",
                            "filePath": null,
                            "updatedAt": "2026-01-01T00:00:00Z"
                        }
                    ]
                }
            }),
        };
        let failure = StorageFailure::from_error(&error).expect("storage error");
        assert_eq!(failure.data_dir, "/tmp/sciark");
        assert_eq!(failure.db_path, "/tmp/sciark/sciark.db");
        assert_eq!(failure.kind, "permission_denied");
        assert_eq!(failure.kind_label(), "权限不足");
        assert!(!failure.writable);
        assert!(failure.db_exists);
        assert_eq!(failure.projects.len(), 1);
        assert_eq!(failure.projects[0].id, "p1");
    }

    #[test]
    fn ignores_non_storage_errors() {
        let error = CoreError::Rejected {
            code: "not_found".into(),
            message: "missing".into(),
            detail: Value::Null,
        };
        assert!(StorageFailure::from_error(&error).is_none());
    }
}
