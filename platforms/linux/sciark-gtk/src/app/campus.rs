//! M2.4 / M2.5 campus UI.
//!
//! The embedded campus browser lives in [`super::campus_browser`] (WebKitGTK
//! 6.0 / GTK 4). This module keeps the M2.4 school picker, the derived
//! `campus-db-N` entry list, and the M2.5 page-schema manager (import JSON,
//! probe-generated rules, saved rules). Entry rows can either open the in-app
//! browser or fall back to the system browser.
//!
//! All state-changing work goes through `CoreClient` -> core. In particular we
//! never clear the selected school by writing `campus.school: null`: core 0.9.0
//! has no method for that, and the setting belongs to core.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use serde_json::Value;

use super::AppState;
use crate::backend::ai;
use crate::backend::{
    parse_campus_page_schema, CampusPageSchema, CampusSchoolSelection, CampusSchoolSummary,
    CampusSource, CoreError, ProjectSummary, CAMPUS_PAGE_FIELDS,
};

const SEARCH_LIMIT: u32 = 30;
const SEARCH_DELAY_MS: u64 = 280;
const MAX_JSON_BYTES: u64 = 2 * 1024 * 1024;

const SAMPLE_PAGE_SCHEMA: &str = r#"{
  "school": "青岛科技大学",
  "source": "campus-db-1",
  "platformId": "example",
  "url": "https://example.edu/search",
  "title": "示例检索页",
  "queryInputSelector": "input[name=q]",
  "submitSelector": "button[type=submit]",
  "itemSelector": "li.result",
  "titleSelector": "a.title",
  "linkSelector": "a.title",
  "authorsSelector": ".authors",
  "yearSelector": ".year",
  "venueSelector": ".venue",
  "abstractSelector": ".abstract",
  "nextPageSelector": "a.next",
  "generatedBy": "user",
  "confidence": 1.0,
  "aiModel": "",
  "capturedAt": "2026-11-22T00:00:00.000Z",
  "notes": "手工录入的 Gate M4 规则示例"
}"#;

const SAMPLE_PROBE: &str = r#"{
  "url": "https://example.edu/search?q=graph",
  "title": "示例检索页",
  "source": "campus-db-1",
  "platformId": "example",
  "loginWall": false,
  "captcha": false,
  "forms": [
    {
      "selector": "form#search",
      "action": "/search",
      "method": "get",
      "inputs": [
        {"name": "q", "type": "search", "placeholder": "检索", "selector": "input[name=q]"}
      ]
    }
  ],
  "candidates": [
    {"selector": "li.result", "count": 10, "sampleTitles": ["图学习综述"]}
  ],
  "text": "检索结果列表",
  "capturedAt": "2026-11-22T00:00:00.000Z"
}"#;

/// M2.4: campus sources, with a current-school card and core-derived WebVPN URLs.
///
/// Entry rows open the in-app WebKitGTK browser ([`super::campus_browser`]) or,
/// as a fallback, the system browser.
pub fn open_campus_sources(
    state: &Rc<AppState>,
    project: Option<&ProjectSummary>,
    anchor: &impl IsA<gtk::Widget>,
) {
    let window = dialog_window(anchor, "校园认证源 · M2.4", 760, 800);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(14);
    outer.set_margin_bottom(14);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    let title = gtk::Label::new(Some("校园认证源"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    outer.append(&title);

    let note = gtk::Label::new(Some(
        "入口可在应用内「校园登录」窗口打开（GTK 内嵌 WebKitGTK 6.0）：完成学校登录、检索后直接提取文献并收入当前课题。\
         也可以用系统浏览器打开，再用 legacy desktop 端导出的 RIS 回到「已收入文献」导入。\
         SciArk 不保存校园账号、Cookie 或 WebVPN 会话；本机只记录登录状态与时间。",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("muted");
    note.add_css_class("caption");
    outer.append(&note);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 2);
    card.add_css_class("panel");
    card.set_margin_top(4);
    card.set_margin_bottom(2);
    let card_label = gtk::Label::new(None);
    card_label.set_xalign(0.0);
    card_label.set_wrap(true);
    card_label.set_selectable(true);
    card.append(&card_label);
    outer.append(&card);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let choose = gtk::Button::with_label("选择学校…");
    choose.set_widget_name("campus-choose-school");
    let refresh = gtk::Button::with_label("刷新入口");
    refresh.set_widget_name("campus-refresh-sources");
    actions.append(&choose);
    actions.append(&refresh);
    outer.append(&actions);

    let hint = gtk::Label::new(None);
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("faint");
    hint.add_css_class("caption");
    outer.append(&hint);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("library-list");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    scroller.set_has_frame(true);
    outer.append(&scroller);

    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.add_css_class("muted");
    status.add_css_class("caption");
    outer.append(&status);

    let close = gtk::Button::with_label("关闭");
    close.set_halign(gtk::Align::End);
    outer.append(&close);
    window.set_child(Some(&outer));

    let reload: Rc<dyn Fn()> = {
        let state = state.clone();
        let project = project.cloned();
        let card_label = card_label.clone();
        let hint = hint.clone();
        let list = list.clone();
        let status = status.clone();
        let window = window.clone();
        Rc::new(move || {
            clear_children(&list);
            let (selection, selection_error) = match state.client.selected_campus_school() {
                Ok(selection) => (selection, None),
                Err(error) => (
                    None,
                    Some(format!(
                        "无法读取当前学校：{}",
                        core_hint(&error, "sciark-core 0.8.0+")
                    )),
                ),
            };
            if let Some(message) = &selection_error {
                card_label.set_text(message);
                hint.set_text("选校不可用；下面仍显示 M2.3 校园目录地址。");
                set_status(&status, message, true);
            } else {
                card_label.set_text(&school_card_text(selection.as_ref()));
                if selection.is_some() {
                    hint.set_text(
                        "带「WebVPN 派生」标记的入口来自 core 的学校模板；未标记的入口仍是目录地址。",
                    );
                } else {
                    hint.set_text(
                        "尚未选择学校：当前使用 M2.3 校园目录地址。先点「选择学校…」，core 会派生 WebVPN 入口。",
                    );
                }
            }

            let sources = match state.client.campus_sources() {
                Ok(sources) => sources,
                Err(error) => {
                    set_status(
                        &status,
                        &format!("无法读取校园源：{}", error.user_message()),
                        true,
                    );
                    return;
                }
            };
            let total = sources.len();
            let mut derived = 0usize;
            for source in sources {
                let derived_url = selection
                    .as_ref()
                    .and_then(|selection| selection.template(&source.id))
                    .map(str::to_string);
                if derived_url.is_some() {
                    derived += 1;
                }
                let url = derived_url
                    .as_deref()
                    .or(source.search_url.as_deref())
                    .map(campus_entry_url);
                list.append(&campus_source_row(
                    &source,
                    url.as_deref(),
                    derived_url.is_some(),
                    &state,
                    project.as_ref(),
                    &window,
                ));
            }
            if selection_error.is_none() {
                set_status(
                    &status,
                    &format!("共 {total} 个校园源；其中 {derived} 个使用该校派生入口。"),
                    false,
                );
            }
        })
    };

    choose.connect_clicked({
        let state = state.clone();
        let choose = choose.clone();
        let reload = reload.clone();
        move |_| {
            let reload = reload.clone();
            open_school_picker(
                &state,
                &choose,
                Some(Rc::new(move || reload()) as Rc<dyn Fn()>),
            );
        }
    });
    refresh.connect_clicked({
        let reload = reload.clone();
        move |_| reload()
    });
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    reload();
    window.present();
}

fn campus_source_row(
    source: &CampusSource,
    url: Option<&str>,
    derived: bool,
    state: &Rc<AppState>,
    project: Option<&ProjectSummary>,
    window: &gtk::Window,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_top(4);
    row.set_margin_bottom(4);
    row.set_margin_start(6);
    row.set_margin_end(6);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(&source.label));
    name.set_xalign(0.0);
    let meta = gtk::Label::new(Some(&source.group));
    meta.set_xalign(0.0);
    meta.add_css_class("muted");
    meta.add_css_class("caption");
    text.append(&name);
    text.append(&meta);
    row.append(&text);

    if derived {
        let badge = gtk::Label::new(Some("WebVPN 派生"));
        badge.add_css_class("chip");
        badge.add_css_class("chip-outline");
        row.append(&badge);
    }

    match url {
        Some(url) if !url.trim().is_empty() => {
            let url = url.to_string();
            let in_app = gtk::Button::with_label("在应用内打开");
            in_app.set_tooltip_text(Some(
                "在本应用的 WebKitGTK 窗口中打开：可登录学校、检索并直接提取文献",
            ));
            in_app.connect_clicked({
                let state = state.clone();
                let project = project.cloned();
                let window = window.clone();
                let source_id = source.id.clone();
                let url = url.clone();
                move |_| {
                    super::campus_browser::open(
                        &state,
                        project.as_ref(),
                        Some(&source_id),
                        Some(&url),
                        &window,
                    );
                }
            });
            let external = gtk::Button::with_label("系统浏览器");
            external.set_tooltip_text(Some(&url));
            external.connect_clicked({
                let window = window.clone();
                move |_| open_external(&window, &url)
            });
            row.append(&in_app);
            row.append(&external);
        }
        _ => {
            let manual = gtk::Label::new(Some("需手动进入"));
            manual.add_css_class("faint");
            row.append(&manual);
        }
    }
    row
}

/// M2.4: search schools and apply one; core persists the selection.
pub fn open_school_picker(
    state: &Rc<AppState>,
    anchor: &impl IsA<gtk::Widget>,
    on_applied: Option<Rc<dyn Fn()>>,
) {
    let window = dialog_window(anchor, "选择学校 · M2.4", 760, 700);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(14);
    outer.set_margin_bottom(14);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    let title = gtk::Label::new(Some("选择学校"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    outer.append(&title);

    let note = gtk::Label::new(Some(
        "检索走 core 的校园注册表，应用后 core 会把选校结果写入 settings.json 的 campus.school。\
         派生 WebVPN 入口默认在应用内「校园登录」窗口打开，也可以改用系统浏览器。",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("muted");
    note.add_css_class("caption");
    outer.append(&note);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 2);
    card.add_css_class("panel");
    let card_label = gtk::Label::new(None);
    card_label.set_xalign(0.0);
    card_label.set_wrap(true);
    card_label.set_selectable(true);
    card.append(&card_label);
    outer.append(&card);

    let entry = gtk::SearchEntry::new();
    entry.set_placeholder_text(Some("输入校名、别名或域名，例如：青岛科技 / qust.edu.cn"));
    entry.set_widget_name("campus-school-search");
    outer.append(&entry);

    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.add_css_class("muted");
    status.add_css_class("caption");
    outer.append(&status);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("library-list");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    scroller.set_has_frame(true);
    outer.append(&scroller);

    let close = gtk::Button::with_label("关闭");
    close.set_halign(gtk::Align::End);
    outer.append(&close);
    window.set_child(Some(&outer));

    match state.client.selected_campus_school() {
        Ok(selection) => card_label.set_text(&school_card_text(selection.as_ref())),
        Err(error) => card_label.set_text(&format!(
            "无法读取当前学校：{}",
            core_hint(&error, "sciark-core 0.8.0+")
        )),
    }
    set_status(
        &status,
        "输入至少 2 个字符开始检索；结果来自 core 的校园注册表。",
        false,
    );

    let timer: Rc<RefCell<Option<gtk::glib::SourceId>>> = Rc::new(RefCell::new(None));
    entry.connect_changed({
        let state = state.clone();
        let list = list.clone();
        let status = status.clone();
        let card_label = card_label.clone();
        let timer = timer.clone();
        let on_applied = on_applied.clone();
        move |entry| {
            if let Some(source) = timer.borrow_mut().take() {
                source.remove();
            }
            let query = entry.text().trim().to_string();
            clear_children(&list);
            if query.chars().count() < 2 {
                set_status(&status, "输入至少 2 个字符开始检索。", false);
                return;
            }
            let state = state.clone();
            let list = list.clone();
            let status = status.clone();
            let card_label = card_label.clone();
            let timer_cb = timer.clone();
            let on_applied = on_applied.clone();
            let source = gtk::glib::timeout_add_local_once(
                Duration::from_millis(SEARCH_DELAY_MS),
                move || {
                    *timer_cb.borrow_mut() = None;
                    run_school_search(&state, &query, &list, &status, &card_label, on_applied);
                },
            );
            *timer.borrow_mut() = Some(source);
        }
    });

    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    window.present();
}

fn run_school_search(
    state: &Rc<AppState>,
    query: &str,
    list: &gtk::ListBox,
    status: &gtk::Label,
    card_label: &gtk::Label,
    on_applied: Option<Rc<dyn Fn()>>,
) {
    clear_children(list);
    set_status(status, &format!("正在检索「{query}」…"), false);
    match state.client.search_campus_schools(query, SEARCH_LIMIT) {
        Ok(result) => {
            let total = result.total;
            let shown = result.schools.len();
            if result.schools.is_empty() {
                set_status(
                    status,
                    &format!("没有找到匹配的学校（总计 {total} 条）。试试域名或别名。"),
                    false,
                );
                return;
            }
            for school in &result.schools {
                list.append(&school_row(
                    school,
                    state,
                    status,
                    card_label,
                    on_applied.clone(),
                ));
            }
            let more = if total as usize > shown {
                format!("，显示前 {shown} 条")
            } else {
                String::new()
            };
            set_status(status, &format!("命中 {total} 条{more}。"), false);
        }
        Err(error) => set_status(
            status,
            &format!("检索学校失败：{}", core_hint(&error, "sciark-core 0.8.0+")),
            true,
        ),
    }
}

fn school_row(
    school: &CampusSchoolSummary,
    state: &Rc<AppState>,
    status: &gtk::Label,
    card_label: &gtk::Label,
    on_applied: Option<Rc<dyn Fn()>>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 3);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    row.set_margin_start(6);
    row.set_margin_end(6);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let name = gtk::Label::new(Some(&school.name));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.add_css_class("library-title");
    head.append(&name);

    let access = gtk::Label::new(Some(school.access_label()));
    access.add_css_class("chip");
    head.append(&access);

    let entry_count = gtk::Label::new(Some(&format!("{} 个入口", school.entry_count)));
    entry_count.add_css_class("chip");
    entry_count.add_css_class("chip-outline");
    head.append(&entry_count);

    let apply = gtk::Button::with_label("使用该校");
    apply.set_sensitive(!school.name.trim().is_empty());
    head.append(&apply);
    row.append(&head);

    let meta = gtk::Label::new(Some(&school_meta(school)));
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.add_css_class("muted");
    meta.add_css_class("caption");
    row.append(&meta);

    apply.connect_clicked({
        let state = state.clone();
        let status = status.clone();
        let card_label = card_label.clone();
        let name = school.name.clone();
        let on_applied = on_applied.clone();
        move |_| {
            set_status(&status, &format!("正在应用「{name}」…"), false);
            match state.client.apply_campus_school(&name) {
                Ok(selection) => {
                    card_label.set_text(&school_card_text(Some(&selection)));
                    set_status(
                        &status,
                        &format!(
                            "已应用「{}」：core 派生了 {} 条入口。回到校园源列表即可看到 WebVPN 派生地址。",
                            selection.name,
                            selection.derived_count()
                        ),
                        false,
                    );
                    if let Some(callback) = on_applied.as_ref() {
                        callback();
                    }
                }
                Err(error) => set_status(
                    &status,
                    &format!(
                        "应用学校失败：{}",
                        core_hint(&error, "sciark-core 0.8.0+")
                    ),
                    true,
                ),
            }
        }
    });
    row
}

/// M2.5: manage Gate M4 page schemas and propose one from a pasted probe fixture.
pub fn open_page_schemas(state: &Rc<AppState>, anchor: &impl IsA<gtk::Widget>) {
    let window = dialog_window(anchor, "校园页面规则 · M2.5", 940, 820);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(12);
    outer.set_margin_bottom(12);
    outer.set_margin_start(14);
    outer.set_margin_end(14);

    let title = gtk::Label::new(Some("校园页面规则（Gate M4）"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    outer.append(&title);

    let note = gtk::Label::new(Some(
        "GTK 4 没有可用的 WebKitGTK 6.0 Rust 绑定，所以本期没有内嵌校园浏览器，也不能在应用内探测页面 DOM。\
         规则可以手工粘贴/导入，或从 legacy desktop 端采集的探测 fixture 生成；规则本身由 core 持久化。",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("muted");
    note.add_css_class("caption");
    outer.append(&note);

    let notebook = gtk::Notebook::new();
    notebook.set_vexpand(true);
    outer.append(&notebook);

    // ---- saved schemas -------------------------------------------------
    let saved_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    saved_page.set_margin_top(10);
    saved_page.set_margin_bottom(10);
    saved_page.set_margin_start(10);
    saved_page.set_margin_end(10);

    let saved_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let saved_title = gtk::Label::new(Some("已保存规则"));
    saved_title.set_xalign(0.0);
    saved_title.set_hexpand(true);
    saved_head.append(&saved_title);
    let saved_refresh = gtk::Button::with_label("刷新");
    saved_head.append(&saved_refresh);
    saved_page.append(&saved_head);

    let saved_status = gtk::Label::new(None);
    saved_status.set_xalign(0.0);
    saved_status.set_wrap(true);
    saved_status.add_css_class("muted");
    saved_status.add_css_class("caption");
    saved_page.append(&saved_status);

    let saved_list = gtk::ListBox::new();
    saved_list.set_selection_mode(gtk::SelectionMode::None);
    saved_list.add_css_class("library-list");
    let saved_scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&saved_list)
        .build();
    saved_scroller.set_has_frame(true);
    saved_page.append(&saved_scroller);
    notebook.append_page(&saved_page, Some(&gtk::Label::new(Some("已保存规则"))));

    // ---- import JSON ---------------------------------------------------
    let import_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    import_page.set_margin_top(10);
    import_page.set_margin_bottom(10);
    import_page.set_margin_start(10);
    import_page.set_margin_end(10);

    let import_note = gtk::Label::new(Some(
        "粘贴或导入一条 CampusPageSchema。保存前会先做本地校验；id 留空时由 core 生成 UUID。\
         同一 id 再次保存会覆盖旧规则。",
    ));
    import_note.set_xalign(0.0);
    import_note.set_wrap(true);
    import_note.add_css_class("muted");
    import_note.add_css_class("caption");
    import_page.append(&import_note);

    let fields_note = gtk::Label::new(Some(&format!(
        "十项选择器：{}。另需 url、generatedBy（heuristic / ai / user）与 confidence（0–1）。",
        CAMPUS_PAGE_FIELDS.join("、")
    )));
    fields_note.set_xalign(0.0);
    fields_note.set_wrap(true);
    fields_note.add_css_class("faint");
    fields_note.add_css_class("caption");
    import_page.append(&fields_note);

    let import_view = gtk::TextView::new();
    import_view.set_monospace(true);
    import_view.set_wrap_mode(gtk::WrapMode::WordChar);
    import_view.set_top_margin(6);
    import_view.set_bottom_margin(6);
    import_view.set_left_margin(6);
    import_view.set_right_margin(6);
    let import_scroller = gtk::ScrolledWindow::builder()
        .min_content_height(300)
        .vexpand(true)
        .child(&import_view)
        .build();
    import_scroller.set_has_frame(true);
    import_page.append(&import_scroller);

    let import_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let import_file = gtk::Button::with_label("从文件导入…");
    let import_sample = gtk::Button::with_label("填入契约示例");
    let import_validate = gtk::Button::with_label("校验");
    let import_save = gtk::Button::with_label("校验并保存");
    import_buttons.append(&import_file);
    import_buttons.append(&import_sample);
    import_buttons.append(&import_validate);
    import_buttons.append(&import_save);
    import_page.append(&import_buttons);

    let import_status = gtk::Label::new(None);
    import_status.set_xalign(0.0);
    import_status.set_wrap(true);
    import_status.add_css_class("muted");
    import_status.add_css_class("caption");
    import_page.append(&import_status);
    notebook.append_page(&import_page, Some(&gtk::Label::new(Some("导入 JSON"))));

    // ---- propose from probe -------------------------------------------
    let probe_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    probe_page.set_margin_top(10);
    probe_page.set_margin_bottom(10);
    probe_page.set_margin_start(10);
    probe_page.set_margin_end(10);

    let probe_note = gtk::Label::new(Some(
        "探测 fixture 是 legacy desktop 端采集的页面快照（url / forms / candidates）。\
         GTK 只把 JSON 交给 core 的启发式生成器，不在本地打开网页。",
    ));
    probe_note.set_xalign(0.0);
    probe_note.set_wrap(true);
    probe_note.add_css_class("muted");
    probe_note.add_css_class("caption");
    probe_page.append(&probe_note);

    let probe_view = gtk::TextView::new();
    probe_view.set_monospace(true);
    probe_view.set_wrap_mode(gtk::WrapMode::WordChar);
    probe_view.set_top_margin(6);
    probe_view.set_bottom_margin(6);
    probe_view.set_left_margin(6);
    probe_view.set_right_margin(6);
    let probe_scroller = gtk::ScrolledWindow::builder()
        .min_content_height(170)
        .child(&probe_view)
        .build();
    probe_scroller.set_has_frame(true);
    probe_page.append(&probe_scroller);

    let probe_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let probe_file = gtk::Button::with_label("从文件导入探测…");
    let probe_sample = gtk::Button::with_label("填入示例探测");
    let probe_generate = gtk::Button::with_label("生成规则");
    probe_buttons.append(&probe_file);
    probe_buttons.append(&probe_sample);
    probe_buttons.append(&probe_generate);
    probe_page.append(&probe_buttons);

    let probe_status = gtk::Label::new(None);
    probe_status.set_xalign(0.0);
    probe_status.set_wrap(true);
    probe_status.add_css_class("muted");
    probe_status.add_css_class("caption");
    probe_page.append(&probe_status);

    let generated_heading = gtk::Label::new(Some("生成的规则"));
    generated_heading.set_xalign(0.0);
    generated_heading.add_css_class("library-title");
    probe_page.append(&generated_heading);

    let generated_view = gtk::TextView::new();
    generated_view.set_monospace(true);
    generated_view.set_editable(false);
    generated_view.set_cursor_visible(false);
    generated_view.set_wrap_mode(gtk::WrapMode::WordChar);
    generated_view.set_top_margin(6);
    generated_view.set_bottom_margin(6);
    generated_view.set_left_margin(6);
    generated_view.set_right_margin(6);
    let generated_scroller = gtk::ScrolledWindow::builder()
        .min_content_height(180)
        .child(&generated_view)
        .build();
    generated_scroller.set_has_frame(true);
    probe_page.append(&generated_scroller);

    let generated_save = gtk::Button::with_label("保存生成的规则");
    generated_save.set_sensitive(false);
    generated_save.set_halign(gtk::Align::Start);
    let probe_refine = gtk::Button::with_label("用 AI 细化");
    probe_refine.set_widget_name("campus-ai-refine");
    probe_refine.add_css_class("suggested-action");
    probe_refine.set_sensitive(false);
    let generated_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    generated_actions.append(&generated_save);
    generated_actions.append(&probe_refine);
    probe_page.append(&generated_actions);
    notebook.append_page(&probe_page, Some(&gtk::Label::new(Some("探测生成"))));

    let close = gtk::Button::with_label("关闭");
    close.set_halign(gtk::Align::End);
    outer.append(&close);
    window.set_child(Some(&outer));

    let reload_holder: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let reload: Rc<dyn Fn()> = {
        let state = state.clone();
        let saved_list = saved_list.clone();
        let saved_status = saved_status.clone();
        let holder = reload_holder.clone();
        Rc::new(move || {
            reload_page_schemas(&state, &saved_list, &saved_status, &holder);
        })
    };
    *reload_holder.borrow_mut() = Some(reload.clone());

    saved_refresh.connect_clicked({
        let reload = reload.clone();
        move |_| reload()
    });
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    // import tab actions
    import_file.connect_clicked({
        let window = window.clone();
        let view = import_view.clone();
        let status = import_status.clone();
        move |_| {
            choose_json_file(&window, "导入页面规则 JSON", {
                let view = view.clone();
                let status = status.clone();
                move |result| match result {
                    Ok(text) => {
                        view.buffer().set_text(&text);
                        set_status(&status, "已载入 JSON；可先点「校验」。", false);
                    }
                    Err(error) => set_status(&status, &error, true),
                }
            });
        }
    });
    import_sample.connect_clicked({
        let view = import_view.clone();
        let status = import_status.clone();
        move |_| {
            view.buffer().set_text(SAMPLE_PAGE_SCHEMA);
            set_status(&status, "已填入示例规则；可直接「校验并保存」。", false);
        }
    });
    import_validate.connect_clicked({
        let view = import_view.clone();
        let status = import_status.clone();
        move |_| match parse_import_view(&view) {
            Ok(schema) => set_status(&status, &schema_summary(&schema), false),
            Err(errors) => set_status(&status, &errors.join("\n"), true),
        }
    });
    import_save.connect_clicked({
        let state = state.clone();
        let view = import_view.clone();
        let status = import_status.clone();
        let reload = reload.clone();
        let notebook = notebook.clone();
        move |_| match parse_import_view(&view) {
            Err(errors) => set_status(&status, &errors.join("\n"), true),
            Ok(schema) => match state.client.save_campus_page_schema(&schema) {
                Ok((saved, _)) => {
                    set_status(
                        &status,
                        &format!(
                            "已保存「{}」，id={}。",
                            schema_heading(&saved),
                            short_id(&saved.id)
                        ),
                        false,
                    );
                    reload();
                    let _ = notebook.set_current_page(Some(0));
                }
                Err(error) => set_status(
                    &status,
                    &format!("保存规则失败：{}", core_hint(&error, "sciark-core 0.9.0+")),
                    true,
                ),
            },
        }
    });

    // probe tab actions
    probe_sample.connect_clicked({
        let view = probe_view.clone();
        let status = probe_status.clone();
        move |_| {
            view.buffer().set_text(SAMPLE_PROBE);
            set_status(&status, "已填入示例探测；点「生成规则」交给 core。", false);
        }
    });
    probe_file.connect_clicked({
        let window = window.clone();
        let view = probe_view.clone();
        let status = probe_status.clone();
        move |_| {
            choose_json_file(&window, "导入探测 fixture JSON", {
                let view = view.clone();
                let status = status.clone();
                move |result| match result {
                    Ok(text) => {
                        view.buffer().set_text(&text);
                        set_status(&status, "已载入探测 JSON；点「生成规则」。", false);
                    }
                    Err(error) => set_status(&status, &error, true),
                }
            });
        }
    });

    let pending: Rc<RefCell<Option<CampusPageSchema>>> = Rc::new(RefCell::new(None));
    let pending_probe: Rc<RefCell<Option<Value>>> = Rc::new(RefCell::new(None));
    probe_generate.connect_clicked({
        let state = state.clone();
        let view = probe_view.clone();
        let status = probe_status.clone();
        let generated_view = generated_view.clone();
        let save_button = generated_save.clone();
        let refine_button = probe_refine.clone();
        let pending = pending.clone();
        let pending_probe = pending_probe.clone();
        move |_| {
            let raw = view.buffer().text(
                &view.buffer().start_iter(),
                &view.buffer().end_iter(),
                false,
            );
            let raw = raw.trim();
            if raw.is_empty() {
                set_status(&status, "先粘贴或导入探测 JSON。", true);
                return;
            }
            let probe: Value = match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => {
                    set_status(&status, &format!("探测 JSON 解析失败：{error}"), true);
                    return;
                }
            };
            match state.client.propose_campus_page_schema(&probe) {
                Ok(proposal) => {
                    let Some(schema) = proposal.schema else {
                        set_status(&status, "core 没有返回规则。", true);
                        return;
                    };
                    let pretty = schema_json(&schema);
                    generated_view.buffer().set_text(&pretty);
                    let mut detail = format!("置信度 {:.2}", proposal.confidence);
                    if !proposal.notes.trim().is_empty() {
                        detail.push_str(" · ");
                        detail.push_str(proposal.notes.trim());
                    }
                    set_status(&status, &format!("已生成规则：{detail}。"), false);
                    *pending.borrow_mut() = Some(schema);
                    *pending_probe.borrow_mut() = Some(probe);
                    save_button.set_sensitive(true);
                    refine_button.set_sensitive(true);
                }
                Err(error) => set_status(
                    &status,
                    &format!("生成规则失败：{}", core_hint(&error, "sciark-core 0.9.0+")),
                    true,
                ),
            }
        }
    });
    // 「用 AI 细化」：只用探测摘要（标题/url/source/表单/候选，绝不含正文）
    // 请求一次 chat.completions，把回复里的选择器按探测白名单过滤后合并到启发式
    // 规则上；任何失败都保留启发式规则不动。
    probe_refine.connect_clicked({
        let state = state.clone();
        let pending = pending.clone();
        let pending_probe = pending_probe.clone();
        let status = probe_status.clone();
        let generated_view = generated_view.clone();
        let refine_button = probe_refine.clone();
        let save_button = generated_save.clone();
        move |_| {
            let schema = pending.borrow().clone();
            let Some(schema) = schema else {
                set_status(&status, "还没有生成的规则；先点「生成规则」。", true);
                return;
            };
            let probe = pending_probe.borrow().clone();
            let Some(probe) = probe else {
                set_status(&status, "没有探测 JSON；先点「生成规则」。", true);
                return;
            };
            let settings = match state.client.ai_settings() {
                Ok(settings) => settings,
                Err(error) => {
                    set_status(
                        &status,
                        &format!(
                            "AI 细化失败：{}（已保留启发式规则）",
                            core_hint(&error, "sciark-core 0.12.0+")
                        ),
                        true,
                    );
                    return;
                }
            };
            if !settings.enabled {
                set_status(
                    &status,
                    "AI 细化失败：AI 尚未启用；先到「设置 → AI」打开「启用 AI」并保存。（已保留启发式规则）",
                    true,
                );
                return;
            }
            let key = match ai::read_ai_key(&state.data_dir) {
                Ok(Some(key)) => key,
                Ok(None) => {
                    set_status(
                        &status,
                        "AI 细化失败：还没有配置密钥；到「设置 → AI」保存密钥（仅本机 0600 文件，不是系统钥匙串）。（已保留启发式规则）",
                        true,
                    );
                    return;
                }
                Err(error) => {
                    set_status(
                        &status,
                        &format!("AI 细化失败：读取密钥失败：{error}（已保留启发式规则）"),
                        true,
                    );
                    return;
                }
            };

            let prompt = ai::refine_prompt(&probe);
            refine_button.set_sensitive(false);
            save_button.set_sensitive(false);
            set_status(
                &status,
                &format!(
                    "正在请求 {} 细化规则（探测摘要 ≤2500 字符，不含正文）…",
                    or_unknown(&settings.model)
                ),
                false,
            );

            let (sender, receiver) = std::sync::mpsc::channel::<Result<ai::ChatReply, ai::AiError>>();
            let request_settings = settings.clone();
            std::thread::spawn(move || {
                let _ = sender.send(ai::chat(
                    &request_settings,
                    &key,
                    &prompt,
                ));
            });

            glib::timeout_add_local(Duration::from_millis(120), {
                let pending = pending.clone();
                let status = status.clone();
                let generated_view = generated_view.clone();
                let refine_button = refine_button.clone();
                let save_button = save_button.clone();
                move || match receiver.try_recv() {
                    Ok(Ok(reply)) => {
                        refine_button.set_sensitive(true);
                        match ai::parse_refinement_reply(&reply.content) {
                            Ok(refinement) => {
                                let outcome =
                                    ai::refine_schema(&probe, &schema, &refinement, &reply.model);
                                generated_view.buffer().set_text(&schema_json(&outcome.schema));
                                *pending.borrow_mut() = Some(outcome.schema);
                                save_button.set_sensitive(true);
                                let mut detail = format!(
                                    "AI 已细化：应用 {} 个字段",
                                    outcome.applied.len()
                                );
                                if !outcome.dropped.is_empty() {
                                    detail.push_str(&format!(
                                        "，丢弃 {} 个不在探测里的选择器",
                                        outcome.dropped.len()
                                    ));
                                }
                                detail.push_str(&format!(
                                    " · {} · {} ms",
                                    or_unknown(&reply.model),
                                    reply.elapsed.as_millis()
                                ));
                                if !outcome.notes.trim().is_empty() {
                                    detail.push_str(&format!(
                                        "。AI 备注：{}",
                                        ai::snippet(&outcome.notes, 240)
                                    ));
                                }
                                detail.push('。');
                                set_status(&status, &detail, false);
                            }
                            Err(error) => {
                                save_button.set_sensitive(true);
                                set_status(
                                    &status,
                                    &format!(
                                        "AI 细化失败：回复不是约定 JSON（{error}），已保留启发式规则。"
                                    ),
                                    true,
                                );
                            }
                        }
                        glib::ControlFlow::Break
                    }
                    Ok(Err(error)) => {
                        refine_button.set_sensitive(true);
                        save_button.set_sensitive(true);
                        set_status(
                            &status,
                            &format!(
                                "AI 细化失败：{}（已保留启发式规则）",
                                error.user_message()
                            ),
                            true,
                        );
                        glib::ControlFlow::Break
                    }
                    Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(TryRecvError::Disconnected) => {
                        refine_button.set_sensitive(true);
                        save_button.set_sensitive(true);
                        set_status(
                            &status,
                            "AI 细化失败：请求线程意外结束，请重试。（已保留启发式规则）",
                            true,
                        );
                        glib::ControlFlow::Break
                    }
                }
            });
        }
    });
    generated_save.connect_clicked({
        let state = state.clone();
        let status = probe_status.clone();
        let save_button = generated_save.clone();
        let refine_button = probe_refine.clone();
        let pending = pending.clone();
        let reload = reload.clone();
        let notebook = notebook.clone();
        move |_| {
            let schema = pending.borrow_mut().take();
            let Some(schema) = schema else {
                set_status(&status, "还没有生成的规则；先点「生成规则」。", true);
                return;
            };
            save_button.set_sensitive(false);
            refine_button.set_sensitive(false);
            match state.client.save_campus_page_schema(&schema) {
                Ok((saved, _)) => {
                    set_status(
                        &status,
                        &format!(
                            "已保存生成的规则「{}」，id={}。",
                            schema_heading(&saved),
                            short_id(&saved.id)
                        ),
                        false,
                    );
                    reload();
                    let _ = notebook.set_current_page(Some(0));
                }
                Err(error) => {
                    set_status(
                        &status,
                        &format!(
                            "保存生成的规则失败：{}",
                            core_hint(&error, "sciark-core 0.9.0+")
                        ),
                        true,
                    );
                    *pending.borrow_mut() = Some(schema);
                    save_button.set_sensitive(true);
                    refine_button.set_sensitive(true);
                }
            }
        }
    });

    reload();
    window.present();
}

fn reload_page_schemas(
    state: &Rc<AppState>,
    list: &gtk::ListBox,
    status: &gtk::Label,
    holder: &Rc<RefCell<Option<Rc<dyn Fn()>>>>,
) {
    clear_children(list);
    match state.client.campus_page_schemas() {
        Ok(schemas) => {
            let count = schemas.len();
            for schema in &schemas {
                list.append(&schema_row(schema, state, status, holder.clone()));
            }
            if count == 0 {
                set_status(
                    status,
                    "还没有规则。可在「导入 JSON」或「探测生成」里创建第一条。",
                    false,
                );
            } else {
                set_status(
                    status,
                    &format!("共 {count} 条规则（core 上限 100 条）。"),
                    false,
                );
            }
        }
        Err(error) => set_status(
            status,
            &format!(
                "读取页面规则失败：{}",
                core_hint(&error, "sciark-core 0.9.0+")
            ),
            true,
        ),
    }
}

fn schema_row(
    schema: &CampusPageSchema,
    state: &Rc<AppState>,
    status: &gtk::Label,
    holder: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    row.set_margin_start(6);
    row.set_margin_end(6);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(Some(&schema_heading(schema)));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.add_css_class("library-title");
    head.append(&title);

    let delete = gtk::Button::with_label("删除");
    delete.add_css_class("destructive-action");
    head.append(&delete);
    row.append(&head);

    let meta = gtk::Label::new(Some(&schema_meta(schema)));
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.add_css_class("muted");
    meta.add_css_class("caption");
    row.append(&meta);

    delete.connect_clicked({
        let state = state.clone();
        let status = status.clone();
        let row = row.clone();
        let id = schema.id.clone();
        let heading = schema_heading(schema);
        move |_| match state.client.delete_campus_page_schema(&id) {
            Ok(result) => {
                let remaining = result.schemas.len();
                if result.deleted {
                    if let Some(parent) = row.parent() {
                        if let Some(list) = parent.downcast_ref::<gtk::ListBox>() {
                            list.remove(&row);
                        }
                    }
                    set_status(
                        &status,
                        &format!(
                            "已删除「{heading}」，id={}；剩余 {remaining} 条。",
                            short_id(&id)
                        ),
                        false,
                    );
                } else {
                    set_status(
                        &status,
                        &format!("「{heading}」已不存在；剩余 {remaining} 条。"),
                        false,
                    );
                }
                let reload = holder.borrow().clone();
                if let Some(reload) = reload {
                    reload();
                }
            }
            Err(error) => set_status(
                &status,
                &format!("删除规则失败：{}", core_hint(&error, "sciark-core 0.9.0+")),
                true,
            ),
        }
    });
    row
}

fn parse_import_view(view: &gtk::TextView) -> Result<CampusPageSchema, Vec<String>> {
    let buffer = view.buffer();
    let raw = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    parse_campus_page_schema(&raw)
}

fn schema_summary(schema: &CampusPageSchema) -> String {
    format!(
        "校验通过：{} · url={} · generatedBy={} · confidence={:.2}。点「校验并保存」写入 core。",
        schema_heading(schema),
        schema.url.trim(),
        schema.generated_by.trim(),
        schema.confidence
    )
}

fn schema_json(schema: &CampusPageSchema) -> String {
    serde_json::to_string_pretty(schema).unwrap_or_else(|_| "{}".to_string())
}

fn schema_heading(schema: &CampusPageSchema) -> String {
    let title = schema.title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let url = schema.url.trim();
    if !url.is_empty() {
        return url.to_string();
    }
    "（未命名页面规则）".to_string()
}

fn schema_meta(schema: &CampusPageSchema) -> String {
    let mut parts = Vec::new();
    if !schema.source.trim().is_empty() {
        parts.push(format!("来源 {}", schema.source.trim()));
    }
    if !schema.platform_id.trim().is_empty() {
        parts.push(format!("平台 {}", schema.platform_id.trim()));
    }
    parts.push(format!("generatedBy {}", or_unknown(&schema.generated_by)));
    parts.push(format!("置信度 {:.2}", schema.confidence));
    if !schema.school.trim().is_empty() {
        parts.push(format!("学校 {}", schema.school.trim()));
    }
    parts.push(format!("id {}", short_id(&schema.id)));
    let mut text = parts.join(" · ");
    if !schema.url.trim().is_empty() {
        text.push_str(&format!("\n{}", schema.url.trim()));
    }
    text
}

fn short_id(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return "（空，保存时生成）".to_string();
    }
    if trimmed.chars().count() <= 12 {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(8).collect();
    let tail: String = {
        let chars: Vec<char> = trimmed.chars().collect();
        chars[chars.len().saturating_sub(4)..].iter().collect()
    };
    format!("{head}…{tail}")
}

fn school_card_text(selection: Option<&CampusSchoolSelection>) -> String {
    let Some(selection) = selection else {
        return "当前学校：未选择\n\
                选校后 core 会派生 campus-db-1…30 的 WebVPN 入口。入口可以在应用内「校园登录」窗口（WebKitGTK 6.0）打开，也可以用系统浏览器打开。\n\
                core 没有清除学校的方法，所以这里不提供「清除」；直接改选另一所学校即可覆盖。"
            .to_string();
    };
    format!(
        "当前学校：{}\n\
         WebVPN：{} · 类型/产品：{}\n\
         入口：{} 个已验证入口 · {} 条派生 URL\n\
         CARSI IdP：{}\n\
         派生时间：{}\n\
         更换学校请直接重新选择；core 没有清除学校的方法，本窗口不提供「清除」。",
        selection.name.trim(),
        or_unknown(&selection.vpn_host),
        or_unknown(&selection.vpn_type),
        selection.entries.len(),
        selection.derived_count(),
        or_unknown(&selection.carsi_idp),
        or_unknown(&selection.derived_at),
    )
}

fn school_meta(school: &CampusSchoolSummary) -> String {
    let roots = if school.roots.is_empty() {
        "未登记".to_string()
    } else {
        school.roots.join("、")
    };
    format!(
        "域名：{} · WebVPN：{} · 产品：{}",
        roots,
        or_unknown(&school.vpn_host),
        or_unknown(&school.vpn_product)
    )
}

fn or_unknown(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "未登记"
    } else {
        trimmed
    }
}

/// M2.3 URLs carry a `{q}` placeholder; the campus sources dialog has no query
/// box, so drop the placeholder and its query segment before handing the entry
/// to the in-app browser or the system browser.
pub(super) fn campus_entry_url(raw: &str) -> String {
    let url = raw.trim();
    match url.find("{q}") {
        Some(index) => {
            let prefix = &url[..index];
            let cut = prefix
                .rfind('?')
                .or_else(|| prefix.rfind('&'))
                .or_else(|| prefix.rfind('/'))
                .unwrap_or(prefix.len());
            prefix[..cut].to_string()
        }
        None => url.to_string(),
    }
}

fn core_hint(error: &CoreError, minimum: &str) -> String {
    let message = error.user_message();
    if matches!(
        error.code(),
        Some("method_not_found") | Some("unknown_method")
    ) {
        format!("{message}（需要 {minimum}；当前后端可能仍是旧版 core）")
    } else {
        message
    }
}

fn dialog_window(
    anchor: &impl IsA<gtk::Widget>,
    title: &str,
    width: i32,
    height: i32,
) -> gtk::Window {
    let window = gtk::Window::builder()
        .title(title)
        .default_width(width)
        .default_height(height)
        .modal(true)
        .build();
    if let Some(root) = anchor.root() {
        if let Some(parent) = root.downcast_ref::<gtk::Window>() {
            window.set_transient_for(Some(parent));
        }
    }
    window
}

fn clear_children(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn set_status(label: &gtk::Label, text: &str, is_error: bool) {
    label.set_text(text);
    if is_error {
        label.add_css_class("library-status-error");
    } else {
        label.remove_css_class("library-status-error");
    }
}

fn choose_json_file(
    parent: &gtk::Window,
    title: &str,
    done: impl Fn(Result<String, String>) + 'static,
) {
    let dialog = gtk::FileDialog::builder()
        .title(title)
        .accept_label("打开")
        .modal(true)
        .build();
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("JSON"));
    filter.add_mime_type("application/json");
    filter.add_pattern("*.json");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));

    let parent = parent.clone();
    dialog.open(
        Some(&parent),
        None::<&gtk::gio::Cancellable>,
        move |result| match result {
            Ok(file) => {
                let Some(path) = file.path() else {
                    done(Err("所选文件没有本地路径。".to_string()));
                    return;
                };
                match read_json_file(&path) {
                    Ok(text) => done(Ok(text)),
                    Err(error) => done(Err(error)),
                }
            }
            Err(error) => {
                if !chooser_cancelled(&error) {
                    done(Err(format!("没有选择文件：{error}")));
                }
            }
        },
    );
}

fn chooser_cancelled(error: &gtk::glib::Error) -> bool {
    error.matches(gtk::gio::IOErrorEnum::Cancelled) || error.to_string().contains("Dismissed")
}

fn read_json_file(path: &Path) -> Result<String, String> {
    let metadata = std::fs::metadata(path).map_err(|error| format!("无法读取文件信息：{error}"))?;
    if metadata.len() > MAX_JSON_BYTES {
        return Err(format!(
            "文件过大（{} 字节）；页面规则/探测 fixture 不应超过 {} MiB。",
            metadata.len(),
            MAX_JSON_BYTES / 1024 / 1024
        ));
    }
    std::fs::read_to_string(path).map_err(|error| format!("无法读取文件：{error}"))
}

#[allow(deprecated)]
fn open_external(window: &gtk::Window, url: &str) {
    gtk::show_uri(Some(window), url, gtk::gdk::CURRENT_TIME);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::CoreError;

    fn selection() -> CampusSchoolSelection {
        CampusSchoolSelection {
            name: "青岛科技大学".to_string(),
            roots: vec!["qust.edu.cn".to_string()],
            vpn_host: "wvpn.qust.edu.cn".to_string(),
            vpn_type: "网瑞达 WebVPN (wengine)".to_string(),
            vpn_login: "https://wvpn.qust.edu.cn/login".to_string(),
            carsi_idp: "https://idp.qust.edu.cn/idp/shibboleth".to_string(),
            templates: [(
                "campus-db-1".to_string(),
                "https://wvpn.qust.edu.cn/https/webvpn1".to_string(),
            )]
            .into_iter()
            .collect(),
            entries: [(
                "campus-db-1".to_string(),
                "https://wvpn.qust.edu.cn/1".to_string(),
            )]
            .into_iter()
            .collect(),
            derived_at: "2026-11-22T00:00:00.000Z".to_string(),
        }
    }

    fn summary() -> CampusSchoolSummary {
        CampusSchoolSummary {
            name: "青岛科技大学".to_string(),
            roots: vec!["qust.edu.cn".to_string()],
            vpn_host: "wvpn.qust.edu.cn".to_string(),
            vpn_product: "网瑞达 WebVPN (wengine)".to_string(),
            carsi_idp: "https://idp.qust.edu.cn/idp/shibboleth".to_string(),
            entry_count: 30,
            access: "webvpn".to_string(),
        }
    }

    #[test]
    fn school_card_text_explains_missing_selection_and_no_clear() {
        let text = school_card_text(None);
        assert!(text.contains("未选择"));
        assert!(text.contains("没有清除学校的方法"));
        assert!(text.contains("系统浏览器"));
    }

    #[test]
    fn school_card_text_reports_the_selected_school_fields() {
        let text = school_card_text(Some(&selection()));
        assert!(text.contains("青岛科技大学"));
        assert!(text.contains("wvpn.qust.edu.cn"));
        assert!(text.contains("网瑞达 WebVPN"));
        assert!(text.contains("1 条派生 URL"));
        assert!(text.contains("idp.qust.edu.cn"));
        assert!(text.contains("2026-11-22T00:00:00.000Z"));
    }

    #[test]
    fn school_meta_lists_roots_vpn_host_and_entry_count() {
        let text = school_meta(&summary());
        assert!(text.contains("qust.edu.cn"));
        assert!(text.contains("wvpn.qust.edu.cn"));
        assert!(text.contains("网瑞达 WebVPN"));
    }

    #[test]
    fn core_hint_marks_method_not_found_with_the_required_version() {
        let error = CoreError::Rejected {
            code: "method_not_found".to_string(),
            message: "unknown method".to_string(),
            detail: serde_json::json!({}),
        };
        let text = core_hint(&error, "sciark-core 0.9.0+");
        assert!(text.contains("unknown method"));
        assert!(text.contains("sciark-core 0.9.0+"));
    }

    #[test]
    fn campus_entry_url_drops_the_query_placeholder() {
        assert_eq!(
            campus_entry_url("https://wvpn.qust.edu.cn/https/webvpn1?kw={q}"),
            "https://wvpn.qust.edu.cn/https/webvpn1"
        );
        assert_eq!(
            campus_entry_url("https://example.edu/search"),
            "https://example.edu/search"
        );
    }

    #[test]
    fn schema_heading_and_meta_use_contract_fields() {
        let schema = CampusPageSchema {
            id: "12345678-1234-1234-1234-1234567890ab".to_string(),
            school: "青岛科技大学".to_string(),
            source: "campus-db-1".to_string(),
            platform_id: "example".to_string(),
            url: "https://example.edu/search".to_string(),
            title: "示例检索页".to_string(),
            generated_by: "heuristic".to_string(),
            confidence: 0.7,
            ..CampusPageSchema::default()
        };
        assert_eq!(schema_heading(&schema), "示例检索页");
        let meta = schema_meta(&schema);
        assert!(meta.contains("campus-db-1"));
        assert!(meta.contains("generatedBy heuristic"));
        assert!(meta.contains("置信度 0.70"));
        assert!(meta.contains("12345678…90ab"));
    }

    #[test]
    fn short_id_handles_empty_and_long_ids() {
        assert_eq!(short_id(""), "（空，保存时生成）");
        assert_eq!(short_id("short"), "short");
        assert_eq!(
            short_id("12345678-1234-1234-1234-1234567890ab"),
            "12345678…90ab"
        );
    }

    #[test]
    fn read_json_file_rejects_missing_files() {
        let path = std::env::temp_dir().join("sciark-gtk-campus-missing.json");
        let _ = std::fs::remove_file(&path);
        assert!(read_json_file(&path).is_err());
    }
}
