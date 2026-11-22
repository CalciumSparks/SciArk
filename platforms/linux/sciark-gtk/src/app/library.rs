//! 已收入文献（M2.1 / M2.2）：经 native core 的 `papers.list` 读取当前课题的文献库，
//! 并把本地 PDF 交给 core（`papers.importPdf`）复制进数据目录、绑定到文献记录；
//! 已绑定附件的记录可以用系统默认查看器打开（`papers.pdf` + 外部查看器）。
//!
//! 课题打开时立即读取一次；文献雷达导入成功后会调用这里返回的刷新闭包。
//! 读取失败、没有附件或 core 尚未实现 PDF 方法时都给出明确状态，绝不用样例数据填充列表。

use std::path::Path;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{CoreError, PaperList, PdfFile, PdfImport, ProjectSummary, StoredPaper};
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

    let import = gtk::Button::with_label("导入 PDF");
    import.add_css_class("flat");
    import.set_widget_name("papers-import-pdf");
    import.set_tooltip_text(Some(
        "把本地 PDF 复制进课题并绑定到文献记录；库里已有同一篇时复用已有记录",
    ));
    header.append(&import);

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

    // M2.2：PDF 导入/打开的结果单独一行，避免被列表刷新覆盖。
    let pdf_status = gtk::Label::new(None);
    pdf_status.add_css_class("muted");
    pdf_status.add_css_class("library-status");
    pdf_status.set_xalign(0.0);
    pdf_status.set_wrap(true);
    pdf_status.set_widget_name("papers-pdf-status");
    pdf_status.set_visible(false);
    panel.append(&pdf_status);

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
        let pdf_status = pdf_status.clone();
        let list = list.clone();
        let footer = footer.clone();
        Rc::new(move || {
            match state.client.list_papers(&project_id, PAGE_SIZE, 0) {
                Ok(result) => {
                    render_ok(
                        &state,
                        &project_id,
                        &result,
                        &count,
                        &status,
                        &pdf_status,
                        &list,
                        &footer,
                    );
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

    import.connect_clicked({
        let state = state.clone();
        let project_id = project.id.clone();
        let pdf_status = pdf_status.clone();
        let reload = reload.clone();
        move |_| present_pdf_chooser(&state, &project_id, &pdf_status, reload.clone())
    });

    // 课题打开时立即读取一次，让文献库与导航/检索状态同步。
    let _ = reload();

    LibraryPanel { reload }
}

/// M2.2：文件选择器只接受 PDF；选中后交给 core 复制并绑定。
///
/// 导入是同步调用（core 的 C ABI 没有异步版本），大文件会让界面短暂停住；
/// 这正是当前实现的真实限制，README 的已知限制里写明了。
fn present_pdf_chooser(
    state: &Rc<AppState>,
    project_id: &str,
    status: &gtk::Label,
    reload: Rc<dyn Fn() -> Result<u64, String>>,
) {
    let dialog = gtk::FileDialog::builder()
        .title("导入 PDF")
        .accept_label("导入")
        .modal(true)
        .build();

    let filter = gtk::FileFilter::new();
    filter.set_name(Some("PDF 文档（*.pdf）"));
    filter.add_mime_type("application/pdf");
    filter.add_pattern("*.pdf");
    filter.add_pattern("*.PDF");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));

    let state = state.clone();
    let project_id = project_id.to_string();
    let status = status.clone();
    let parent = status.root().and_downcast::<gtk::Window>();
    dialog.open(
        parent.as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            let file = match result {
                Ok(file) => file,
                Err(error) => {
                    // 用户取消时 GTK 也走 Err，不当成失败去刷红字。
                    if !chooser_cancelled(&error) {
                        show_pdf_status(&status, &format!("没有选择 PDF：{error}"), true);
                    }
                    return;
                }
            };
            let Some(path) = file.path() else {
                show_pdf_status(
                    &status,
                    "选择的文件没有本地路径；PDF 导入只接受本机文件。",
                    true,
                );
                return;
            };
            import_chosen_pdf(&state, &project_id, &path, &status, &reload);
        },
    );
}

fn chooser_cancelled(error: &gtk::glib::Error) -> bool {
    error.matches(gtk::gio::IOErrorEnum::Cancelled) || error.to_string().contains("Dismissed")
}

/// 把选中的 PDF 交给 core；成功后刷新列表，让 PDF 徽标立刻出现。
fn import_chosen_pdf(
    state: &Rc<AppState>,
    project_id: &str,
    path: &Path,
    status: &gtk::Label,
    reload: &Rc<dyn Fn() -> Result<u64, String>>,
) {
    if !path.is_file() {
        show_pdf_status(
            status,
            &format!("找不到文件：{}；请重新选择。", path.display()),
            true,
        );
        return;
    }

    show_pdf_status(
        status,
        &format!("正在导入 {}…", display_name(path)),
        false,
    );
    match import_pdf_path(state, project_id, path) {
        Ok(result) => {
            let size = human_size(result.pdf_size);
            let title = if result.title.trim().is_empty() {
                display_name(path)
            } else {
                result.title.clone()
            };
            let message = if result.duplicate {
                format!("库里已有《{title}》，PDF 已挂到现有记录 · {size}。")
            } else {
                format!("已导入 PDF《{title}》· {size} · 新建文献记录。")
            };
            show_pdf_status(status, &message, false);
            if let Err(error) = reload() {
                show_pdf_status(
                    status,
                    &format!("{message} 但列表刷新失败：{error}"),
                    true,
                );
            }
        }
        Err(error) => show_pdf_status(status, &pdf_error_text(&error), true),
    }
}

/// M2.2 的导入入口：把本地文件路径交给 core；标题取文件名主体，交给 core 做去重。
///
/// 单独抽成函数，截图脚本和测试可以直接复用同一条代码路径。
pub fn import_pdf_path(
    state: &Rc<AppState>,
    project_id: &str,
    path: &Path,
) -> Result<PdfImport, CoreError> {
    let title = pdf_title_from_path(path);
    state
        .client
        .import_pdf(project_id, &path.to_string_lossy(), title.as_deref())
}

fn pdf_title_from_path(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().trim().to_string();
    if stem.is_empty() {
        None
    } else {
        Some(stem)
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn open_paper_pdf(
    state: &Rc<AppState>,
    project_id: &str,
    paper: &StoredPaper,
    status: &gtk::Label,
) {
    match state.client.paper_pdf(project_id, &paper.id) {
        Ok(file) => open_pdf_file(&file, status),
        Err(error) => show_pdf_status(status, &pdf_error_text(&error), true),
    }
}

fn open_pdf_file(file: &PdfFile, status: &gtk::Label) {
    let path = Path::new(file.path.trim());
    if file.path.trim().is_empty() || !path.is_file() {
        show_pdf_status(
            status,
            &format!(
                "core 返回的 PDF 路径不可用（{}），可能是附件已被移走；请重新导入。",
                if file.path.trim().is_empty() {
                    "空路径"
                } else {
                    file.path.as_str()
                }
            ),
            true,
        );
        return;
    }
    let uri = match gtk::glib::filename_to_uri(path, None) {
        Ok(uri) => uri,
        Err(error) => {
            show_pdf_status(status, &format!("无法把 PDF 路径转换为 URI：{error}"), true);
            return;
        }
    };
    match gtk::gio::AppInfo::launch_default_for_uri(
        uri.as_str(),
        None::<&gtk::gio::AppLaunchContext>,
    ) {
        Ok(()) => {
            let name = if file.file_name.trim().is_empty() {
                display_name(path)
            } else {
                file.file_name.clone()
            };
            show_pdf_status(
                status,
                &format!(
                    "已交给系统默认查看器 · 外部查看器 · {name}（{}）。",
                    human_size(file.size)
                ),
                false,
            );
        }
        Err(error) => show_pdf_status(
            status,
            &format!("无法打开 PDF：系统默认查看器启动失败（{error}）。"),
            true,
        ),
    }
}

fn show_pdf_status(status: &gtk::Label, message: &str, error: bool) {
    status.set_text(message);
    status.set_visible(!message.trim().is_empty());
    if error {
        status.add_css_class("library-status-error");
    } else {
        status.remove_css_class("library-status-error");
    }
}

fn render_ok(
    state: &Rc<AppState>,
    project_id: &str,
    result: &PaperList,
    count: &gtk::Label,
    status: &gtk::Label,
    pdf_status: &gtk::Label,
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
        status.set_text("文献库为空。检索后勾选结果，点「收入当前课题」即可入库，或点「导入 PDF」直接入库一篇 PDF。");
        status.set_visible(true);
        footer.set_visible(false);
        return;
    }

    for (index, paper) in result.papers.iter().enumerate() {
        list.append(&paper_row(state, project_id, index, paper, pdf_status));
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

fn pdf_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => "当前 native core 尚未实现 PDF 附件（papers.importPdf / papers.pdf，需要 sciark-core 0.6.0），PDF 导入与打开暂不可用。".to_string(),
        Some("not_found") => format!(
            "这条文献没有可打开的 PDF 附件：{}。",
            error.user_message()
        ),
        Some("unavailable") => error.user_message().to_string(),
        _ if error.is_storage_error() => format!(
            "PDF 附件存储失败：{}。请确认数据目录可写后重试。",
            error.user_message()
        ),
        _ => format!("PDF 操作失败：{}", error.user_message()),
    }
}

fn paper_row(
    state: &Rc<AppState>,
    project_id: &str,
    index: usize,
    paper: &StoredPaper,
    pdf_status: &gtk::Label,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("library-row");
    row.set_activatable(false);
    row.set_selectable(false);
    row.set_tooltip_text(Some(&paper_tooltip(paper)));

    let layout = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    layout.set_margin_top(6);
    layout.set_margin_bottom(6);
    layout.set_margin_start(2);
    layout.set_margin_end(2);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);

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
    layout.append(&text);

    let badge = gtk::Label::new(Some(&pdf_badge(paper)));
    badge.add_css_class("library-pdf-badge");
    if !paper.has_pdf {
        badge.add_css_class("library-pdf-none");
    } else {
        badge.set_tooltip_text(Some("此记录已绑定 PDF 附件"));
    }
    badge.set_valign(gtk::Align::Center);
    layout.append(&badge);

    if paper.has_pdf {
        let open = gtk::Button::with_label("打开 PDF");
        open.add_css_class("flat");
        open.set_widget_name(&format!("paper-pdf-{index}"));
        open.set_valign(gtk::Align::Center);
        open.set_tooltip_text(Some("用系统默认查看器打开（外部查看器）"));
        open.connect_clicked({
            let state = state.clone();
            let project_id = project_id.to_string();
            let paper = paper.clone();
            let pdf_status = pdf_status.clone();
            move |_| open_paper_pdf(&state, &project_id, &paper, &pdf_status)
        });
        layout.append(&open);
    }

    row.set_child(Some(&layout));
    row
}

/// PDF 徽标：有附件时显示大小，没有时明确写「无 PDF」。
fn pdf_badge(paper: &StoredPaper) -> String {
    if paper.has_pdf {
        match paper.pdf_size {
            Some(size) => format!("PDF · {}", human_size(size)),
            None => "PDF".to_string(),
        }
    } else {
        "无 PDF".to_string()
    }
}

/// 字节数的人类可读形式；`papers.list` 与 `papers.pdf` 的大小共用这一套格式。
fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < MB {
        format!("{:.1} KB", value / KB)
    } else if value < GB {
        format!("{:.1} MB", value / MB)
    } else {
        format!("{:.2} GB", value / GB)
    }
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
    if paper.has_pdf {
        lines.push(match paper.pdf_size {
            Some(size) => format!("PDF 附件：{}", human_size(size)),
            None => "PDF 附件：已绑定".to_string(),
        });
    } else {
        lines.push("PDF 附件：无（可用「导入 PDF」补上）".to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(has_pdf: bool, pdf_size: Option<u64>) -> StoredPaper {
        StoredPaper {
            id: "p1".into(),
            title: "示例文献".into(),
            has_pdf,
            pdf_size,
            ..StoredPaper::default()
        }
    }

    #[test]
    fn human_size_uses_readable_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(1024 * 1024), "1.0 MB");
        assert_eq!(human_size(2 * 1024 * 1024 + 512 * 1024), "2.5 MB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    #[test]
    fn pdf_badge_says_whether_the_record_has_an_attachment() {
        assert_eq!(pdf_badge(&paper(true, Some(1536))), "PDF · 1.5 KB");
        assert_eq!(pdf_badge(&paper(true, None)), "PDF");
        assert_eq!(pdf_badge(&paper(false, None)), "无 PDF");
    }

    #[test]
    fn pdf_title_comes_from_the_file_stem_and_can_be_absent() {
        assert_eq!(
            pdf_title_from_path(Path::new("/tmp/A Study of Things.pdf")),
            Some("A Study of Things".to_string())
        );
        assert_eq!(
            pdf_title_from_path(Path::new("/tmp/  报告  .pdf")),
            Some("报告".to_string())
        );
        // 没有文件名（只有根目录）时交给 core 自己去处理标题。
        assert_eq!(pdf_title_from_path(Path::new("/")), None);
    }

    #[test]
    fn pdf_errors_name_the_missing_core_method_and_missing_attachment() {
        let missing_method = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "unknown method".into(),
            detail: serde_json::Value::Null,
        };
        let text = pdf_error_text(&missing_method);
        assert!(text.contains("papers.importPdf"), "{text}");
        assert!(text.contains("0.6.0"), "{text}");

        let no_attachment = CoreError::Rejected {
            code: "not_found".into(),
            message: "paper has no pdf".into(),
            detail: serde_json::Value::Null,
        };
        assert!(pdf_error_text(&no_attachment).contains("没有可打开的 PDF 附件"));
    }
}
