//! 已收入文献（M2.1）：经 native core 的 `papers.list` 读取当前课题的文献库。
//!
//! 课题打开时立即读取一次；文献雷达导入成功后会调用这里返回的刷新闭包。
//! 读取失败或为空时给出明确状态，绝不用样例数据填充列表。

use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{CoreError, PaperList, ProjectSummary, StoredPaper};
use crate::format;

/// 与 core 契约一致的分页大小（默认 50，上限 200）。
const PAGE_SIZE: u32 = 50;

/// 「已收入文献」卡片句柄。
#[derive(Clone)]
pub struct LibraryPanel {
    reload: Rc<dyn Fn() -> Result<u64, String>>,
}

impl LibraryPanel {
    /// 重新读取文献库：成功返回库中总数，失败返回可直接展示的错误文案。
    pub fn reload(&self) -> Result<u64, String> {
        (self.reload)()
    }
}

/// 在模块页里追加文献库卡片；返回的句柄供导入成功后刷新计数与列表。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) -> LibraryPanel {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
    panel.add_css_class("panel");
    panel.add_css_class("library-panel");
    panel.set_widget_name("papers-panel");
    parent.append(&panel);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(Some("已收入文献"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    header.append(&title);

    let count = gtk::Label::new(Some("读取中…"));
    count.add_css_class("chip");
    count.add_css_class("library-count");
    count.set_widget_name("papers-count");
    header.append(&count);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);

    let refresh = gtk::Button::with_label("刷新");
    refresh.add_css_class("flat");
    refresh.set_widget_name("papers-refresh");
    refresh.set_tooltip_text(Some("重新读取本课题的已收入文献"));
    header.append(&refresh);
    panel.append(&header);

    let status = gtk::Label::new(Some("正在读取本课题的文献库…"));
    status.add_css_class("muted");
    status.add_css_class("library-status");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_widget_name("papers-status");
    panel.append(&status);

    let list = gtk::ListBox::new();
    list.add_css_class("library-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_widget_name("papers-list");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(90)
        .max_content_height(200)
        .child(&list)
        .build();
    scroller.set_has_frame(false);
    panel.append(&scroller);

    let footer = gtk::Label::new(None);
    footer.add_css_class("faint");
    footer.add_css_class("library-footer");
    footer.set_xalign(0.0);
    footer.set_widget_name("papers-footer");
    footer.set_visible(false);
    panel.append(&footer);

    let reload: Rc<dyn Fn() -> Result<u64, String>> = {
        let state = state.clone();
        let project_id = project.id.clone();
        let count = count.clone();
        let status = status.clone();
        let list = list.clone();
        let footer = footer.clone();
        Rc::new(move || {
            match state.client.list_papers(&project_id, PAGE_SIZE, 0) {
                Ok(result) => {
                    render_ok(&result, &count, &status, &list, &footer);
                    Ok(result.total)
                }
                Err(error) => {
                    let message = error_text(&error);
                    render_error(&message, &count, &status, &list, &footer);
                    Err(message)
                }
            }
        })
    };

    refresh.connect_clicked({
        let reload = reload.clone();
        move |_| {
            let _ = reload();
        }
    });

    // 课题打开时立即读取一次，让文献库与导航/检索状态同步。
    let _ = reload();

    LibraryPanel { reload }
}

fn render_ok(
    result: &PaperList,
    count: &gtk::Label,
    status: &gtk::Label,
    list: &gtk::ListBox,
    footer: &gtk::Label,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    count.set_text(&format!("{} 篇", result.total));
    count.remove_css_class("library-count-error");
    list.remove_css_class("library-list-error");
    status.remove_css_class("library-status-error");

    if result.total == 0 {
        status.set_text("文献库为空。检索后勾选结果，点「收入当前课题」即可入库。");
        status.set_visible(true);
        footer.set_visible(false);
        return;
    }

    for paper in &result.papers {
        list.append(&paper_row(paper));
    }

    if result.papers.is_empty() {
        status.set_text("库中有文献，但当前页没有记录；点「刷新」重试。");
        status.set_visible(true);
    } else {
        status.set_text("");
        status.set_visible(false);
    }

    if result.total > result.papers.len() as u64 {
        footer.set_text(&format!(
            "按入库时间倒序显示最近 {} 篇，共 {} 篇。",
            result.papers.len(),
            result.total
        ));
        footer.set_visible(true);
    } else {
        footer.set_visible(false);
    }
}

fn render_error(
    message: &str,
    count: &gtk::Label,
    status: &gtk::Label,
    list: &gtk::ListBox,
    footer: &gtk::Label,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    count.set_text("—");
    count.add_css_class("library-count-error");
    list.add_css_class("library-list-error");
    status.set_text(message);
    status.add_css_class("library-status-error");
    status.set_visible(true);
    footer.set_visible(false);
}

fn error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => {
            "当前 native core 尚未实现 papers.list（需要 sciark-core 0.3.0），文献库暂不可用。"
                .to_string()
        }
        Some("unavailable") => error.user_message().to_string(),
        _ if error.is_storage_error() => format!(
            "读取文献库失败（存储不可用）：{}。请重新启动并在存储恢复窗口选择可写目录。",
            error.user_message()
        ),
        _ => format!("读取文献库失败：{}", error.user_message()),
    }
}

fn paper_row(paper: &StoredPaper) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("library-row");
    row.set_activatable(false);
    row.set_selectable(false);
    row.set_tooltip_text(Some(&paper_tooltip(paper)));

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_margin_top(6);
    text.set_margin_bottom(6);
    text.set_margin_start(2);
    text.set_margin_end(2);

    let title_text = paper.title.trim();
    let title = gtk::Label::new(Some(if title_text.is_empty() {
        "（无标题）"
    } else {
        title_text
    }));
    title.add_css_class("library-title");
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);
    title.set_tooltip_text(Some(title_text));
    text.append(&title);

    let meta = gtk::Label::new(Some(&meta_line(paper)));
    meta.add_css_class("library-meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&meta);

    row.set_child(Some(&text));
    row
}

fn meta_line(paper: &StoredPaper) -> String {
    let year = paper
        .year
        .map(|year| year.to_string())
        .unwrap_or_else(|| "年份未登记".to_string());
    let venue = paper.venue.trim();
    let venue = if venue.is_empty() {
        "期刊/会议未登记"
    } else {
        venue
    };
    format!(
        "{} · {} · {}",
        year,
        venue,
        super::literature::source_name(&paper.source)
    )
}

fn paper_tooltip(paper: &StoredPaper) -> String {
    let mut lines = Vec::new();
    if !paper.authors.is_empty() {
        lines.push(format!("作者：{}", paper.authors.join("、")));
    }
    if let Some(doi) = paper.doi.as_deref().filter(|doi| !doi.trim().is_empty()) {
        lines.push(format!("DOI：{doi}"));
    }
    if !paper.tags.is_empty() {
        lines.push(format!("标签：{}", paper.tags.join("、")));
    }
    if !paper.added_at.trim().is_empty() {
        lines.push(format!(
            "入库时间：{}",
            format::timestamp_label(&paper.added_at)
        ));
    }
    if lines.is_empty() {
        "已收入本课题的文献".to_string()
    } else {
        lines.join("\n")
    }
}
