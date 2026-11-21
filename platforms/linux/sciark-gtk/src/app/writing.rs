//! 写作舱（M3）：经 native core 的 `drafts.list/get/save` 读写课题草稿。
//!
//! M3 只做基础编辑器：草稿标题与列表、章节列表、LaTeX 源码（主编辑面）
//! 与章节正文各一个 TextBuffer。所有内容都真实落在 core 的 drafts 表里，
//! 不编译 PDF、不渲染排版预览，也不伪造「已编译」状态；排版预览留给 M3.1。
//!
//! 课题打开时立即读一次草稿；列表为空则经 `drafts.save` 创建一份空白骨架草稿，
//! 这样界面上没有「假草稿」，也没有无法编辑的空状态。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::{
    CoreError, Draft, DraftSaveInput, DraftSection, DraftSummary, ProjectSummary,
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
        "M3 基础写作舱把草稿标题、章节正文与 LaTeX 源码写进 native core。\
         PDF 编译、模板排版与版面预览在 M3.1，这里不会伪造编译或预览结果。",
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
        "段落按纯文本保存；M3 不提供引用流、模板或编译，`\\cite` 等命令请写在 LaTeX 源码里。",
    ));
    section_hint.add_css_class("faint");
    section_hint.set_xalign(0.0);
    section_hint.set_wrap(true);
    section_page.append(&section_hint);

    let latex_tab: gtk::Widget = gtk::Label::new(Some("LaTeX 源码（主）")).upcast();
    let section_tab: gtk::Widget = gtk::Label::new(Some("章节内容")).upcast();
    tabs.append_page(&latex_page, Some(&latex_tab));
    tabs.append_page(&section_page, Some(&section_tab));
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
}
