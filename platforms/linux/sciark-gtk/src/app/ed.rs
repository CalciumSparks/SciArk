//! M9 写作诊断与建议（ED-1）。
//!
//! 三栏只读工作台：左栏草稿与章节，中栏段落诊断，右栏建议账本、溯源与事件。
//! 诊断与建议都由 core 计算，界面不复制规则；唯一会改草稿的动作是
//! `editor.decide`，且接受后必须重新走 `drafts.get` 读取 core 的写回结果。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::Orientation;

use crate::backend::{
    CoreError, Draft, DraftSection, DraftSummary, EditorDiagnosticsResult, EditorProvenanceResult,
    EditorSuggestion, ProjectSummary,
};

use super::AppState;

/// 生成规则建议时提交的决策值；core 只接受 accept / reject。
const DECISION_ACCEPT: &str = "accept";
const DECISION_REJECT: &str = "reject";

struct Page {
    state: Rc<AppState>,
    project_id: String,
    draft_dropdown: gtk::DropDown,
    draft_hint: gtk::Label,
    section_list: gtk::ListBox,
    diagnostics: gtk::ListBox,
    diagnostic_counts: gtk::Label,
    suggestions: gtk::ListBox,
    provenance: gtk::Box,
    events: gtk::ListBox,
    status: gtk::Label,
    drafts: RefCell<Vec<DraftSummary>>,
    draft: RefCell<Option<Draft>>,
    sections: RefCell<Vec<DraftSection>>,
    suppress: Cell<bool>,
}

/// 模块页入口。`parent` 是工作区已经放进滚动容器的纵向盒子。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let toolbar = gtk::Box::new(Orientation::Horizontal, 10);
    let counts = gtk::Label::new(Some("写作诊断 · 段落规则与建议账本"));
    counts.add_css_class("card-title");
    counts.set_xalign(0.0);
    counts.set_hexpand(true);
    let refresh = gtk::Button::with_label("刷新");
    refresh.set_widget_name("ed-refresh");
    let suggest = gtk::Button::with_label("生成规则建议");
    suggest.set_widget_name("ed-suggest");
    toolbar.append(&counts);
    toolbar.append(&refresh);
    toolbar.append(&suggest);

    let columns = gtk::Box::new(Orientation::Horizontal, 14);
    columns.set_vexpand(true);
    columns.set_spacing(8);

    // ---- 左栏：草稿下拉 + 章节 -----------------------------------------
    let left = gtk::Box::new(Orientation::Vertical, 8);
    left.set_size_request(180, -1);
    left.append(&section_title("草稿"));
    let draft_dropdown = gtk::DropDown::from_strings(&["（没有草稿）"]);
    draft_dropdown.set_widget_name("ed-draft-list");
    draft_dropdown.set_hexpand(true);
    left.append(&draft_dropdown);
    let draft_hint = hint_label("选择草稿后列出章节。");
    left.append(&draft_hint);
    left.append(&section_title("章节"));
    let section_list = gtk::ListBox::new();
    section_list.set_widget_name("ed-section-list");
    section_list.set_selection_mode(gtk::SelectionMode::Single);
    left.append(&scrolled(&section_list, 260));

    // ---- 中栏：段落诊断 --------------------------------------------------
    let middle = gtk::Box::new(Orientation::Vertical, 8);
    middle.set_size_request(240, -1);
    middle.append(&section_title("段落诊断"));
    let diagnostic_counts = hint_label("尚未读取章节。");
    middle.append(&diagnostic_counts);
    let diagnostics = gtk::ListBox::new();
    diagnostics.set_widget_name("ed-diagnostics");
    diagnostics.set_selection_mode(gtk::SelectionMode::None);
    middle.append(&scrolled(&diagnostics, 320));

    // ---- 右栏：建议 / 溯源 / 事件 ----------------------------------------
    let right = gtk::Box::new(Orientation::Vertical, 8);
    right.set_hexpand(true);
    right.set_size_request(270, -1);
    right.append(&section_title("建议账本"));
    let suggestions = gtk::ListBox::new();
    suggestions.set_widget_name("ed-suggestions");
    suggestions.set_selection_mode(gtk::SelectionMode::None);
    right.append(&scrolled(&suggestions, 300));
    right.append(&section_title("溯源"));
    let provenance = gtk::Box::new(Orientation::Vertical, 4);
    provenance.set_widget_name("ed-provenance");
    right.append(&provenance);
    right.append(&section_title("事件"));
    let events = gtk::ListBox::new();
    events.set_widget_name("ed-events");
    events.set_selection_mode(gtk::SelectionMode::None);
    right.append(&scrolled(&events, 130));

    columns.append(&left);
    columns.append(&gtk::Separator::new(Orientation::Vertical));
    columns.append(&middle);
    columns.append(&gtk::Separator::new(Orientation::Vertical));
    columns.append(&right);

    let status = hint_label("选择草稿与章节查看诊断。");
    status.set_widget_name("ed-status");

    parent.append(&toolbar);
    parent.append(&columns);
    parent.append(&status);

    let page = Rc::new(Page {
        state: state.clone(),
        project_id: project.id.clone(),
        draft_dropdown,
        draft_hint,
        section_list,
        diagnostics,
        diagnostic_counts,
        suggestions,
        provenance,
        events,
        status,
        drafts: RefCell::new(Vec::new()),
        draft: RefCell::new(None),
        sections: RefCell::new(Vec::new()),
        suppress: Cell::new(false),
    });

    {
        let page = page.clone();
        refresh.connect_clicked(move |_| refresh_all(&page));
    }
    {
        let page = page.clone();
        suggest.connect_clicked(move |_| run_suggest(&page));
    }
    {
        let page = page.clone();
        page.draft_dropdown.clone().connect_selected_notify(move |_| {
            if !page.suppress.get() {
                load_selected_draft(&page);
            }
        });
    }
    {
        let page = page.clone();
        page.section_list.clone().connect_row_selected(move |_, row| {
            if page.suppress.get() || row.is_none() {
                return;
            }
            load_selected_section(&page);
        });
    }

    refresh_all(&page);
}

// ---------------------------------------------------------------------------
// 数据流
// ---------------------------------------------------------------------------

fn refresh_all(page: &Rc<Page>) {
    set_status(page, "正在读取草稿…", false);
    let drafts = match page.state.client.drafts_list(&page.project_id) {
        Ok(list) => list.drafts,
        Err(error) => {
            clear_all(page);
            set_status(page, &format!("读取草稿失败：{}", user_message(&error)), true);
            return;
        }
    };

    let current = page.draft.borrow().as_ref().map(|draft| draft.id.clone());
    page.suppress.set(true);
    page.drafts.replace(drafts.clone());
    if drafts.is_empty() {
        page.draft_dropdown
            .set_model(Some(&gtk::StringList::new(&["（没有草稿）"])));
        page.draft_dropdown.set_selected(0);
        page.draft_hint.set_text("还没有草稿。");
        page.suppress.set(false);
        clear_all(page);
        set_status(page, "还没有草稿。先在写作舱创建草稿，再回到这里。", false);
        return;
    }

    let titles: Vec<String> = drafts
        .iter()
        .map(|summary| {
            format!(
                "{} · {} 字 · {} 节",
                title_or_fallback(&summary.title),
                summary.word_count,
                summary.section_count
            )
        })
        .collect();
    let refs: Vec<&str> = titles.iter().map(|title| title.as_str()).collect();
    page.draft_dropdown
        .set_model(Some(&gtk::StringList::new(&refs)));
    let index = current
        .and_then(|id| drafts.iter().position(|summary| summary.id == id))
        .unwrap_or(0);
    page.draft_dropdown.set_selected(index as u32);
    page.draft_hint
        .set_text(&format!("共 {} 份草稿，最新在前。", drafts.len()));
    page.suppress.set(false);
    load_draft_at(page, index, None);
}

fn load_selected_draft(page: &Rc<Page>) {
    let index = page.draft_dropdown.selected() as usize;
    let keep_key = page
        .sections
        .borrow()
        .get(page.section_index().unwrap_or(0))
        .map(|section| section.key.clone());
    load_draft_at(page, index, keep_key.as_deref());
}

fn load_draft_at(page: &Rc<Page>, index: usize, keep_key: Option<&str>) {
    let Some(summary) = page.drafts.borrow().get(index).cloned() else {
        return;
    };
    match page
        .state
        .client
        .drafts_get(&page.project_id, Some(&summary.id))
    {
        Ok(draft) => {
            set_status(
                page,
                &format!("已读取《{}》。", title_or_fallback(&draft.title)),
                false,
            );
            page.suppress.set(true);
            page.draft.replace(Some(draft.clone()));
            fill_sections(page, &draft, keep_key);
            page.suppress.set(false);
            load_selected_section(page);
            refresh_ledger(page);
        }
        Err(error) => {
            clear_all(page);
            set_status(page, &format!("读取草稿失败：{}", user_message(&error)), true);
        }
    }
}

fn reload_draft_keep_section(page: &Rc<Page>) {
    let Some(draft_id) = page.draft.borrow().as_ref().map(|draft| draft.id.clone()) else {
        return;
    };
    let keep_key = page
        .sections
        .borrow()
        .get(page.section_index().unwrap_or(0))
        .map(|section| section.key.clone());
    match page
        .state
        .client
        .drafts_get(&page.project_id, Some(&draft_id))
    {
        Ok(draft) => {
            page.suppress.set(true);
            page.draft.replace(Some(draft.clone()));
            fill_sections(page, &draft, keep_key.as_deref());
            page.suppress.set(false);
            load_selected_section(page);
            refresh_ledger(page);
        }
        Err(error) => set_status(
            page,
            &format!("重新读取草稿失败：{}", user_message(&error)),
            true,
        ),
    }
}

fn fill_sections(page: &Rc<Page>, draft: &Draft, keep_key: Option<&str>) {
    clear_list(&page.section_list);
    page.sections.replace(draft.sections.clone());
    for section in &draft.sections {
        page.section_list.append(&section_row(section));
    }
    if draft.sections.is_empty() {
        page.section_list
            .append(&hint_row("这份草稿还没有章节。先到写作舱添加章节。"));
        return;
    }
    let index = keep_key
        .and_then(|key| draft.sections.iter().position(|section| section.key == key))
        .unwrap_or(0);
    if let Some(row) = page.section_list.row_at_index(index as i32) {
        page.section_list.select_row(Some(&row));
    }
}

fn load_selected_section(page: &Rc<Page>) {
    let Some((section_key, draft_id)) = page.current_section() else {
        clear_list(&page.diagnostics);
        page.diagnostic_counts.set_text("尚未选择章节。");
        return;
    };
    match page
        .state
        .client
        .editor_diagnostics(&page.project_id, &draft_id, &section_key)
    {
        Ok(result) => render_diagnostics(page, &result),
        Err(error) => {
            clear_list(&page.diagnostics);
            page.diagnostic_counts
                .set_text(&format!("诊断失败：{}", user_message(&error)));
        }
    }
}

fn refresh_ledger(page: &Rc<Page>) {
    let Some(draft_id) = page.draft.borrow().as_ref().map(|draft| draft.id.clone()) else {
        clear_ledger(page);
        return;
    };

    match page
        .state
        .client
        .editor_list_suggestions(&page.project_id, &draft_id, None)
    {
        Ok(list) => render_suggestions(page, &list.suggestions),
        Err(error) => {
            clear_list(&page.suggestions);
            page.suggestions
                .append(&hint_row(&format!("读取建议失败：{}", user_message(&error))));
        }
    }

    match page
        .state
        .client
        .editor_provenance(&page.project_id, &draft_id)
    {
        Ok(result) => render_provenance(page, &result),
        Err(error) => {
            clear_box(&page.provenance);
            page.provenance
                .append(&hint_label(&format!("读取溯源失败：{}", user_message(&error))));
        }
    }

    match page
        .state
        .client
        .editor_events(&page.project_id, &draft_id)
    {
        Ok(result) => render_events(page, &result.events),
        Err(error) => {
            clear_list(&page.events);
            page.events
                .append(&hint_row(&format!("读取事件失败：{}", user_message(&error))));
        }
    }
}

fn run_suggest(page: &Rc<Page>) {
    let Some((section_key, draft_id)) = page.current_section() else {
        set_status(page, "先选择草稿与章节，再生成规则建议。", true);
        return;
    };
    match page
        .state
        .client
        .editor_suggest(&page.project_id, &draft_id, &section_key)
    {
        Ok(result) => {
            set_status(
                page,
                &format!(
                    "已生成 {} 条建议，跳过 {} 条重复项；接受或拒绝后才会改动草稿。",
                    result.created, result.skipped
                ),
                false,
            );
            load_selected_section(page);
            refresh_ledger(page);
        }
        Err(error) => set_status(
            page,
            &format!("生成建议失败：{}", user_message(&error)),
            true,
        ),
    }
}

fn decide(page: &Rc<Page>, suggestion: &EditorSuggestion, decision: &str) {
    let Some(draft_id) = page.draft.borrow().as_ref().map(|draft| draft.id.clone()) else {
        return;
    };
    match page.state.client.editor_decide(
        &page.project_id,
        &draft_id,
        &suggestion.id,
        decision,
    ) {
        Ok(result) => {
            if result.applied {
                set_status(page, "已接受建议，草稿已由 core 写回。", false);
                reload_draft_keep_section(page);
            } else {
                let label = suggestion_status_label(&result.suggestion.status);
                let extra = if result.suggestion.status == "stale" {
                    "（原文已改动）"
                } else {
                    ""
                };
                set_status(
                    page,
                    &format!("未应用{extra}：这条建议当前状态是「{label}」。"),
                    true,
                );
                refresh_ledger(page);
            }
        }
        Err(error) => set_status(
            page,
            &format!("决策失败：{}", user_message(&error)),
            true,
        ),
    }
}

// ---------------------------------------------------------------------------
// 渲染
// ---------------------------------------------------------------------------

fn render_diagnostics(page: &Rc<Page>, result: &EditorDiagnosticsResult) {
    clear_list(&page.diagnostics);
    page.diagnostic_counts.set_text(&format!(
        "共 {} 段 · 标记 {} 段 · 规则引擎只提示，不改正文",
        result.paragraph_count, result.flagged_count
    ));
    if result.paragraphs.is_empty() {
        page.diagnostics
            .append(&hint_row("这一节没有规则诊断，读起来是干净的。"));
        return;
    }
    for paragraph in &result.paragraphs {
        page.diagnostics.append(&diagnostic_row(paragraph));
    }
}

fn diagnostic_row(paragraph: &crate::backend::EditorParagraph) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let body = gtk::Box::new(Orientation::Vertical, 5);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    body.set_margin_start(6);
    body.set_margin_end(6);

    let index = paragraph.block_index.saturating_add(1);
    let head = gtk::Label::new(Some(&format!(
        "第 {index} 段 · {} 字 · {} 句",
        paragraph.chars, paragraph.sentence_count
    )));
    head.add_css_class("card-title");
    head.set_xalign(0.0);
    body.append(&head);

    let chips = gtk::Box::new(Orientation::Horizontal, 6);
    for diagnostic in &paragraph.diagnostics {
        let chip = gtk::Label::new(Some(diagnostic_kind_label(&diagnostic.kind)));
        chip.add_css_class(severity_chip(&diagnostic.severity));
        chips.append(&chip);
    }
    body.append(&chips);

    if !paragraph.excerpt.trim().is_empty() {
        let excerpt = gtk::Label::new(Some(&format!("「{}」", paragraph.excerpt.trim())));
        excerpt.add_css_class("muted");
        excerpt.set_xalign(0.0);
        excerpt.set_wrap(true);
        excerpt.set_max_width_chars(18);
        body.append(&excerpt);
    }

    for diagnostic in &paragraph.diagnostics {
        let message = gtk::Label::new(Some(&format!(
            "{}：{}",
            severity_label(&diagnostic.severity),
            diagnostic.message.trim()
        )));
        message.add_css_class("faint");
        message.set_xalign(0.0);
        message.set_wrap(true);
        message.set_max_width_chars(18);
        body.append(&message);
        if !diagnostic.hint.trim().is_empty() {
            let hint = gtk::Label::new(Some(&format!("建议：{}", diagnostic.hint.trim())));
            hint.add_css_class("faint");
            hint.set_xalign(0.0);
            hint.set_wrap(true);
            hint.set_max_width_chars(18);
            body.append(&hint);
        }
    }

    row.set_child(Some(&body));
    row
}

fn render_suggestions(page: &Rc<Page>, suggestions: &[EditorSuggestion]) {
    clear_list(&page.suggestions);
    if suggestions.is_empty() {
        page.suggestions.append(&hint_row(
            "还没有建议。点「生成规则建议」让规则引擎给出候选。",
        ));
        return;
    }
    let mut ordered: Vec<&EditorSuggestion> = suggestions.iter().collect();
    ordered.sort_by_key(|suggestion| status_rank(&suggestion.status));
    for suggestion in ordered {
        page.suggestions.append(&suggestion_card(page, suggestion));
    }
}

fn suggestion_card(page: &Rc<Page>, suggestion: &EditorSuggestion) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let body = gtk::Box::new(Orientation::Vertical, 5);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    body.set_margin_start(6);
    body.set_margin_end(6);

    let head = gtk::Box::new(Orientation::Horizontal, 6);
    let status = gtk::Label::new(Some(suggestion_status_label(&suggestion.status)));
    status.add_css_class(status_chip(&suggestion.status));
    let block = gtk::Label::new(Some(&format!(
        "第 {} 段",
        suggestion.block_index.saturating_add(1)
    )));
    block.add_css_class("faint");
    block.set_xalign(0.0);
    block.set_hexpand(true);
    block.set_tooltip_text(Some(source_label(&suggestion.source)));
    head.append(&status);
    head.append(&block);
    if suggestion.status == "pending" {
        let accept = gtk::Button::with_label("接受");
        accept.set_widget_name("ed-accept");
        let reject = gtk::Button::with_label("拒绝");
        reject.set_widget_name("ed-reject");
        {
            let page = page.clone();
            let suggestion = suggestion.clone();
            accept.connect_clicked(move |_| decide(&page, &suggestion, DECISION_ACCEPT));
        }
        {
            let page = page.clone();
            let suggestion = suggestion.clone();
            reject.connect_clicked(move |_| decide(&page, &suggestion, DECISION_REJECT));
        }
        head.append(&accept);
        head.append(&reject);
    }
    body.append(&head);

    if suggestion.status == "stale" {
        let stale = gtk::Label::new(Some("未应用（原文已改动）"));
        stale.add_css_class("library-status-warning");
        stale.set_xalign(0.0);
        body.append(&stale);
    }

    let original = gtk::Label::new(Some(&format!(
        "原文：{}",
        truncate(&suggestion.original_text, 45)
    )));
    original.set_xalign(0.0);
    original.set_wrap(true);
    original.set_max_width_chars(18);
    body.append(&original);

    let proposed = gtk::Label::new(Some(&format!(
        "建议：{}",
        truncate(&suggestion.proposed_text, 45)
    )));
    proposed.add_css_class("detail-value");
    proposed.set_xalign(0.0);
    proposed.set_wrap(true);
    proposed.set_max_width_chars(18);
    body.append(&proposed);

    if !suggestion.rationale.trim().is_empty() {
        let rationale = gtk::Label::new(Some(&format!("理由：{}", truncate(suggestion.rationale.trim(), 45))));
        rationale.add_css_class("faint");
        rationale.set_xalign(0.0);
        rationale.set_wrap(true);
        rationale.set_max_width_chars(18);
        body.append(&rationale);
    }

    row.set_child(Some(&body));
    row
}

fn render_provenance(page: &Rc<Page>, result: &EditorProvenanceResult) {
    clear_box(&page.provenance);
    let summary = &result.summary;
    let total = if summary.paragraphs > 0 {
        summary.paragraphs
    } else {
        result.paragraphs.len() as u32
    };
    let mut line = format!(
        "已追踪 {total} 段 · AI 草稿 {} · 人工改写 {} · 混合 {} · 接受建议 {}",
        summary.ai_draft, summary.human_edited, summary.mixed, summary.accepted_suggestion
    );
    if summary.untracked > 0 {
        line.push_str(&format!(" · 未追踪 {}", summary.untracked));
    }
    page.provenance.append(&hint_label(&line));
    if result.paragraphs.is_empty() {
        page.provenance
            .append(&hint_label("还没有段落溯源；接受一条建议后出现。"));
        return;
    }
    for row in result.paragraphs.iter().take(8) {
        let label = gtk::Label::new(Some(&format!(
            "{} · 第 {} 段 · {}",
            section_label(&row.section_key),
            row.block_index.saturating_add(1),
            provenance_label(&row.provenance)
        )));
        label.add_css_class("faint");
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_max_width_chars(18);
        page.provenance.append(&label);
    }
}

fn render_events(page: &Rc<Page>, events: &[crate::backend::EditorEvent]) {
    clear_list(&page.events);
    if events.is_empty() {
        page.events.append(&hint_row("还没有审计事件。"));
        return;
    }
    for event in events {
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        let block = event
            .detail
            .split("block ")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|digits| digits.parse::<u32>().ok());
        let label = gtk::Label::new(Some(&format!(
            "{} · {} · {}",
            event_kind_label(&event.kind),
            block
                .map(|index| format!("第 {} 段", index.saturating_add(1)))
                .unwrap_or_else(|| "—".to_string()),
            short_time(&event.created_at)
        )));
        label.set_tooltip_text(Some(&format!("{} · {}", event.detail, event.created_at)));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_max_width_chars(18);
        label.set_margin_top(4);
        label.set_margin_bottom(4);
        label.set_margin_start(4);
        label.set_margin_end(4);
        row.set_child(Some(&label));
        page.events.append(&row);
    }
}

// ---------------------------------------------------------------------------
// 标签与控件
// ---------------------------------------------------------------------------

fn status_rank(status: &str) -> u8 {
    match status {
        "pending" => 0,
        "stale" => 1,
        _ => 2,
    }
}

fn diagnostic_kind_label(kind: &str) -> &'static str {
    match kind {
        "long_sentence" => "长句",
        "hedge_stack" => "模糊限定",
        "stock_phrase" => "套语",
        "list_of_three" => "三项并列",
        _ => "诊断",
    }
}

fn severity_label(severity: &str) -> &'static str {
    match severity {
        "warn" => "警告",
        "info" => "提示",
        _ => "诊断",
    }
}

fn severity_chip(severity: &str) -> &'static str {
    match severity {
        "warn" => "chip-live",
        _ => "chip-outline",
    }
}

fn suggestion_status_label(status: &str) -> &'static str {
    match status {
        "pending" => "待处理",
        "accepted" => "已接受",
        "rejected" => "已拒绝",
        "stale" => "未应用（原文已改动）",
        _ => "未知状态",
    }
}

fn status_chip(status: &str) -> &'static str {
    match status {
        "accepted" => "chip-live",
        "rejected" => "chip",
        "stale" => "chip-outline",
        _ => "chip-outline",
    }
}

fn source_label(source: &str) -> &'static str {
    match source {
        "rule" => "规则引擎",
        "ai" => "AI",
        "manual" => "手工",
        _ => "其他来源",
    }
}

fn provenance_label(provenance: &str) -> &'static str {
    match provenance {
        "ai_draft" => "AI 草稿",
        "human_edited" => "人工改写",
        "mixed" => "人机混合",
        "accepted_suggestion" => "接受建议",
        _ => "未追踪",
    }
}

fn event_kind_label(kind: &str) -> &'static str {
    match kind {
        "created" => "已生成",
        "accepted" => "已接受",
        "rejected" => "已拒绝",
        "stale" => "已过期",
        _ => "事件",
    }
}

fn section_label(key: &str) -> &str {
    if key.trim().is_empty() {
        "未命名章节"
    } else {
        key.trim()
    }
}

fn title_or_fallback(title: &str) -> &str {
    if title.trim().is_empty() {
        "未命名草稿"
    } else {
        title.trim()
    }
}

fn short_time(value: &str) -> String {
    let rest = value
        .split_once(' ')
        .map(|(_, time)| time)
        .or_else(|| value.split_once('T').map(|(_, time)| time))
        .unwrap_or(value);
    rest.chars().take(5).collect()
}

fn truncate(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }
    let shortened: String = trimmed.chars().take(limit).collect();
    format!("{shortened}…")
}

impl Page {
    fn section_index(&self) -> Option<usize> {
        self.section_list
            .selected_row()
            .map(|row| row.index().max(0) as usize)
    }

    fn current_section(&self) -> Option<(String, String)> {
        let draft_id = self
            .draft
            .borrow()
            .as_ref()
            .map(|draft| draft.id.clone())
            .filter(|id| !id.trim().is_empty())?;
        let index = self.section_index()?;
        let key = self
            .sections
            .borrow()
            .get(index)
            .map(|section| section.key.clone())
            .filter(|key| !key.trim().is_empty())?;
        Some((key, draft_id))
    }
}

fn section_row(section: &DraftSection) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(true);
    let body = gtk::Box::new(Orientation::Vertical, 2);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    body.set_margin_start(4);
    body.set_margin_end(4);
    let title = gtk::Label::new(Some(if section.title.trim().is_empty() {
        section_label(&section.key)
    } else {
        section.title.trim()
    }));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    body.append(&title);
    let meta = gtk::Label::new(Some(&format!(
        "{} · {} 字",
        section.key,
        section.word_count.unwrap_or_default()
    )));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    body.append(&meta);
    row.set_child(Some(&body));
    row
}

fn scrolled(child: &impl IsA<gtk::Widget>, height: i32) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_min_content_height(height);
    scroll.set_vexpand(true);
    scroll.set_has_frame(false);
    scroll.set_child(Some(child));
    scroll
}

fn section_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("card-title");
    label.set_xalign(0.0);
    label
}

fn hint_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(24);
    label
}

fn hint_row(text: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let label = hint_label(text);
    label.set_margin_top(8);
    label.set_margin_bottom(8);
    label.set_margin_start(6);
    label.set_margin_end(6);
    row.set_child(Some(&label));
    row
}

fn set_status(page: &Page, text: &str, error: bool) {
    page.status.set_text(text);
    page.status.remove_css_class("library-status-error");
    page.status.remove_css_class("library-status-warning");
    if error {
        page.status.add_css_class("library-status-warning");
    }
}

fn user_message(error: &CoreError) -> String {
    error.user_message().to_string()
}

fn clear_all(page: &Rc<Page>) {
    clear_list(&page.section_list);
    clear_list(&page.diagnostics);
    page.diagnostic_counts.set_text("尚未选择章节。");
    page.sections.borrow_mut().clear();
    page.draft.replace(None);
    clear_ledger(page);
}

fn clear_ledger(page: &Rc<Page>) {
    clear_list(&page.suggestions);
    clear_list(&page.events);
    clear_box(&page.provenance);
}

fn clear_list(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_kind_and_severity_labels_cover_contract() {
        let kinds = [
            ("long_sentence", "长句"),
            ("hedge_stack", "模糊限定"),
            ("stock_phrase", "套语"),
            ("list_of_three", "三项并列"),
            ("invented", "诊断"),
        ];
        for (kind, expected) in kinds {
            assert_eq!(diagnostic_kind_label(kind), expected, "{kind}");
        }
        assert_eq!(severity_label("warn"), "警告");
        assert_eq!(severity_label("info"), "提示");
        assert_eq!(severity_label("mystery"), "诊断");
        assert_eq!(severity_chip("warn"), "chip-live");
        assert_eq!(severity_chip("info"), "chip-outline");
    }

    #[test]
    fn suggestion_status_source_and_provenance_labels_cover_contract() {
        let statuses = [
            ("pending", "待处理"),
            ("accepted", "已接受"),
            ("rejected", "已拒绝"),
            ("stale", "未应用（原文已改动）"),
            ("invented", "未知状态"),
        ];
        for (status, expected) in statuses {
            assert_eq!(suggestion_status_label(status), expected, "{status}");
        }
        assert_eq!(source_label("rule"), "规则引擎");
        assert_eq!(source_label("ai"), "AI");
        assert_eq!(source_label("manual"), "手工");
        assert_eq!(source_label("invented"), "其他来源");
        assert_eq!(provenance_label("ai_draft"), "AI 草稿");
        assert_eq!(provenance_label("human_edited"), "人工改写");
        assert_eq!(provenance_label("mixed"), "人机混合");
        assert_eq!(provenance_label("accepted_suggestion"), "接受建议");
        assert_eq!(provenance_label("invented"), "未追踪");
        assert_eq!(event_kind_label("created"), "已生成");
        assert_eq!(event_kind_label("accepted"), "已接受");
        assert_eq!(event_kind_label("rejected"), "已拒绝");
        assert_eq!(event_kind_label("stale"), "已过期");
        assert_eq!(truncate("一二三四五", 3), "一二三…");
        assert_eq!(truncate(" 短 ", 10), "短");
    }
}
