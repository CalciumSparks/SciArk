//! 已收入文献（M2.1 / M2.2 / M2.3a）：经 native core 的 `papers.list` 读取当前课题的文献库，
//! 把本地 PDF 交给 core（`papers.importPdf`）复制进数据目录、绑定到文献记录；
//! 已绑定附件的记录可以用系统默认查看器打开（`papers.pdf` + 外部查看器）；
//! 也能读取 RIS 导出文件（`papers.importRis`），由 core 解析、去重并写入。
//!
//! 课题打开时立即读取一次；文献雷达导入成功后会调用这里返回的刷新闭包。
//! 读取失败、没有附件、core 尚未实现 PDF/RIS 方法时都给出明确状态，绝不用样例数据填充列表。

use std::path::Path;
use std::rc::Rc;

use gtk::pango;
use gtk::prelude::*;

use super::AppState;
use crate::backend::{
    CoreError, PaperList, PdfFile, PdfImport, ProjectSummary, RisImport, StoredPaper,
};
use crate::format;

/// 与 core 契约一致的分页大小（默认 50，上限 200）。
const PAGE_SIZE: u32 = 50;

/// RIS 导入的来源与标签：与 core 契约及其它平台客户端保持一致。
const RIS_SOURCE: &str = "campus";
const RIS_TAG: &str = "Campus";

/// core 的单次 RIS 上限（10 MiB）；客户端先挡掉超大文件，避免把整份文本读进内存。
const MAX_RIS_BYTES: u64 = 10 * 1024 * 1024;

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

    // M2.3a：RIS 是校园数据库最常用的导出格式，导入后同样由 core 去重并写入。
    let import_ris = gtk::Button::with_label("导入 RIS");
    import_ris.add_css_class("flat");
    import_ris.set_widget_name("papers-import-ris");
    import_ris.set_tooltip_text(Some(
        "读取 RIS 导出文件（Web of Science、Scopus 或校园数据库），由 core 去重后写入本课题",
    ));
    header.append(&import_ris);

    let campus = gtk::Button::with_label("校园源");
    campus.add_css_class("flat");
    campus.set_widget_name("papers-campus-sources");
    campus.set_tooltip_text(Some(
        "列出 33 个校园认证源；用系统浏览器登录、检索并导出 RIS 后再导入。客户端不保存账号或 Cookie",
    ));
    header.append(&campus);
    let state_for_campus = Rc::clone(state);
    let root_for_campus = panel.clone();
    campus.connect_clicked(move |_| open_campus_sources(&state_for_campus, &root_for_campus));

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

    // M2.3a：RIS 导入结果单独一行，成功、有重复、失败三种状态都在这里说明。
    let ris_status = gtk::Label::new(None);
    ris_status.add_css_class("muted");
    ris_status.add_css_class("library-status");
    ris_status.set_xalign(0.0);
    ris_status.set_wrap(true);
    ris_status.set_widget_name("papers-ris-status");
    ris_status.set_visible(false);
    panel.append(&ris_status);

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
        Rc::new(
            move || match state.client.list_papers(&project_id, PAGE_SIZE, 0) {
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
            },
        )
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

    import_ris.connect_clicked({
        let state = state.clone();
        let project_id = project.id.clone();
        let ris_status = ris_status.clone();
        let reload = reload.clone();
        move |_| present_ris_chooser(&state, &project_id, &ris_status, reload.clone())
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

    show_pdf_status(status, &format!("正在导入 {}…", display_name(path)), false);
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
                show_pdf_status(status, &format!("{message} 但列表刷新失败：{error}"), true);
            }
        }
        Err(error) => show_pdf_status(status, &pdf_error_text(&error), true),
    }
}

/// M2.3a：文件选择器只接受 RIS；选中后读取文本交给 core 解析。
fn present_ris_chooser(
    state: &Rc<AppState>,
    project_id: &str,
    status: &gtk::Label,
    reload: Rc<dyn Fn() -> Result<u64, String>>,
) {
    let dialog = gtk::FileDialog::builder()
        .title("导入 RIS")
        .accept_label("导入")
        .modal(true)
        .build();

    let filter = gtk::FileFilter::new();
    filter.set_name(Some("RIS 文献（*.ris）"));
    filter.add_mime_type("application/x-research-info-systems");
    filter.add_pattern("*.ris");
    filter.add_pattern("*.RIS");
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
                        show_status(
                            &status,
                            &format!("没有选择 RIS 文件：{error}"),
                            StatusTone::Error,
                        );
                    }
                    return;
                }
            };
            let Some(path) = file.path() else {
                show_status(
                    &status,
                    "选择的文件没有本地路径；RIS 导入只接受本机文件。",
                    StatusTone::Error,
                );
                return;
            };
            import_chosen_ris(&state, &project_id, &path, &status, &reload);
        },
    );
}

/// 读取并转交 RIS 文件；成功后刷新文献库，让新记录与计数立刻出现。
fn import_chosen_ris(
    state: &Rc<AppState>,
    project_id: &str,
    path: &Path,
    status: &gtk::Label,
    reload: &Rc<dyn Fn() -> Result<u64, String>>,
) {
    show_status(
        status,
        &format!("正在读取 {}，由 core 解析并去重…", display_name(path)),
        StatusTone::Success,
    );
    match import_ris_path(state, project_id, path) {
        Ok(result) => {
            show_ris_result(status, result.imported, result.duplicates);
            match reload() {
                Ok(total) if result.imported > 0 => {
                    let message = format!("{}当前课题文献库共 {total} 篇。", status.text(),);
                    status.set_text(&message);
                }
                Ok(_) => {}
                Err(error) => {
                    let message = format!("{} 但列表刷新失败：{error}", status.text());
                    show_status(status, &message, StatusTone::Error);
                }
            }
        }
        Err(message) => show_status(status, &message, StatusTone::Error),
    }
}

/// 读取 RIS 文本：只接受 UTF-8、非空且不超过 core 的 10 MiB 上限。
///
/// 选择器已按扩展名过滤，但用户仍可手动输入其它文件，所以这里再校验一遍大小与编码；
/// 失败信息直接面向用户，不把底层错误码拼进去。UTF-8 BOM 会去掉，避免第一行 `TY`
/// 前多出不可见字符而让 core 漏掉记录。
pub fn read_ris_text(path: &Path) -> Result<String, String> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "无法读取 RIS 文件 {}：{error}；请重新选择。",
            path.display()
        )
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "{} 不是普通文件；RIS 导入只接受本机文件。",
            path.display()
        ));
    }
    if metadata.len() == 0 {
        return Err("这个 RIS 文件是空的，没有任何可导入记录。".to_string());
    }
    if let Some(problem) = ris_size_problem(metadata.len()) {
        return Err(problem);
    }
    let text = std::fs::read_to_string(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::InvalidData {
            format!(
                "无法按 UTF-8 读取 RIS 文件 {}：{error}。请把文件另存为 UTF-8 后重试。",
                path.display()
            )
        } else {
            format!("无法读取 RIS 文件 {}：{error}。", path.display())
        }
    })?;
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err("这个 RIS 文件里没有文本内容；没有向 core 写入任何记录。".to_string());
    }
    Ok(text.to_string())
}

fn ris_size_problem(bytes: u64) -> Option<String> {
    (bytes > MAX_RIS_BYTES).then(|| {
        format!(
            "这个 RIS 文件有 {}，超过 core 的 10 MB 上限；请拆分后再导入。",
            human_size(bytes)
        )
    })
}

/// M2.3a 的导入入口：读取本地 RIS 文件后交给 core；截图脚本与测试复用同一条路径。
pub fn import_ris_path(
    state: &Rc<AppState>,
    project_id: &str,
    path: &Path,
) -> Result<RisImport, String> {
    let text = read_ris_text(path)?;
    state
        .client
        .import_ris(project_id, &text, Some(RIS_SOURCE), &[RIS_TAG.to_string()])
        .map_err(|error| ris_error_text(&error))
}

/// 把一次 RIS 导入的计数写成中文三态文案；截图脚本也用它渲染真实导入结果。
pub fn show_ris_result(status: &gtk::Label, imported: u64, duplicates: u64) {
    let (message, tone) = ris_result_message(imported, duplicates);
    show_status(status, &message, tone);
}

fn ris_result_message(imported: u64, duplicates: u64) -> (String, StatusTone) {
    match (imported, duplicates) {
        (0, 0) => (
            "core 没有从这份 RIS 里解析出可导入记录（0 新增 / 0 重复）；请确认文件由 Web of Science、Scopus 或校园数据库导出，并包含 TY / ER 记录标记。".to_string(),
            StatusTone::Error,
        ),
        (0, duplicates) => (
            format!(
                "这份 RIS 里的 {duplicates} 条记录都已存在于当前课题（按 DOI 或标题去重），没有新增文献。"
            ),
            StatusTone::Warning,
        ),
        (imported, 0) => (
            format!("已导入 {imported} 篇 RIS 文献（来源 campus · 标签 Campus）。"),
            StatusTone::Success,
        ),
        (imported, duplicates) => (
            format!(
                "部分导入：新增 {imported} 篇，{duplicates} 篇因 DOI 或标题重复已跳过（来源 campus · 标签 Campus）。"
            ),
            StatusTone::Warning,
        ),
    }
}

/// RIS 导入失败文案：区分「core 太旧」「课题不存在」「文件被拒」与「存储不可用」。
fn ris_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found" | "unknown_method") => "当前 native core 尚未实现 RIS 导入（papers.importRis，需要 sciark-core 0.7.0）；文献库不会被改动，更新 core 后重试。".to_string(),
        Some("not_found") => format!(
            "core 中找不到当前课题，无法导入 RIS：{}。请返回启动页重新打开课题。",
            error.user_message()
        ),
        Some("invalid_params" | "invalid_ris" | "ris_too_large" | "too_many_records") => format!(
            "core 拒绝了这份 RIS（{}）：{}。",
            error.code().unwrap_or("invalid_ris"),
            error.user_message()
        ),
        Some("unavailable") => error.user_message().to_string(),
        _ if error.is_storage_error() => format!(
            "课题数据库当前不可用，无法保存 RIS 记录：{}。请确认数据目录可写后重试。",
            error.user_message()
        ),
        _ => format!("导入 RIS 失败：{}", error.user_message()),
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StatusTone {
    Success,
    Warning,
    Error,
}

/// 统一的状态行渲染：成功、警示、失败三态共用可见性与 CSS 切换。
fn show_status(label: &gtk::Label, message: &str, tone: StatusTone) {
    label.set_text(message);
    label.set_visible(!message.trim().is_empty());
    label.remove_css_class("library-status-error");
    label.remove_css_class("library-status-warning");
    match tone {
        StatusTone::Success => {}
        StatusTone::Warning => label.add_css_class("library-status-warning"),
        StatusTone::Error => label.add_css_class("library-status-error"),
    }
}

fn show_pdf_status(status: &gtk::Label, message: &str, error: bool) {
    show_status(
        status,
        message,
        if error {
            StatusTone::Error
        } else {
            StatusTone::Success
        },
    );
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
fn campus_entry_url(url: &str) -> String {
    match url.find("{q}") {
        None => url.to_string(),
        Some(index) => {
            let prefix = &url[..index];
            let cut = prefix.rfind(['?', '&', '/']).unwrap_or(prefix.len());
            prefix[..cut].trim_end_matches('/').to_string()
        }
    }
}

fn open_campus_sources(state: &Rc<AppState>, anchor: &gtk::Box) {
    let window = gtk::Window::builder()
        .title("校园认证源")
        .modal(true)
        .default_width(620)
        .default_height(680)
        .build();
    if let Some(root) = anchor.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&root));
    }

    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(12);
    outer.set_margin_bottom(12);
    outer.set_margin_start(12);
    outer.set_margin_end(12);
    let note = gtk::Label::new(Some(
        "SciArk 不保存校园账号、Cookie 或 WebVPN 会话。点击「打开」在系统浏览器登录并检索，导出 RIS 后回到这里导入。",
    ));
    note.set_wrap(true);
    note.set_xalign(0.0);
    note.add_css_class("muted");
    outer.append(&note);

    let sources = match state.client.campus_sources() {
        Ok(sources) if !sources.is_empty() => sources,
        Ok(_) => {
            outer.append(&gtk::Label::new(Some("核心没有返回校园源。")));
            Vec::new()
        }
        Err(error) => {
            let label = gtk::Label::new(Some(&format!("无法读取校园源：{error}")));
            label.set_wrap(true);
            label.set_xalign(0.0);
            outer.append(&label);
            Vec::new()
        }
    };

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("library-list");
    for source in sources {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(4);
        row.set_margin_bottom(4);
        let name = gtk::Label::new(Some(&source.label));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        let group = gtk::Label::new(Some(&source.group));
        group.add_css_class("muted");
        group.add_css_class("caption");
        row.append(&name);
        row.append(&group);
        match source.search_url.as_deref() {
            Some(url) if !url.is_empty() => {
                let open = gtk::Button::with_label("打开");
                open.add_css_class("flat");
                let url = campus_entry_url(url);
                let window_for_open = window.clone();
                open.connect_clicked(move |_| {
                    gtk::show_uri(Some(&window_for_open), &url, gtk::gdk::CURRENT_TIME);
                });
                row.append(&open);
            }
            _ => {
                let manual = gtk::Label::new(Some("需手动进入"));
                manual.add_css_class("muted");
                row.append(&manual);
            }
        }
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&list)
        .build();
    outer.append(&scroller);
    let close = gtk::Button::with_label("关闭");
    close.add_css_class("flat");
    let window_for_close = window.clone();
    close.connect_clicked(move |_| window_for_close.close());
    outer.append(&close);
    window.set_child(Some(&outer));
    window.present();
}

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

    #[test]
    fn ris_result_message_reports_success_duplicates_and_empty_files() {
        let (success, tone) = ris_result_message(2, 0);
        assert_eq!(tone, StatusTone::Success);
        assert!(success.contains("已导入 2 篇"), "{success}");
        assert!(success.contains("Campus"), "{success}");

        let (all_duplicate, tone) = ris_result_message(0, 3);
        assert_eq!(tone, StatusTone::Warning);
        assert!(
            all_duplicate.contains("3 条记录都已存在"),
            "{all_duplicate}"
        );
        assert!(all_duplicate.contains("没有新增"), "{all_duplicate}");

        let (partial, tone) = ris_result_message(2, 1);
        assert_eq!(tone, StatusTone::Warning);
        assert!(partial.contains("部分导入：新增 2 篇，1 篇"), "{partial}");

        let (empty, tone) = ris_result_message(0, 0);
        assert_eq!(tone, StatusTone::Error);
        assert!(empty.contains("没有从这份 RIS"), "{empty}");
        assert!(empty.contains("TY / ER"), "{empty}");
    }

    #[test]
    fn ris_errors_name_the_missing_core_method_and_rejections() {
        let missing_method = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "unknown method".into(),
            detail: serde_json::Value::Null,
        };
        let text = ris_error_text(&missing_method);
        assert!(text.contains("papers.importRis"), "{text}");
        assert!(text.contains("0.7.0"), "{text}");
        assert!(text.contains("不会被改动"), "{text}");

        let rejected = CoreError::Rejected {
            code: "invalid_ris".into(),
            message: "RIS 记录缺少 ER".into(),
            detail: serde_json::Value::Null,
        };
        let text = ris_error_text(&rejected);
        assert!(text.contains("invalid_ris"), "{text}");
        assert!(text.contains("RIS 记录缺少 ER"), "{text}");

        let storage = CoreError::Rejected {
            code: "storage_error".into(),
            message: "database is locked".into(),
            detail: serde_json::Value::Null,
        };
        let text = ris_error_text(&storage);
        assert!(text.contains("数据库当前不可用"), "{text}");
        assert!(text.contains("database is locked"), "{text}");
    }

    #[test]
    fn read_ris_text_strips_bom_and_rejects_empty_or_oversized_files() {
        assert!(ris_size_problem(MAX_RIS_BYTES).is_none());
        let oversized = ris_size_problem(MAX_RIS_BYTES + 1).expect("超限应给出提示");
        assert!(oversized.contains("10 MB"), "{oversized}");

        let dir = std::env::temp_dir().join(format!("sciark-gtk-ris-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        let path = dir.join("campus.ris");
        std::fs::write(
            &path,
            "\u{feff}TY  - JOUR\r\nTI  - 校园导出样本\r\nER  - \r\n",
        )
        .expect("写出样例 RIS");
        let text = read_ris_text(&path).expect("应读取 RIS");
        assert!(text.starts_with("TY  - JOUR"), "BOM 应被去掉：{text:?}");
        assert!(text.contains("TI  - 校园导出样本"), "{text}");

        let empty = dir.join("empty.ris");
        std::fs::write(&empty, "").expect("写出空文件");
        let error = read_ris_text(&empty).expect_err("空文件应被拒绝");
        assert!(error.contains("空的"), "{error}");

        let blank = dir.join("blank.ris");
        std::fs::write(&blank, "  \r\n\t").expect("写出空白文件");
        let error = read_ris_text(&blank).expect_err("空白文件应被拒绝");
        assert!(error.contains("没有文本内容"), "{error}");

        std::fs::remove_dir_all(&dir).ok();
    }
}
