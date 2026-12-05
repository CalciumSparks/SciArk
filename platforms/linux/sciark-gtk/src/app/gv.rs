//! M10 版本控制（GV-1）。
//!
//! 课题级本地 Git：左栏提交历史，右栏仓库状态与操作，底部审计事件。
//! 仓库与提交都由 core 维护，界面只负责调用七个 `vcs.*` 方法并展示结果；
//! 恢复前必须显式确认，core 会自行做「恢复前自动提交」。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::Orientation;

use crate::backend::{CoreError, ProjectSummary, VcsCommitEntry, VcsEvent, VcsStatus};

use super::AppState;

/// 历史一次拉取的提交数；core 默认 50，与这里的展示一致。
const LOG_LIMIT: u32 = 50;
/// 审计事件一次拉取的数量。
const EVENT_LIMIT: u32 = 20;

struct Page {
    state: Rc<AppState>,
    project_id: String,
    repo_label: gtk::Label,
    branch_label: gtk::Label,
    head_label: gtk::Label,
    state_label: gtk::Label,
    commits_label: gtk::Label,
    init_button: gtk::Button,
    message: gtk::Entry,
    commit_button: gtk::Button,
    diff_button: gtk::Button,
    restore_button: gtk::Button,
    history: gtk::ListBox,
    diff_view: gtk::TextView,
    events: gtk::ListBox,
    status: gtk::Label,
    status_data: RefCell<Option<VcsStatus>>,
    commits: RefCell<Vec<VcsCommitEntry>>,
    selected_hash: RefCell<Option<String>>,
    suppress: Cell<bool>,
}

/// 模块页入口。`parent` 是工作区已经放进滚动容器的纵向盒子。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let toolbar = gtk::Box::new(Orientation::Horizontal, 10);
    let title = gtk::Label::new(Some("版本控制 · 课题本地 Git"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_hexpand(true);
    let refresh = gtk::Button::with_label("刷新");
    refresh.set_widget_name("gv-refresh");
    toolbar.append(&title);
    toolbar.append(&refresh);

    let columns = gtk::Box::new(Orientation::Horizontal, 14);
    columns.set_vexpand(true);

    // ---- 左栏：提交历史 ---------------------------------------------------
    let left = gtk::Box::new(Orientation::Vertical, 8);
    left.set_size_request(250, -1);
    left.append(&section_title("提交历史"));
    let history = gtk::ListBox::new();
    history.set_widget_name("gv-history");
    history.set_selection_mode(gtk::SelectionMode::Single);
    left.append(&scrolled(&history, 300));

    // ---- 右栏：状态卡 + 提交 + 差异 ---------------------------------------
    let right = gtk::Box::new(Orientation::Vertical, 8);
    right.set_hexpand(true);

    let card = gtk::Frame::builder().label("仓库状态").build();
    let card_body = gtk::Box::new(Orientation::Vertical, 6);
    card_body.set_margin_top(8);
    card_body.set_margin_bottom(8);
    card_body.set_margin_start(12);
    card_body.set_margin_end(12);

    let repo_label = value_label("—");
    repo_label.set_selectable(true);
    let branch_label = value_label("—");
    let head_label = value_label("—");
    let state_label = value_label("未初始化");
    let commits_label = value_label("0");

    card_body.append(&status_row("仓库", &repo_label));
    card_body.append(&status_row("分支", &branch_label));
    card_body.append(&status_row("HEAD", &head_label));
    card_body.append(&status_row("工作区", &state_label));
    card_body.append(&status_row("提交数", &commits_label));
    card.set_child(Some(&card_body));
    right.append(&card);

    right.append(&section_title("提交当前版本"));
    let commit_hint = hint_label("说明会写进提交记录；留空时 core 使用「版本快照」。");
    right.append(&commit_hint);
    let commit_row = gtk::Box::new(Orientation::Horizontal, 8);
    let message = gtk::Entry::new();
    message.set_widget_name("gv-message");
    message.set_placeholder_text(Some("提交说明（留空用「版本快照」）"));
    message.set_hexpand(true);
    message.set_sensitive(false);
    let commit_button = gtk::Button::with_label("提交版本");
    commit_button.set_widget_name("gv-commit");
    commit_button.add_css_class("primary");
    commit_button.set_sensitive(false);
    commit_row.append(&message);
    commit_row.append(&commit_button);
    right.append(&commit_row);

    let init_button = gtk::Button::with_label("初始化版本库");
    init_button.set_widget_name("gv-init");
    init_button.set_halign(gtk::Align::Start);
    init_button.set_visible(false);
    right.append(&init_button);

    let action_row = gtk::Box::new(Orientation::Horizontal, 8);
    let diff_button = gtk::Button::with_label("查看差异");
    diff_button.set_widget_name("gv-diff");
    diff_button.set_sensitive(false);
    let restore_button = gtk::Button::with_label("恢复到此版本");
    restore_button.set_widget_name("gv-restore");
    restore_button.set_sensitive(false);
    action_row.append(&diff_button);
    action_row.append(&restore_button);
    right.append(&action_row);

    right.append(&section_title("差异"));
    let diff_view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .build();
    diff_view.set_widget_name("gv-diff-view");
    diff_view.set_monospace(true);
    right.append(&scrolled(&diff_view, 110));

    columns.append(&left);
    columns.append(&gtk::Separator::new(Orientation::Vertical));
    columns.append(&right);

    // ---- 底部：最近事件 ---------------------------------------------------
    let events_title = section_title("最近事件");
    let events = gtk::ListBox::new();
    events.set_widget_name("gv-events");
    events.set_selection_mode(gtk::SelectionMode::None);
    let events_scroll = scrolled(&events, 96);

    let status = hint_label("正在读取版本状态…");
    status.set_widget_name("gv-status");

    parent.append(&toolbar);
    parent.append(&columns);
    parent.append(&events_title);
    parent.append(&events_scroll);
    parent.append(&status);

    let page = Rc::new(Page {
        state: state.clone(),
        project_id: project.id.clone(),
        repo_label,
        branch_label,
        head_label,
        state_label,
        commits_label,
        init_button,
        message,
        commit_button,
        diff_button,
        restore_button,
        history,
        diff_view,
        events,
        status,
        status_data: RefCell::new(None),
        commits: RefCell::new(Vec::new()),
        selected_hash: RefCell::new(None),
        suppress: Cell::new(false),
    });

    {
        let page = page.clone();
        refresh.connect_clicked(move |_| {
            set_status(&page, "正在重新读取版本状态…", false);
            refresh_all(&page);
        });
    }
    {
        let page = page.clone();
        page.init_button
            .clone()
            .connect_clicked(move |_| init_repo(&page));
    }
    {
        let page = page.clone();
        page.commit_button
            .clone()
            .connect_clicked(move |_| commit_now(&page));
    }
    {
        let page = page.clone();
        page.message
            .clone()
            .connect_activate(move |_| commit_now(&page));
    }
    {
        let page = page.clone();
        page.diff_button
            .clone()
            .connect_clicked(move |_| show_diff(&page));
    }
    {
        let page = page.clone();
        page.restore_button
            .clone()
            .connect_clicked(move |_| confirm_restore(&page));
    }
    {
        let page = page.clone();
        page.history.clone().connect_row_selected(move |_, row| {
            if page.suppress.get() {
                return;
            }
            let Some(row) = row else {
                return;
            };
            let index = row.index().max(0) as usize;
            let Some(commit) = page.commits.borrow().get(index).cloned() else {
                return;
            };
            page.selected_hash.replace(Some(commit.hash.clone()));
            page.diff_button.set_sensitive(true);
            page.restore_button.set_sensitive(is_initialized(&page));
            set_status(
                &page,
                &format!(
                    "已选择 {}：{}",
                    commit.short_hash,
                    message_or_placeholder(&commit.message)
                ),
                false,
            );
        });
    }

    refresh_all(&page);
}

// ---------------------------------------------------------------------------
// 数据流
// ---------------------------------------------------------------------------

fn refresh_all(page: &Rc<Page>) -> bool {
    let status = match page.state.client.vcs_status(&page.project_id) {
        Ok(status) => status,
        Err(error) => {
            apply_unavailable(page);
            set_status(
                page,
                &format!("读取版本状态失败：{}", user_message(&error)),
                true,
            );
            return false;
        }
    };
    apply_status(page, &status);

    let log_error = load_log(page).err();
    let events_error = load_events(page).err();
    if let Some(error) = log_error.or(events_error) {
        set_status(page, &error, true);
        return false;
    }
    set_status(page, &status_summary(&status), false);
    true
}

fn apply_unavailable(page: &Rc<Page>) {
    page.status_data.replace(None);
    page.repo_label.set_text("—");
    page.branch_label.set_text("—");
    page.head_label.set_text("—");
    page.state_label.set_text("不可用");
    page.commits_label.set_text("—");
    page.init_button.set_visible(false);
    page.message.set_sensitive(false);
    page.commit_button.set_sensitive(false);
    page.diff_button.set_sensitive(false);
    page.restore_button.set_sensitive(false);
    page.selected_hash.replace(None);
    clear_list(&page.history);
    clear_list(&page.events);
    page.commits.borrow_mut().clear();
    page.history.append(&hint_row("版本状态不可用。"));
    page.events.append(&hint_row("没有可显示的事件。"));
}

fn apply_status(page: &Rc<Page>, status: &VcsStatus) {
    page.repo_label
        .set_text(if status.repo_path.trim().is_empty() {
            "—"
        } else {
            status.repo_path.trim()
        });
    page.branch_label
        .set_text(status.branch.as_deref().unwrap_or("—"));

    let head = match (status.head_short.as_deref(), status.head_message.as_deref()) {
        (Some(short), Some(message)) if !message.trim().is_empty() => {
            format!("{} · {}", short, message.trim())
        }
        (Some(short), _) => short.to_string(),
        _ => "—".to_string(),
    };
    page.head_label.set_text(&head);
    if let Some(at) = status.head_at.as_deref() {
        page.head_label
            .set_tooltip_text(Some(&format!("提交时间：{at}")));
    } else {
        page.head_label.set_tooltip_text(None);
    }

    page.state_label
        .set_text(repo_state_label(status.initialized, status.dirty));
    page.state_label.remove_css_class("chip-live");
    page.state_label.remove_css_class("chip-outline");
    page.state_label
        .add_css_class(if status.initialized && !status.dirty {
            "chip-live"
        } else {
            "chip-outline"
        });
    page.commits_label.set_text(&status.commits.to_string());

    page.init_button.set_visible(!status.initialized);
    page.init_button.set_sensitive(status.git_available);
    let writable = status.initialized && status.git_available;
    page.message.set_sensitive(writable);
    page.commit_button.set_sensitive(writable);
    let has_selection = page.selected_hash.borrow().is_some();
    page.diff_button
        .set_sensitive(status.initialized && has_selection);
    page.restore_button
        .set_sensitive(status.initialized && has_selection);

    page.status_data.replace(Some(status.clone()));
}

fn load_log(page: &Rc<Page>) -> Result<(), String> {
    match page.state.client.vcs_log(&page.project_id, Some(LOG_LIMIT)) {
        Ok(log) => {
            page.commits.replace(log.commits.clone());
            fill_history(page, &log.commits);
            Ok(())
        }
        Err(error) => {
            page.commits.borrow_mut().clear();
            page.selected_hash.replace(None);
            page.diff_button.set_sensitive(false);
            page.restore_button.set_sensitive(false);
            clear_list(&page.history);
            page.history.append(&hint_row(&format!(
                "读取提交历史失败：{}",
                user_message(&error)
            )));
            Err(format!("读取提交历史失败：{}", user_message(&error)))
        }
    }
}

fn fill_history(page: &Rc<Page>, commits: &[VcsCommitEntry]) {
    page.suppress.set(true);
    clear_list(&page.history);
    if commits.is_empty() {
        page.selected_hash.replace(None);
        page.diff_button.set_sensitive(false);
        page.restore_button.set_sensitive(false);
        page.history
            .append(&hint_row("还没有提交。先初始化版本库或提交当前版本。"));
        page.suppress.set(false);
        return;
    }
    for commit in commits {
        page.history.append(&commit_row(commit));
    }
    let selected = page
        .selected_hash
        .borrow()
        .as_deref()
        .and_then(|hash| commits.iter().position(|commit| commit.hash == hash));
    if let Some(index) = selected.or(Some(0)) {
        if let Some(row) = page.history.row_at_index(index as i32) {
            page.history.select_row(Some(&row));
            if page.selected_hash.borrow().is_none() {
                page.selected_hash
                    .replace(Some(commits[index].hash.clone()));
                page.diff_button.set_sensitive(true);
                page.restore_button.set_sensitive(is_initialized(page));
                set_status(
                    page,
                    &format!(
                        "已选择 {}：{}",
                        commits[index].short_hash,
                        message_or_placeholder(&commits[index].message)
                    ),
                    false,
                );
            }
        }
    }
    page.suppress.set(false);
}

fn load_events(page: &Rc<Page>) -> Result<(), String> {
    match page
        .state
        .client
        .vcs_events(&page.project_id, Some(EVENT_LIMIT))
    {
        Ok(events) => {
            clear_list(&page.events);
            if events.events.is_empty() {
                page.events.append(&hint_row("还没有版本控制事件。"));
                return Ok(());
            }
            for event in &events.events {
                page.events.append(&event_row(event));
            }
            Ok(())
        }
        Err(error) => {
            clear_list(&page.events);
            page.events.append(&hint_row(&format!(
                "读取事件失败：{}",
                user_message(&error)
            )));
            Err(format!("读取事件失败：{}", user_message(&error)))
        }
    }
}

// ---------------------------------------------------------------------------
// 操作
// ---------------------------------------------------------------------------

fn init_repo(page: &Rc<Page>) {
    if is_initialized(page) {
        return;
    }
    match page.state.client.vcs_init(&page.project_id) {
        Ok(status) => {
            apply_status(page, &status);
            let notice = format!("版本库已初始化：{}", status_summary(&status));
            if refresh_all(page) {
                set_status(page, &notice, false);
            }
            set_status(page, "版本库已初始化，首个提交是「初始化版本库」。", false);
        }
        Err(error) => set_status(
            page,
            &format!("初始化版本库失败：{}", user_message(&error)),
            true,
        ),
    }
}

fn commit_now(page: &Rc<Page>) {
    if !is_initialized(page) {
        set_status(page, "仓库尚未初始化，先点「初始化版本库」。", true);
        return;
    }
    let message = page.message.text().to_string();
    match page.state.client.vcs_commit(&page.project_id, &message) {
        Ok(result) => {
            if result.created {
                page.message.set_text("");
                let label = result
                    .commit
                    .as_ref()
                    .map(commit_label)
                    .unwrap_or_else(|| "新提交".to_string());
                let notice = format!("已创建提交：{label}");
                if refresh_all(page) {
                    set_status(page, &notice, false);
                }
            } else {
                let label = result
                    .commit
                    .as_ref()
                    .map(commit_label)
                    .unwrap_or_else(|| "当前版本".to_string());
                let notice = format!("工作区与 {label} 一致，core 没有创建新提交。");
                if refresh_all(page) {
                    set_status(page, &notice, false);
                }
            }
        }
        Err(error) => set_status(page, &format!("提交失败：{}", user_message(&error)), true),
    }
}

fn show_diff(page: &Rc<Page>) {
    let Some(commit) = selected_commit(page) else {
        set_status(page, "先在左栏选中一个提交。", true);
        return;
    };
    match page.state.client.vcs_diff(&page.project_id, &commit.hash) {
        Ok(diff) => {
            let buffer = page.diff_view.buffer();
            if diff.patch.trim().is_empty() {
                buffer.set_text("（这个提交没有可显示的补丁。）");
                set_status(
                    page,
                    &format!("{} 没有补丁文本。", commit.short_hash),
                    false,
                );
            } else {
                buffer.set_text(&diff.patch);
                if diff.truncated {
                    let mut text = buffer
                        .text(&buffer.start_iter(), &buffer.end_iter(), false)
                        .to_string();
                    text.push_str("\n…（补丁超过 20000 字符，core 已截断）");
                    buffer.set_text(&text);
                    set_status(
                        page,
                        &format!("已读取 {} 的差异；补丁已截断。", commit.short_hash),
                        true,
                    );
                } else {
                    set_status(
                        page,
                        &format!("已读取 {} 的差异。", commit.short_hash),
                        false,
                    );
                }
            }
        }
        Err(error) => set_status(
            page,
            &format!("读取差异失败：{}", user_message(&error)),
            true,
        ),
    }
}

fn confirm_restore(page: &Rc<Page>) {
    if !is_initialized(page) {
        set_status(page, "仓库尚未初始化。", true);
        return;
    }
    let Some(commit) = selected_commit(page) else {
        set_status(page, "先在左栏选中一个提交。", true);
        return;
    };
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(format!(
            "恢复草稿到 {}「{}」？",
            commit.short_hash,
            message_or_placeholder(&commit.message)
        ))
        .detail(
            "恢复前 core 会先检查工作区：有未提交改动时自动创建「恢复前自动提交」，\
             再用该提交里的 .sciark/state.json 覆盖同名草稿（一次事务内完成）。\n\
             该提交之后新建的草稿不会被删除，引用账本不受影响；恢复本身也会留下\
             一条「恢复到 <短哈希>」提交。",
        )
        .buttons(["取消", "恢复到此版本"])
        .cancel_button(0)
        .default_button(0)
        .build();
    let parent = page.history.root().and_downcast::<gtk::Window>();
    let page_for_dialog = page.clone();
    let commit_for_dialog = commit.clone();
    dialog.choose(
        parent.as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Ok(choice) = result {
                if choice == 1 {
                    restore_now(&page_for_dialog, &commit_for_dialog);
                }
            }
        },
    );
}

fn restore_now(page: &Rc<Page>, commit: &VcsCommitEntry) {
    match page
        .state
        .client
        .vcs_restore(&page.project_id, &commit.hash)
    {
        Ok(result) => {
            page.diff_view.buffer().set_text("");
            let notice = if result.restored {
                let safety = result
                    .safety_commit
                    .as_deref()
                    .map(|hash| format!("；恢复前已自动提交 {hash}"))
                    .unwrap_or_default();
                format!(
                    "已恢复 {} 个草稿到 {}{}。",
                    result.drafts, commit.short_hash, safety
                )
            } else {
                format!("core 没有恢复任何草稿（目标 {}）。", commit.short_hash)
            };
            if refresh_all(page) {
                set_status(page, &notice, false);
            }
        }
        Err(error) => set_status(page, &format!("恢复失败：{}", user_message(&error)), true),
    }
}

// ---------------------------------------------------------------------------
// 标签与控件
// ---------------------------------------------------------------------------

fn is_initialized(page: &Page) -> bool {
    page.status_data
        .borrow()
        .as_ref()
        .map(|status| status.initialized)
        .unwrap_or(false)
}

fn selected_commit(page: &Page) -> Option<VcsCommitEntry> {
    let hash = page.selected_hash.borrow().clone()?;
    page.commits
        .borrow()
        .iter()
        .find(|commit| commit.hash == hash)
        .cloned()
}

fn status_summary(status: &VcsStatus) -> String {
    if !status.git_available {
        return "未检测到 git：版本控制需要本机安装 git 后才能使用。".to_string();
    }
    if !status.initialized {
        return "仓库尚未初始化。点「初始化版本库」创建本地仓库、.gitignore 与首个提交。"
            .to_string();
    }
    format!(
        "分支 {} · {} 个提交 · {}",
        status.branch.as_deref().unwrap_or("—"),
        status.commits,
        repo_state_label(true, status.dirty)
    )
}

fn repo_state_label(initialized: bool, dirty: bool) -> &'static str {
    if !initialized {
        "未初始化"
    } else if dirty {
        "有未提交改动"
    } else {
        "干净"
    }
}

fn event_kind_label(kind: &str) -> &'static str {
    match kind {
        "init" => "已初始化",
        "commit" => "已提交",
        "restore" => "已恢复",
        _ => "事件",
    }
}

fn commit_label(commit: &VcsCommitEntry) -> String {
    format!(
        "{}「{}」",
        commit.short_hash,
        message_or_placeholder(&commit.message)
    )
}

fn message_or_placeholder(message: &str) -> String {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        "（无说明）".to_string()
    } else {
        trimmed.to_string()
    }
}

fn status_row(title: &str, value: &gtk::Label) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    let key = gtk::Label::new(Some(title));
    key.add_css_class("muted");
    key.set_xalign(0.0);
    key.set_size_request(56, -1);
    row.append(&key);
    row.append(value);
    row
}

fn value_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(30);
    label.set_selectable(false);
    label.set_hexpand(true);
    label
}

fn commit_row(commit: &VcsCommitEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&commit.hash);
    row.set_tooltip_text(Some(&format!(
        "{} · {} · {}",
        commit.hash,
        message_or_placeholder(&commit.message),
        commit.at
    )));
    let block = gtk::Box::new(Orientation::Vertical, 3);
    block.set_margin_top(6);
    block.set_margin_bottom(6);
    block.set_margin_start(6);
    block.set_margin_end(6);
    let title = gtk::Label::new(Some(&format!(
        "{}  {}",
        commit.short_hash,
        message_or_placeholder(&commit.message)
    )));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(26);
    let meta = gtk::Label::new(Some(&format!(
        "{} · {}",
        if commit.author.trim().is_empty() {
            "未知作者"
        } else {
            commit.author.trim()
        },
        crate::format::updated_label(&commit.at)
    )));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.set_max_width_chars(26);
    block.append(&title);
    block.append(&meta);
    row.set_child(Some(&block));
    row
}

fn event_row(event: &VcsEvent) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let label = gtk::Label::new(Some(&format!(
        "{} · {} · {}",
        event_kind_label(&event.kind),
        event.message,
        crate::format::updated_label(&event.created_at)
    )));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(56);
    label.set_margin_top(4);
    label.set_margin_bottom(4);
    label.set_margin_start(6);
    label.set_margin_end(6);
    if let Some(hash) = event.hash.as_deref() {
        label.set_tooltip_text(Some(&format!("{hash} · {}", event.event_id)));
    } else {
        label.set_tooltip_text(Some(&event.event_id));
    }
    row.set_child(Some(&label));
    row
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

fn scrolled(child: &impl IsA<gtk::Widget>, height: i32) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_min_content_height(height);
    scroll.set_vexpand(true);
    scroll.set_has_frame(false);
    scroll.set_child(Some(child));
    scroll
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

fn clear_list(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_kind_labels_cover_contract() {
        assert_eq!(event_kind_label("init"), "已初始化");
        assert_eq!(event_kind_label("commit"), "已提交");
        assert_eq!(event_kind_label("restore"), "已恢复");
        assert_eq!(event_kind_label("invented"), "事件");
    }

    #[test]
    fn repo_state_and_status_summary_labels_cover_contract() {
        assert_eq!(repo_state_label(false, false), "未初始化");
        assert_eq!(repo_state_label(true, true), "有未提交改动");
        assert_eq!(repo_state_label(true, false), "干净");

        let mut status = VcsStatus {
            git_available: true,
            ..VcsStatus::default()
        };
        assert!(status_summary(&status).contains("尚未初始化"));

        status.initialized = true;
        status.branch = Some("main".into());
        status.commits = 3;
        status.dirty = true;
        let summary = status_summary(&status);
        assert!(summary.contains("main"));
        assert!(summary.contains("3 个提交"));
        assert!(summary.contains("有未提交改动"));

        let no_git = VcsStatus::default();
        assert!(status_summary(&no_git).contains("未检测到 git"));
    }

    #[test]
    fn module_17_is_versions_and_history() {
        let info = crate::format::module("17");
        assert_eq!(info.code, "17");
        assert_eq!(info.name, "版本控制");
        assert_eq!(info.name_en, "Versions & history");
        assert_eq!(info.milestone, "M10");
        assert!(info.live);
        assert_eq!(crate::format::module("16").name, "结构化分析");
    }
}
