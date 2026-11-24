//! 写作舱（M3 / M3.1 / M3.2）：经 native core 的 `drafts.*` 读写课题草稿，
//! 经 `latex.*` 调用本机 Tectonic 编译 PDF，并在 M3.2 接上模板、自动保存、
//! 版本历史与文献引用。
//!
//! 基础编辑器包含草稿标题与列表、章节列表、LaTeX 源码（主编辑面）与章节正文
//! 各一个 TextBuffer。M3.1 的编译预览只读 LaTeX 源码，不修改草稿，也不在应用内
//! 渲染 PDF：生成成功时把字节写入临时文件，由系统默认查看器打开，并明确标注
//! 「外部预览」。引擎缺失、超时或编译器报错都原样展示，不伪造「已编译」。
//!
//! M3.2 在同一个页面里加了三组能力：
//!
//! * 模板：新建草稿时从 `drafts.templates` 选模板，用模板的 `latexSource` 与
//!   `sectionTitles` 一次性 `drafts.save`；空白草稿入口保留。
//! * 自动保存：停止输入 1.5 秒后自动 `drafts.save`，状态 chip 明确显示
//!   未保存 / 保存中 / 已保存；恢复快照期间不触发，避免把刚恢复的旧内容写回。
//! * 版本历史：`drafts.snapshot` 建快照、`drafts.versions` 列表、`drafts.restore`
//!   恢复。core 不会隐式建「恢复前快照」，所以界面在恢复前先显式保存并快照。
//!
//! 引用：从 `papers.list` 选文献，经 `papers.bibtex` 换成 key 与参考文献条目，
//! 在光标处插入 `\cite{...}`，并维护**唯一**一个 `\section*{References}` +
//! `thebibliography` 区块；已出现过的 key 不会重复插入。
//!
//! 课题打开时立即读一次草稿；列表为空则经 `drafts.save` 创建一份空白骨架草稿，
//! 这样界面上没有「假草稿」，也没有无法编辑的空状态。

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{
    Bibliography, BibliographyEntry, BibtexEntry, BibtexResult, CitationNode, CitationRenumber,
    CoreError, Draft, DraftSaveInput, DraftSection, DraftSummary, DraftTemplate,
    DraftVersionSummary, LatexCompileError, LatexCompileResult, ProjectSummary, StoredPaper,
};
use crate::format;

/// 空标题回退值，与 `DraftSaveInput::from_draft` 保持一致。
const EMPTY_TITLE: &str = "未命名草稿";
/// 本阶段的模式说明，作为界面上的主标签原样展示。
const MODE_TITLE: &str = "LaTeX 源码模式，模板 / 自动保存 / 版本 / 引用 M3.2";
/// 首次打开且没有任何草稿时创建的骨架章节。
const BLANK_SECTIONS: [(&str, &str); 3] = [
    ("intro", "引言"),
    ("methods", "方法"),
    ("conclusion", "结论"),
];
/// 自动保存的防抖窗口：停止输入 1.5 秒后才写 core。
const AUTOSAVE_DELAY_MS: u64 = 1_500;
/// 参考文献块的唯一标题；源码里只允许出现一个。
const REFERENCES_HEADER: &str = "\\section*{References}";
/// 章节标题上限（契约允许 200 节，标题 300 字符），这里只防异常模板。
const MAX_TEMPLATE_SECTIONS: usize = 200;
/// 恢复前自动快照的标签，让用户在版本历史里一眼看出这是安全网。
const PRE_RESTORE_LABEL: &str = "恢复前自动快照";
/// 光标占位符：重建 References 区块后用它把光标放回 `\cite{...}` 之后。
const CURSOR_MARK: &str = "\u{1}SCIARK_CURSOR\u{1}";
/// 契约规定 marker/key/prefix/suffix/locator 两端都裁剪到 200 个字符。
const MAX_CITATION_TEXT: usize = 200;
/// 结构化引用区一次读取的文献条数（与「插入引用」对话框一致）。
const CITATION_PAPER_LIMIT: u32 = 200;


struct Model {
    summaries: Vec<DraftSummary>,
    draft: Option<Draft>,
    selected_section: Option<usize>,
    /// 当前草稿的版本历史（`drafts.versions`，最新在前）。
    versions: Vec<DraftVersionSummary>,
    /// 课题已入库文献（`papers.list`），用于文献标题与 `[P<n>]` 默认标记。
    papers: Vec<StoredPaper>,
    /// 当前草稿的结构化引用（`drafts.citations`）。
    citations: Vec<CitationNode>,
    /// 当前草稿最近一次生成的参考文献表（`drafts.bibliography`，M3.4）。
    bibliography: Option<Bibliography>,
    dirty: bool,
    available: bool,
    busy: bool,
}

/// 自动保存状态：界面 chip 的文案与颜色都由它决定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Autosave {
    /// 有未提交的修改，1.5 秒后会自动保存。
    Unsaved,
    /// 正在写 core（同步调用，窗口很短）。
    Saving,
    /// 最近一次保存已成功。
    Saved,
}

struct Page {
    state: Rc<AppState>,
    project_id: String,
    draft_list: gtk::ListBox,
    draft_count: gtk::Label,
    section_list: gtk::ListBox,
    section_count: gtk::Label,
    title_entry: gtk::Entry,
    latex_view: gtk::TextView,
    section_title: gtk::Entry,
    section_view: gtk::TextView,
    tabs: gtk::Notebook,
    status: gtk::Label,
    wordcount: gtk::Label,
    error: gtk::Label,
    new_button: gtk::Button,
    template_button: gtk::Button,
    cite_button: gtk::Button,
    save_button: gtk::Button,
    compile_button: gtk::Button,
    open_pdf_button: gtk::Button,
    compile_status: gtk::Label,
    compile_error: gtk::Label,
    engine_reason: gtk::Label,
    pdf_path: gtk::Label,
    compile_errors: gtk::Label,
    log_view: gtk::TextView,
    log_expander: gtk::Expander,
    /// 自动保存状态 chip（未保存 / 保存中 / 已保存）。
    autosave_label: gtk::Label,
    /// 已排队的自动保存定时器；每次编辑先撤销旧的，实现 1.5 秒防抖。
    autosave_source: RefCell<Option<gtk::glib::SourceId>>,
    /// 恢复快照进行中：期间的缓冲区变化不得写回 core，也不得排自动保存。
    restoring: Cell<bool>,
    snapshot_label: gtk::Entry,
    snapshot_button: gtk::Button,
    versions_refresh: gtk::Button,
    version_list: gtk::ListBox,
    version_count: gtk::Label,
    version_empty: gtk::Label,
    version_status: gtk::Label,
    cite_status: gtk::Label,
    /// 结构化引用页：条数 chip、刷新按钮、文献单选列表、locator/prefix 输入、插入按钮。
    citation_count: gtk::Label,
    citation_refresh: gtk::Button,
    citation_paper_list: gtk::ListBox,
    citation_locator: gtk::Entry,
    citation_prefix: gtk::Entry,
    citation_insert: gtk::Button,
    citation_error: gtk::Label,
    citation_status: gtk::Label,
    citation_list: gtk::ListBox,
    citation_empty: gtk::Label,
    /// 参考文献页签（M3.4）：生成 / 追加到源码 / 重新编号与条目列表。
    bibliography_button: gtk::Button,
    bibliography_append: gtk::Button,
    renumber_button: gtk::Button,
    bibliography_count: gtk::Label,
    bibliography_list: gtk::ListBox,
    bibliography_empty: gtk::Label,
    bibliography_error: gtk::Label,
    bibliography_status: gtk::Label,
    /// 最近一次成功编译写出的临时 PDF；失败时保留，供「外部预览」继续打开。
    last_pdf: RefCell<Option<std::path::PathBuf>>,
    /// 是否检测到可用的 Tectonic；`false` 时编译按钮禁用，但源码编辑不受影响。
    engine_available: Cell<bool>,
    /// 编译进行中（最多 75 秒），防止重复点击。
    compile_busy: Cell<bool>,
    model: RefCell<Model>,
    /// 程序化更新控件时置位，避免 TextBuffer / Entry / ListBox 信号回写模型。
    syncing: Cell<bool>,
}


/// 在模块页里追加写作舱；`build` 返回时已经完成一次 `drafts.list/get`。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let banner = gtk::Box::new(gtk::Orientation::Vertical, 3);
    banner.add_css_class("writing-banner");
    let mode = gtk::Label::new(Some(MODE_TITLE));
    mode.add_css_class("writing-mode-title");
    mode.set_xalign(0.0);
    mode.set_widget_name("writing-mode-title");
    let mode_body = gtk::Label::new(Some(
        "M3.2 在源码写作舱上补齐模板、自动保存、版本历史与文献引用：\
         新建草稿可从 core 的模板目录生成（带 LaTeX 骨架与章节），\
         停止输入 1.5 秒后自动保存，快照与恢复都经 core 的版本表，\
         引用从课题文献库选文并自动维护唯一的参考文献块。\
         编译预览仍由本机 Tectonic 生成 PDF 并在外部查看器打开，不伪造编译结果。",
    ));
    mode_body.add_css_class("writing-mode-body");
    mode_body.set_xalign(0.0);
    mode_body.set_wrap(true);
    banner.append(&mode);
    banner.append(&mode_body);
    parent.append(&banner);

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.add_css_class("writing-toolbar");
    let title_label = gtk::Label::new(Some("草稿标题"));
    title_label.add_css_class("faint");
    toolbar.append(&title_label);

    let title_entry = gtk::Entry::new();
    title_entry.set_placeholder_text(Some(EMPTY_TITLE));
    title_entry.set_hexpand(true);
    title_entry.set_widget_name("draft-title");
    title_entry.set_tooltip_text(Some(
        "保存时去掉首尾空白；空标题会按「未命名草稿」保存。",
    ));
    toolbar.append(&title_entry);

    let new_button = gtk::Button::with_label("新建空白草稿");
    new_button.add_css_class("quiet");
    new_button.set_widget_name("draft-new");
    toolbar.append(&new_button);

    let template_button = gtk::Button::with_label("从模板新建…");
    template_button.add_css_class("quiet");
    template_button.set_widget_name("draft-new-template");
    template_button.set_tooltip_text(Some(
        "读取 core 的 drafts.templates：用模板的 LaTeX 骨架与章节标题新建草稿。",
    ));
    toolbar.append(&template_button);

    let cite_button = gtk::Button::with_label("插入引用…");
    cite_button.add_css_class("quiet");
    cite_button.set_widget_name("draft-cite");
    cite_button.set_tooltip_text(Some(
        "从课题已入库文献选择条目，经 papers.bibtex 换成 key，在 LaTeX 源码光标处插入 \\cite{...}。",
    ));
    toolbar.append(&cite_button);

    let save_button = gtk::Button::with_label("保存草稿");
    save_button.add_css_class("primary");
    save_button.set_widget_name("draft-save");
    toolbar.append(&save_button);
    parent.append(&toolbar);

    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    status_row.add_css_class("writing-status-row");
    let status = gtk::Label::new(Some("正在读取本课题的草稿…"));
    status.add_css_class("chip");
    status.add_css_class("writing-status");
    status.set_widget_name("draft-save-status");
    status_row.append(&status);
    let autosave_label = gtk::Label::new(Some("已保存"));
    autosave_label.add_css_class("chip");
    autosave_label.add_css_class("writing-autosave");
    autosave_label.add_css_class("writing-autosave-saved");
    autosave_label.set_widget_name("draft-autosave-state");
    autosave_label.set_tooltip_text(Some(
        "自动保存：停止输入 1.5 秒后写 core；恢复快照期间暂停。",
    ));
    status_row.append(&autosave_label);
    let wordcount = gtk::Label::new(Some("—"));
    wordcount.add_css_class("muted");
    wordcount.add_css_class("writing-wordcount");
    wordcount.set_xalign(0.0);
    wordcount.set_widget_name("draft-wordcount");
    status_row.append(&wordcount);
    let status_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    status_spacer.set_hexpand(true);
    status_row.append(&status_spacer);
    parent.append(&status_row);

    let error = gtk::Label::new(None);
    error.add_css_class("writing-error");
    error.set_xalign(0.0);
    error.set_wrap(true);
    error.set_visible(false);
    error.set_widget_name("draft-error");
    parent.append(&error);

    // 左侧：草稿列表 + 章节列表；右侧：LaTeX 源码（主）与章节内容两个页签。
    let left = gtk::Box::new(gtk::Orientation::Vertical, 8);
    left.add_css_class("writing-sidebar");
    left.set_size_request(286, -1);
    left.set_margin_end(12);

    let drafts_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let drafts_title = gtk::Label::new(Some("草稿"));
    drafts_title.add_css_class("card-title");
    drafts_title.set_xalign(0.0);
    drafts_head.append(&drafts_title);
    let draft_count = gtk::Label::new(Some("读取中…"));
    draft_count.add_css_class("chip");
    draft_count.add_css_class("writing-count");
    draft_count.set_widget_name("draft-count");
    drafts_head.append(&draft_count);
    left.append(&drafts_head);

    let draft_list = gtk::ListBox::new();
    draft_list.add_css_class("writing-draft-list");
    draft_list.set_selection_mode(gtk::SelectionMode::None);
    draft_list.set_widget_name("draft-list");
    let draft_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(96)
        .max_content_height(190)
        .child(&draft_list)
        .build();
    draft_scroll.set_has_frame(false);
    left.append(&draft_scroll);
    left.append(&hairline());

    let sections_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let sections_title = gtk::Label::new(Some("章节"));
    sections_title.add_css_class("card-title");
    sections_title.set_xalign(0.0);
    sections_head.append(&sections_title);
    let section_count = gtk::Label::new(Some("—"));
    section_count.add_css_class("chip");
    section_count.add_css_class("writing-count");
    section_count.set_widget_name("section-count");
    sections_head.append(&section_count);
    left.append(&sections_head);

    let section_list = gtk::ListBox::new();
    section_list.add_css_class("writing-section-list");
    section_list.set_selection_mode(gtk::SelectionMode::Single);
    section_list.set_widget_name("section-list");
    let section_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(120)
        .vexpand(true)
        .child(&section_list)
        .build();
    section_scroll.set_has_frame(false);
    left.append(&section_scroll);

    let hint = gtk::Label::new(Some(
        "点草稿切换；点章节会打开右侧「章节内容」。标题与正文改动需点「保存草稿」才会写入 core。",
    ));
    hint.add_css_class("faint");
    hint.add_css_class("writing-hint");
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    left.append(&hint);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 0);
    right.add_css_class("writing-editor");
    right.set_hexpand(true);
    right.set_vexpand(true);
    right.set_margin_start(8);

    let tabs = gtk::Notebook::new();
    tabs.add_css_class("writing-tabs");
    tabs.set_show_border(false);
    tabs.set_hexpand(true);
    tabs.set_vexpand(true);
    tabs.set_widget_name("draft-editor-tabs");

    let latex_page = gtk::Box::new(gtk::Orientation::Vertical, 5);
    latex_page.set_margin_top(10);
    latex_page.set_margin_bottom(10);
    latex_page.set_margin_start(10);
    latex_page.set_margin_end(10);
    let latex_caption = gtk::Label::new(Some("LaTeX 源码（主）"));
    latex_caption.add_css_class("writing-editor-caption");
    latex_caption.set_xalign(0.0);
    latex_page.append(&latex_caption);
    let latex_hint = gtk::Label::new(Some(
        "主编辑面：保存时把源码原文提交给 core；章节正文与 LaTeX 是两份独立字段，不会自动同步。",
    ));
    latex_hint.add_css_class("faint");
    latex_hint.set_xalign(0.0);
    latex_hint.set_wrap(true);
    latex_page.append(&latex_hint);

    let cite_status = gtk::Label::new(Some(
        "尚未插入引用：点工具栏「插入引用…」从课题文献库选文。",
    ));
    cite_status.add_css_class("faint");
    cite_status.add_css_class("writing-cite-status");
    cite_status.set_xalign(0.0);
    cite_status.set_wrap(true);
    cite_status.set_widget_name("draft-cite-status");
    latex_page.append(&cite_status);
    let latex_view = gtk::TextView::new();
    latex_view.add_css_class("writing-latex");
    latex_view.set_monospace(true);
    latex_view.set_wrap_mode(gtk::WrapMode::None);
    latex_view.set_left_margin(10);
    latex_view.set_right_margin(10);
    latex_view.set_top_margin(8);
    latex_view.set_bottom_margin(8);
    latex_view.set_widget_name("draft-latex");
    let latex_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(300)
        .vexpand(true)
        .child(&latex_view)
        .build();
    latex_scroll.set_has_frame(false);
    latex_page.append(&latex_scroll);

    let section_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    section_page.set_margin_top(10);
    section_page.set_margin_bottom(10);
    section_page.set_margin_start(10);
    section_page.set_margin_end(10);
    let section_caption = gtk::Label::new(Some("章节内容"));
    section_caption.add_css_class("writing-editor-caption");
    section_caption.set_xalign(0.0);
    section_page.append(&section_caption);
    let section_field = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let section_field_label = gtk::Label::new(Some("标题"));
    section_field_label.add_css_class("faint");
    section_field.append(&section_field_label);
    let section_title = gtk::Entry::new();
    section_title.set_placeholder_text(Some("章节标题"));
    section_title.set_hexpand(true);
    section_title.set_widget_name("draft-section-title");
    section_field.append(&section_title);
    section_page.append(&section_field);
    let section_view = gtk::TextView::new();
    section_view.add_css_class("writing-section");
    section_view.set_wrap_mode(gtk::WrapMode::WordChar);
    section_view.set_left_margin(10);
    section_view.set_right_margin(10);
    section_view.set_top_margin(8);
    section_view.set_bottom_margin(8);
    section_view.set_widget_name("draft-section");
    let section_view_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(280)
        .vexpand(true)
        .child(&section_view)
        .build();
    section_view_scroll.set_has_frame(false);
    section_page.append(&section_view_scroll);
    let section_hint = gtk::Label::new(Some(
        "段落按纯文本保存；编译预览只编译 LaTeX 源码，不修改草稿。\
         引用命令建议用工具栏的「插入引用…」，它会同时维护 \\cite 与参考文献块。",
    ));
    section_hint.add_css_class("faint");
    section_hint.set_xalign(0.0);
    section_hint.set_wrap(true);
    section_page.append(&section_hint);

    // 编译预览：只读 LaTeX 源码，经 core 调 Tectonic；PDF 写临时文件并在外部查看器打开。
    let compile_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    compile_page.set_margin_top(10);
    compile_page.set_margin_bottom(10);
    compile_page.set_margin_start(10);
    compile_page.set_margin_end(10);

    let compile_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let compile_caption = gtk::Label::new(Some("编译预览"));
    compile_caption.add_css_class("writing-editor-caption");
    compile_caption.set_xalign(0.0);
    compile_head.append(&compile_caption);
    let compile_status = gtk::Label::new(Some("正在检测排版引擎…"));
    compile_status.add_css_class("chip");
    compile_status.add_css_class("writing-compile-status");
    compile_status.set_widget_name("latex-status");
    compile_status.set_xalign(0.0);
    compile_status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    compile_status.set_max_width_chars(30);
    compile_head.append(&compile_status);
    let compile_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    compile_spacer.set_hexpand(true);
    compile_head.append(&compile_spacer);
    let compile_button = gtk::Button::with_label("编译 PDF");
    compile_button.add_css_class("primary");
    compile_button.set_widget_name("latex-compile");
    compile_button.set_sensitive(false);
    compile_button.set_tooltip_text(Some(
        "把当前 LaTeX 源码交给 core 调用 Tectonic 编译；不会自动保存草稿。",
    ));
    compile_head.append(&compile_button);
    let open_pdf_button = gtk::Button::with_label("打开 PDF");
    open_pdf_button.add_css_class("quiet");
    open_pdf_button.set_widget_name("latex-open-pdf");
    open_pdf_button.set_sensitive(false);
    open_pdf_button.set_tooltip_text(Some(
        "用系统默认 PDF 查看器打开最近一次成功编译的临时文件（外部预览，不在应用内渲染）。",
    ));
    compile_head.append(&open_pdf_button);
    compile_page.append(&compile_head);

    let compile_note = gtk::Label::new(Some(
        "M3.1 不在应用内渲染 PDF：编译成功后 PDF 字节写入临时文件，\
         用系统默认浏览器/查看器打开，并在下方显示路径与引擎信息。",
    ));
    compile_note.add_css_class("faint");
    compile_note.set_xalign(0.0);
    compile_note.set_wrap(true);
    compile_page.append(&compile_note);

    let engine_reason = gtk::Label::new(None);
    engine_reason.add_css_class("writing-engine-reason");
    engine_reason.set_xalign(0.0);
    engine_reason.set_wrap(true);
    engine_reason.set_visible(false);
    engine_reason.set_widget_name("latex-engine-reason");
    compile_page.append(&engine_reason);

    let compile_error = gtk::Label::new(None);
    compile_error.add_css_class("writing-error");
    compile_error.set_xalign(0.0);
    compile_error.set_wrap(true);
    compile_error.set_visible(false);
    compile_error.set_widget_name("latex-error");
    compile_page.append(&compile_error);

    let pdf_path = gtk::Label::new(Some(
        "尚未生成 PDF。编译成功后临时文件路径会显示在这里。",
    ));
    pdf_path.add_css_class("faint");
    pdf_path.add_css_class("writing-pdf-path");
    pdf_path.set_xalign(0.0);
    pdf_path.set_wrap(true);
    pdf_path.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    pdf_path.set_width_chars(1);
    pdf_path.set_max_width_chars(70);
    pdf_path.set_hexpand(true);
    pdf_path.set_selectable(true);
    pdf_path.set_widget_name("latex-pdf-path");
    compile_page.append(&pdf_path);

    let compile_errors = gtk::Label::new(None);
    compile_errors.add_css_class("writing-compile-errors");
    compile_errors.set_xalign(0.0);
    compile_errors.set_wrap(true);
    compile_errors.set_selectable(true);
    compile_errors.set_visible(false);
    compile_errors.set_widget_name("latex-errors");
    compile_page.append(&compile_errors);

    let log_view = gtk::TextView::new();
    log_view.add_css_class("writing-log");
    log_view.set_monospace(true);
    log_view.set_editable(false);
    log_view.set_cursor_visible(false);
    log_view.set_wrap_mode(gtk::WrapMode::WordChar);
    log_view.set_left_margin(10);
    log_view.set_right_margin(10);
    log_view.set_top_margin(8);
    log_view.set_bottom_margin(8);
    log_view.set_widget_name("latex-log");
    log_view
        .buffer()
        .set_text("尚未编译。点击「编译 PDF」后会在这里显示 core 返回的 Tectonic 日志。");
    let log_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(110)
        .max_content_height(160)
        .child(&log_view)
        .build();
    log_scroll.set_has_frame(false);
    let log_expander = gtk::Expander::new(Some("编译日志（Tectonic 原样输出）"));
    log_expander.add_css_class("writing-log-expander");
    log_expander.set_expanded(false);
    log_expander.set_widget_name("latex-log-expander");
    log_expander.set_child(Some(&log_scroll));
    compile_page.append(&log_expander);

    let compile_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .child(&compile_page)
        .build();
    compile_scroll.set_has_frame(false);
    compile_scroll.set_widget_name("compile-preview-scroll");

    // 版本历史：快照写在 core 的 draft_versions 表；恢复前必须先有安全网。
    let versions_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    versions_page.set_margin_top(10);
    versions_page.set_margin_bottom(10);
    versions_page.set_margin_start(10);
    versions_page.set_margin_end(10);

    let versions_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let versions_caption = gtk::Label::new(Some("版本历史"));
    versions_caption.add_css_class("writing-editor-caption");
    versions_caption.set_xalign(0.0);
    versions_head.append(&versions_caption);
    let version_count = gtk::Label::new(Some("—"));
    version_count.add_css_class("chip");
    version_count.add_css_class("writing-count");
    version_count.set_widget_name("draft-version-count");
    versions_head.append(&version_count);
    versions_page.append(&versions_head);

    let versions_note = gtk::Label::new(Some(
        "快照保存 core 里的标题、章节与 LaTeX 源码。恢复会覆盖当前草稿，\
         因此界面在恢复前先保存当前编辑并自动创建「恢复前自动快照」，之后仍可从本列表回退。",
    ));
    versions_note.add_css_class("faint");
    versions_note.set_xalign(0.0);
    versions_note.set_wrap(true);
    versions_page.append(&versions_note);

    let snapshot_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let snapshot_caption = gtk::Label::new(Some("快照标签"));
    snapshot_caption.add_css_class("faint");
    snapshot_row.append(&snapshot_caption);
    let snapshot_label = gtk::Entry::new();
    snapshot_label.set_placeholder_text(Some("可选，例如：结构调整"));
    snapshot_label.set_hexpand(true);
    snapshot_label.set_widget_name("draft-snapshot-label");
    snapshot_label.set_tooltip_text(Some(
        "留空时由 core 命名为「未命名快照」；超过 120 个字符会被 core 拒绝。",
    ));
    snapshot_row.append(&snapshot_label);
    let snapshot_button = gtk::Button::with_label("保存快照");
    snapshot_button.add_css_class("primary");
    snapshot_button.set_widget_name("draft-snapshot");
    snapshot_button.set_tooltip_text(Some(
        "先保存当前编辑，再调用 drafts.snapshot 记录一个版本。",
    ));
    snapshot_row.append(&snapshot_button);
    let versions_refresh = gtk::Button::with_label("刷新");
    versions_refresh.add_css_class("quiet");
    versions_refresh.set_widget_name("draft-versions-refresh");
    snapshot_row.append(&versions_refresh);
    versions_page.append(&snapshot_row);

    let version_status = gtk::Label::new(Some("尚未读取版本历史。"));
    version_status.add_css_class("faint");
    version_status.add_css_class("writing-version-status");
    version_status.set_xalign(0.0);
    version_status.set_wrap(true);
    version_status.set_widget_name("draft-versions-status");
    versions_page.append(&version_status);

    let version_list = gtk::ListBox::new();
    version_list.add_css_class("writing-version-list");
    version_list.set_selection_mode(gtk::SelectionMode::None);
    version_list.set_widget_name("draft-version-list");
    let version_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(220)
        .vexpand(true)
        .child(&version_list)
        .build();
    version_scroll.set_has_frame(false);
    version_scroll.set_widget_name("draft-versions-scroll");
    versions_page.append(&version_scroll);

    let version_empty = gtk::Label::new(Some(
        "还没有快照。点「保存快照」记录当前草稿，之后就能在这里恢复。",
    ));
    version_empty.add_css_class("faint");
    version_empty.add_css_class("writing-version-empty");
    version_empty.set_xalign(0.0);
    version_empty.set_wrap(true);
    version_empty.set_visible(false);
    version_empty.set_widget_name("draft-versions-empty");
    versions_page.append(&version_empty);

    // 结构化引用（M3.3）：节点落在 core 的 draft_citations 表，正文里只写 [P<n>] 标记。
    let citation_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    citation_page.set_margin_top(10);
    citation_page.set_margin_bottom(10);
    citation_page.set_margin_start(10);
    citation_page.set_margin_end(10);

    let citation_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let citation_caption = gtk::Label::new(Some("结构化引用"));
    citation_caption.add_css_class("writing-editor-caption");
    citation_caption.set_xalign(0.0);
    citation_head.append(&citation_caption);
    let citation_count = gtk::Label::new(Some("—"));
    citation_count.add_css_class("chip");
    citation_count.add_css_class("writing-count");
    citation_count.set_widget_name("citation-count");
    citation_head.append(&citation_count);
    let citation_refresh = gtk::Button::with_label("刷新");
    citation_refresh.add_css_class("quiet");
    citation_refresh.set_widget_name("citation-refresh");
    citation_refresh.set_tooltip_text(Some("重新读取 papers.list 与 drafts.citations。"));
    citation_head.append(&citation_refresh);
    citation_page.append(&citation_head);

    let citation_note = gtk::Label::new(Some(
        "选一篇已入库文献，可选填定位符（如 p. 12）与前缀（如 see ），点「插入引用」会把 \
         契约生成的 [P<n>] 标记写到 LaTeX 源码光标处，并把节点写进 drafts.citations。\
         删除只删节点，正文里的标记需要手工删。",
    ));
    citation_note.add_css_class("faint");
    citation_note.set_xalign(0.0);
    citation_note.set_wrap(true);
    citation_page.append(&citation_note);

    let citation_paper_list = gtk::ListBox::new();
    citation_paper_list.add_css_class("writing-template-list");
    citation_paper_list.set_selection_mode(gtk::SelectionMode::Single);
    citation_paper_list.set_widget_name("citation-paper-list");
    let citation_paper_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(140)
        .vexpand(true)
        .child(&citation_paper_list)
        .build();
    citation_paper_scroll.set_has_frame(false);
    citation_paper_scroll.set_widget_name("citation-paper-scroll");
    citation_page.append(&citation_paper_scroll);

    let citation_form = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let locator_caption = gtk::Label::new(Some("定位符"));
    locator_caption.add_css_class("faint");
    citation_form.append(&locator_caption);
    let citation_locator = gtk::Entry::new();
    citation_locator.set_placeholder_text(Some("可选，如 p. 12"));
    citation_locator.set_width_chars(12);
    citation_locator.set_widget_name("citation-locator");
    citation_locator.set_tooltip_text(Some(
        "随节点保存，列表里显示在标记后面；超过 200 个字符会被 core 裁剪。",
    ));
    citation_form.append(&citation_locator);
    let prefix_caption = gtk::Label::new(Some("前缀"));
    prefix_caption.add_css_class("faint");
    citation_form.append(&prefix_caption);
    let citation_prefix = gtk::Entry::new();
    citation_prefix.set_placeholder_text(Some("可选，如 see "));
    citation_prefix.set_width_chars(10);
    citation_prefix.set_widget_name("citation-prefix");
    citation_prefix.set_tooltip_text(Some("引文前缀，例如 see ；同样按契约裁剪到 200 个字符。"));
    citation_form.append(&citation_prefix);
    let citation_insert = gtk::Button::with_label("插入引用");
    citation_insert.add_css_class("primary");
    citation_insert.set_widget_name("citation-insert");
    citation_insert.set_tooltip_text(Some(
        "先写 drafts.saveCitation（由 core 生成 [P<n>]），成功后再把标记插到源码光标处，\
         因此保存失败不会在正文里留下半截标记。",
    ));
    citation_form.append(&citation_insert);
    citation_page.append(&citation_form);

    let citation_error = gtk::Label::new(None);
    citation_error.add_css_class("writing-error");
    citation_error.set_xalign(0.0);
    citation_error.set_wrap(true);
    citation_error.set_visible(false);
    citation_error.set_widget_name("citation-error");
    citation_page.append(&citation_error);

    let citation_status = gtk::Label::new(Some("尚未读取结构化引用。"));
    citation_status.add_css_class("faint");
    citation_status.add_css_class("writing-version-status");
    citation_status.set_xalign(0.0);
    citation_status.set_wrap(true);
    citation_status.set_widget_name("citation-status");
    citation_page.append(&citation_status);

    let citation_list = gtk::ListBox::new();
    citation_list.add_css_class("writing-version-list");
    citation_list.set_selection_mode(gtk::SelectionMode::None);
    citation_list.set_widget_name("citation-list");
    let citation_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(180)
        .vexpand(true)
        .child(&citation_list)
        .build();
    citation_scroll.set_has_frame(false);
    citation_scroll.set_widget_name("citation-scroll");
    citation_page.append(&citation_scroll);

    let citation_empty = gtk::Label::new(Some("还没有结构化引用。"));
    citation_empty.add_css_class("faint");
    citation_empty.add_css_class("writing-version-empty");
    citation_empty.set_xalign(0.0);
    citation_empty.set_wrap(true);
    citation_empty.set_visible(false);
    citation_empty.set_widget_name("citation-empty");
    citation_page.append(&citation_empty);

    // 参考文献（M3.4）：drafts.bibliography 按正文 marker 顺序给出条目与
    // 可直接排版的 thebibliography；重新编号走 drafts.renumberCitations。
    let bibliography_separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    bibliography_separator.set_margin_top(6);
    citation_page.append(&bibliography_separator);

    let bibliography_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let bibliography_caption = gtk::Label::new(Some("参考文献"));
    bibliography_caption.add_css_class("writing-editor-caption");
    bibliography_caption.set_xalign(0.0);
    bibliography_head.append(&bibliography_caption);
    let bibliography_count = gtk::Label::new(Some("—"));
    bibliography_count.add_css_class("chip");
    bibliography_count.add_css_class("writing-count");
    bibliography_count.set_widget_name("bibliography-count");
    bibliography_head.append(&bibliography_count);
    let bibliography_button = gtk::Button::with_label("生成参考文献");
    bibliography_button.add_css_class("quiet");
    bibliography_button.set_widget_name("bibliography-build");
    bibliography_button.set_tooltip_text(Some(
        "调 drafts.bibliography：按正文里 marker 首次出现的顺序生成参考文献表；\
         同一篇论文的多个标记会合并，后来者进别名。",
    ));
    bibliography_head.append(&bibliography_button);
    let bibliography_append = gtk::Button::with_label("追加到 LaTeX 源码");
    bibliography_append.add_css_class("quiet");
    bibliography_append.set_widget_name("bibliography-append");
    bibliography_append.set_sensitive(false);
    bibliography_append.set_tooltip_text(Some(
        "把 core 生成的 thebibliography 插到 \\end{document} 之前；\
         已有的参考文献区块会先被替换，源码改动仍要在编辑器里保存。",
    ));
    bibliography_head.append(&bibliography_append);
    let renumber_button = gtk::Button::with_label("重新编号");
    renumber_button.add_css_class("quiet");
    renumber_button.set_widget_name("citation-renumber");
    renumber_button.set_tooltip_text(Some(
        "先确认，再调 drafts.renumberCitations：只改正文里的 [P<n>] 标记，\
         成功后写回编辑器并保存；引用账本由 core 维护。",
    ));
    bibliography_head.append(&renumber_button);
    citation_page.append(&bibliography_head);

    let bibliography_note = gtk::Label::new(Some(
        "「生成参考文献」读取 core 的参考文献表（条目已按正文首次引用顺序排好、\
         同篇论文合并别名）；「追加到 LaTeX 源码」只改编辑器里的源码，\
         保存仍由你点「保存」或自动保存完成。",
    ));
    bibliography_note.add_css_class("faint");
    bibliography_note.set_xalign(0.0);
    bibliography_note.set_wrap(true);
    citation_page.append(&bibliography_note);

    let bibliography_error = gtk::Label::new(None);
    bibliography_error.add_css_class("writing-error");
    bibliography_error.set_xalign(0.0);
    bibliography_error.set_wrap(true);
    bibliography_error.set_visible(false);
    bibliography_error.set_widget_name("bibliography-error");
    citation_page.append(&bibliography_error);

    let bibliography_status = gtk::Label::new(Some("尚未生成参考文献。"));
    bibliography_status.add_css_class("faint");
    bibliography_status.add_css_class("writing-version-status");
    bibliography_status.set_xalign(0.0);
    bibliography_status.set_wrap(true);
    bibliography_status.set_widget_name("bibliography-status");
    citation_page.append(&bibliography_status);

    let bibliography_list = gtk::ListBox::new();
    bibliography_list.add_css_class("writing-version-list");
    bibliography_list.set_selection_mode(gtk::SelectionMode::None);
    bibliography_list.set_widget_name("bibliography-list");
    let bibliography_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(140)
        .vexpand(true)
        .child(&bibliography_list)
        .build();
    bibliography_scroll.set_has_frame(false);
    bibliography_scroll.set_widget_name("bibliography-scroll");
    citation_page.append(&bibliography_scroll);

    let bibliography_empty = gtk::Label::new(Some(
        "还没有参考文献。先在正文里插入引用（[P<n>]），再点「生成参考文献」。",
    ));
    bibliography_empty.add_css_class("faint");
    bibliography_empty.add_css_class("writing-version-empty");
    bibliography_empty.set_xalign(0.0);
    bibliography_empty.set_wrap(true);
    bibliography_empty.set_visible(false);
    bibliography_empty.set_widget_name("bibliography-empty");
    citation_page.append(&bibliography_empty);

    // 引用页现在有两段（引用节点 + 参考文献），窗口矮时必须能滚动，
    // 否则「生成参考文献」的结果会落在可视区外。
    let citation_page_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&citation_page)
        .build();
    citation_page_scroll.set_has_frame(false);
    citation_page_scroll.set_widget_name("citation-page-scroll");

    let compile_tab: gtk::Widget = gtk::Label::new(Some("编译预览")).upcast();
    let latex_tab: gtk::Widget = gtk::Label::new(Some("LaTeX 源码（主）")).upcast();
    let section_tab: gtk::Widget = gtk::Label::new(Some("章节内容")).upcast();
    let versions_tab: gtk::Widget = gtk::Label::new(Some("版本历史")).upcast();
    let citation_tab: gtk::Widget = gtk::Label::new(Some("结构化引用")).upcast();
    tabs.append_page(&latex_page, Some(&latex_tab));
    tabs.append_page(&section_page, Some(&section_tab));
    tabs.append_page(&compile_scroll, Some(&compile_tab));
    tabs.append_page(&versions_page, Some(&versions_tab));
    tabs.append_page(&citation_page_scroll, Some(&citation_tab));
    let _ = tabs.set_current_page(Some(0));
    right.append(&tabs);

    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.add_css_class("writing-paned");
    paned.set_position(286);
    paned.set_resize_start_child(false);
    paned.set_shrink_start_child(false);
    paned.set_wide_handle(true);
    paned.set_vexpand(true);
    paned.set_start_child(Some(&left));
    paned.set_end_child(Some(&right));
    parent.append(&paned);

    let page = Rc::new(Page {
        state: state.clone(),
        project_id: project.id.clone(),
        draft_list,
        draft_count,
        section_list,
        section_count,
        title_entry,
        latex_view,
        section_title,
        section_view,
        tabs,
        status,
        wordcount,
        error,
        new_button,
        template_button,
        cite_button,
        save_button,
        compile_button,
        open_pdf_button,
        compile_status,
        compile_error,
        engine_reason,
        pdf_path,
        compile_errors,
        log_view,
        log_expander,
        autosave_label,
        autosave_source: RefCell::new(None),
        restoring: Cell::new(false),
        snapshot_label,
        snapshot_button,
        versions_refresh,
        version_list,
        version_count,
        version_empty,
        version_status,
        cite_status,
        citation_count,
        citation_refresh,
        citation_paper_list,
        citation_locator,
        citation_prefix,
        citation_insert,
        citation_error,
        citation_status,
        citation_list,
        citation_empty,
        bibliography_button,
        bibliography_append,
        renumber_button,
        bibliography_count,
        bibliography_list,
        bibliography_empty,
        bibliography_error,
        bibliography_status,
        last_pdf: RefCell::new(None),
        engine_available: Cell::new(false),
        compile_busy: Cell::new(false),
        model: RefCell::new(Model {
            summaries: Vec::new(),
            draft: None,
            selected_section: None,
            versions: Vec::new(),
            papers: Vec::new(),
            citations: Vec::new(),
            bibliography: None,
            dirty: false,
            available: false,
            busy: false,
        }),
        syncing: Cell::new(false),
    });

    wire_signals(&page);
    load(&page);
    let page_for_status = page.clone();
    gtk::glib::idle_add_local_once(move || refresh_engine_status(&page_for_status));
}

fn draft_editable(page: &Rc<Page>) -> bool {
    !page.syncing.get() && page.model.borrow().draft.is_some()
}

fn wire_signals(page: &Rc<Page>) {
    let title_entry = page.title_entry.clone();
    {
        let page = page.clone();
        title_entry.connect_changed(move |entry| {
            if !draft_editable(&page) {
                return;
            }
            let text = entry.text().to_string();
            {
                let mut model = page.model.borrow_mut();
                if let Some(draft) = model.draft.as_mut() {
                    draft.title = text;
                }
            }
            mark_dirty(&page);
        });
    }

    let latex_view = page.latex_view.clone();
    {
        let page = page.clone();
        latex_view.buffer().connect_changed(move |buffer| {
            if !draft_editable(&page) {
                return;
            }
            let text = buffer_text(buffer);
            {
                let mut model = page.model.borrow_mut();
                if let Some(draft) = model.draft.as_mut() {
                    draft.latex_source = text;
                }
            }
            mark_dirty(&page);
        });
    }

    let section_title = page.section_title.clone();
    {
        let page = page.clone();
        section_title.connect_changed(move |entry| {
            if page.syncing.get() {
                return;
            }
            let Some(index) = page.model.borrow().selected_section else {
                return;
            };
            let title = entry.text().to_string();
            {
                let mut model = page.model.borrow_mut();
                if let Some(section) = model
                    .draft
                    .as_mut()
                    .and_then(|draft| draft.sections.get_mut(index))
                {
                    section.title = title.clone();
                }
            }
            update_section_row_title(&page, index, &title);
            mark_dirty(&page);
        });
    }

    let section_view = page.section_view.clone();
    {
        let page = page.clone();
        section_view.buffer().connect_changed(move |buffer| {
            if page.syncing.get() {
                return;
            }
            let Some(index) = page.model.borrow().selected_section else {
                return;
            };
            let text = buffer_text(buffer);
            {
                let mut model = page.model.borrow_mut();
                if let Some(section) = model
                    .draft
                    .as_mut()
                    .and_then(|draft| draft.sections.get_mut(index))
                {
                    section.content = text;
                }
            }
            mark_dirty(&page);
        });
    }

    let section_list = page.section_list.clone();
    {
        let page = page.clone();
        section_list.connect_row_selected(move |_, row| {
            if page.syncing.get() {
                return;
            }
            let Some(row) = row else {
                return;
            };
            let name = row.widget_name();
            let Some(index) = name
                .strip_prefix("section-")
                .and_then(|index| index.parse::<usize>().ok())
            else {
                return;
            };
            page.model.borrow_mut().selected_section = Some(index);
            load_section_editor(&page, index, true);
        });
    }

    let save_button = page.save_button.clone();
    {
        let page = page.clone();
        save_button.connect_clicked(move |_| {
            save_current(&page);
        });
    }

    let new_button = page.new_button.clone();
    {
        let page = page.clone();
        new_button.connect_clicked(move |_| create_blank_draft(&page));
    }

    let template_button = page.template_button.clone();
    {
        let page = page.clone();
        template_button.connect_clicked(move |_| present_template_dialog(&page));
    }

    let cite_button = page.cite_button.clone();
    {
        let page = page.clone();
        cite_button.connect_clicked(move |_| present_citation_dialog(&page));
    }

    let snapshot_button = page.snapshot_button.clone();
    {
        let page = page.clone();
        snapshot_button.connect_clicked(move |_| create_snapshot(&page));
    }

    let versions_refresh = page.versions_refresh.clone();
    {
        let page = page.clone();
        versions_refresh.connect_clicked(move |_| refresh_versions(&page));
    }

    let compile_button = page.compile_button.clone();
    {
        let page = page.clone();
        compile_button.connect_clicked(move |_| compile_current(&page));
    }

    let open_pdf_button = page.open_pdf_button.clone();
    {
        let page = page.clone();
        open_pdf_button.connect_clicked(move |_| open_last_pdf(&page));
    }

    let citation_refresh = page.citation_refresh.clone();
    {
        let page = page.clone();
        citation_refresh.connect_clicked(move |_| refresh_citation_panel(&page));
    }

    let citation_insert = page.citation_insert.clone();
    {
        let page = page.clone();
        citation_insert.connect_clicked(move |_| insert_citation(&page));
    }

    let citation_paper_list = page.citation_paper_list.clone();
    {
        let page = page.clone();
        citation_paper_list.connect_row_selected(move |_, row| {
            // 选中文献时把契约默认标记回显在状态行，用户点按钮前就知道会插入什么。
            let Some(row) = row else {
                return;
            };
            let Some(index) = citation_paper_index(row) else {
                return;
            };
            let papers = page.model.borrow().papers.clone();
            let Some(paper) = papers.get(index) else {
                return;
            };
            let marker = default_citation_marker(&papers, &paper.id);
            let marker = if marker.is_empty() { "[P?]".to_string() } else { marker };
            page.citation_status
                .set_text(&format!("将插入 {marker}：《{}》。", short_title(&paper.title)));
        });
    }

    let bibliography_button = page.bibliography_button.clone();
    {
        let page = page.clone();
        bibliography_button.connect_clicked(move |_| present_bibliography(&page));
    }

    let bibliography_append = page.bibliography_append.clone();
    {
        let page = page.clone();
        bibliography_append.connect_clicked(move |_| append_bibliography(&page));
    }

    let renumber_button = page.renumber_button.clone();
    {
        let page = page.clone();
        renumber_button.connect_clicked(move |_| confirm_renumber(&page));
    }

    let tabs = page.tabs.clone();
    {
        let page = page.clone();
        tabs.connect_switch_page(move |_, _, index| match index {
            2 => refresh_engine_status(&page),
            // 版本历史只在切到该页时读一次，避免每次保存都多打一次 core。
            3 => refresh_versions(&page),
            // 结构化引用同理：切到该页才读 papers.list / drafts.citations。
            4 => refresh_citation_panel(&page),
            _ => {}
        });
    }
}

/// 课题打开时的首次读取：列表为空则创建空白骨架草稿。
fn load(page: &Rc<Page>) {
    set_status(page, "正在读取本课题的草稿…", None);
    let list = match page.state.client.list_drafts(&page.project_id) {
        Ok(list) => list,
        Err(error) => {
            show_unavailable(page, &error);
            return;
        }
    };

    if list.drafts.is_empty() {
        match page.state.client.save_draft(&page.project_id, &blank_input()) {
            Ok(draft) => {
                load_draft(page, draft);
                match refresh_summaries(page) {
                    Ok(()) => set_status(
                        page,
                        "已创建空白草稿 · 填写标题与源码后点「保存草稿」",
                        Some("writing-status-saved"),
                    ),
                    Err(error) => show_error(page, &error_text(&error)),
                }
            }
            Err(error) => show_unavailable(page, &error),
        }
        return;
    }

    {
        let mut model = page.model.borrow_mut();
        model.summaries = list.drafts.clone();
        model.available = true;
    }
    render_summaries(page);
    if let Some(first) = list.drafts.first() {
        let id = first.id.clone();
        load_draft_by_id(page, &id);
    }
}

fn load_draft_by_id(page: &Rc<Page>, id: &str) {
    match page.state.client.get_draft(&page.project_id, Some(id)) {
        Ok(draft) => load_draft(page, draft),
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "读取草稿失败", Some("writing-status-error"));
            set_enabled(page, false);
            page.model.borrow_mut().available = false;
        }
    }
}

fn load_draft(page: &Rc<Page>, draft: Draft) {
    // 换草稿/恢复快照前先摘掉待触发的自动保存，避免把旧草稿写进新上下文。
    cancel_autosave(page);
    let selected = if draft.sections.is_empty() { None } else { Some(0) };
    {
        let mut model = page.model.borrow_mut();
        model.draft = Some(draft.clone());
        model.selected_section = selected;
        // 结构化引用跟着草稿走：换草稿必须清空，等切到引用页再读 core。
        model.citations.clear();
        model.dirty = false;
        model.available = true;
    }
    set_enabled(page, true);

    page.syncing.set(true);
    let title = draft.title.trim();
    page.title_entry
        .set_text(if title.is_empty() { EMPTY_TITLE } else { title });
    set_buffer(&page.latex_view, &draft.latex_source);
    page.syncing.set(false);

    render_summaries(page);
    render_sections(page);
    match selected {
        Some(index) => load_section_editor(page, index, false),
        None => clear_section_editor(page),
    }
    let _ = page.tabs.set_current_page(Some(0));

    hide_error(page);
    set_status(
        page,
        &format!(
            "已载入 · 最近保存 {}",
            format::timestamp_label(&draft.updated_at)
        ),
        Some("writing-status-saved"),
    );
    set_autosave_state(page, Autosave::Saved);
    update_wordcount(page);
    // 版本历史只依赖草稿 id，载入后顺手读一次；失败也不影响编辑。
    refresh_versions(page);
    // 结构化引用列表同理：先渲染空列表并给一句「切到引用页读取」的提示，
    // 避免旧草稿的引用残留在新草稿的界面上。
    render_citations(page);
    page.citation_status
        .set_text("切到「结构化引用」页读取本稿的引用节点。");
    // 参考文献同理：换稿后清空，避免上一稿的条目留在界面上。
    reset_bibliography(page);
}

fn save_current(page: &Rc<Page>) -> bool {
    if !page.model.borrow().available {
        return false;
    }
    let Some(current) = page.model.borrow().draft.clone() else {
        return false;
    };
    if page.model.borrow().busy {
        return false;
    }
    // 手动保存与自动保存都会取代待触发的定时器：不取消的话 1.5 秒后会再存一次。
    cancel_autosave(page);
    page.model.borrow_mut().busy = true;
    page.save_button.set_sensitive(false);
    page.new_button.set_sensitive(false);
    page.template_button.set_sensitive(false);
    page.cite_button.set_sensitive(false);

    let title = page.title_entry.text().to_string();
    let latex_source = buffer_text(&page.latex_view.buffer());
    let mut sections = current.sections.clone();
    if let Some(index) = page.model.borrow().selected_section {
        if let Some(section) = sections.get_mut(index) {
            let section_title = page.section_title.text().to_string();
            section.title = if section_title.trim().is_empty() {
                "未命名章节".to_string()
            } else {
                section_title
            };
            section.content = buffer_text(&page.section_view.buffer());
        }
    }
    let input = DraftSaveInput::from_draft(&current, &title, sections, &latex_source);
    let result = page.state.client.save_draft(&page.project_id, &input);

    page.model.borrow_mut().busy = false;
    let available = page.model.borrow().available;
    page.save_button.set_sensitive(available);
    page.new_button.set_sensitive(available);
    page.template_button.set_sensitive(available);
    page.cite_button.set_sensitive(available);

    match result {
        Ok(saved) => {
            let saved_title = saved.title.clone();
            let updated_at = saved.updated_at.clone();
            {
                let mut model = page.model.borrow_mut();
                model.draft = Some(saved);
                model.dirty = false;
            }
            page.syncing.set(true);
            page.title_entry.set_text(&saved_title);
            page.syncing.set(false);

            render_sections(page);
            hide_error(page);
            set_status(
                page,
                &format!("已保存 · {}", format::timestamp_label(&updated_at)),
                Some("writing-status-saved"),
            );
            set_autosave_state(page, Autosave::Saved);
            update_wordcount(page);
            if let Err(error) = refresh_summaries(page) {
                show_error(page, &error_text(&error));
            }
            true
        }
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "保存失败 · 修改仍留在编辑器中", Some("writing-status-error"));
            set_autosave_state(page, Autosave::Unsaved);
            update_wordcount(page);
            false
        }
    }
}

// ---------------------------------------------------------------------------
// M3.2 自动保存：停笔 1.5 秒后写 core；恢复快照期间完全不触发。
// ---------------------------------------------------------------------------

/// 自动保存状态 chip：未保存 / 保存中 / 已保存。刻意与手动保存的状态 chip 分开，
/// 这样「有未保存修改」不会被自动保存的计时器状态覆盖掉。
fn set_autosave_state(page: &Rc<Page>, state: Autosave) {
    let (text, css, tooltip) = match state {
        Autosave::Unsaved => (
            "未保存",
            "writing-autosave-unsaved",
            "停止输入 1.5 秒后自动保存；恢复快照期间暂停。",
        ),
        Autosave::Saving => (
            "保存中…",
            "writing-autosave-saving",
            "正在把编辑器内容写入 core…",
        ),
        Autosave::Saved => (
            "已保存",
            "writing-autosave-saved",
            "编辑器内容与 core 中的草稿一致。",
        ),
    };
    page.autosave_label.set_text(text);
    page.autosave_label.set_tooltip_text(Some(tooltip));
    page.autosave_label.add_css_class("chip");
    page.autosave_label.add_css_class("writing-autosave");
    for class in [
        "writing-autosave-unsaved",
        "writing-autosave-saving",
        "writing-autosave-saved",
    ] {
        page.autosave_label.remove_css_class(class);
    }
    page.autosave_label.add_css_class(css);
}

fn cancel_autosave(page: &Rc<Page>) {
    if let Some(source) = page.autosave_source.borrow_mut().take() {
        source.remove();
    }
}

fn schedule_autosave(page: &Rc<Page>) {
    cancel_autosave(page);
    let page_for_timer = page.clone();
    let source = gtk::glib::timeout_add_local_once(
        Duration::from_millis(AUTOSAVE_DELAY_MS),
        move || {
            // 定时器已触发：先摘下句柄，避免随后 cancel 时重复 remove。
            page_for_timer.autosave_source.borrow_mut().take();
            autosave_now(&page_for_timer);
        },
    );
    *page.autosave_source.borrow_mut() = Some(source);
}

fn autosave_now(page: &Rc<Page>) {
    if page.restoring.get() {
        // 恢复流程会重新载入草稿；此刻保存只会把旧内容写回去。
        return;
    }
    if !page.model.borrow().available || !page.model.borrow().dirty {
        return;
    }
    if page.model.borrow().busy {
        // 手动保存正在进行：等它写完再补一次，别丢这次编辑。
        schedule_autosave(page);
        return;
    }
    set_autosave_state(page, Autosave::Saving);
    if save_current(page) {
        set_autosave_state(page, Autosave::Saved);
    } else {
        set_autosave_state(page, Autosave::Unsaved);
    }
}

// ---------------------------------------------------------------------------
// M3.2 新建草稿：空白骨架，或来自 `drafts.templates` 的模板。
// ---------------------------------------------------------------------------

fn create_blank_draft(page: &Rc<Page>) {
    if !page.model.borrow().available || page.model.borrow().busy {
        return;
    }
    if page.model.borrow().dirty && !save_current(page) {
        return;
    }
    match page.state.client.save_draft(&page.project_id, &blank_input()) {
        Ok(draft) => {
            load_draft(page, draft);
            if let Err(error) = refresh_summaries(page) {
                show_error(page, &error_text(&error));
            }
            set_status(page, "已新建空白草稿", Some("writing-status-saved"));
        }
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "新建草稿失败", Some("writing-status-error"));
        }
    }
}

/// 用模板的 `sectionTitles` 生成章节骨架：key 稳定为 `section-N`，正文留空。
/// 模板没有章节标题时退回空白草稿的三段骨架，保证草稿永远能编辑。
fn sections_from_titles(titles: &[String]) -> Vec<DraftSection> {
    let mut sections = Vec::new();
    for title in titles {
        if sections.len() >= MAX_TEMPLATE_SECTIONS {
            break;
        }
        let title = title.trim();
        if title.is_empty() {
            continue;
        }
        let key = format!("section-{}", sections.len() + 1);
        sections.push(DraftSection::new(&key, title, ""));
    }
    if sections.is_empty() {
        return BLANK_SECTIONS
            .iter()
            .map(|(key, title)| DraftSection::new(key, title, ""))
            .collect();
    }
    sections
}

fn create_draft_from_template(page: &Rc<Page>, template: &DraftTemplate) {
    if !page.model.borrow().available || page.model.borrow().busy {
        return;
    }
    if page.model.borrow().dirty && !save_current(page) {
        return;
    }
    let sections = sections_from_titles(&template.section_titles);
    let section_count = sections.len();
    let input = DraftSaveInput {
        id: None,
        title: template.name.trim().to_string(),
        sections,
        latex_source: template.latex_source.clone(),
        template_id: Some(template.id.clone()).filter(|id| !id.trim().is_empty()),
    };
    match page.state.client.save_draft(&page.project_id, &input) {
        Ok(draft) => {
            load_draft(page, draft);
            if let Err(error) = refresh_summaries(page) {
                show_error(page, &error_text(&error));
            }
            set_status(
                page,
                &format!(
                    "已从模板「{}」新建草稿 · {section_count} 个章节",
                    template.name
                ),
                Some("writing-status-saved"),
            );
        }
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "从模板新建草稿失败", Some("writing-status-error"));
        }
    }
}

/// 模板选择窗：先读 `drafts.templates`，读不到就如实报错，不造假模板。
fn present_template_dialog(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    let templates = match page.state.client.draft_templates() {
        Ok(templates) => templates,
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "读取模板失败", Some("writing-status-error"));
            return;
        }
    };
    if templates.is_empty() {
        show_error(
            page,
            "core 没有返回任何模板，已放弃新建：空模板会写出无法编辑的草稿。",
        );
        return;
    }

    let window = gtk::Window::builder()
        .title("从模板新建草稿")
        .modal(true)
        .resizable(false)
        .default_width(560)
        .build();
    window.add_css_class("writing-dialog");
    if let Some(parent) = page.title_entry.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&parent));
    }

    let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
    container.set_margin_top(16);
    container.set_margin_bottom(16);
    container.set_margin_start(18);
    container.set_margin_end(18);

    let intro = gtk::Label::new(Some(
        "模板来自 core 的 drafts.templates（静态目录）。选定后用模板的 LaTeX 源码与章节标题\
         调用 drafts.save，模板 id 一并写入草稿。",
    ));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    intro.add_css_class("faint");
    container.append(&intro);

    let list = gtk::ListBox::new();
    list.add_css_class("writing-template-list");
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_widget_name("template-list");
    for (index, template) in templates.iter().enumerate() {
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&format!("template-{index}"));
        let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
        body.set_margin_top(8);
        body.set_margin_bottom(8);
        body.set_margin_start(10);
        body.set_margin_end(10);

        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = gtk::Label::new(Some(&template.name));
        name.set_xalign(0.0);
        name.add_css_class("card-title");
        head.append(&name);
        let code = gtk::Label::new(Some(&template.id));
        code.set_xalign(0.0);
        code.add_css_class("faint");
        head.append(&code);
        body.append(&head);

        if !template.description.trim().is_empty() {
            let description = gtk::Label::new(Some(template.description.trim()));
            description.set_xalign(0.0);
            description.set_wrap(true);
            description.add_css_class("muted");
            body.append(&description);
        }
        let sections = if template.section_titles.is_empty() {
            "章节：（模板未提供章节标题，将退回三段骨架）".to_string()
        } else {
            format!("章节：{}", template.section_titles.join("、"))
        };
        let section_line = gtk::Label::new(Some(&sections));
        section_line.set_xalign(0.0);
        section_line.set_wrap(true);
        section_line.add_css_class("faint");
        body.append(&section_line);

        row.set_child(Some(&body));
        list.append(&row);
    }

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(260)
        .vexpand(true)
        .child(&list)
        .build();
    scroll.set_has_frame(false);
    container.append(&scroll);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    actions.append(&spacer);
    let cancel = gtk::Button::with_label("取消");
    cancel.add_css_class("quiet");
    cancel.set_widget_name("template-cancel");
    actions.append(&cancel);
    let create = gtk::Button::with_label("用此模板新建");
    create.add_css_class("primary");
    create.set_widget_name("template-create");
    create.set_sensitive(false);
    actions.append(&create);
    container.append(&actions);

    window.set_child(Some(&container));

    {
        let create = create.clone();
        list.connect_row_selected(move |_, row| create.set_sensitive(row.is_some()));
    }
    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let templates = templates.clone();
        let page = page.clone();
        let window = window.clone();
        let list = list.clone();
        create.connect_clicked(move |_| {
            let Some(row) = list.selected_row() else {
                return;
            };
            let Some(template) = templates.get(row.index().max(0) as usize).cloned() else {
                return;
            };
            window.close();
            create_draft_from_template(&page, &template);
        });
    }

    window.present();
}

// ---------------------------------------------------------------------------
// M3.2 版本历史：先快照、再恢复；core 不会隐式建「恢复前快照」。
// ---------------------------------------------------------------------------

fn refresh_versions(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    let Some(draft_id) = page
        .model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone())
    else {
        return;
    };
    match page.state.client.draft_versions(&page.project_id, &draft_id) {
        Ok(versions) => {
            page.model.borrow_mut().versions = versions;
            render_versions(page);
            let count = page.model.borrow().versions.len();
            page.version_status.set_text(&format!(
                "共 {count} 个快照（core 最多保留 30 个，最旧的在后面）。"
            ));
        }
        Err(error) => {
            page.model.borrow_mut().versions.clear();
            render_versions(page);
            page.version_status
                .set_text(&format!("读取版本历史失败：{}", error_text(&error)));
        }
    }
}

fn render_versions(page: &Rc<Page>) {
    let versions = page.model.borrow().versions.clone();
    clear_list(&page.version_list);
    page.version_count
        .set_text(&format!("{} 个快照", versions.len()));
    page.version_empty.set_visible(versions.is_empty());
    for (index, version) in versions.iter().enumerate() {
        page.version_list.append(&version_row(page, index, version));
    }
}

fn version_meta(version: &DraftVersionSummary) -> String {
    let mut parts = vec![format::timestamp_label(&version.created_at)];
    if !version.title.trim().is_empty() {
        parts.push(format!("标题：{}", version.title.trim()));
    }
    parts.push(format!("{} 字", version.word_count));
    parts.join(" · ")
}

fn version_row(page: &Rc<Page>, index: usize, version: &DraftVersionSummary) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("version-{index}"));
    row.set_activatable(false);

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    body.set_margin_start(10);
    body.set_margin_end(10);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let label = if version.label.trim().is_empty() {
        "未命名快照".to_string()
    } else {
        version.label.trim().to_string()
    };
    let label = gtk::Label::new(Some(&label));
    label.set_xalign(0.0);
    label.add_css_class("writing-version-label");
    text.append(&label);
    let meta = gtk::Label::new(Some(&version_meta(version)));
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.add_css_class("faint");
    text.append(&meta);
    body.append(&text);

    let restore = gtk::Button::with_label("恢复");
    restore.add_css_class("quiet");
    restore.set_widget_name(&format!("version-restore-{index}"));
    restore.set_tooltip_text(Some(
        "先保存当前编辑并创建「恢复前自动快照」，然后再恢复这个版本。",
    ));
    body.append(&restore);
    row.set_child(Some(&body));

    {
        let page = page.clone();
        let version = version.clone();
        restore.connect_clicked(move |_| confirm_restore(&page, version.clone()));
    }
    row
}

fn create_snapshot(page: &Rc<Page>) {
    if !page.model.borrow().available || page.model.borrow().busy {
        return;
    }
    let Some(draft_id) = page
        .model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone())
    else {
        return;
    };
    if page.model.borrow().dirty && !save_current(page) {
        page.version_status
            .set_text("当前修改保存失败，未创建快照（避免把未写入的编辑当成快照）。");
        return;
    }
    let label = page.snapshot_label.text().to_string();
    let label = label.trim();
    let label = if label.is_empty() { None } else { Some(label) };
    match page
        .state
        .client
        .snapshot_draft(&page.project_id, &draft_id, label)
    {
        Ok(version) => {
            page.snapshot_label.set_text("");
            refresh_versions(page);
            page.version_status.set_text(&format!(
                "已创建快照「{}」· {}",
                version.label,
                format::timestamp_label(&version.created_at)
            ));
            set_status(page, "已保存快照", Some("writing-status-saved"));
        }
        Err(error) => {
            page.version_status
                .set_text(&format!("创建快照失败：{}", error_text(&error)));
            show_error(page, &error_text(&error));
        }
    }
}

fn confirm_restore(page: &Rc<Page>, version: DraftVersionSummary) {
    if !page.model.borrow().available || page.model.borrow().busy {
        return;
    }
    let label = if version.label.trim().is_empty() {
        "未命名快照".to_string()
    } else {
        version.label.trim().to_string()
    };
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(format!("恢复到快照「{label}」？"))
        .detail(
            "恢复会用快照覆盖当前标题、章节与 LaTeX 源码。\n\
             界面会先保存当前编辑并创建「恢复前自动快照」，恢复后仍能在版本历史里回退。",
        )
        .buttons(["取消", "恢复快照"])
        .cancel_button(0)
        .default_button(0)
        .build();
    let parent = page.version_list.root().and_downcast::<gtk::Window>();
    let page_for_dialog = page.clone();
    dialog.choose(
        parent.as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Ok(choice) = result {
                if choice == 1 {
                    restore_version(&page_for_dialog, &version);
                }
            }
        },
    );
}

fn restore_version(page: &Rc<Page>, version: &DraftVersionSummary) {
    if !page.model.borrow().available || page.model.borrow().busy {
        return;
    }
    let Some(draft_id) = page
        .model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone())
    else {
        return;
    };
    if page.model.borrow().dirty && !save_current(page) {
        page.version_status
            .set_text("当前修改保存失败，已取消恢复（先保住编辑内容）。");
        return;
    }
    // core 的 drafts.restore 不会隐式建恢复前快照：这里显式建一个，恢复才有退路。
    if let Err(error) =
        page.state
            .client
            .snapshot_draft(&page.project_id, &draft_id, Some(PRE_RESTORE_LABEL))
    {
        page.version_status.set_text(&format!(
            "无法创建恢复前快照，已取消恢复：{}",
            error_text(&error)
        ));
        return;
    }
    cancel_autosave(page);
    page.restoring.set(true);
    let result = page
        .state
        .client
        .restore_draft(&page.project_id, &draft_id, &version.id);
    page.restoring.set(false);
    match result {
        Ok(draft) => {
            load_draft(page, draft);
            let _ = page.tabs.set_current_page(Some(3));
            refresh_versions(page);
            page.version_status.set_text(&format!(
                "已恢复快照「{}」；恢复前状态已保存为「{}」。",
                version.label, PRE_RESTORE_LABEL
            ));
            set_status(
                page,
                &format!(
                    "已恢复到快照「{}」· 恢复前状态已存为快照",
                    version.label
                ),
                Some("writing-status-saved"),
            );
        }
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "恢复快照失败", Some("writing-status-error"));
            page.version_status
                .set_text(&format!("恢复失败：{}", error_text(&error)));
        }
    }
}

// ---------------------------------------------------------------------------
// M3.2 引用：papers.list 选文 → papers.bibtex 换 key → 插入 \cite + 参考文献块。
// ---------------------------------------------------------------------------

fn paper_meta(paper: &StoredPaper) -> String {
    let mut parts = Vec::new();
    if !paper.authors.is_empty() {
        parts.push(paper.authors.join("、"));
    }
    if let Some(year) = paper.year {
        parts.push(year.to_string());
    }
    if !paper.venue.trim().is_empty() {
        parts.push(paper.venue.trim().to_string());
    }
    if paper.citation_count > 0 {
        parts.push(format!("被引 {}", paper.citation_count));
    }
    if parts.is_empty() {
        "（文献库没有更多字段）".to_string()
    } else {
        parts.join(" · ")
    }
}

fn update_citation_selection(
    checks: &[gtk::CheckButton],
    count: &gtk::Label,
    insert: &gtk::Button,
) {
    let selected = checks.iter().filter(|check| check.is_active()).count();
    count.set_text(&format!("已选 {selected} 篇"));
    insert.set_sensitive(selected > 0);
}

fn present_citation_dialog(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    let papers = match page.state.client.list_papers(&page.project_id, 200, 0) {
        Ok(list) => list.papers,
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "读取文献库失败", Some("writing-status-error"));
            return;
        }
    };
    if papers.is_empty() {
        page.cite_status.set_text(
            "课题文献库还没有条目：先到「02 文献雷达」检索并导入，再回来插入引用。",
        );
        set_status(page, "文献库为空，无法插入引用", Some("writing-status-error"));
        return;
    }

    let window = gtk::Window::builder()
        .title("插入引用")
        .modal(true)
        .default_width(640)
        .default_height(560)
        .build();
    window.add_css_class("writing-dialog");
    if let Some(parent) = page.latex_view.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&parent));
    }

    let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
    container.set_margin_top(16);
    container.set_margin_bottom(16);
    container.set_margin_start(18);
    container.set_margin_end(18);

    let intro = gtk::Label::new(Some(
        "勾选要引用的文献；插入时调用 papers.bibtex 换取稳定 key，然后：\n\
         · 在 LaTeX 源码的光标处插入 \\cite{...}（有选区则替换选区）；\n\
         · 维护唯一一个 \\section*{References} + thebibliography 区块，\
         已出现的 key 只跳过、不重复生成。",
    ));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    intro.add_css_class("faint");
    container.append(&intro);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_widget_name("cite-paper-list");
    let mut checks: Vec<gtk::CheckButton> = Vec::new();
    for (index, paper) in papers.iter().enumerate() {
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&format!("cite-paper-{index}"));
        row.set_activatable(false);

        let body = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        body.set_margin_top(8);
        body.set_margin_bottom(8);
        body.set_margin_start(10);
        body.set_margin_end(10);

        let check = gtk::CheckButton::new();
        check.set_valign(gtk::Align::Start);
        check.set_widget_name(&format!("cite-paper-check-{index}"));
        body.append(&check);

        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        let title = gtk::Label::new(Some(paper.title.trim()));
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.add_css_class("card-title");
        text.append(&title);
        let meta = gtk::Label::new(Some(&paper_meta(paper)));
        meta.set_xalign(0.0);
        meta.set_wrap(true);
        meta.add_css_class("faint");
        text.append(&meta);
        body.append(&text);

        row.set_child(Some(&body));
        list.append(&row);
        checks.push(check);
    }
    let checks: Rc<Vec<gtk::CheckButton>> = Rc::new(checks);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(280)
        .vexpand(true)
        .child(&list)
        .build();
    scroll.set_has_frame(false);
    container.append(&scroll);

    let error_label = gtk::Label::new(None);
    error_label.add_css_class("writing-error");
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    error_label.set_widget_name("cite-error");
    container.append(&error_label);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let count = gtk::Label::new(Some("已选 0 篇"));
    count.add_css_class("chip");
    count.set_widget_name("cite-selected-count");
    actions.append(&count);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    actions.append(&spacer);
    let cancel = gtk::Button::with_label("取消");
    cancel.add_css_class("quiet");
    cancel.set_widget_name("cite-cancel");
    actions.append(&cancel);
    let insert = gtk::Button::with_label("插入引用");
    insert.add_css_class("primary");
    insert.set_widget_name("cite-insert");
    insert.set_sensitive(false);
    insert.set_tooltip_text(Some("在 LaTeX 源码光标处插入 \\cite{...}。"));
    actions.append(&insert);
    container.append(&actions);

    window.set_child(Some(&container));

    for check in checks.iter() {
        let checks = checks.clone();
        let count = count.clone();
        let insert = insert.clone();
        check.connect_toggled(move |_| update_citation_selection(&checks, &count, &insert));
    }
    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let page = page.clone();
        let window = window.clone();
        let checks = checks.clone();
        let papers = papers.clone();
        let error_label = error_label.clone();
        insert.connect_clicked(move |_| {
            let ids: Vec<String> = checks
                .iter()
                .enumerate()
                .filter(|(_, check)| check.is_active())
                .filter_map(|(index, _)| papers.get(index).map(|paper| paper.id.clone()))
                .collect();
            if ids.is_empty() {
                return;
            }
            match page.state.client.papers_bibtex(&page.project_id, &ids) {
                Ok(result) => {
                    window.close();
                    apply_citations_to_view(&page, &result);
                }
                Err(error) => {
                    error_label.set_text(&error_text(&error));
                    error_label.set_visible(true);
                }
            }
        });
    }

    window.present();
}

/// 把 `papers.bibtex` 的结果写进 LaTeX 编辑器：替换/插入 `\cite`，并合并参考文献块。
fn apply_citations_to_view(page: &Rc<Page>, result: &BibtexResult) {
    let buffer = page.latex_view.buffer();
    let source = buffer_text(&buffer);
    let cursor = buffer.cursor_position().max(0) as usize;
    let selection = buffer
        .selection_bounds()
        .map(|(start, end)| (start.offset().max(0) as usize, end.offset().max(0) as usize));
    let edit = apply_citations(
        &source,
        cursor,
        selection,
        &result.entries,
        &result.thebibliography,
    );
    if edit.text != source {
        buffer.set_text(&edit.text);
    }
    let mut iter = buffer.iter_at_offset(edit.cursor.min(i32::MAX as usize) as i32);
    buffer.place_cursor(&iter);
    page.latex_view
        .scroll_to_iter(&mut iter, 0.0, false, 0.0, 0.0);
    page.latex_view.grab_focus();

    if edit.inserted.is_empty() {
        let skipped = if edit.skipped.is_empty() {
            "没有可插入的条目".to_string()
        } else {
            format!("{} 已经在源码里引用过", edit.skipped.join("、"))
        };
        page.cite_status
            .set_text(&format!("未插入新的引用：{skipped}。"));
        return;
    }
    let mut message = format!("已插入 \\cite{{{}}}", edit.inserted.join(","));
    if edit.added_bibitems > 0 {
        message.push_str(&format!("，参考文献新增 {} 条", edit.added_bibitems));
    }
    if !edit.skipped.is_empty() {
        message.push_str(&format!("；已存在的 key 跳过：{}", edit.skipped.join(",")));
    }
    page.cite_status.set_text(&message);
    set_status(page, &message, Some("writing-status-dirty"));
}

/// 一次引用编辑的结果；纯数据，方便离线单测。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CitationEdit {
    text: String,
    /// 编辑完成后光标应落的字符偏移（TextBuffer 用字符计数）。
    cursor: usize,
    inserted: Vec<String>,
    skipped: Vec<String>,
    added_bibitems: usize,
}

/// 引用插入的纯逻辑：不碰 GTK，只处理字符串。
///
/// * `cursor_chars` / `selection_chars` 都是**字符**偏移（TextBuffer 语义），
///   内部再换算成字节，避免 CJK 文本被切在 UTF-8 字节中间。
/// * 已经在源码里出现过的 key 只记进 `skipped`，不会重复插入。
/// * `thebibliography` 里的条目按 key 合并，整块参考文献只会出现一次。
fn apply_citations(
    source: &str,
    cursor_chars: usize,
    selection_chars: Option<(usize, usize)>,
    entries: &[BibtexEntry],
    bibliography: &str,
) -> CitationEdit {
    let existing = collect_cite_keys(source);
    let mut inserted: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for entry in entries {
        let key = entry.key.trim();
        if key.is_empty() {
            continue;
        }
        if existing.iter().any(|known| known == key)
            || inserted.iter().any(|known| known == key)
        {
            if !skipped.iter().any(|known| known == key) {
                skipped.push(key.to_string());
            }
            continue;
        }
        inserted.push(key.to_string());
    }

    if inserted.is_empty() {
        return CitationEdit {
            text: source.to_string(),
            cursor: cursor_chars,
            inserted,
            skipped,
            added_bibitems: 0,
        };
    }

    let (start_char, end_char) = match selection_chars {
        Some((start, end)) if end > start => (start, end),
        _ => (cursor_chars, cursor_chars),
    };
    let start = char_to_byte(source, start_char);
    let end = char_to_byte(source, end_char);
    let mut text = String::with_capacity(source.len() + 64);
    text.push_str(&source[..start]);
    text.push_str("\\cite{");
    text.push_str(&inserted.join(","));
    text.push('}');
    text.push_str(CURSOR_MARK);
    text.push_str(&source[end..]);

    let mut items = parse_bibitems(&text);
    let mut added_bibitems = 0usize;
    for (key, value) in parse_bibitems(bibliography) {
        if items.iter().any(|(existing_key, _)| existing_key == &key) {
            continue;
        }
        items.push((key, value));
        added_bibitems += 1;
    }
    if added_bibitems > 0 {
        let stripped = strip_references(&text);
        let block = render_references(&items);
        text = insert_references(&stripped, &block);
    }

    let cursor = match text.find(CURSOR_MARK) {
        Some(byte) => {
            let cursor = byte_to_char(&text, byte);
            text.replace_range(byte..byte + CURSOR_MARK.len(), "");
            cursor
        }
        None => cursor_chars,
    };

    CitationEdit {
        text,
        cursor,
        inserted,
        skipped,
        added_bibitems,
    }
}

/// 收集源码里 `\cite{a,b}` 已经用到的 key（去重，保持出现顺序）。
fn collect_cite_keys(source: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut rest = source;
    while let Some(position) = rest.find("\\cite") {
        let after = &rest[position + "\\cite".len()..];
        // 只认紧邻的 `{`：`\citet{...}` / `\citep{...}` 不当作已引用，避免误判。
        if let Some(inner) = after.strip_prefix('{') {
            if let Some(close) = inner.find('}') {
                for key in inner[..close].split(',') {
                    let key = key.trim();
                    if !key.is_empty() && !keys.iter().any(|known| known == key) {
                        keys.push(key.to_string());
                    }
                }
                rest = &inner[close + 1..];
                continue;
            }
        }
        rest = after;
    }
    keys
}

/// 解析 `\bibitem{key} 正文` 片段，返回 (key, 正文) 列表。
fn parse_bibitems(text: &str) -> Vec<(String, String)> {
    let mut items: Vec<(String, String)> = Vec::new();
    let mut rest = text;
    while let Some(position) = rest.find("\\bibitem") {
        let after = &rest[position + "\\bibitem".len()..];
        let Some(after) = after.trim_start().strip_prefix('{') else {
            rest = after;
            continue;
        };
        let Some(close) = after.find('}') else {
            break;
        };
        let key = after[..close].trim().to_string();
        let body = &after[close + 1..];
        let end = body
            .find("\\bibitem")
            .or_else(|| body.find("\\end{thebibliography}"))
            .unwrap_or(body.len());
        let value = body[..end].trim().to_string();
        if !key.is_empty() && !items.iter().any(|(known, _)| known == &key) {
            items.push((key, value));
        }
        rest = &body[end..];
    }
    items
}

/// 删掉已有的 References 小标题与 thebibliography 区块，以便整块重建。
fn strip_references(source: &str) -> String {
    let Some(begin) = source.find("\\begin{thebibliography}") else {
        return source.to_string();
    };
    let Some(relative_end) = source[begin..].find("\\end{thebibliography}") else {
        return source.to_string();
    };
    let end = begin + relative_end + "\\end{thebibliography}".len();

    let mut start = begin;
    let head = source[..begin].trim_end();
    if head.ends_with(REFERENCES_HEADER) {
        start = head.len() - REFERENCES_HEADER.len();
        start = source[..start].trim_end().len();
    }

    let mut text = String::with_capacity(source.len());
    text.push_str(&source[..start]);
    let tail = &source[end..];
    if text.ends_with('\n') && tail.starts_with('\n') {
        // 保留一个换行，避免区块删掉后留下三段空行。
        text.push_str(&tail[1..]);
    } else {
        text.push_str(tail);
    }
    if source[end..].trim().is_empty() {
        let trimmed = text.trim_end().to_string();
        return format!("{trimmed}\n");
    }
    text
}

fn render_references(items: &[(String, String)]) -> String {
    let mut block = String::new();
    block.push_str(REFERENCES_HEADER);
    block.push_str("\n\\begin{thebibliography}{200}\n");
    for (key, value) in items {
        block.push_str("\\bibitem{");
        block.push_str(key);
        block.push_str("} ");
        block.push_str(value);
        block.push('\n');
    }
    block.push_str("\\end{thebibliography}");
    block
}

/// 参考文献块放到 `\end{document}` 之前；没有尾部时追加到文末。
fn insert_references(source: &str, block: &str) -> String {
    let mut text = String::with_capacity(source.len() + block.len() + 16);
    match source.rfind("\\end{document}") {
        Some(position) => {
            text.push_str(&source[..position]);
            if !text.ends_with('\n') {
                text.push('\n');
            }
            text.push('\n');
            text.push_str(block);
            text.push('\n');
            text.push_str(&source[position..]);
        }
        None => {
            text.push_str(source);
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(block);
            text.push('\n');
        }
    }
    text
}

// ---- M3.4 参考文献（drafts.bibliography / drafts.renumberCitations）----
//
// core 已经按正文首次引用顺序排好条目、把重复引用收进 aliases；客户端再做一层
// 防御性合并（旧 core 或异常数据仍可能发重复条目），并把缺题名、孤立标记转成
// 可读的中文提示。参考文献只改 LaTeX 源码，引用账本始终由 core 维护。

/// 同 `paperId` 的条目合并成一条：后来者的 marker 进别名，空字段用后面的非空值补齐。
fn merge_bibliography_entries(entries: &[BibliographyEntry]) -> Vec<BibliographyEntry> {
    let mut merged: Vec<BibliographyEntry> = Vec::new();
    for entry in entries {
        if entry.paper_id.trim().is_empty() {
            merged.push(entry.clone());
            continue;
        }
        let Some(existing) = merged
            .iter_mut()
            .find(|item| item.paper_id == entry.paper_id)
        else {
            merged.push(entry.clone());
            continue;
        };
        for alias in std::iter::once(&entry.marker).chain(entry.aliases.iter()) {
            let alias = alias.trim();
            if alias.is_empty()
                || alias == existing.marker.trim()
                || existing.aliases.iter().any(|item| item == alias)
            {
                continue;
            }
            existing.aliases.push(alias.to_string());
        }
        if existing.key.trim().is_empty() {
            existing.key = entry.key.clone();
        }
        if existing.authors.trim().is_empty() {
            existing.authors = entry.authors.clone();
        }
        if existing.title.trim().is_empty() {
            existing.title = entry.title.clone();
        }
        if existing.venue.trim().is_empty() {
            existing.venue = entry.venue.clone();
        }
        if existing.year.is_none() {
            existing.year = entry.year;
        }
        if existing.doi.trim().is_empty() {
            existing.doi = entry.doi.clone();
        }
        if existing.url.trim().is_empty() {
            existing.url = entry.url.clone();
        }
        if existing.text.trim().is_empty() {
            existing.text = entry.text.clone();
        }
    }
    merged
}

/// 条目正文：优先用 core 排好的 `text`，缺题名时退回 title / paperId，避免空行。
fn bibliography_entry_body(entry: &BibliographyEntry) -> String {
    if !entry.text.trim().is_empty() {
        return entry.text.trim().to_string();
    }
    if !entry.title.trim().is_empty() {
        return entry.title.trim().to_string();
    }
    if !entry.paper_id.trim().is_empty() {
        return entry.paper_id.trim().to_string();
    }
    "（缺少题名）".to_string()
}

/// 列表行文案：`[i] 正文`，有别名时补一句，和 core 的 plainText 风格一致。
fn bibliography_entry_line(index: usize, entry: &BibliographyEntry) -> String {
    let mut line = format!("[{}] {}", index + 1, bibliography_entry_body(entry));
    if !entry.aliases.is_empty() {
        line.push_str(&format!("（别名 {}）", entry.aliases.join("、")));
    }
    line
}

/// 列表行的副标题：标记 / key / 年份 / DOI，缺什么就跳过什么。
fn bibliography_entry_meta(entry: &BibliographyEntry) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !entry.marker.trim().is_empty() {
        parts.push(format!("标记 {}", entry.marker.trim()));
    }
    if !entry.key.trim().is_empty() {
        parts.push(format!("key {}", entry.key.trim()));
    }
    if let Some(year) = entry.year {
        parts.push(year.to_string());
    }
    if !entry.doi.trim().is_empty() {
        parts.push(format!("doi {}", entry.doi.trim()));
    }
    parts.join(" · ")
}

/// 把 core 返回的 `thebibliography` 合进源码：旧的 References 区块先整块删掉再重建。
///
/// `latex` 不是完整环境时返回 `None`，避免把半截文本写进源码。
fn merge_bibliography(source: &str, latex: &str) -> Option<String> {
    let latex = latex.trim();
    if !latex.starts_with("\\begin{thebibliography}") || !latex.ends_with("\\end{thebibliography}")
    {
        return None;
    }
    let block = format!("{REFERENCES_HEADER}\n{latex}");
    Some(insert_references(&strip_references(source), &block))
}

/// 孤立标记提示：正文里有、引用账本里没有的 `[P<n>]` 需要补引用或手工删。
fn orphan_hint(markers: &[String]) -> Option<String> {
    if markers.is_empty() {
        return None;
    }
    let shown: Vec<&str> = markers.iter().take(8).map(|item| item.as_str()).collect();
    let tail = if markers.len() > shown.len() { " 等" } else { "" };
    Some(format!(
        "正文有 {} 个标记不在引用账本里：{}{}；请在「结构化引用」里补引用，或手工删掉这些标记。",
        markers.len(),
        shown.join("、"),
        tail
    ))
}

/// 缺题名提示：core 用 paperId 占位，提醒用户去文献库补元数据。
fn bibliography_missing_hint(missing: &[String]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let shown: Vec<&str> = missing.iter().take(6).map(|item| item.as_str()).collect();
    let tail = if missing.len() > shown.len() { " 等" } else { "" };
    Some(format!(
        "其中 {} 篇缺题名，core 用 paperId 占位：{}{}；补齐文献元数据后重新生成即可。",
        missing.len(),
        shown.join("、"),
        tail
    ))
}

/// 重新编号的一句话总结；孤立标记单独提示，不让「0 处」看起来像成功。
fn renumber_summary(mapping: &[CitationRenumber], orphans: &[String]) -> String {
    let mut text = if mapping.is_empty() {
        "正文里的标记已经连续，不需要重新编号。".to_string()
    } else {
        let pairs: Vec<String> = mapping
            .iter()
            .take(8)
            .map(|item| format!("[P{}]→[P{}]", item.from_marker, item.to))
            .collect();
        let tail = if mapping.len() > pairs.len() { "…" } else { "" };
        format!(
            "已重新编号 {} 处：{}{tail}。",
            mapping.len(),
            pairs.join("、")
        )
    };
    if let Some(hint) = orphan_hint(orphans) {
        text.push(' ');
        text.push_str(&hint);
    }
    text
}

fn bibliography_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => "当前 native core 还没有 drafts.bibliography / \
             drafts.renumberCitations（需要 sciark-core 0.11.0），参考文献页签暂时只显示本地提示。"
            .to_string(),
        Some("not_found") => format!("找不到这份草稿，参考文献没有生成：{}", error.user_message()),
        Some("unavailable") => format!(
            "native core 暂时不可用，参考文献没有生成：{}",
            error.user_message()
        ),
        _ if error.is_storage_error() => format!(
            "core 读写存储失败，参考文献没有生成：{}",
            error.user_message()
        ),
        _ => format!("生成参考文献失败：{}", error.user_message()),
    }
}

fn char_to_byte(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn byte_to_char(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

// ---- M3.3 结构化引用（drafts.citations / drafts.saveCitation / drafts.deleteCitation）----
//
// 分工与 Android 客户端一致：core 生成默认 `[P<n>]`、裁剪 200 字符、校验 paperId；
// GTK 先把节点写进 core，成功后把 core 认可的 marker 插进正文，因此保存失败不会
// 在源码里留下没有节点的半截标记。

/// 契约：marker / key / prefix / suffix / locator 两端 trim 后按字符截断到 200。
fn clamp_citation_text(value: &str) -> String {
    value.trim().chars().take(MAX_CITATION_TEXT).collect()
}

/// 解析 `[P12]` 里的序号；其它形状（含空 marker、`[p1]`）都返回 `None`。
fn citation_marker_number(marker: &str) -> Option<u32> {
    let digits = marker.trim().strip_prefix("[P")?.strip_suffix(']')?;
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// 契约的默认标记：文献在 `papers.list` 里的 1 基序号 → `[P<n>]`。
///
/// 文献不在列表里时返回空串而不是瞎编号：core 会用 `CORE_NOT_FOUND` 拒绝这种
/// `paperId`，界面据此提示刷新文献库，不会把 `[P?]` 之类假标记写进正文。
fn default_citation_marker(papers: &[StoredPaper], paper_id: &str) -> String {
    papers
        .iter()
        .position(|paper| paper.id == paper_id)
        .map(|index| format!("[P{}]", index + 1))
        .unwrap_or_default()
}

/// 列表行文案：`[P1] · p. 12`；没有 marker 时显示 `[P?]` 而不是空白。
fn citation_label(node: &CitationNode) -> String {
    let marker = node.marker.trim();
    let marker = if marker.is_empty() { "[P?]" } else { marker };
    let locator = node.locator.trim();
    if locator.is_empty() {
        marker.to_string()
    } else {
        format!("{marker} · {locator}")
    }
}

/// 按标记序号升序排列，没有序号的排最后；同序号按 `createdAt` 保持时间顺序。
/// `slice::sort_by` 是稳定排序，等键时 core 返回的顺序不会被搅乱。
fn sort_citations(nodes: &mut [CitationNode]) {
    nodes.sort_by(|left, right| {
        let left_number = citation_marker_number(&left.marker).unwrap_or(u32::MAX);
        let right_number = citation_marker_number(&right.marker).unwrap_or(u32::MAX);
        left_number
            .cmp(&right_number)
            .then_with(|| left.created_at.cmp(&right.created_at))
    });
}

/// 去重后的标记（忽略空白 marker），保持列表顺序。
fn distinct_citation_markers(nodes: &[CitationNode]) -> Vec<String> {
    let mut markers: Vec<String> = Vec::new();
    for node in nodes {
        let marker = node.marker.trim();
        if !marker.is_empty() && !markers.iter().any(|seen| seen == marker) {
            markers.push(marker.to_string());
        }
    }
    markers
}

/// 正文里找不到的标记：用于「标记被删了」的明确提示，而不是静默。
fn missing_citation_markers(source: &str, nodes: &[CitationNode]) -> Vec<String> {
    distinct_citation_markers(nodes)
        .into_iter()
        .filter(|marker| !source.contains(marker.as_str()))
        .collect()
}

/// 正文里出现的 `[P<n>]` 标记，按出现顺序去重（不做正则，避免多一个依赖）。
fn citation_markers_in_source(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut markers: Vec<String> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '[' && chars.get(index + 1) == Some(&'P') {
            let mut end = index + 2;
            while chars.get(end).is_some_and(|ch| ch.is_ascii_digit()) {
                end += 1;
            }
            if end > index + 2 && chars.get(end) == Some(&']') {
                let marker: String = chars[index..=end].iter().collect();
                if !markers.contains(&marker) {
                    markers.push(marker);
                }
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    markers
}

/// 正文里有、但 core 里没有对应节点的标记：删掉节点后最容易出现。
fn orphan_citation_markers(source: &str, nodes: &[CitationNode]) -> Vec<String> {
    let known = distinct_citation_markers(nodes);
    citation_markers_in_source(source)
        .into_iter()
        .filter(|marker| !known.iter().any(|seen| seen == marker))
        .collect()
}

/// 引用区的一句话状态：空列表 / 标记齐全 / 有标记缺失 / 有孤儿标记。
fn citation_status_text(source: &str, nodes: &[CitationNode]) -> String {
    let orphans = orphan_citation_markers(source, nodes);
    if nodes.is_empty() {
        if orphans.is_empty() {
            return "尚未插入结构化引用：在上方选一篇已入库文献，点「插入引用」把 [P<n>] 写进源码。"
                .to_string();
        }
        return format!(
            "引用列表为空，但正文里还有 {} 个没有节点的标记：{}。删节点不会改源码，重新插入才会在 core 里补回记录。",
            orphans.len(),
            orphans.join("、")
        );
    }
    let markers = distinct_citation_markers(nodes);
    let missing = missing_citation_markers(source, nodes);
    if missing.is_empty() {
        let mut text = format!(
            "已插入 {} 条结构化引用，正文里能找到全部 {} 个标记。",
            nodes.len(),
            markers.len()
        );
        if !orphans.is_empty() {
            text.push_str(&format!(
                "另有 {} 个标记不在引用列表里：{}。",
                orphans.len(),
                orphans.join("、")
            ));
        }
        text
    } else {
        format!(
            "已插入 {} 条结构化引用，但正文里找不到 {} 个标记：{}。点「插入引用」可补回，或手工把标记写进源码。",
            nodes.len(),
            missing.len(),
            missing.join("、")
        )
    }
}

/// 一次标记插入的结果；纯数据，方便离线单测。
#[derive(Debug, Clone, PartialEq, Eq)]
struct CitationInsertion {
    text: String,
    /// 插入后光标应落的字符偏移（TextBuffer 用字符计数，CJK 安全）。
    cursor: usize,
}

/// 把标记插到正文光标处：前一字符不是空白时补一个空格，光标落在标记之后。
///
/// 空标记返回 `None`（不伪造标记），光标越界时夹到正文长度。
fn insert_citation_marker(source: &str, cursor: usize, marker: &str) -> Option<CitationInsertion> {
    let token = clamp_citation_text(marker);
    if token.is_empty() {
        return None;
    }
    let chars: Vec<char> = source.chars().collect();
    let at = cursor.min(chars.len());
    let mut text: String = chars[..at].iter().copied().collect();
    if at > 0 && !chars[at - 1].is_whitespace() {
        text.push(' ');
    }
    text.push_str(&token);
    let cursor = text.chars().count();
    text.extend(chars[at..].iter().copied());
    Some(CitationInsertion { text, cursor })
}

/// 用 core 返回的列表替换本地列表并重新排序；返回条数是否变化。
fn replace_citations(current: &mut Vec<CitationNode>, next: Vec<CitationNode>) -> bool {
    let changed = current.len() != next.len();
    *current = next;
    sort_citations(current);
    changed
}

/// 结构化引用的错误文案：不同 code 给出不同下一步，而不是统一的「失败」。
fn citation_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => {
            "当前 native core 还没有 drafts.citations（需要 sciark-core 0.10.0）：\
             结构化引用暂不可用，草稿编辑与 LaTeX 编译不受影响。"
                .to_string()
        }
        Some("unavailable") => format!(
            "{} —— 样例后端不伪造引用，去掉 --fixture 用 native core。",
            error.user_message()
        ),
        Some("not_found") => {
            "草稿或文献不存在：文献可能已被删除，到「文献雷达」确认后再插入。".to_string()
        }
        Some("invalid_params") => format!("core 拒绝了引用请求：{}", error.user_message()),
        _ if error.is_storage_error() => format!(
            "读写结构化引用失败（存储不可用）：{} 请重新启动并在存储恢复窗口选择可写目录。",
            error.user_message()
        ),
        _ => format!("读写结构化引用失败：{}", error.user_message()),
    }
}

fn citation_draft_id(page: &Rc<Page>) -> Option<String> {
    page.model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone())
        .filter(|id| !id.trim().is_empty())
}

/// 文献行的索引来自 widget name `citation-paper-<i>`，不依赖 ListBox 的可见顺序。
fn citation_paper_index(row: &gtk::ListBoxRow) -> Option<usize> {
    row.widget_name()
        .strip_prefix("citation-paper-")?
        .parse()
        .ok()
}

/// 切到结构化引用页：读文献库 + 读当前草稿的引用节点。
fn refresh_citation_panel(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    refresh_citation_papers(page);
    refresh_citations(page);
}

fn refresh_citation_papers(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    match page
        .state
        .client
        .list_papers(&page.project_id, CITATION_PAPER_LIMIT, 0)
    {
        Ok(list) => {
            page.model.borrow_mut().papers = list.papers;
            render_citation_papers(page);
        }
        Err(error) => {
            // 文献库读不到时清空选择列表，但保留已读到的引用列表继续展示。
            page.model.borrow_mut().papers.clear();
            render_citation_papers(page);
            page.citation_status.set_text(&format!(
                "读取文献库失败：{}",
                error.user_message()
            ));
        }
    }
}

fn render_citation_papers(page: &Rc<Page>) {
    let papers = page.model.borrow().papers.clone();
    clear_list(&page.citation_paper_list);
    for (index, paper) in papers.iter().enumerate() {
        let marker = format!("[P{}]", index + 1);
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&format!("citation-paper-{index}"));
        row.set_activatable(true);
        let layout = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        layout.set_margin_top(6);
        layout.set_margin_bottom(6);
        layout.set_margin_start(8);
        layout.set_margin_end(8);
        let marker_label = gtk::Label::new(Some(&marker));
        marker_label.add_css_class("writing-version-label");
        marker_label.set_width_chars(6);
        layout.append(&marker_label);
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        let title = gtk::Label::new(Some(&short_title(&paper.title)));
        title.add_css_class("writing-version-label");
        title.set_xalign(0.0);
        title.set_ellipsize(pango::EllipsizeMode::End);
        text.append(&title);
        let meta = gtk::Label::new(Some(&paper_meta(paper)));
        meta.add_css_class("faint");
        meta.set_xalign(0.0);
        meta.set_ellipsize(pango::EllipsizeMode::End);
        text.append(&meta);
        layout.append(&text);
        row.set_child(Some(&layout));
        page.citation_paper_list.append(&row);
    }
}

fn refresh_citations(page: &Rc<Page>) {
    if !page.model.borrow().available {
        return;
    }
    let Some(draft_id) = citation_draft_id(page) else {
        return;
    };
    match page.state.client.draft_citations(&page.project_id, &draft_id) {
        Ok(mut nodes) => {
            sort_citations(&mut nodes);
            page.model.borrow_mut().citations = nodes;
            render_citations(page);
            update_citation_status(page);
            page.citation_error.set_visible(false);
        }
        Err(error) => {
            // 读不到就清空，避免把上一稿的引用继续挂在界面上。
            page.model.borrow_mut().citations.clear();
            render_citations(page);
            let message = citation_error_text(&error);
            page.citation_error.set_text(&message);
            page.citation_error.set_visible(true);
            page.citation_status
                .set_text("结构化引用不可用；草稿编辑与编译不受影响。");
        }
    }
}

fn render_citations(page: &Rc<Page>) {
    let nodes = page.model.borrow().citations.clone();
    let papers_empty = page.model.borrow().papers.is_empty();
    clear_list(&page.citation_list);
    page.citation_count.set_text(&format!("{} 条", nodes.len()));
    page.citation_empty.set_visible(nodes.is_empty());
    page.citation_empty.set_text(if papers_empty {
        "文献库为空：先到「文献雷达」检索并导入，再回到这里插入结构化引用。"
    } else {
        "还没有结构化引用。在上方选一篇文献，填好定位符后点「插入引用」。"
    });
    for (index, node) in nodes.iter().enumerate() {
        page.citation_list.append(&citation_row(page, index, node));
    }
}

/// 切到引用页后按需生成参考文献：读 core 的条目表并渲染成可读列表。
fn present_bibliography(page: &Rc<Page>) {
    if !page.model.borrow().available
        || page.model.borrow().busy
        || page.model.borrow().draft.is_none()
    {
        return;
    }
    let Some(draft_id) = citation_draft_id(page) else {
        return;
    };
    page.bibliography_error.set_visible(false);
    page.bibliography_status.set_text("正在按正文首次引用顺序生成参考文献…");
    match page
        .state
        .client
        .draft_bibliography(&page.project_id, &draft_id)
    {
        Ok(bibliography) => {
            let merged = merge_bibliography_entries(&bibliography.entries);
            let latex_ready = !bibliography.latex.trim().is_empty();
            {
                let mut model = page.model.borrow_mut();
                model.bibliography = Some(Bibliography {
                    entries: merged.clone(),
                    latex: bibliography.latex.clone(),
                    plain_text: bibliography.plain_text.clone(),
                    missing_papers: bibliography.missing_papers.clone(),
                });
            }
            render_bibliography(page);
            page.bibliography_append.set_sensitive(latex_ready);
            let source = buffer_text(&page.latex_view.buffer());
            let nodes = page.model.borrow().citations.clone();
            let orphans = orphan_citation_markers(&source, &nodes);
            let mut status = if merged.is_empty() {
                "没有生成条目：正文里还没有 [P<n>] 标记，或账本里的论文都已不在文献库。"
                    .to_string()
            } else {
                format!("已生成 {} 条参考文献。", merged.len())
            };
            if !latex_ready && !merged.is_empty() {
                status.push_str(" core 没有返回 thebibliography，暂时不能追加到源码。");
            }
            if let Some(hint) = bibliography_missing_hint(&bibliography.missing_papers) {
                status.push(' ');
                status.push_str(&hint);
            }
            if let Some(hint) = orphan_hint(&orphans) {
                status.push(' ');
                status.push_str(&hint);
            }
            page.bibliography_status.set_text(&status);
        }
        Err(error) => {
            let message = bibliography_error_text(&error);
            page.bibliography_error.set_text(&message);
            page.bibliography_error.set_visible(true);
            page.bibliography_status
                .set_text("参考文献没有生成；引用与正文编辑不受影响。");
        }
    }
}

fn render_bibliography(page: &Rc<Page>) {
    let entries = page
        .model
        .borrow()
        .bibliography
        .as_ref()
        .map(|bibliography| merge_bibliography_entries(&bibliography.entries))
        .unwrap_or_default();
    clear_list(&page.bibliography_list);
    page.bibliography_count
        .set_text(&format!("{} 条", entries.len()));
    page.bibliography_empty.set_visible(entries.is_empty());
    for (index, entry) in entries.iter().enumerate() {
        page.bibliography_list
            .append(&bibliography_row(index, entry));
    }
}

fn bibliography_row(index: usize, entry: &BibliographyEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("bibliography-row-{index}"));
    row.set_activatable(false);
    let layout = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    layout.set_margin_top(6);
    layout.set_margin_bottom(6);
    layout.set_margin_start(8);
    layout.set_margin_end(8);
    let number = gtk::Label::new(Some(&format!("[{}]", index + 1)));
    number.add_css_class("writing-version-label");
    number.set_width_chars(5);
    layout.append(&number);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let body = gtk::Label::new(Some(&bibliography_entry_line(index, entry)));
    body.add_css_class("writing-version-label");
    body.set_xalign(0.0);
    body.set_wrap(true);
    text.append(&body);
    let meta_text = bibliography_entry_meta(entry);
    if !meta_text.is_empty() {
        let meta = gtk::Label::new(Some(&meta_text));
        meta.add_css_class("faint");
        meta.set_xalign(0.0);
        meta.set_ellipsize(pango::EllipsizeMode::End);
        text.append(&meta);
    }
    layout.append(&text);
    row.set_child(Some(&layout));
    row
}

/// 把 core 生成的 thebibliography 写进源码：替换旧的 References 区块，交给用户保存。
fn append_bibliography(page: &Rc<Page>) {
    let latex = page
        .model
        .borrow()
        .bibliography
        .as_ref()
        .map(|bibliography| bibliography.latex.clone())
        .unwrap_or_default();
    if latex.trim().is_empty() {
        page.bibliography_error.set_text(
            "还没有可用的 thebibliography：先点「生成参考文献」，且正文里至少有一条引用。",
        );
        page.bibliography_error.set_visible(true);
        return;
    }
    let source = buffer_text(&page.latex_view.buffer());
    let Some(merged) = merge_bibliography(&source, &latex) else {
        page.bibliography_error.set_text(
            "core 返回的参考文献不是完整的 thebibliography 环境，没有写进源码。",
        );
        page.bibliography_error.set_visible(true);
        return;
    };
    page.bibliography_error.set_visible(false);
    if merged == source {
        page.bibliography_status
            .set_text("源码里的参考文献已经是最新的，没有改动。");
        return;
    }
    set_buffer(&page.latex_view, &merged);
    mark_dirty(page);
    page.bibliography_status.set_text(
        "参考文献已插入 LaTeX 源码（替换了旧的 References 区块），还没有保存；\
         保存后才会写进 core。",
    );
}

/// 重新编号会覆盖正文并立即保存，所以先弹确认对话框。
fn confirm_renumber(page: &Rc<Page>) {
    if !page.model.borrow().available
        || page.model.borrow().busy
        || page.model.borrow().draft.is_none()
    {
        return;
    }
    let dirty = page.model.borrow().dirty;
    let detail = if dirty {
        "正文有未保存修改：重新编号会用 core 返回的正文覆盖编辑器，并立即保存。"
    } else {
        "只改正文里的 [P<n>] 标记，不动引用账本；确认后写入编辑器并立即保存。"
    };
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message("按引用账本重新编号正文里的标记？")
        .detail(detail)
        .buttons(["取消", "重新编号"])
        .cancel_button(0)
        .default_button(0)
        .build();
    let page_for_dialog = page.clone();
    let parent = page.latex_view.root().and_downcast::<gtk::Window>();
    dialog.choose(
        parent.as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Ok(choice) = result {
                if choice == 1 {
                    renumber_now(&page_for_dialog);
                }
            }
        },
    );
}

fn renumber_now(page: &Rc<Page>) {
    let Some(draft_id) = citation_draft_id(page) else {
        return;
    };
    let source = buffer_text(&page.latex_view.buffer());
    if source.trim().is_empty() {
        page.bibliography_status
            .set_text("正文是空的，没有需要重新编号的标记。");
        return;
    }
    match page
        .state
        .client
        .renumber_citations(&page.project_id, &draft_id, &source)
    {
        Ok(result) => {
            page.bibliography_error.set_visible(false);
            let summary = renumber_summary(&result.mapping, &result.orphans);
            if result.changed {
                set_buffer(&page.latex_view, &result.text);
                mark_dirty(page);
                cancel_autosave(page);
                let saved = save_current(page);
                let suffix = if saved {
                    ""
                } else {
                    "（保存失败，改动仍在编辑器里，请点「保存」重试）"
                };
                page.bibliography_status
                    .set_text(&format!("{summary}{suffix}"));
                page.citation_status.set_text(&summary);
            } else {
                page.bibliography_status.set_text(&summary);
                page.citation_status.set_text(&summary);
            }
        }
        Err(error) => {
            let message = bibliography_error_text(&error);
            page.bibliography_error.set_text(&message);
            page.bibliography_error.set_visible(true);
            page.bibliography_status
                .set_text("重新编号没有执行，正文与引用账本都没有改动。");
        }
    }
}

/// 换草稿时清掉上一稿的参考文献，等用户在引用页重新生成。
fn reset_bibliography(page: &Rc<Page>) {
    page.model.borrow_mut().bibliography = None;
    clear_list(&page.bibliography_list);
    page.bibliography_count.set_text("—");
    page.bibliography_empty.set_visible(false);
    page.bibliography_error.set_visible(false);
    page.bibliography_status.set_text("尚未生成参考文献。");
    page.bibliography_append.set_sensitive(false);
}

fn citation_row(page: &Rc<Page>, index: usize, node: &CitationNode) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("citation-row-{index}"));
    row.set_activatable(false);
    let layout = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    layout.set_margin_top(6);
    layout.set_margin_bottom(6);
    layout.set_margin_start(8);
    layout.set_margin_end(8);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let title = gtk::Label::new(Some(&citation_paper_title(page, &node.paper_id)));
    title.add_css_class("writing-version-label");
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&title);
    let mut meta_parts = vec![citation_label(node)];
    let key = node.key.trim();
    if !key.is_empty() {
        meta_parts.push(format!("key {key}"));
    }
    if !node.created_at.trim().is_empty() {
        meta_parts.push(format::timestamp_label(&node.created_at));
    }
    let meta = gtk::Label::new(Some(&meta_parts.join(" · ")));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&meta);
    layout.append(&text);
    let delete = gtk::Button::with_label("删除");
    delete.add_css_class("quiet");
    delete.set_widget_name(&format!("citation-delete-{index}"));
    delete.set_tooltip_text(Some(
        "只删 drafts.citations 里的节点；正文里的 [P<n>] 标记需要手工删。",
    ));
    let id = node.id.clone();
    {
        let page = page.clone();
        delete.connect_clicked(move |_| delete_citation_node(&page, &id));
    }
    layout.append(&delete);
    row.set_child(Some(&layout));
    row
}

/// 列表里的文献标题：文献库还没加载到这篇时明确说「不在列表」，不猜标题。
fn citation_paper_title(page: &Rc<Page>, paper_id: &str) -> String {
    let papers = page.model.borrow().papers.clone();
    if let Some(paper) = papers.iter().find(|paper| paper.id == paper_id) {
        return short_title(&paper.title);
    }
    let short: String = paper_id.chars().take(8).collect();
    if short.is_empty() {
        "（未知文献）".to_string()
    } else {
        format!("（文献不在列表：{short}…）")
    }
}

fn selected_citation_paper(page: &Rc<Page>) -> Option<StoredPaper> {
    let row = page.citation_paper_list.selected_row()?;
    let index = citation_paper_index(&row)?;
    page.model.borrow().papers.get(index).cloned()
}

fn insert_citation(page: &Rc<Page>) {
    page.citation_error.set_visible(false);
    if !page.model.borrow().available {
        return;
    }
    let Some(draft_id) = citation_draft_id(page) else {
        page.citation_status.set_text("当前没有草稿：先新建或打开一篇草稿。");
        return;
    };
    let Some(paper) = selected_citation_paper(page) else {
        page.citation_status
            .set_text("先在上面的文献列表里选一篇已入库文献。");
        return;
    };
    let marker = default_citation_marker(&page.model.borrow().papers, &paper.id);
    if marker.is_empty() {
        page.citation_status.set_text(
            "这篇文献不在当前 papers.list 里，core 会拒绝该 paperId；点「刷新」重读文献库。",
        );
        return;
    }
    // 先记下插入点：core 保存成功后才改正文，避免源码出现没有节点的标记。
    let buffer = page.latex_view.buffer();
    let source = buffer_text(&buffer);
    let cursor = buffer.cursor_position().max(0) as usize;
    if insert_citation_marker(&source, cursor, &marker).is_none() {
        page.citation_status.set_text("标记为空，未插入。");
        return;
    }

    let mut node = CitationNode::for_paper(&paper.id, &marker);
    node.prefix = clamp_citation_text(&page.citation_prefix.text());
    node.locator = clamp_citation_text(&page.citation_locator.text());

    page.citation_insert.set_sensitive(false);
    let result = page
        .state
        .client
        .save_citation(&page.project_id, &draft_id, &node);
    page.citation_insert.set_sensitive(true);

    match result {
        Ok(saved) => {
            // core 可能改写 marker（默认值 / 裁剪），插入时以返回值再说一遍。
            let returned = saved.citation.marker.trim();
            let marker = if returned.is_empty() {
                marker
            } else {
                returned.to_string()
            };
            if let Some(edit) = insert_citation_marker(&source, cursor, &marker) {
                if edit.text != source {
                    buffer.set_text(&edit.text);
                }
                let mut iter = buffer.iter_at_offset(edit.cursor.min(i32::MAX as usize) as i32);
                buffer.place_cursor(&iter);
                page.latex_view
                    .scroll_to_iter(&mut iter, 0.0, false, 0.0, 0.0);
                page.latex_view.grab_focus();
            }
            replace_citations(&mut page.model.borrow_mut().citations, saved.citations);
            render_citations(page);
            update_citation_status_with(page, Some(&format!("本次插入 {marker}。")));
            page.citation_prefix.set_text("");
            page.citation_locator.set_text("");
            set_status(
                page,
                &format!(
                    "已插入 {marker}：《{}》并写入 drafts.citations",
                    short_title(&paper.title)
                ),
                Some("writing-status-dirty"),
            );
        }
        Err(error) => {
            let message = citation_error_text(&error);
            page.citation_error.set_text(&message);
            page.citation_error.set_visible(true);
            page.citation_status.set_text("引用未写入 core，正文没有改动。");
            set_status(page, "结构化引用保存失败", Some("writing-status-error"));
        }
    }
}

fn delete_citation_node(page: &Rc<Page>, id: &str) {
    if !page.model.borrow().available || id.trim().is_empty() {
        return;
    }
    let Some(draft_id) = citation_draft_id(page) else {
        return;
    };
    page.citation_error.set_visible(false);
    match page
        .state
        .client
        .delete_citation(&page.project_id, &draft_id, id)
    {
        Ok(result) => {
            let note = if result.deleted {
                "本次删除已写入 core；正文里的标记需要手工删。"
            } else {
                "这条引用本来就不在 core 里，已按 core 返回的列表刷新。"
            };
            replace_citations(&mut page.model.borrow_mut().citations, result.citations);
            render_citations(page);
            update_citation_status_with(page, Some(note));
            set_status(page, "已删除一条结构化引用", Some("writing-status-saved"));
        }
        Err(error) => {
            let message = citation_error_text(&error);
            page.citation_error.set_text(&message);
            page.citation_error.set_visible(true);
            page.citation_status.set_text("删除失败，列表保持不变。");
        }
    }
}

fn update_citation_status(page: &Rc<Page>) {
    update_citation_status_with(page, None);
}

fn update_citation_status_with(page: &Rc<Page>, note: Option<&str>) {
    let source = buffer_text(&page.latex_view.buffer());
    let nodes = page.model.borrow().citations.clone();
    let mut text = citation_status_text(&source, &nodes);
    if let Some(note) = note.filter(|note| !note.trim().is_empty()) {
        text.push(' ');
        text.push_str(note);
    }
    page.citation_status.set_text(&text);
}

fn refresh_summaries(page: &Rc<Page>) -> Result<(), CoreError> {
    let list = page.state.client.list_drafts(&page.project_id)?;
    page.model.borrow_mut().summaries = list.drafts;
    render_summaries(page);
    Ok(())
}

fn render_summaries(page: &Rc<Page>) {
    let (summaries, current_id) = {
        let model = page.model.borrow();
        (
            model.summaries.clone(),
            model.draft.as_ref().map(|draft| draft.id.clone()),
        )
    };
    page.draft_count.set_text(&format!("{} 份", summaries.len()));
    clear_list(&page.draft_list);
    for summary in &summaries {
        let row = draft_row(
            page,
            summary,
            current_id.as_deref() == Some(summary.id.as_str()),
        );
        page.draft_list.append(&row);
    }
}

fn draft_row(page: &Rc<Page>, summary: &DraftSummary, current: bool) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("writing-draft-row");
    if current {
        row.add_css_class("writing-draft-current");
    }
    row.set_widget_name(&format!("draft-{}", summary.id));

    let button = gtk::Button::new();
    button.add_css_class("writing-draft-open");
    button.set_widget_name(&format!("draft-open-{}", summary.id));
    button.set_halign(gtk::Align::Fill);
    button.set_tooltip_text(Some(&format!(
        "{} · 最近保存 {}",
        short_title(&summary.title),
        format::timestamp_label(&summary.updated_at)
    )));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_margin_top(7);
    content.set_margin_bottom(7);
    content.set_margin_start(8);
    content.set_margin_end(8);

    let title = gtk::Label::new(Some(&short_title(&summary.title)));
    title.add_css_class("writing-draft-title");
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);
    content.append(&title);

    let meta = gtk::Label::new(Some(&format!(
        "{} 字 · {} 节 · {}",
        summary.word_count,
        summary.section_count,
        format::updated_label(&summary.updated_at)
    )));
    meta.add_css_class("writing-draft-meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(pango::EllipsizeMode::End);
    content.append(&meta);

    button.set_child(Some(&content));
    row.set_child(Some(&button));

    {
        let page = page.clone();
        let id = summary.id.clone();
        button.connect_clicked(move |_| {
            switch_draft(&page, &id);
        });
    }
    row
}

fn switch_draft(page: &Rc<Page>, id: &str) {
    if page.model.borrow().draft.as_ref().map(|draft| draft.id.as_str()) == Some(id) {
        return;
    }
    if page.model.borrow().dirty && !save_current(page) {
        return;
    }
    load_draft_by_id(page, id);
}

fn render_sections(page: &Rc<Page>) {
    let (sections, selected) = {
        let model = page.model.borrow();
        (
            model
                .draft
                .as_ref()
                .map(|draft| draft.sections.clone())
                .unwrap_or_default(),
            model.selected_section,
        )
    };
    page.section_count.set_text(&format!("{} 节", sections.len()));
    clear_list(&page.section_list);
    page.syncing.set(true);
    for (index, section) in sections.iter().enumerate() {
        page.section_list.append(&section_row(index, section));
    }
    if let Some(index) = selected {
        if let Some(row) = page.section_list.row_at_index(index as i32) {
            page.section_list.select_row(Some(&row));
        }
    }
    page.syncing.set(false);
}

fn section_row(index: usize, section: &DraftSection) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("writing-section-row");
    row.set_widget_name(&format!("section-{index}"));

    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.set_margin_top(5);
    line.set_margin_bottom(5);
    line.set_margin_start(6);
    line.set_margin_end(6);

    let number = gtk::Label::new(Some(&format!("{:02}", index + 1)));
    number.add_css_class("writing-section-index");
    number.set_valign(gtk::Align::Start);
    line.append(&number);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let title = gtk::Label::new(Some(if section.title.trim().is_empty() {
        "未命名章节"
    } else {
        section.title.trim()
    }));
    title.add_css_class("writing-section-title");
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);
    title.set_widget_name(&format!("section-label-{index}"));
    text.append(&title);

    let key = gtk::Label::new(Some(if section.key.trim().is_empty() {
        "（无 key）"
    } else {
        section.key.trim()
    }));
    key.add_css_class("writing-section-key");
    key.set_xalign(0.0);
    key.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&key);
    line.append(&text);

    if let Some(count) = section.word_count {
        let words = gtk::Label::new(Some(&format!("{count} 字")));
        words.add_css_class("writing-section-words");
        words.set_valign(gtk::Align::Center);
        line.append(&words);
    }

    row.set_child(Some(&line));
    row
}

fn load_section_editor(page: &Rc<Page>, index: usize, switch_tab: bool) {
    let section = {
        let model = page.model.borrow();
        model
            .draft
            .as_ref()
            .and_then(|draft| draft.sections.get(index))
            .cloned()
    };
    let Some(section) = section else {
        clear_section_editor(page);
        return;
    };
    page.syncing.set(true);
    page.section_title.set_text(&section.title);
    set_buffer(&page.section_view, &section.content);
    page.syncing.set(false);
    if switch_tab {
        let _ = page.tabs.set_current_page(Some(1));
    }
}

fn clear_section_editor(page: &Rc<Page>) {
    page.syncing.set(true);
    page.section_title.set_text("");
    set_buffer(&page.section_view, "");
    page.syncing.set(false);
}

fn update_section_row_title(page: &Rc<Page>, index: usize, title: &str) {
    let Some(row) = page.section_list.row_at_index(index as i32) else {
        return;
    };
    let Some(label) = find_by_name(row.upcast_ref(), &format!("section-label-{index}"))
        .and_then(|widget| widget.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    label.set_text(if title.trim().is_empty() {
        "未命名章节"
    } else {
        title
    });
}

fn mark_dirty(page: &Rc<Page>) {
    // 恢复快照期间重新填充编辑器会触发 changed：此时既不该标脏，也不该排自动保存。
    if page.restoring.get() || page.model.borrow().draft.is_none() {
        return;
    }
    page.model.borrow_mut().dirty = true;
    set_status(page, "有未保存修改", Some("writing-status-dirty"));
    set_autosave_state(page, Autosave::Unsaved);
    update_wordcount(page);
    schedule_autosave(page);
}

fn update_wordcount(page: &Rc<Page>) {
    let (dirty, core_total, local) = {
        let model = page.model.borrow();
        let Some(draft) = model.draft.as_ref() else {
            return;
        };
        // DraftDocument 没有顶层 wordCount；core 会为每个 section 重算并返回，
        // 因此未修改时优先显示章节 wordCount 合计，而不是本地估算。
        let mut core_total = Some(0u64);
        for section in &draft.sections {
            match section.word_count {
                Some(count) => {
                    if let Some(total) = core_total.as_mut() {
                        *total += count;
                    }
                }
                None => {
                    core_total = None;
                    break;
                }
            }
        }
        (model.dirty, core_total, local_word_count(draft))
    };
    if dirty {
        page.wordcount
            .set_text(&format!("约 {local} 字 · 未保存（本地统计）"));
    } else if let Some(count) = core_total {
        page.wordcount
            .set_text(&format!("{count} 字 · core 统计（章节合计）"));
    } else {
        page.wordcount.set_text(&format!("约 {local} 字 · 本地统计"));
    }
}

fn set_status(page: &Rc<Page>, text: &str, css: Option<&str>) {
    page.status.set_text(text);
    // 重复添加同一个 class 是幂等的；状态 chip 的基础样式始终保留。
    page.status.add_css_class("chip");
    for class in ["writing-status-dirty", "writing-status-saved", "writing-status-error"] {
        page.status.remove_css_class(class);
    }
    if let Some(css) = css {
        page.status.add_css_class(css);
    }
}

fn show_error(page: &Rc<Page>, message: &str) {
    page.error.set_text(message);
    page.error.set_visible(true);
}

fn hide_error(page: &Rc<Page>) {
    page.error.set_text("");
    page.error.set_visible(false);
}

fn show_unavailable(page: &Rc<Page>, error: &CoreError) {
    let message = error_text(error);
    show_error(page, &message);
    set_status(page, "写作舱暂不可用", Some("writing-status-error"));
    page.draft_count.set_text("—");
    page.section_count.set_text("—");
    page.wordcount.set_text("—");
    clear_list(&page.draft_list);
    clear_list(&page.section_list);
    {
        let mut model = page.model.borrow_mut();
        model.available = false;
        model.draft = None;
        model.summaries.clear();
        model.selected_section = None;
        model.citations.clear();
    }
    render_citations(page);
    page.citation_status.set_text("写作舱暂不可用，结构化引用同样不可用。");
    set_enabled(page, false);
}

fn error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => {
            "当前 native core 尚未实现 drafts.*（需要 sciark-core 0.4.0），写作舱暂不可用。"
                .to_string()
        }
        Some("unavailable") => error.user_message(),
        Some("not_found") => "草稿不存在或已被删除；请重新打开课题后再试。".to_string(),
        Some("invalid_params") => format!("core 拒绝了草稿请求：{}", error.user_message()),
        _ if error.is_storage_error() => format!(
            "读写草稿失败（存储不可用）：{}。请重新启动并在存储恢复窗口选择可写目录。",
            error.user_message()
        ),
        _ => format!("读写草稿失败：{}", error.user_message()),
    }
}

fn set_enabled(page: &Rc<Page>, enabled: bool) {
    page.title_entry.set_sensitive(enabled);
    page.new_button.set_sensitive(enabled);
    page.template_button.set_sensitive(enabled);
    page.cite_button.set_sensitive(enabled);
    page.save_button.set_sensitive(enabled);
    page.latex_view.set_sensitive(enabled);
    page.section_title.set_sensitive(enabled);
    page.section_view.set_sensitive(enabled);
    page.tabs.set_sensitive(enabled);
    page.draft_list.set_sensitive(enabled);
    page.section_list.set_sensitive(enabled);
    page.snapshot_label.set_sensitive(enabled);
    page.snapshot_button.set_sensitive(enabled);
    page.versions_refresh.set_sensitive(enabled);
    page.version_list.set_sensitive(enabled);
    page.citation_refresh.set_sensitive(enabled);
    page.citation_paper_list.set_sensitive(enabled);
    page.citation_locator.set_sensitive(enabled);
    page.citation_prefix.set_sensitive(enabled);
    page.citation_insert.set_sensitive(enabled);
    page.citation_list.set_sensitive(enabled);
    page.bibliography_button.set_sensitive(enabled);
    page.renumber_button.set_sensitive(enabled);
    page.bibliography_list.set_sensitive(enabled);
    // 「追加到源码」还取决于是否已生成 thebibliography，不能让 set_enabled 把它打开。
    if !enabled {
        page.bibliography_append.set_sensitive(false);
    }
}

const TECTONIC_HINT: &str = "安装 Tectonic 后设置 SCIARK_TECTONIC 指向可执行文件（或加入 PATH）再重启应用；LaTeX 源码编辑与草稿保存不受影响。";

fn set_compile_status(page: &Rc<Page>, text: &str, css: Option<&str>) {
    page.compile_status.set_text(text);
    page.compile_status.set_tooltip_text(Some(text));
    page.compile_status.add_css_class("chip");
    for class in [
        "writing-status-dirty",
        "writing-status-saved",
        "writing-status-error",
    ] {
        page.compile_status.remove_css_class(class);
    }
    if let Some(css) = css {
        page.compile_status.add_css_class(css);
    }
}

/// 查询 `latex.status`；只在引擎可用时启用「编译 PDF」，原因原样展示。
fn refresh_engine_status(page: &Rc<Page>) {
    if page.compile_busy.get() {
        return;
    }
    match page.state.client.latex_status() {
        Ok(status) if status.available => {
            page.engine_available.set(true);
            page.compile_button.set_sensitive(true);
            page.engine_reason.set_visible(false);
            let engine = status.engine.as_deref().unwrap_or("tectonic");
            set_compile_status(
                page,
                &format!("排版引擎可用 · {engine}"),
                Some("writing-status-saved"),
            );
            let mut tip = format!("引擎：{engine}");
            if let Some(binary) = status.binary.as_deref().filter(|path| !path.trim().is_empty()) {
                tip.push_str(&format!(" · 可执行文件：{binary}"));
            }
            if let Some(cache) = status.cache_dir.as_deref().filter(|path| !path.trim().is_empty()) {
                tip.push_str(&format!(" · 缓存目录：{cache}"));
            }
            page.compile_button.set_tooltip_text(Some(&tip));
        }
        Ok(status) => {
            page.engine_available.set(false);
            page.compile_button.set_sensitive(false);
            set_compile_status(page, "排版引擎不可用", Some("writing-status-dirty"));
            let reason = status
                .reason
                .as_deref()
                .filter(|reason| !reason.trim().is_empty())
                .unwrap_or("core 未找到可执行的 Tectonic。");
            page.engine_reason
                .set_text(&format!("原因：{reason}\n{TECTONIC_HINT}"));
            page.engine_reason.set_visible(true);
        }
        Err(error) => {
            page.engine_available.set(false);
            page.compile_button.set_sensitive(false);
            set_compile_status(page, "排版服务不可用", Some("writing-status-error"));
            page.engine_reason
                .set_text(&format!("{}\n{TECTONIC_HINT}", error_text_latex(&error)));
            page.engine_reason.set_visible(true);
        }
    }
}

fn compile_current(page: &Rc<Page>) {
    if page.compile_busy.get() {
        return;
    }
    if !page.engine_available.get() {
        refresh_engine_status(page);
        return;
    }
    let source = buffer_text(&page.latex_view.buffer());
    if source.trim().is_empty() {
        show_compile_error(
            page,
            "LaTeX 源码为空，无法编译；请先在「LaTeX 源码（主）」页填写内容。",
        );
        set_compile_status(page, "未编译 · 源码为空", Some("writing-status-error"));
        return;
    }

    let document_id = page
        .model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone());
    page.compile_busy.set(true);
    page.compile_button.set_sensitive(false);
    page.compile_button.set_label("编译中…");
    hide_compile_error(page);
    page.compile_errors.set_visible(false);
    page.log_expander.set_expanded(false);
    set_compile_status(
        page,
        "正在编译 PDF…（Tectonic 最长 75 秒）",
        Some("writing-status-dirty"),
    );
    page.log_view
        .buffer()
        .set_text("正在调用 core 的 latex.compile…");

    let state = page.state.clone();
    let page = page.clone();
    super::compile_latex(&state, source, document_id, move |result| {
        on_compile_done(&page, result);
    });
}

fn on_compile_done(page: &Rc<Page>, result: Result<LatexCompileResult, CoreError>) {
    page.compile_busy.set(false);
    page.compile_button.set_label("编译 PDF");
    page.compile_button.set_sensitive(page.engine_available.get());

    let output = match result {
        Ok(output) => output,
        Err(error) => {
            handle_compile_error(page, &error);
            return;
        }
    };

    let log = if output.log.trim().is_empty() {
        "（Tectonic 没有返回日志）".to_string()
    } else {
        output.log.clone()
    };
    page.log_view.buffer().set_text(&log);
    render_compile_errors(page, &output.errors);

    if !output.compiled {
        let kept = page.last_pdf.borrow().is_some();
        let status = if kept {
            "编译失败 · 已保留上次成功 PDF"
        } else {
            "编译失败 · 请查看编译器日志"
        };
        set_compile_status(page, status, Some("writing-status-error"));
        show_compile_error(
            page,
            "Tectonic 未能生成 PDF。请查看下方错误行与编译日志；草稿内容和上次成功预览均未改变。",
        );
        page.log_expander.set_expanded(true);
        return;
    }

    page.engine_available.set(true);
    page.compile_button.set_sensitive(true);
    let Some(encoded) = output
        .pdf_base64
        .as_deref()
        .filter(|encoded| !encoded.trim().is_empty())
    else {
        set_compile_status(page, "编译失败 · core 未返回 PDF", Some("writing-status-error"));
        show_compile_error(
            page,
            "core 报告 compiled=true，但没有返回 pdfBase64；无法生成预览文件。",
        );
        return;
    };
    let bytes = match decode_base64(encoded) {
        Ok(bytes) => bytes,
        Err(message) => {
            set_compile_status(page, "编译失败 · PDF 数据无效", Some("writing-status-error"));
            show_compile_error(page, &message);
            return;
        }
    };
    if !bytes.starts_with(b"%PDF") {
        set_compile_status(page, "编译失败 · PDF 数据无效", Some("writing-status-error"));
        show_compile_error(page, "core 返回的数据不是 PDF（缺少 %PDF 文件头），已拒绝写出预览文件。");
        return;
    }
    write_preview(page, &bytes, output.duration_ms, output.engine.as_deref());
}

fn handle_compile_error(page: &Rc<Page>, error: &CoreError) {
    page.compile_button.set_sensitive(page.engine_available.get());
    if error.code() == Some("engine_unavailable") {
        page.engine_available.set(false);
        page.compile_button.set_sensitive(false);
    }
    let kept = page.last_pdf.borrow().is_some();
    let status = if kept {
        "编译失败 · 已保留上次成功 PDF"
    } else {
        "编译失败 · 请查看错误信息"
    };
    set_compile_status(page, status, Some("writing-status-error"));
    show_compile_error(page, &error_text_latex(error));
    page.log_view.buffer().set_text(&format!(
        "core 在返回 PDF 之前失败（{}），没有收到 Tectonic 日志。\n{}",
        error.code().unwrap_or("unknown"),
        error.user_message()
    ));
    page.log_expander.set_expanded(true);
}

fn render_compile_errors(page: &Rc<Page>, errors: &[LatexCompileError]) {
    if errors.is_empty() {
        page.compile_errors.set_text("");
        page.compile_errors.set_visible(false);
        return;
    }
    let mut lines = Vec::with_capacity(errors.len());
    for error in errors.iter().take(12) {
        let message: String = error.message.chars().take(500).collect();
        if let Some(line) = error.line {
            lines.push(format!("• 第 {line} 行：{message}"));
        } else {
            lines.push(format!("• 编译器：{message}"));
        }
    }
    page.compile_errors.set_text(&lines.join("\n"));
    page.compile_errors.set_visible(true);
}

fn write_preview(
    page: &Rc<Page>,
    bytes: &[u8],
    duration_ms: Option<u64>,
    engine: Option<&str>,
) -> bool {
    let path = preview_pdf_path(page);
    if let Err(error) = std::fs::write(&path, bytes) {
        set_compile_status(page, "编译成功 · 写入预览失败", Some("writing-status-error"));
        show_compile_error(
            page,
            &format!(
                "PDF 已生成（{} 字节），但写入临时文件失败：{error}。请检查临时目录权限后重试。",
                bytes.len()
            ),
        );
        return false;
    }
    *page.last_pdf.borrow_mut() = Some(path.clone());
    page.open_pdf_button.set_sensitive(true);
    page.pdf_path.set_text(&format!(
        "PDF：{} · {} 字节（外部预览，不在应用内渲染）",
        path.display(),
        bytes.len()
    ));
    hide_compile_error(page);
    let duration = duration_ms.map(|ms| format!(" · {ms} ms")).unwrap_or_default();
    let engine = engine.unwrap_or("tectonic");
    set_compile_status(
        page,
        &format!("已编译 · {engine}{duration} · 临时 PDF 已生成"),
        Some("writing-status-saved"),
    );
    page.log_expander.set_expanded(false);
    true
}

fn preview_pdf_path(page: &Rc<Page>) -> PathBuf {
    let id = page
        .model
        .borrow()
        .draft
        .as_ref()
        .map(|draft| draft.id.clone())
        .unwrap_or_else(|| "draft".to_string());
    let safe: String = id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    std::env::temp_dir().join(format!("sciark-preview-{}-{safe}.pdf", std::process::id()))
}

fn open_last_pdf(page: &Rc<Page>) {
    let Some(path) = page.last_pdf.borrow().clone() else {
        return;
    };
    if !path.is_file() {
        *page.last_pdf.borrow_mut() = None;
        page.open_pdf_button.set_sensitive(false);
        page.pdf_path.set_text("临时 PDF 已不存在；请重新编译。");
        show_compile_error(page, "临时 PDF 已被清理或删除，请重新点「编译 PDF」。");
        return;
    }
    let uri = match gtk::glib::filename_to_uri(&path, None) {
        Ok(uri) => uri,
        Err(error) => {
            show_compile_error(page, &format!("无法把临时 PDF 路径转换为 URI：{error}"));
            return;
        }
    };
    match gtk::gio::AppInfo::launch_default_for_uri(
        uri.as_str(),
        None::<&gtk::gio::AppLaunchContext>,
    ) {
        Ok(()) => set_compile_status(
            page,
            "已交给系统默认查看器 · 外部预览",
            Some("writing-status-saved"),
        ),
        Err(error) => show_compile_error(
            page,
            &format!(
                "系统默认查看器未能打开 PDF：{error}。可手动打开：{}",
                path.display()
            ),
        ),
    }
}

fn show_compile_error(page: &Rc<Page>, message: &str) {
    page.compile_error.set_text(message);
    page.compile_error.set_visible(true);
}

fn hide_compile_error(page: &Rc<Page>) {
    page.compile_error.set_text("");
    page.compile_error.set_visible(false);
}

fn error_text_latex(error: &CoreError) -> String {
    match error.code() {
        Some("engine_unavailable") => {
            let reason = error
                .detail()
                .and_then(|detail| {
                    detail
                        .get("data")
                        .and_then(|data| data.get("reason"))
                        .or_else(|| detail.get("reason"))
                })
                .and_then(|reason| reason.as_str())
                .unwrap_or("core 未找到可执行的 Tectonic。");
            format!("排版引擎不可用：{reason}")
        }
        Some("compile_timeout") => "编译超过 75 秒，core 已终止 Tectonic；草稿内容和上次成功生成的 PDF 均未受影响。".to_string(),
        Some("method_not_found") => "当前 native core 尚未实现 latex.status / latex.compile（M3.1 需要更新的 core）；编译预览暂不可用，草稿编辑与保存不受影响。".to_string(),
        Some("invalid_params") => format!("core 拒绝了编译请求：{}", error.user_message()),
        Some("storage_error") => format!(
            "排版服务读写临时文件失败：{}。请检查数据目录与临时目录权限。",
            error.user_message()
        ),
        _ => format!("编译失败：{}", error.user_message()),
    }
}

/// 标准 base64（core 使用带 padding 的标准字母表）；只用于解码 `pdfBase64`。
fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4 + 3);
    let mut accumulator: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'a'..=b'z' => (byte - b'a' + 26) as u32,
            b'0'..=b'9' => (byte - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err(format!("PDF 数据含非法 base64 字节 0x{byte:02x}，已拒绝写出预览。")),
        };
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((accumulator >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn blank_input() -> DraftSaveInput {
    DraftSaveInput {
        id: None,
        title: EMPTY_TITLE.to_string(),
        sections: BLANK_SECTIONS
            .iter()
            .map(|(key, title)| DraftSection::new(key, title, ""))
            .collect(),
        latex_source: String::new(),
        template_id: None,
    }
}

/// 本地字数兜底：CJK 字符逐字计数，拉丁/数字按连续词计数。
fn local_word_count(draft: &Draft) -> u64 {
    draft
        .sections
        .iter()
        .map(|section| count_words(&section.content))
        .sum()
}

fn count_words(text: &str) -> u64 {
    let mut count = 0u64;
    let mut in_word = false;
    for ch in text.chars() {
        if is_cjk(ch) {
            count += 1;
            in_word = false;
        } else if ch.is_alphanumeric() {
            if !in_word {
                count += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    count
}

fn is_cjk(ch: char) -> bool {
    // Keep in sync with `is_cjk` in core/sciark-core/src/drafts.rs so the
    // local dirty-state estimate matches the core's wordCount semantics.
    matches!(
        u32::from(ch),
        0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0xFF66..=0xFF9D
            | 0x1100..=0x11FF
            | 0x3130..=0x318F
            | 0xAC00..=0xD7AF
            | 0x20000..=0x2FA1F
    )
}

fn short_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        EMPTY_TITLE.to_string()
    } else {
        trimmed.to_string()
    }
}

fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}

fn set_buffer(view: &gtk::TextView, text: &str) {
    let buffer = view.buffer();
    if buffer_text(&buffer) != text {
        buffer.set_text(text);
    }
}

fn clear_list(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn find_by_name(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(current) = child {
        if let Some(found) = find_by_name(&current, name) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

fn hairline() -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.add_css_class("hairline");
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_label_is_the_agreed_m3_2_wording() {
        assert_eq!(MODE_TITLE, "LaTeX 源码模式，模板 / 自动保存 / 版本 / 引用 M3.2");
    }

    #[test]
    fn blank_draft_uses_contract_skeleton() {
        let input = blank_input();
        assert_eq!(input.title, "未命名草稿");
        assert!(input.id.is_none());
        assert!(input.latex_source.is_empty());
        assert_eq!(input.sections.len(), 3);
        assert_eq!(
            input
                .sections
                .iter()
                .map(|section| section.key.as_str())
                .collect::<Vec<_>>(),
            ["intro", "methods", "conclusion"]
        );
        assert!(input.sections.iter().all(|section| section.word_count.is_none()));
    }

    #[test]
    fn local_word_count_mixes_cjk_and_latin_words() {
        assert_eq!(count_words("数字转型 changes innovation 2024"), 7);
        assert_eq!(count_words("只有中文，四个字"), 7);
        // 与 core 的 is_cjk 保持同步：半角片假名、Hangul Jamo、扩展 B 汉字各算一字。
        assert_eq!(count_words("ｱｲｳ"), 3);
        assert_eq!(count_words("한"), 3);
        assert_eq!(count_words("𠀀"), 1);
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("  \n\t "), 0);
    }

    #[test]
    fn error_copy_is_honest_about_core_version() {
        let error = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "未知方法 drafts.list".into(),
            detail: serde_json::Value::Null,
        };
        let message = error_text(&error);
        assert!(message.contains("sciark-core 0.4.0"), "{message}");
        assert!(message.contains("暂不可用"), "{message}");
        // 不把失败包装成“已保存/已编译”。
        assert!(!message.contains("已保存"));
        assert!(!message.contains("已编译"));
    }

    #[test]
    fn storage_error_keeps_recovery_hint() {
        let error = CoreError::Rejected {
            code: "storage_error".into(),
            message: "数据库不可写".into(),
            detail: serde_json::Value::Null,
        };
        let message = error_text(&error);
        assert!(message.contains("存储不可用"), "{message}");
        assert!(message.contains("存储恢复"), "{message}");
    }

    #[test]
    fn base64_preview_decoder_accepts_pdf_and_rejects_garbage() {
        assert_eq!(decode_base64("JVBERi0=").unwrap(), b"%PDF-");
        assert_eq!(decode_base64("JVBE\nRi0=").unwrap(), b"%PDF-");
        assert!(decode_base64("not-base64!").is_err());
        assert!(decode_base64("").unwrap().is_empty());
    }

    #[test]
    fn compile_error_copy_is_honest() {
        let engine = CoreError::Rejected {
            code: "engine_unavailable".into(),
            message: "tectonic not found".into(),
            detail: serde_json::json!({ "data": { "reason": "SCIARK_TECTONIC 未设置" } }),
        };
        let message = error_text_latex(&engine);
        assert!(message.contains("引擎不可用"), "{message}");
        assert!(message.contains("SCIARK_TECTONIC"), "{message}");

        let missing = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "未知方法 latex.compile".into(),
            detail: serde_json::Value::Null,
        };
        let message = error_text_latex(&missing);
        assert!(message.contains("latex.compile"), "{message}");
        assert!(message.contains("草稿编辑与保存不受影响"), "{message}");

        let timeout = CoreError::Rejected {
            code: "compile_timeout".into(),
            message: "编译超时".into(),
            detail: serde_json::Value::Null,
        };
        let message = error_text_latex(&timeout);
        assert!(message.contains("75 秒"), "{message}");
        assert!(!message.contains("已编译"), "{message}");
    }

    // -- M3.2：模板 -----------------------------------------------------------------

    #[test]
    fn template_sections_derive_stable_keys_from_titles() {
        let titles = vec!["引言".to_string(), "方法".to_string(), "结论".to_string()];
        let sections = sections_from_titles(&titles);
        assert_eq!(sections.len(), 3);
        assert_eq!(
            sections.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
            ["section-1", "section-2", "section-3"]
        );
        assert_eq!(sections[0].title, "引言");
        assert!(sections.iter().all(|section| section.content.is_empty()));
    }

    #[test]
    fn template_sections_skip_blank_titles_and_fall_back_to_skeleton() {
        let titles = vec![
            "  ".to_string(),
            "摘要".to_string(),
            "".to_string(),
            "参考文献".to_string(),
        ];
        let sections = sections_from_titles(&titles);
        assert_eq!(
            sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
            ["摘要", "参考文献"]
        );
        assert_eq!(sections[1].key, "section-2");

        // 模板完全没给章节标题时，不能产出零章节草稿，退回空白骨架。
        let fallback = sections_from_titles(&[]);
        assert_eq!(fallback.len(), 3);
        assert_eq!(fallback[0].key, "intro");
    }

    // -- M3.2：引用 -----------------------------------------------------------------

    fn entry(paper_id: &str, key: &str, bibtex: &str) -> BibtexEntry {
        BibtexEntry {
            paper_id: paper_id.to_string(),
            key: key.to_string(),
            bibtex: bibtex.to_string(),
        }
    }

    const BIB_LOVELACE: &str = "\\begin{thebibliography}{200}\n\\bibitem{lovelace2024} Ada Lovelace. \\emph{A Study of Things}. 2024.\n\\end{thebibliography}\n";

    #[test]
    fn cite_keys_are_collected_from_plain_cite_commands_only() {
        let source = "\\cite{alpha,beta}\n\\citet{gamma}\n\\cite{beta, delta}\n";
        assert_eq!(collect_cite_keys(source), ["alpha", "beta", "delta"]);
        assert!(collect_cite_keys("没有引用").is_empty());
    }

    #[test]
    fn bibitems_parse_key_and_body() {
        let items = parse_bibitems(BIB_LOVELACE);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "lovelace2024");
        assert!(items[0].1.contains("Ada Lovelace"));

        let two = "\\begin{thebibliography}{200}\n\\bibitem{a} A.\n\\bibitem{b} B.\n\\end{thebibliography}";
        let items = parse_bibitems(two);
        assert_eq!(
            items.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn citation_insertion_writes_cite_at_cursor_and_one_reference_block() {
        let source = "\\begin{document}\n引言\n\\end{document}\n";
        let cursor = source[..source.find("\\end{document}").unwrap()].chars().count();
        let edit = apply_citations(
            source,
            cursor,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        assert_eq!(edit.inserted, ["lovelace2024"]);
        assert!(edit.skipped.is_empty());
        assert_eq!(edit.added_bibitems, 1);
        assert_eq!(edit.text.matches("\\section*{References}").count(), 1);
        assert_eq!(edit.text.matches("\\begin{thebibliography}").count(), 1);
        assert!(edit.text.contains("\\cite{lovelace2024}"));
        let block = edit.text.find("\\begin{thebibliography}").unwrap();
        let end = edit.text.find("\\end{document}").unwrap();
        assert!(block < end, "参考文献块必须在文档结束之前");
        // 插入后光标应紧跟在 \cite{...} 之后（字符偏移）。
        let after = char_to_byte(&edit.text, edit.cursor);
        assert!(
            edit.text[after..].starts_with('\n') || edit.text[after..].starts_with("\n\n"),
            "光标位置后的内容：{:?}",
            &edit.text[after..]
        );
    }

    #[test]
    fn citation_insertion_respects_cjk_char_offsets() {
        // 光标偏移是字符数；若按字节换算会切在「中」的 UTF-8 中间。
        let source = "中文\n正文\n\\end{document}\n";
        let edit = apply_citations(
            source,
            3,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        assert!(edit.text.starts_with("中文\n\\cite{lovelace2024}"), "{}", edit.text);
        assert!(edit.text.contains("正文"));
    }

    #[test]
    fn citation_insertion_replaces_selection() {
        let source = "abcXYZdef\n\\end{document}\n";
        let edit = apply_citations(
            source,
            3,
            Some((3, 6)),
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        assert!(edit.text.starts_with("abc\\cite{lovelace2024}def"), "{}", edit.text);
    }

    #[test]
    fn repeated_citation_does_not_duplicate_cite_or_bibitem() {
        let source = "\\begin{document}\n引言\n\\end{document}\n";
        let cursor = source[..source.find("\\end{document}").unwrap()].chars().count();
        let first = apply_citations(
            source,
            cursor,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        let second = apply_citations(
            &first.text,
            cursor + 30,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        assert!(second.inserted.is_empty());
        assert_eq!(second.skipped, ["lovelace2024"]);
        assert_eq!(second.added_bibitems, 0);
        assert_eq!(second.text, first.text, "重复引用不应改动源码");
        assert_eq!(second.text.matches("\\cite{lovelace2024}").count(), 1);
    }

    #[test]
    fn second_citation_merges_into_the_single_reference_block() {
        let source = "\\begin{document}\n引言\n\\end{document}\n";
        let cursor = source[..source.find("\\end{document}").unwrap()].chars().count();
        let bib_turing = "\\begin{thebibliography}{200}\n\\bibitem{turing1950} Alan Turing. Computing Machinery. 1950.\n\\end{thebibliography}\n";
        let first = apply_citations(
            source,
            cursor,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        // 第二次把光标放在正文里，模拟用户在别处继续插入。
        let cursor = first.text.find("引言").unwrap();
        let cursor = first.text[..cursor].chars().count();
        let second = apply_citations(
            &first.text,
            cursor,
            None,
            &[entry("p2", "turing1950", bib_turing)],
            bib_turing,
        );
        assert_eq!(second.inserted, ["turing1950"]);
        assert_eq!(second.added_bibitems, 1);
        assert_eq!(second.text.matches("\\section*{References}").count(), 1);
        assert_eq!(second.text.matches("\\begin{thebibliography}").count(), 1);
        assert!(second.text.contains("\\bibitem{lovelace2024}"));
        assert!(second.text.contains("\\bibitem{turing1950}"));
        assert!(second.text.contains("\\cite{lovelace2024}"));
        assert!(second.text.contains("\\cite{turing1950}"));
        let block = second.text.find("\\begin{thebibliography}").unwrap();
        let end = second.text.find("\\end{document}").unwrap();
        assert!(block < end);
    }

    #[test]
    fn reference_block_rebuild_keeps_document_tail() {
        let source = "\\begin{document}\n\\end{document}\n尾部注释\n";
        let edit = apply_citations(
            source,
            0,
            None,
            &[entry("p1", "lovelace2024", BIB_LOVELACE)],
            BIB_LOVELACE,
        );
        assert!(edit.text.ends_with("尾部注释\n"), "{}", edit.text);
        let block = edit.text.find("\\begin{thebibliography}").unwrap();
        let end = edit.text.find("\\end{document}").unwrap();
        assert!(block < end);
    }

    // ---- M3.3 结构化引用 ----

    fn citation_papers() -> Vec<StoredPaper> {
        vec![
            StoredPaper {
                id: "p1".into(),
                title: "论文一".into(),
                ..StoredPaper::default()
            },
            StoredPaper {
                id: "p2".into(),
                title: "论文二".into(),
                ..StoredPaper::default()
            },
            StoredPaper {
                id: "p3".into(),
                title: "论文三".into(),
                ..StoredPaper::default()
            },
        ]
    }

    fn citation_node(id: &str, marker: &str, created_at: &str) -> CitationNode {
        CitationNode {
            id: id.into(),
            paper_id: "p1".into(),
            marker: marker.into(),
            created_at: created_at.into(),
            ..CitationNode::default()
        }
    }

    #[test]
    fn citation_marker_follows_the_paper_position_in_papers_list() {
        let papers = citation_papers();
        assert_eq!(default_citation_marker(&papers, "p1"), "[P1]");
        assert_eq!(default_citation_marker(&papers, "p2"), "[P2]");
        assert_eq!(default_citation_marker(&papers, "p3"), "[P3]");
        // 不在 papers.list 里就不编号：core 会拒绝这个 paperId。
        assert_eq!(default_citation_marker(&papers, "missing"), "");
        assert_eq!(default_citation_marker(&[], "p1"), "");

        assert_eq!(citation_marker_number("[P12]"), Some(12));
        assert_eq!(citation_marker_number(" [P1] "), Some(1));
        assert_eq!(citation_marker_number("[p1]"), None);
        assert_eq!(citation_marker_number("P1"), None);
        assert_eq!(citation_marker_number("[P]"), None);
        assert_eq!(citation_marker_number("[P1x]"), None);
        assert_eq!(citation_marker_number(""), None);
    }

    #[test]
    fn repeated_insertion_reuses_the_same_marker_for_the_same_paper() {
        let papers = citation_papers();
        let marker = default_citation_marker(&papers, "p2");
        let first = insert_citation_marker("引言。\n", 0, &marker).unwrap();
        let second = insert_citation_marker(&first.text, first.text.chars().count(), &marker).unwrap();
        assert_eq!(marker, "[P2]");
        assert_eq!(second.text.matches("[P2]").count(), 2, "{}", second.text);
        // 同一篇文献重复引用仍用同一序号，不会因为插入次数变成 [P3]。
        assert_eq!(default_citation_marker(&papers, "p2"), marker);
    }

    #[test]
    fn citation_text_is_trimmed_and_clipped_to_the_contract_limit() {
        assert_eq!(clamp_citation_text("  see  "), "see");
        assert_eq!(clamp_citation_text(""), "");
        let long = "标".repeat(250);
        let clamped = clamp_citation_text(&long);
        assert_eq!(clamped.chars().count(), MAX_CITATION_TEXT, "{clamped}");
        assert_eq!(MAX_CITATION_TEXT, 200);
        // 定位符同样按字符截断：CJK 不能按字节切。
        let clipped = clamp_citation_text(&format!("  {}  ", "位".repeat(220)));
        assert_eq!(clipped.chars().count(), 200);

        // 超长 marker 落进正文时也只写 200 个字符。
        let edit = insert_citation_marker("x ", 2, &long).unwrap();
        assert_eq!(edit.text.chars().count(), 2 + 200);
    }

    #[test]
    fn insert_citation_marker_places_the_token_at_the_cursor() {
        let start = insert_citation_marker("\\section{Intro}", 0, "[P1]").unwrap();
        assert_eq!(start.text, "[P1]\\section{Intro}");
        assert_eq!(start.cursor, 4);

        // 前一字符不是空白时补一个空格，避免粘在词上。
        let mid_word = insert_citation_marker("abc", 3, "[P1]").unwrap();
        assert_eq!(mid_word.text, "abc [P1]");
        assert_eq!(mid_word.cursor, 8);

        // 前面已经是空白就不重复补空格。
        let after_space = insert_citation_marker("text ", 5, "[P1]").unwrap();
        assert_eq!(after_space.text, "text [P1]");
        assert_eq!(after_space.cursor, 9);

        // CJK 用字符偏移，光标落在标记之后而不是插进标记中间。
        let cjk = insert_citation_marker("中文正文", 2, "[P1]").unwrap();
        assert_eq!(cjk.text, "中文 [P1]正文");
        assert_eq!(cjk.cursor, 7);

        // 越界光标夹到末尾；空正文也能插入。
        let clamped = insert_citation_marker("abc", 9_999, "[P1]").unwrap();
        assert_eq!(clamped.text, "abc [P1]");
        let empty = insert_citation_marker("", 0, "[P1]").unwrap();
        assert_eq!(empty.text, "[P1]");
        assert_eq!(empty.cursor, 4);
    }

    #[test]
    fn insert_citation_marker_refuses_blank_markers() {
        assert!(insert_citation_marker("正文", 1, "").is_none());
        assert!(insert_citation_marker("正文", 1, "   ").is_none());
        assert!(insert_citation_marker("正文", 1, "\n\t").is_none());
    }

    #[test]
    fn citations_sort_by_marker_number_with_unnumbered_last() {
        let mut nodes = vec![
            citation_node("c10", "[P10]", "2026-11-24T09:00:03.000Z"),
            citation_node("cnone", "", "2026-11-24T09:00:04.000Z"),
            citation_node("c2", "[P2]", "2026-11-24T09:00:02.000Z"),
            citation_node("c1", "[P1]", "2026-11-24T09:00:01.000Z"),
        ];
        sort_citations(&mut nodes);
        let markers: Vec<&str> = nodes.iter().map(|node| node.marker.as_str()).collect();
        assert_eq!(markers, ["[P1]", "[P2]", "[P10]", ""]);

        // 同一序号按 createdAt 排，稳定且可预测。
        let mut tie = vec![
            citation_node("late", "[P1]", "2026-11-24T09:30:00.000Z"),
            citation_node("early", "[P1]", "2026-11-24T09:00:00.000Z"),
        ];
        sort_citations(&mut tie);
        let ids: Vec<&str> = tie.iter().map(|node| node.id.as_str()).collect();
        assert_eq!(ids, ["early", "late"]);
    }

    #[test]
    fn citation_label_shows_marker_and_locator() {
        let mut node = citation_node("c1", "[P1]", "2026-11-24T09:00:00.000Z");
        assert_eq!(citation_label(&node), "[P1]");
        node.locator = "  p. 12  ".into();
        assert_eq!(citation_label(&node), "[P1] · p. 12");
        node.marker = "   ".into();
        node.locator.clear();
        assert_eq!(citation_label(&node), "[P?]");
    }

    #[test]
    fn citation_status_reports_missing_markers_instead_of_silence() {
        let empty = citation_status_text("正文", &[]);
        assert!(empty.contains("尚未插入结构化引用"), "{empty}");

        let nodes = vec![
            citation_node("c1", "[P1]", "2026-11-24T09:00:00.000Z"),
            citation_node("c2", "[P2]", "2026-11-24T09:00:01.000Z"),
            citation_node("c3", "[P3]", "2026-11-24T09:00:02.000Z"),
        ];
        let missing = citation_status_text("正文 [P1] 与 [P2]", &nodes);
        assert!(missing.contains("找不到"), "{missing}");
        assert!(missing.contains("[P3]"), "{missing}");
        assert!(!missing.contains("[P1]"), "{missing}");

        let complete = citation_status_text("正文 [P1] 与 [P2]、[P3]", &nodes);
        assert!(complete.contains("3 条结构化引用"), "{complete}");
        assert!(!complete.contains("找不到"), "{complete}");

        // 同一篇文献被引用两次：条数与标记数分开说，缺失检测也只报一次。
        let duplicate = vec![
            citation_node("c1", "[P1]", "2026-11-24T09:00:00.000Z"),
            citation_node("c2", "[P1]", "2026-11-24T09:00:01.000Z"),
        ];
        assert_eq!(missing_citation_markers("", &duplicate), ["[P1]"]);
        let duplicated = citation_status_text("没有标记", &duplicate);
        assert!(duplicated.contains("2 条"), "{duplicated}");
        assert!(duplicated.contains("找不到 1 个标记"), "{duplicated}");
    }

    #[test]
    fn deleting_a_node_leaves_a_visible_orphan_hint() {
        // 删节点只动 core，不动源码：页面必须点出「标记还在、节点没了」。
        let empty_list = citation_status_text("正文末尾 [P1]", &[]);
        assert!(empty_list.contains("没有节点的标记"), "{empty_list}");
        assert!(empty_list.contains("[P1]"), "{empty_list}");
        assert!(!empty_list.contains("尚未插入"), "{empty_list}");

        let nodes = vec![citation_node("c1", "[P1]", "2026-11-24T09:00:00.000Z")];
        let with_extra = citation_status_text("正文 [P1] 和 [P9]", &nodes);
        assert!(with_extra.contains("全部 1 个标记"), "{with_extra}");
        assert!(with_extra.contains("不在引用列表里"), "{with_extra}");
        assert!(with_extra.contains("[P9]"), "{with_extra}");

        // 扫描器只认 [P<数字>]，不把 [P] / [P1x] / 普通正文当成标记。
        let scanned = citation_markers_in_source("[P1] [P] [P2x] [ 3] [P12] [P1]");
        assert_eq!(scanned, ["[P1]", "[P12]"]);
    }

    #[test]
    fn delete_refreshes_the_list_and_drops_the_removed_node() {
        let mut current = vec![
            citation_node("c2", "[P2]", "2026-11-24T09:00:02.000Z"),
            citation_node("c1", "[P1]", "2026-11-24T09:00:01.000Z"),
        ];
        // core 删除后返回的列表可能更短且顺序不同；本地替换后必须重新排序。
        let changed = replace_citations(
            &mut current,
            vec![citation_node("c2", "[P2]", "2026-11-24T09:00:02.000Z")],
        );
        assert!(changed);
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].id, "c2");

        // 条数没变时返回 false（用于区分「列表被刷新」与「少了一条」）。
        let unchanged = replace_citations(
            &mut current,
            vec![citation_node("c2", "[P2]", "2026-11-24T09:00:02.000Z")],
        );
        assert!(!unchanged);

        let mut sorted = vec![
            citation_node("c3", "[P3]", "2026-11-24T09:00:03.000Z"),
            citation_node("c1", "[P1]", "2026-11-24T09:00:01.000Z"),
        ];
        let returned = sorted.clone();
        replace_citations(&mut sorted, returned);
        let markers: Vec<&str> = sorted.iter().map(|node| node.marker.as_str()).collect();
        assert_eq!(markers, ["[P1]", "[P3]"]);
    }

    #[test]
    fn citation_error_copy_is_honest_about_core_version() {
        let not_found_method = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "未知方法 drafts.citations".into(),
            detail: serde_json::Value::Null,
        };
        let message = citation_error_text(&not_found_method);
        assert!(message.contains("sciark-core 0.10.0"), "{message}");
        assert!(message.contains("暂不可用"), "{message}");
        assert!(!message.contains("已插入"), "{message}");

        let unavailable = CoreError::Rejected {
            code: "unavailable".into(),
            message: "样例后端没有写作草稿库".into(),
            detail: serde_json::Value::Null,
        };
        let message = citation_error_text(&unavailable);
        assert!(message.contains("不伪造"), "{message}");
        assert!(message.contains("--fixture"), "{message}");

        let storage = CoreError::Rejected {
            code: "storage_error".into(),
            message: "数据库不可写".into(),
            detail: serde_json::Value::Null,
        };
        let message = citation_error_text(&storage);
        assert!(message.contains("存储不可用"), "{message}");
        assert!(message.contains("存储恢复"), "{message}");
    }

    // ---- M3.4 参考文献 ----

    fn bibliography_entry(paper_id: &str, marker: &str, text: &str) -> BibliographyEntry {
        BibliographyEntry {
            marker: marker.to_string(),
            paper_id: paper_id.to_string(),
            text: text.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn bibliography_entries_merge_duplicate_papers_into_aliases() {
        // core 一般已经合并；旧 core 或异常数据发两条时客户端仍要合成一行。
        let mut second = bibliography_entry("paper-1", "[P2]", "重复条目不该出现");
        second.title = "补上的题名".to_string();
        let entries = vec![
            bibliography_entry("paper-1", "[P1]", "张三. 论文. 期刊, 2024."),
            second,
            bibliography_entry("paper-2", "[P3]", "李四. 另一篇. 会议, 2023."),
        ];
        let merged = merge_bibliography_entries(&entries);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].marker, "[P1]");
        assert_eq!(merged[0].aliases, vec!["[P2]".to_string()]);
        // 空字段用后来的非空值补齐，正文仍用第一条的 text。
        assert_eq!(merged[0].title, "补上的题名");
        assert_eq!(merged[0].text, "张三. 论文. 期刊, 2024.");
        assert_eq!(merged[1].marker, "[P3]");
        assert!(merged[1].aliases.is_empty());
    }

    #[test]
    fn bibliography_entry_line_keeps_number_text_and_aliases() {
        let mut entry = bibliography_entry("paper-1", "[P1]", "张三. 论文. 期刊, 2024.");
        entry.aliases = vec!["[P4]".to_string()];
        let line = bibliography_entry_line(0, &entry);
        assert_eq!(line, "[1] 张三. 论文. 期刊, 2024.（别名 [P4]）");

        // text 缺失时退回题名，题名也缺失时用 paperId，绝不出现空行。
        let mut no_text = bibliography_entry("paper-9", "[P9]", "");
        no_text.title = "只有题名".to_string();
        assert_eq!(bibliography_entry_line(2, &no_text), "[3] 只有题名");
        let bare = bibliography_entry("paper-8", "[P8]", "");
        assert_eq!(bibliography_entry_line(0, &bare), "[1] paper-8");
    }

    #[test]
    fn bibliography_merge_replaces_the_existing_block_and_keeps_the_tail() {
        let source = "\\documentclass{article}\n\\begin{document}\n正文 [P1]。\n\
                      \\section*{References}\n\\begin{thebibliography}{9}\n\
                      \\bibitem{p1} 旧条目\n\\end{thebibliography}\n\\end{document}\n";
        let latex = "\\begin{thebibliography}{99}\n\\bibitem{p1} 新条目\n\\end{thebibliography}";
        let merged = merge_bibliography(source, latex).expect("完整环境应当合并成功");
        assert_eq!(merged.matches("\\begin{thebibliography}").count(), 1);
        assert_eq!(merged.matches("\\end{thebibliography}").count(), 1);
        assert_eq!(merged.matches(REFERENCES_HEADER).count(), 1);
        assert!(!merged.contains("旧条目"), "{merged}");
        assert!(merged.contains("新条目"), "{merged}");
        assert!(merged.ends_with("\\end{document}\n"), "{merged}");
    }

    #[test]
    fn bibliography_merge_refuses_partial_latex() {
        let source = "\\begin{document}\n正文\n\\end{document}";
        // 半截文本 / 空返回都不能写进源码，否则用户要手工收拾坏掉的参考文献。
        assert!(merge_bibliography(source, "").is_none());
        assert!(merge_bibliography(source, "\\bibitem{p1} 裸条目").is_none());
        assert!(merge_bibliography(
            source,
            "\\begin{thebibliography}{9}\n没结束"
        )
        .is_none());
    }

    #[test]
    fn renumber_summary_reports_mapping_and_orphan_markers() {
        let mapping = vec![
            CitationRenumber {
                id: "c1".into(),
                from_marker: 2,
                to: 1,
            },
            CitationRenumber {
                id: "c2".into(),
                from_marker: 5,
                to: 2,
            },
        ];
        let orphans = vec!["[P9]".to_string()];
        let summary = renumber_summary(&mapping, &orphans);
        assert!(summary.contains("已重新编号 2 处"), "{summary}");
        assert!(summary.contains("[P2]→[P1]"), "{summary}");
        assert!(summary.contains("[P5]→[P2]"), "{summary}");
        assert!(summary.contains("不在引用账本里"), "{summary}");
        assert!(summary.contains("[P9]"), "{summary}");
    }

    #[test]
    fn renumber_summary_is_honest_when_nothing_changed() {
        let summary = renumber_summary(&[], &[]);
        assert!(summary.contains("不需要重新编号"), "{summary}");
        assert!(!summary.contains("已重新编号"), "{summary}");
        // 0 处但有孤立标记时，也必须有提示，不能让人以为一切正常。
        let summary = renumber_summary(&[], &["[P7]".to_string()]);
        assert!(summary.contains("不需要重新编号"), "{summary}");
        assert!(summary.contains("[P7]"), "{summary}");
    }

    #[test]
    fn bibliography_error_copy_is_honest_about_core_version() {
        let missing_method = CoreError::Rejected {
            code: "method_not_found".into(),
            message: "未知方法 drafts.bibliography".into(),
            detail: serde_json::Value::Null,
        };
        let message = bibliography_error_text(&missing_method);
        assert!(message.contains("sciark-core 0.11.0"), "{message}");
        assert!(message.contains("drafts.bibliography"), "{message}");
        assert!(!message.contains("已生成"), "{message}");
    }
}
