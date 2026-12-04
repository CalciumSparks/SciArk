//! M6 连接器与轨迹页（只读）。
//!
//! 左边是内核编译期内置的连接器目录（`connector.registry`），右边是本课题的
//! 合并时间线（`trace.timeline`：运行轨迹与连接器事件，新到旧）。GTK 端不提供
//! 写入按钮：连接器的确认与记录由真正发起操作的工作流负责，这里只负责看。

use std::rc::Rc;

use gtk::prelude::*;

use super::AppState;
use crate::backend::{ConnectorSpec, ProjectSummary, TraceEntry};
use crate::format;

/// 时间线一次读取的条数上限（契约允许 1..=100，默认 50）。
const TIMELINE_LIMIT: u32 = 50;

pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let counts = gtk::Label::new(Some("正在读连接器目录…"));
    counts.add_css_class("muted");
    counts.set_xalign(0.0);
    counts.set_hexpand(true);
    counts.set_widget_name("trace-counts");
    let refresh_button = gtk::Button::with_label("刷新");
    refresh_button.add_css_class("quiet");
    refresh_button.set_widget_name("trace-refresh");
    head.append(&counts);
    head.append(&refresh_button);
    parent.append(&head);

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    columns.set_vexpand(true);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 8);
    left.set_hexpand(true);
    left.set_vexpand(true);
    let left_title = gtk::Label::new(Some("内置连接器"));
    left_title.add_css_class("card-title");
    left_title.set_xalign(0.0);
    left.append(&left_title);
    let left_hint = gtk::Label::new(Some(
        "静态目录：只登记工具与边界，不代表已经联网调用。",
    ));
    left_hint.add_css_class("muted");
    left_hint.set_xalign(0.0);
    left_hint.set_wrap(true);
    left.append(&left_hint);
    let connectors = gtk::ListBox::new();
    connectors.set_selection_mode(gtk::SelectionMode::None);
    connectors.add_css_class("sidebar-list");
    connectors.set_widget_name("trace-connector-list");
    let connectors_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&connectors)
        .build();
    left.append(&connectors_scroll);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 8);
    right.set_hexpand(true);
    right.set_vexpand(true);
    let right_title = gtk::Label::new(Some("课题时间线"));
    right_title.add_css_class("card-title");
    right_title.set_xalign(0.0);
    right.append(&right_title);
    let right_hint = gtk::Label::new(Some(
        "运行轨迹与连接器事件合并，只记录摘要与状态，不保存正文。",
    ));
    right_hint.add_css_class("muted");
    right_hint.set_xalign(0.0);
    right_hint.set_wrap(true);
    right.append(&right_hint);
    let timeline = gtk::ListBox::new();
    timeline.set_selection_mode(gtk::SelectionMode::None);
    timeline.set_widget_name("trace-timeline-list");
    let timeline_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&timeline)
        .build();
    right.append(&timeline_scroll);

    columns.append(&left);
    columns.append(&right);
    parent.append(&columns);

    let state = state.clone();
    let project = project.clone();
    refresh(&state, &project, &counts, &connectors, &timeline);
    refresh_button.connect_clicked({
        let state = state.clone();
        let project = project.clone();
        let counts = counts.clone();
        let connectors = connectors.clone();
        let timeline = timeline.clone();
        move |_| refresh(&state, &project, &counts, &connectors, &timeline)
    });
}

fn refresh(
    state: &Rc<AppState>,
    project: &ProjectSummary,
    counts: &gtk::Label,
    connectors: &gtk::ListBox,
    timeline: &gtk::ListBox,
) {
    let registry = state.client.connector_registry();
    let trace = state.client.trace_timeline(&project.id, TIMELINE_LIMIT);

    clear(connectors);
    clear(timeline);

    match registry {
        Ok(result) => {
            for spec in &result.connectors {
                connectors.append(&connector_row(spec));
            }
            let schema = if result.schema.is_empty() {
                "—"
            } else {
                &result.schema
            };
            counts.set_text(&format!(
                "{} 个连接器 · {} · 时间线 {} 条",
                result.connectors.len(),
                schema,
                trace.as_ref().map(|t| t.entries.len()).unwrap_or(0)
            ));
        }
        Err(error) => {
            counts.set_text(&format!("连接器目录读取失败：{}", error.user_message()));
        }
    }

    match trace {
        Ok(result) => {
            if result.entries.is_empty() {
                timeline.append(&hint_row("这个课题还没有记录任何运行或连接器事件。"));
            }
            for entry in &result.entries {
                timeline.append(&timeline_row(entry));
            }
        }
        Err(error) => {
            timeline.append(&hint_row(&format!("时间线读取失败：{}", error.user_message())));
        }
    }
}

fn connector_row(spec: &ConnectorSpec) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.set_margin_top(10);
    card.set_margin_bottom(10);
    card.set_margin_start(4);
    card.set_margin_end(4);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let name = gtk::Label::new(Some(if spec.name.is_empty() {
        &spec.id
    } else {
        &spec.name
    }));
    name.add_css_class("card-title");
    name.set_xalign(0.0);
    name.set_hexpand(true);
    let mode = gtk::Label::new(Some(mode_label(&spec.mode)));
    mode.add_css_class("chip");
    mode.add_css_class(mode_class(&spec.mode));
    top.append(&name);
    top.append(&mode);
    card.append(&top);

    let meta = gtk::Label::new(Some(&format!(
        "{} · {} · {}{}",
        spec.id,
        line_tags(spec),
        if spec.requires_confirmation {
            "需用户确认"
        } else {
            "无需确认"
        },
        if spec.requires_account {
            " · 需账户"
        } else {
            ""
        }
    )));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    card.append(&meta);

    if !spec.boundary.is_empty() {
        let boundary = gtk::Label::new(Some(&spec.boundary));
        boundary.add_css_class("muted");
        boundary.set_xalign(0.0);
        boundary.set_wrap(true);
        boundary.set_lines(2);
        boundary.set_ellipsize(gtk::pango::EllipsizeMode::End);
        card.append(&boundary);
    }

    row.set_child(Some(&card));
    row
}

fn timeline_row(entry: &TraceEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.set_margin_top(10);
    card.set_margin_bottom(10);
    card.set_margin_start(4);
    card.set_margin_end(4);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(Some(entry_or_placeholder(&entry.title)));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_wrap(true);
    top.append(&title);
    let status = gtk::Label::new(Some(status_label(&entry.status)));
    status.add_css_class("chip");
    status.add_css_class(status_class(&entry.status));
    top.append(&status);
    card.append(&top);

    let meta = gtk::Label::new(Some(&entry_meta(entry)));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    card.append(&meta);

    row.set_child(Some(&card));
    row
}

fn hint_row(text: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_margin_top(16);
    label.set_margin_bottom(16);
    label.set_margin_start(4);
    label.set_margin_end(4);
    row.set_child(Some(&label));
    row
}

fn clear(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn entry_or_placeholder(title: &str) -> &str {
    if title.trim().is_empty() {
        "未命名记录"
    } else {
        title
    }
}

pub(crate) fn mode_label(mode: &str) -> &'static str {
    match mode {
        "read_only" => "只读",
        "external_open" => "外部打开",
        "external_manual" => "手动外部",
        "user_confirmed" => "需确认",
        "user_confirmed_upload" => "确认后上传",
        "local" => "本机",
        _ => "未标注",
    }
}

fn line_tags(spec: &ConnectorSpec) -> String {
    if spec.lines.is_empty() {
        "—".to_string()
    } else {
        spec.lines.join("/")
    }
}

fn mode_class(mode: &str) -> &'static str {
    match mode {
        "read_only" | "local" => "stage-done",
        "external_open" | "external_manual" => "stage-literature",
        "user_confirmed" | "user_confirmed_upload" => "stage-question",
        _ => "chip-outline",
    }
}

pub(crate) fn status_label(status: &str) -> &'static str {
    match status {
        "succeeded" | "ok" | "completed" => "成功",
        "running" | "fetching" | "queued" => "进行中",
        "failed" => "失败",
        "cancelled" => "已取消",
        "skipped" => "跳过",
        _ => "未知",
    }
}

fn status_class(status: &str) -> &'static str {
    match status {
        "succeeded" | "ok" | "completed" => "stage-done",
        "running" | "fetching" | "queued" => "stage-literature",
        "failed" => "stage-writing",
        "cancelled" | "skipped" => "chip-outline",
        _ => "chip-outline",
    }
}

pub(crate) fn entry_meta(entry: &TraceEntry) -> String {
    let kind = if entry.entry_type == "run" {
        "运行"
    } else if entry.entry_type == "connector" {
        "连接器"
    } else {
        "记录"
    };
    let at = if entry.at.trim().is_empty() {
        "时间未知".to_string()
    } else {
        format::timestamp_label(&entry.at)
    };
    let id = if entry.ref_id.trim().is_empty() {
        String::new()
    } else {
        format!(" · {}", short_id(&entry.ref_id))
    };
    format!("{kind} · {at}{id}")
}

fn short_id(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.len() <= 12 {
        return trimmed.to_string();
    }
    format!("{}…", &trimmed[..8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_labels_map_the_contract_modes() {
        assert_eq!(mode_label("read_only"), "只读");
        assert_eq!(mode_label("user_confirmed_upload"), "确认后上传");
        assert_eq!(mode_label("something_new"), "未标注");
    }

    #[test]
    fn status_labels_cover_runs_and_connector_events() {
        assert_eq!(status_label("succeeded"), "成功");
        assert_eq!(status_label("ok"), "成功");
        assert_eq!(status_label("running"), "进行中");
        assert_eq!(status_label("failed"), "失败");
        assert_eq!(status_label("cancelled"), "已取消");
    }

    #[test]
    fn timeline_rows_show_kind_time_and_short_id() {
        let entry = TraceEntry {
            entry_type: "connector".into(),
            at: "2026-12-04T12:30:00Z".into(),
            ref_id: "11111111-2222-3333-4444-555555555555".into(),
            title: "CatalyzeX 检索".into(),
            status: "ok".into(),
        };
        let meta = entry_meta(&entry);
        assert!(meta.starts_with("连接器 · 2026-12-04 12:30"));
        assert!(meta.contains("11111111…"));
        assert_eq!(entry_or_placeholder("  "), "未命名记录");
    }

    #[test]
    fn registry_and_timeline_payloads_decode() {
        let registry: crate::backend::ConnectorRegistryResult = serde_json::from_str(
            r#"{"schema":"sciark-connectors@1","connectors":[{"id":"ar5iv","name":"ar5iv","kind":"fulltext","mode":"read_only","requiresConfirmation":false,"requiresAccount":false,"lines":["ft"],"boundary":"只读"}]}"#,
        )
        .expect("registry decodes");
        assert_eq!(registry.schema, "sciark-connectors@1");
        assert_eq!(registry.connectors[0].id, "ar5iv");
        assert!(!registry.connectors[0].requires_confirmation);

        let trace: crate::backend::TraceTimelineResult = serde_json::from_str(
            r#"{"entries":[{"entryType":"run","at":"2026-12-04T12:30:00Z","refId":"run-1","title":"全文获取","status":"succeeded"}]}"#,
        )
        .expect("timeline decodes");
        assert_eq!(trace.entries[0].entry_type, "run");
        assert_eq!(trace.entries[0].status, "succeeded");
    }
}
