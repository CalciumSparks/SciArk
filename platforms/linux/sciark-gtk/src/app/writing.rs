//! 写作舱（M3 / M3.1）：经 native core 的 `drafts.list/get/save` 读写课题草稿，
//! 并经 `latex.status` / `latex.compile` 调用本机 Tectonic 编译 PDF。
//!
//! 基础编辑器包含草稿标题与列表、章节列表、LaTeX 源码（主编辑面）与章节正文
//! 各一个 TextBuffer。M3.1 的编译预览只读 LaTeX 源码，不修改草稿，也不在应用内
//! 渲染 PDF：生成成功时把字节写入临时文件，由系统默认查看器打开，并明确标注
//! 「外部预览」。引擎缺失、超时或编译器报错都原样展示，不伪造「已编译」。
//!
//! 课题打开时立即读一次草稿；列表为空则经 `drafts.save` 创建一份空白骨架草稿，
//! 这样界面上没有「假草稿」，也没有无法编辑的空状态。

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{
    CoreError, Draft, DraftSaveInput, DraftSection, DraftSummary, LatexCompileError,
    LatexCompileResult, ProjectSummary,
};
use crate::format;

/// 空标题回退值，与 `DraftSaveInput::from_draft` 保持一致。
const EMPTY_TITLE: &str = "未命名草稿";
/// 本阶段的模式说明，作为界面上的主标签原样展示。
const MODE_TITLE: &str = "LaTeX 源码模式，排版预览 M3.1";
/// 首次打开且没有任何草稿时创建的骨架章节。
const BLANK_SECTIONS: [(&str, &str); 3] = [
    ("intro", "引言"),
    ("methods", "方法"),
    ("conclusion", "结论"),
];

struct Model {
    summaries: Vec<DraftSummary>,
    draft: Option<Draft>,
    selected_section: Option<usize>,
    dirty: bool,
    available: bool,
    busy: bool,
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
        "M3 基础写作舱把草稿标题、章节正文与 LaTeX 源码写进 native core；M3.1 增加编译预览：\
         由 core 调用本机 Tectonic 生成 PDF，写入临时文件后用系统查看器打开。\
         这里不做模板排版或应用内预览，也不伪造编译结果。",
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
        "段落按纯文本保存；M3.1 的「编译预览」页只编译 LaTeX 源码，不修改草稿。\
         `\\cite` 等命令请写在 LaTeX 源码里。",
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
    let compile_tab: gtk::Widget = gtk::Label::new(Some("编译预览")).upcast();
    let latex_tab: gtk::Widget = gtk::Label::new(Some("LaTeX 源码（主）")).upcast();
    let section_tab: gtk::Widget = gtk::Label::new(Some("章节内容")).upcast();
    tabs.append_page(&latex_page, Some(&latex_tab));
    tabs.append_page(&section_page, Some(&section_tab));
    tabs.append_page(&compile_scroll, Some(&compile_tab));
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
        last_pdf: RefCell::new(None),
        engine_available: Cell::new(false),
        compile_busy: Cell::new(false),
        model: RefCell::new(Model {
            summaries: Vec::new(),
            draft: None,
            selected_section: None,
            dirty: false,
            available: false,
            busy: false,
        }),
        syncing: Cell::new(false),
    });

    wire_signals(&page);
    load(&page);
    let page_for_status = page.clone();
    gtk::glib::idle_add_local_once(move || refresh_engine_status(&page_for_status));}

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
        new_button.connect_clicked(move |_| {
            let available = page.model.borrow().available;
            if !available {
                return;
            }
            let dirty = page.model.borrow().dirty;
            if dirty && !save_current(&page) {
                return;
            }
            match page.state.client.save_draft(&page.project_id, &blank_input()) {
                Ok(draft) => {
                    load_draft(&page, draft);
                    if let Err(error) = refresh_summaries(&page) {
                        show_error(&page, &error_text(&error));
                    }
                }
                Err(error) => {
                    show_error(&page, &error_text(&error));
                    set_status(&page, "新建草稿失败", Some("writing-status-error"));
                }
            }
        });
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

    let tabs = page.tabs.clone();
    {
        let page = page.clone();
        tabs.connect_switch_page(move |_, _, index| {
            if index == 2 {
                refresh_engine_status(&page);
            }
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
    let selected = if draft.sections.is_empty() { None } else { Some(0) };
    {
        let mut model = page.model.borrow_mut();
        model.draft = Some(draft.clone());
        model.selected_section = selected;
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
    update_wordcount(page);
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
    page.model.borrow_mut().busy = true;
    page.save_button.set_sensitive(false);
    page.new_button.set_sensitive(false);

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
            update_wordcount(page);
            if let Err(error) = refresh_summaries(page) {
                show_error(page, &error_text(&error));
            }
            true
        }
        Err(error) => {
            show_error(page, &error_text(&error));
            set_status(page, "保存失败 · 修改仍留在编辑器中", Some("writing-status-error"));
            update_wordcount(page);
            false
        }
    }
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
    if page.model.borrow().draft.is_none() {
        return;
    }
    page.model.borrow_mut().dirty = true;
    set_status(page, "有未保存修改", Some("writing-status-dirty"));
    update_wordcount(page);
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
    }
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
    page.save_button.set_sensitive(enabled);
    page.latex_view.set_sensitive(enabled);
    page.section_title.set_sensitive(enabled);
    page.section_view.set_sensitive(enabled);
    page.tabs.set_sensitive(enabled);
    page.draft_list.set_sensitive(enabled);
    page.section_list.set_sensitive(enabled);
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
    fn mode_label_is_the_agreed_m3_wording() {
        assert_eq!(MODE_TITLE, "LaTeX 源码模式，排版预览 M3.1");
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
}
