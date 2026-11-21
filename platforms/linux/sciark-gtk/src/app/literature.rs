//! 文献雷达（M2）：经 native core 的 `literature.search` 检索 Crossref / OpenAlex，
//! 并把选中的记录通过 `papers.import` 收入当前课题。
//!
//! 这个页面只做展示与调用：请求参数、去重、网络、入库全部由 core 负责；
//! 没有结果时显示来源状态，绝不用样例数据填充空列表。

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{CoreError, LiteratureRecord, LiteratureSearch, ProjectSummary, SourceReport};
use crate::format;

/// 在模块页容器里追加文献雷达的全部控件。
pub fn build(
    state: &Rc<AppState>,
    project: &ProjectSummary,
    window: &gtk::ApplicationWindow,
    parent: &gtk::Box,
) {
    let intro = gtk::Box::new(gtk::Orientation::Vertical, 6);
    intro.add_css_class("panel");
    let intro_title = gtk::Label::new(Some("检索开放文献，收入当前课题"));
    intro_title.add_css_class("card-title");
    intro_title.set_xalign(0.0);
    let intro_text = gtk::Label::new(Some(
        "M2 通过 native core 调用 Crossref 与 OpenAlex，只取元数据，不下载 PDF、不需要账号或密钥。\
         检索结果由 core 去重；收入课题后会立刻出现在下方的「已收入文献」卡片中。",
    ));
    intro_text.add_css_class("muted");
    intro_text.set_xalign(0.0);
    intro_text.set_wrap(true);
    intro.append(&intro_title);
    intro.append(&intro_text);
    parent.append(&intro);

    let library = super::library::build(state, project, parent);

    let query_entry = gtk::Entry::new();
    query_entry.set_placeholder_text(Some("输入主题、作者或 DOI，例如：digital transformation innovation"));
    query_entry.set_hexpand(true);
    query_entry.set_widget_name("lit-query");

    // 来源目录由 core 的 literature.sources 给出：只展示当前可用的来源，
    // 不可用的来源只在下方用一行说明，避免把禁用项排成溢出工具栏。
    let source_checks: Rc<RefCell<Vec<(String, gtk::CheckButton)>>> =
        Rc::new(RefCell::new(Vec::new()));
    let catalogue = match state.client.literature_sources() {
        Ok(sources) => sources,
        Err(_) => vec![
            crate::backend::LiteratureSource::enabled("crossref", "Crossref"),
            crate::backend::LiteratureSource::enabled("openalex", "OpenAlex"),
        ],
    };

    let limit = gtk::SpinButton::with_range(1.0, 50.0, 1.0);
    limit.set_value(10.0);
    limit.set_numeric(true);
    limit.set_width_chars(3);
    limit.set_tooltip_text(Some("最多返回的条数（1–50），core 默认 10"));

    let search = gtk::Button::with_label("检索");
    search.add_css_class("primary");
    search.set_widget_name("lit-search");

    let sources_box = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let mut disabled_sources = Vec::new();
    for source in &catalogue {
        if !source.enabled {
            disabled_sources.push(source.name.clone());
            continue;
        }
        let check = gtk::CheckButton::with_label(&source.name);
        check.set_active(true);
        check.set_widget_name(&format!("lit-source-{}", source.id));
        sources_box.append(&check);
        source_checks
            .borrow_mut()
            .push((source.id.clone(), check));
    }

    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    search_row.add_css_class("lit-search-row");
    search_row.append(&query_entry);
    search_row.append(&limit);
    search_row.append(&search);
    parent.append(&search_row);

    let sources_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    sources_row.add_css_class("lit-source-row");
    let sources_label = gtk::Label::new(Some("来源"));
    sources_label.add_css_class("faint");
    sources_row.append(&sources_label);
    sources_row.append(&sources_box);
    if !disabled_sources.is_empty() {
        let head = disabled_sources
            .iter()
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
            .join("、");
        let note_text = if disabled_sources.len() > 2 {
            format!("M2 未开放：{head} 等 {} 个来源", disabled_sources.len())
        } else {
            format!("M2 未开放：{head}")
        };
        let note = gtk::Label::new(Some(&note_text));
        note.add_css_class("faint");
        note.set_ellipsize(pango::EllipsizeMode::End);
        note.set_xalign(1.0);
        note.set_tooltip_text(Some(&format!(
            "M2 未开放：{}（校园源与预印本源在当前 native M2 里程碑不可用）",
            disabled_sources.join("、")
        )));
        sources_row.append(&note);
    }
    parent.append(&sources_row);

    let reports = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    reports.add_css_class("lit-reports");
    reports.set_widget_name("lit-reports");
    parent.append(&reports);

    let summary = gtk::Label::new(Some("尚未检索。输入至少 2 个字符，选择来源后点「检索」。"));
    summary.add_css_class("faint");
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    summary.set_widget_name("lit-summary");
    parent.append(&summary);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("lit-results");
    list.set_widget_name("lit-results");

    let list_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_width(false)
        .min_content_height(260)
        .vexpand(true)
        .child(&list)
        .build();
    list_scroll.set_has_frame(false);

    let empty = gtk::Box::new(gtk::Orientation::Vertical, 6);
    empty.add_css_class("lit-empty");
    empty.set_valign(gtk::Align::Center);
    let empty_title = gtk::Label::new(Some("还没有结果"));
    empty_title.add_css_class("empty-title");
    let empty_detail = gtk::Label::new(Some(
        "检索完成后，这里显示 core 归一化后的文献；若来源失败，上方会给出错误状态而不是空列表。",
    ));
    empty_detail.add_css_class("faint");
    empty_detail.set_wrap(true);
    empty_detail.set_justify(gtk::Justification::Center);
    empty.append(&empty_title);
    empty.append(&empty_detail);

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.add_named(&list_scroll, Some("list"));
    stack.add_named(&empty, Some("empty"));
    stack.set_visible_child_name("empty");
    stack.set_vexpand(true);
    parent.append(&stack);

    let import_button = gtk::Button::with_label("收入当前课题");
    import_button.add_css_class("primary");
    import_button.set_sensitive(false);
    import_button.set_widget_name("lit-import");
    let import_status = gtk::Label::new(Some("勾选文献后导入；重复 DOI/标题由 core 去重。"));
    import_status.add_css_class("faint");
    import_status.set_xalign(0.0);
    import_status.set_wrap(true);
    import_status.set_widget_name("lit-import-status");

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    actions.append(&import_button);
    actions.append(&import_status);
    parent.append(&actions);

    let records: Rc<RefCell<Vec<LiteratureRecord>>> = Rc::new(RefCell::new(Vec::new()));
    let selected: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let busy = Rc::new(RefCell::new(false));

    let update_import: Rc<dyn Fn()> = {
        let selected = selected.clone();
        let import_button = import_button.clone();
        Rc::new(move || {
            let count = selected.borrow().iter().filter(|checked| **checked).count();
            import_button.set_label(&if count == 0 {
                "收入当前课题".to_string()
            } else {
                format!("收入当前课题（{count}）")
            });
            import_button.set_sensitive(count > 0);
        })
    };

    let rebuild_rows = {
        let list = list.clone();
        let records = records.clone();
        let selected = selected.clone();
        let update_import = update_import.clone();
        Rc::new(move || {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let snapshot = records.borrow().clone();
            for (index, record) in snapshot.iter().enumerate() {
                let row = result_row(index, record, &selected, &update_import);
                list.append(&row);
            }
            update_import();
        })
    };

    let apply_result: Rc<dyn Fn(Result<LiteratureSearch, CoreError>)> = {
        let records = records.clone();
        let selected = selected.clone();
        let list = list.clone();
        let stack = stack.clone();
        let summary = summary.clone();
        let reports = reports.clone();
        let rebuild_rows = rebuild_rows.clone();
        let update_import = update_import.clone();
        Rc::new(move |result: Result<LiteratureSearch, CoreError>| {
            while let Some(child) = reports.first_child() {
                reports.remove(&child);
            }
            match result {
                Ok(search) => {
                    for report in &search.reports {
                        reports.append(&report_chip(report));
                    }
                    let count = search.results.len();
                    let query_label = if search.query.trim().is_empty() {
                        "当前查询".to_string()
                    } else {
                        format!("「{}」", search.query.trim())
                    };
                    if count == 0 {
                        summary.set_text(&format!(
                            "{query_label} 没有检索到结果。core 返回合并前 {} 条、去除重复 {} 条；来源状态见上方。",
                            search.total_before_dedupe, search.duplicates_removed
                        ));
                        stack.set_visible_child_name("empty");
                    } else {
                        summary.set_text(&format!(
                            "{query_label} 去重后 {count} 条 · 合并前 {} 条 · 去除重复 {} 条",
                            search.total_before_dedupe, search.duplicates_removed
                        ));
                        stack.set_visible_child_name("list");
                    }
                    let flags = vec![false; search.results.len()];
                    *selected.borrow_mut() = flags;
                    *records.borrow_mut() = search.results;
                    rebuild_rows();
                    list.grab_focus();
                }
                Err(error) => {
                    let chip = gtk::Label::new(Some(&format!("检索失败 · {}", error.user_message())));
                    chip.add_css_class("chip");
                    chip.add_css_class("lit-report-error");
                    chip.set_wrap(true);
                    chip.set_xalign(0.0);
                    reports.append(&chip);
                    summary.set_text(
                        "检索失败。请检查网络或 core 日志；界面不会静默展示空列表或示例数据。",
                    );
                    *records.borrow_mut() = Vec::new();
                    *selected.borrow_mut() = Vec::new();
                    while let Some(child) = list.first_child() {
                        list.remove(&child);
                    }
                    update_import();
                    stack.set_visible_child_name("empty");
                }
            }
        })
    };

    let run_search: Rc<dyn Fn()> = {
        let state = state.clone();
        let query_entry = query_entry.clone();
        let source_checks = source_checks.clone();
        let limit = limit.clone();
        let search = search.clone();
        let summary = summary.clone();
        let busy = busy.clone();
        let apply_result = apply_result.clone();
        Rc::new(move || {
            if *busy.borrow() {
                return;
            }
            let query = query_entry.text().trim().to_string();
            if query.chars().count() < 2 {
                summary.set_text("查询词至少需要 2 个字符。");
                return;
            }
            let sources: Vec<String> = source_checks
                .borrow()
                .iter()
                .filter(|(_, check)| check.is_active() && check.is_sensitive())
                .map(|(id, _)| id.clone())
                .collect();
            if sources.is_empty() {
                summary.set_text("请至少选择一个可用来源（Crossref / OpenAlex）。");
                return;
            }
            let limit = limit.value() as u32;
            *busy.borrow_mut() = true;
            search.set_sensitive(false);
            search.set_label("检索中…");
            summary.set_text(&format!(
                "正在经 native core 检索「{query}」…（最长等待 15 秒/来源）"
            ));
            let apply_result = apply_result.clone();
            let search_button = search.clone();
            let busy = busy.clone();
            let done = move |result| {
                *busy.borrow_mut() = false;
                search_button.set_sensitive(true);
                search_button.set_label("检索");
                apply_result(result);
            };
            super::search_literature(&state, query, sources, limit, done);
        })
    };

    search.connect_clicked({
        let run_search = run_search.clone();
        move |_| run_search()
    });
    query_entry.connect_activate({
        let run_search = run_search.clone();
        move |_| run_search()
    });

    import_button.connect_clicked({
        let state = state.clone();
        let project_id = project.id.clone();
        let records = records.clone();
        let selected = selected.clone();
        let import_status = import_status.clone();
        let window = window.clone();
        let rebuild_rows = rebuild_rows.clone();
        let library = library.clone();
        move |_| {
            let chosen: Vec<LiteratureRecord> = records
                .borrow()
                .iter()
                .enumerate()
                .filter(|(index, _)| selected.borrow().get(*index).copied().unwrap_or(false))
                .map(|(_, record)| record.clone())
                .collect();
            if chosen.is_empty() {
                import_status.set_text("请先勾选要收入的文献。");
                return;
            }
            import_status.set_text(&format!("正在导入 {} 篇…", chosen.len()));
            match state.client.import_papers(&project_id, &chosen) {
                Ok(summary) => {
                    // 导入后立即重读 papers.list：卡片计数/列表与 SQLite 同步，
                    // 不用导入返回值推测库大小。
                    let library_note = match library.reload() {
                        Ok(total) => format!("文献库现有 {total} 篇"),
                        Err(error) => format!("但读取文献库失败：{error}"),
                    };
                    match state.reload_projects() {
                        Ok(()) => {
                            state.refresh_ui();
                            import_status.set_text(&format!(
                                "已收入 {} 篇；{} 篇重复（按 DOI/标题去重）。{}。",
                                summary.imported, summary.duplicates, library_note
                            ));
                        }
                        Err(error) => import_status.set_text(&format!(
                            "已收入 {} 篇；{} 篇重复。{}。但刷新课题列表失败：{}",
                            summary.imported,
                            summary.duplicates,
                            library_note,
                            error.user_message()
                        )),
                    }
                    let _ = rebuild_rows;
                }
                Err(error) => {
                    let detail = if error.is_storage_error() {
                        format!(
                            "导入失败（存储不可用）：{}。请重新启动并在存储恢复窗口选择可写目录。",
                            error.user_message()
                        )
                    } else {
                        format!("导入失败：{}", error.user_message())
                    };
                    import_status.set_text(&detail);
                    super::alert(Some(&window), "收入当前课题失败", &detail);
                }
            }
        }
    });
}

fn result_row(
    index: usize,
    record: &LiteratureRecord,
    selected: &Rc<RefCell<Vec<bool>>>,
    update_import: &Rc<dyn Fn()>,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("lit-result");
    row.set_activatable(false);

    let check = gtk::CheckButton::new();
    check.set_active(selected.borrow().get(index).copied().unwrap_or(false));
    check.set_valign(gtk::Align::Start);
    check.set_widget_name(&format!("lit-select-{index}"));
    check.set_tooltip_text(Some("选中后可收入当前课题"));
    check.connect_toggled({
        let selected = selected.clone();
        let update_import = update_import.clone();
        move |check| {
            if let Some(flag) = selected.borrow_mut().get_mut(index) {
                *flag = check.is_active();
            }
            update_import();
        }
    });

    let text = gtk::Box::new(gtk::Orientation::Vertical, 4);
    text.set_hexpand(true);

    let title_text = if record.title.trim().is_empty() {
        "（无标题记录）".to_string()
    } else {
        record.title.trim().to_string()
    };
    let title = gtk::Label::new(Some(&title_text));
    title.add_css_class("lit-result-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_lines(3);
    title.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&title);

    let authors = if record.authors.is_empty() {
        "作者未知".to_string()
    } else {
        let mut shown = record.authors.iter().take(3).cloned().collect::<Vec<_>>().join("、");
        if record.authors.len() > 3 {
            shown.push_str(" 等");
        }
        shown
    };
    let mut meta_parts = vec![authors];
    if let Some(year) = record.year {
        meta_parts.push(year.to_string());
    }
    if !record.venue.trim().is_empty() {
        meta_parts.push(record.venue.trim().to_string());
    }
    let meta = gtk::Label::new(Some(&meta_parts.join(" · ")));
    meta.add_css_class("lit-result-meta");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.set_lines(2);
    meta.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&meta);

    let tail = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let source = gtk::Label::new(Some(&source_name(&record.source)));
    source.add_css_class("chip");
    source.add_css_class("lit-source-chip");
    tail.append(&source);
    if let Some(doi) = record.doi.as_deref().filter(|doi| !doi.trim().is_empty()) {
        let doi_label = gtk::Label::new(Some(&format!("DOI {doi}")));
        doi_label.add_css_class("lit-result-doi");
        doi_label.set_xalign(0.0);
        doi_label.set_ellipsize(pango::EllipsizeMode::End);
        doi_label.set_hexpand(true);
        tail.append(&doi_label);
    }
    text.append(&tail);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.append(&check);
    content.append(&text);
    row.set_child(Some(&content));
    row
}

fn report_chip(report: &SourceReport) -> gtk::Label {
    let status = match report.status.as_str() {
        "ok" => "ok",
        "empty" => "无结果",
        "error" => "错误",
        other => other,
    };
    let label = gtk::Label::new(Some(&format!(
        "{} · {} · {} 条 · {} ms",
        source_name(&report.source),
        status,
        report.count,
        report.ms
    )));
    label.add_css_class("chip");
    label.add_css_class(match report.status.as_str() {
        "ok" => "lit-report-ok",
        "empty" => "lit-report-empty",
        _ => "lit-report-error",
    });
    if let Some(message) = report.message.as_deref().filter(|message| !message.trim().is_empty()) {
        label.set_tooltip_text(Some(message));
    }
    label
}

pub(super) fn source_name(source: &str) -> &str {
    match source {
        "crossref" => "Crossref",
        "openalex" => "OpenAlex",
        "europepmc" => "Europe PMC",
        "campus-cnki" => "校园 · 知网",
        other if other.trim().is_empty() => "未知来源",
        other => other,
    }
}

/// 供工作区占位页显示“尚未接入”的模块使用（M2 文献雷达已接入后不再调用）。
#[allow(dead_code)]
pub fn module_hint() -> &'static str {
    format::module("02").desc
}
