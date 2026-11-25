//! 启动器窗口：品牌说明、新建/打开入口与最近课题列表。

use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::{create_dialog, workspace, AppState};
use crate::backend::ProjectSummary;
use crate::format;

/// 构建启动器并显示。返回窗口，便于截图模式取用。
pub fn present(app: &gtk::Application, state: &Rc<AppState>) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("智研方舟 SciArk")
        .default_width(1_120)
        .default_height(720)
        .build();
    window.add_css_class("sciark-window");

    window.set_titlebar(Some(&build_header(state, &window)));

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body.set_vexpand(true);
    body.append(&build_hero(app, &window, state));
    body.append(&build_recent(app, &window, state));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&body);
    root.append(&build_statusbar(state));
    window.set_child(Some(&root));

    window.present();
    window
}

fn build_header(state: &Rc<AppState>, window: &gtk::ApplicationWindow) -> gtk::HeaderBar {
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);

    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let mark = gtk::Label::new(Some("智研方舟"));
    mark.add_css_class("card-title");
    let slash = gtk::Label::new(Some("SCIARK / LINUX"));
    slash.add_css_class("brand-en");
    brand.append(&mark);
    brand.append(&slash);
    header.pack_start(&brand);

    let backend = gtk::Label::new(Some(&format!(
        "{} · 契约 v{}",
        state.backend_label(),
        state.contract_version
    )));
    backend.add_css_class("pill-version");

    let settings_button = gtk::Button::with_label("设置");
    settings_button.set_widget_name("open-settings");
    settings_button.add_css_class("quiet");
    settings_button.connect_clicked({
        let state = state.clone();
        let window = window.clone();
        move |_| {
            super::settings::open(&state, &window);
        }
    });

    header.pack_end(&super::window_controls(window.upcast_ref()));
    header.pack_end(&backend);
    header.pack_end(&settings_button);
    header
}

fn build_hero(
    app: &gtk::Application,
    window: &gtk::ApplicationWindow,
    state: &Rc<AppState>,
) -> gtk::Box {
    let band = gtk::Box::new(gtk::Orientation::Vertical, 0);
    band.add_css_class("hero-band");
    band.set_size_request(470, -1);
    band.set_vexpand(true);

    let inner = gtk::Box::new(gtk::Orientation::Vertical, 18);
    inner.set_margin_top(38);
    inner.set_margin_bottom(30);
    inner.set_margin_start(38);
    inner.set_margin_end(34);
    inner.set_vexpand(true);

    let brand_block = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let name = gtk::Label::new(Some("智研方舟"));
    name.add_css_class("brand");
    name.set_xalign(0.0);
    let latin = gtk::Label::new(Some("SCIENTIFIC RESEARCH WORKBENCH · 科研工作台"));
    latin.add_css_class("brand-en");
    latin.set_xalign(0.0);
    brand_block.append(&name);
    brand_block.append(&latin);
    inner.append(&brand_block);

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    inner.append(&spacer);

    let copy = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let eyebrow = gtk::Label::new(Some("RECENT PROJECTS / 最近课题"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let title = gtk::Label::new(Some("先定一条航线，\n再把证据放上船。"));
    title.add_css_class("hero-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    let blurb = gtk::Label::new(Some(
        "课题、文献、方案、数据与写作，在同一条研究航线上彼此可见。",
    ));
    blurb.add_css_class("faint");
    blurb.set_xalign(0.0);
    blurb.set_wrap(true);
    copy.append(&eyebrow);
    copy.append(&title);
    copy.append(&blurb);
    inner.append(&copy);

    let actions = gtk::Box::new(gtk::Orientation::Vertical, 9);
    actions.set_margin_top(6);
    let create = gtk::Button::with_label("新建研究课题");
    create.add_css_class("primary");
    create.add_css_class("hero-action");
    connect_create(&create, app, window, state);
    let open = gtk::Button::with_label("打开课题文件…");
    open.add_css_class("hero-action");
    connect_open_file(&open, window, state);
    let demo = gtk::Button::with_label("载入演示课题");
    demo.add_css_class("quiet");
    connect_reload(&demo, window, state);
    actions.append(&create);
    actions.append(&open);
    actions.append(&demo);
    inner.append(&actions);

    let divider = gtk::Box::new(gtk::Orientation::Vertical, 0);
    divider.add_css_class("hairline");
    divider.set_margin_top(8);
    inner.append(&divider);

    let backend = gtk::Label::new(Some(&state.backend_detail()));
    backend.add_css_class("muted");
    backend.set_xalign(0.0);
    backend.set_wrap(true);
    let data_dir = gtk::Label::new(Some(&format!("数据目录 {}", state.data_dir)));
    data_dir.add_css_class("muted");
    data_dir.set_xalign(0.0);
    data_dir.set_wrap(true);
    inner.append(&backend);
    inner.append(&data_dir);

    band.append(&inner);
    band
}

fn build_recent(
    app: &gtk::Application,
    window: &gtk::ApplicationWindow,
    state: &Rc<AppState>,
) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 14);
    panel.set_hexpand(true);
    panel.set_vexpand(true);
    panel.set_margin_top(32);
    panel.set_margin_bottom(24);
    panel.set_margin_start(32);
    panel.set_margin_end(32);

    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let titles = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let title = gtk::Label::new(Some("最近课题"));
    title.add_css_class("section-title");
    title.set_xalign(0.0);
    let eyebrow = gtk::Label::new(Some("RECENT PROJECTS"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    titles.append(&title);
    titles.append(&eyebrow);

    let count = gtk::Label::new(Some(&format!("{} 个课题", state.project_count())));
    count.add_css_class("chip-count");
    count.set_valign(gtk::Align::Center);

    let refresh = gtk::Button::with_label("刷新");
    refresh.add_css_class("quiet");
    refresh.set_valign(gtk::Align::Center);

    heading.append(&titles);
    heading.append(&count);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    heading.append(&spacer);
    heading.append(&refresh);
    panel.append(&heading);

    let rule = gtk::Box::new(gtk::Orientation::Vertical, 0);
    rule.add_css_class("hairline");
    panel.append(&rule);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_activate_on_single_click(true);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&list)
        .build();
    scroll.set_has_frame(false);

    let empty = build_empty_state(app, window, state);

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(140);
    stack.set_vexpand(true);
    stack.add_named(&scroll, Some("list"));
    stack.add_named(&empty, Some("empty"));
    panel.append(&stack);

    let rebuild: Rc<dyn Fn()> = {
        let state = state.clone();
        let list = list.clone();
        let stack = stack.clone();
        let count = count.clone();
        Rc::new(move || {
            list.remove_all();
            let projects = state.projects.borrow();
            for (index, project) in projects.iter().enumerate() {
                list.append(&project_row(project, index));
            }
            count.set_label(&format!("{} 个课题", projects.len()));
            stack.set_visible_child_name(if projects.is_empty() { "empty" } else { "list" });
        })
    };

    rebuild();
    state.set_refresh_hook(rebuild.clone());

    list.connect_row_activated({
        let app = app.clone();
        let state = state.clone();
        move |_, row| {
            let index = row.index() as usize;
            if let Some(project) = state.projects.borrow().get(index).cloned() {
                workspace::open(&app, &state, &project);
            }
        }
    });

    refresh.connect_clicked({
        let state = state.clone();
        let window = window.clone();
        let rebuild = rebuild.clone();
        move |_| match state.reload_projects() {
            Ok(()) => rebuild(),
            Err(error) => super::alert(Some(&window), "刷新课题列表失败", &error.user_message()),
        }
    });

    panel
}

fn build_empty_state(
    app: &gtk::Application,
    window: &gtk::ApplicationWindow,
    state: &Rc<AppState>,
) -> gtk::Box {
    let empty = gtk::Box::new(gtk::Orientation::Vertical, 10);
    empty.set_valign(gtk::Align::Center);
    empty.set_halign(gtk::Align::Center);

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("signal-dot");
    dot.set_halign(gtk::Align::Center);
    empty.append(&dot);

    let title = gtk::Label::new(Some("还没有课题"));
    title.add_css_class("empty-title");
    empty.append(&title);

    let hint = gtk::Label::new(Some(
        "新建第一个课题，或载入样例数据，看看原生工作区长什么样。",
    ));
    hint.add_css_class("muted");
    hint.set_wrap(true);
    hint.set_justify(gtk::Justification::Center);
    empty.append(&hint);

    let create = gtk::Button::with_label("新建研究课题");
    create.add_css_class("primary");
    create.set_halign(gtk::Align::Center);
    connect_create(&create, app, window, state);
    empty.append(&create);
    empty
}

fn project_row(project: &ProjectSummary, index: usize) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("project-row");
    row.set_activatable(true);

    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    outer.set_margin_top(11);
    outer.set_margin_bottom(11);
    outer.set_margin_start(12);
    outer.set_margin_end(12);

    let stage = format::stage(&project.stage);
    let badge = gtk::Label::new(Some(stage.label));
    badge.add_css_class("chip");
    badge.add_css_class(stage.css);
    badge.set_size_request(46, -1);
    badge.set_valign(gtk::Align::Center);
    outer.append(&badge);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 3);
    text.set_hexpand(true);
    let title = gtk::Label::new(Some(if project.title.trim().is_empty() {
        "未命名课题"
    } else {
        &project.title
    }));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);

    let field = if project.field.trim().is_empty() {
        "未标注方向".to_string()
    } else {
        project.field.clone()
    };
    let question = if project.question.trim().is_empty() {
        project.summary.clone()
    } else {
        project.question.clone()
    };
    let subtitle_text = if question.trim().is_empty() {
        field
    } else {
        format!("{field} · {question}")
    };
    let subtitle = gtk::Label::new(Some(&subtitle_text));
    subtitle.add_css_class("card-sub");
    subtitle.set_xalign(0.0);
    subtitle.set_ellipsize(pango::EllipsizeMode::End);

    text.append(&title);
    text.append(&subtitle);
    outer.append(&text);

    let meta = gtk::Box::new(gtk::Orientation::Vertical, 3);
    meta.set_valign(gtk::Align::Center);
    let when = gtk::Label::new(Some(&format::updated_label(&project.updated_at)));
    when.add_css_class("faint");
    when.set_halign(gtk::Align::End);
    let kind = gtk::Label::new(Some(format::research_type(&project.research_type)));
    kind.add_css_class("muted");
    kind.set_halign(gtk::Align::End);
    meta.append(&when);
    meta.append(&kind);
    outer.append(&meta);

    row.set_child(Some(&outer));
    row.set_widget_name(&format!("project-{index}"));
    row
}

fn connect_create(
    button: &gtk::Button,
    app: &gtk::Application,
    window: &gtk::ApplicationWindow,
    state: &Rc<AppState>,
) {
    let app = app.clone();
    let window = window.clone();
    let state = state.clone();
    button.connect_clicked(move |_| {
        let app = app.clone();
        let state = state.clone();
        create_dialog::present(&window, state.clone(), move |project| {
            state.refresh_ui();
            workspace::open(&app, &state, &project);
        });
    });
}

fn connect_open_file(button: &gtk::Button, window: &gtk::ApplicationWindow, state: &Rc<AppState>) {
    let window = window.clone();
    let state = state.clone();
    button.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("打开课题文件");
        dialog.set_modal(true);

        let filter = gtk::FileFilter::new();
        filter.set_name(Some("课题文件（*.json、*.sciark）"));
        filter.add_pattern("*.json");
        filter.add_pattern("*.sciark");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));

        let dialog_window = window.clone();
        let dialog_state = state.clone();
        dialog.open(
            Some(&window),
            None::<&gtk::gio::Cancellable>,
            move |result| match result {
                Ok(file) => open_selected_file(&dialog_window, &dialog_state, file),
                Err(error) => {
                    if !error.matches(gtk::gio::IOErrorEnum::Cancelled) {
                        super::alert(
                            Some(&dialog_window),
                            "无法打开文件选择器",
                            &error.to_string(),
                        );
                    }
                }
            },
        );
    });
}

/// 在已登记课题里按 `filePath` 查找；未登记时明确告知需要 core 解析。
fn open_selected_file(window: &gtk::ApplicationWindow, state: &Rc<AppState>, file: gtk::gio::File) {
    let Some(path) = file.path() else {
        super::alert(Some(window), "无法读取该文件路径", "请选择一个本地文件。");
        return;
    };
    let path_text = path.to_string_lossy().to_string();

    let matched = state
        .projects
        .borrow()
        .iter()
        .find(|project| project.file_path.as_deref() == Some(path_text.as_str()))
        .cloned();

    match matched {
        Some(project) => {
            let app = window
                .application()
                .and_downcast::<gtk::Application>()
                .expect("ApplicationWindow 应关联 gtk::Application");
            workspace::open(&app, state, &project);
        }
        None => {
            let detail = format!(
                "所选文件：{path_text}\n\n当前启动器只解析已登记在课题库中的条目。\
                 解析 .sciark 工程文件属于 core 的职责，core/ crate 接入后即可打开任意本地课题。"
            );
            super::alert(Some(window), "这个文件还没有登记到课题库", &detail);
        }
    }
}

fn connect_reload(button: &gtk::Button, window: &gtk::ApplicationWindow, state: &Rc<AppState>) {
    let state = state.clone();
    let window = window.clone();
    button.connect_clicked(move |_| match state.reload_projects() {
        Ok(()) => state.refresh_ui(),
        Err(error) => super::alert(Some(&window), "载入样例课题失败", &error.user_message()),
    });
}

fn build_statusbar(state: &AppState) -> gtk::Box {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    bar.add_css_class("statusbar");

    let left = gtk::Label::new(Some(&format!(
        "{} · 数据目录 {}",
        state.backend_detail(),
        state.data_dir
    )));
    left.set_xalign(0.0);
    left.set_hexpand(true);
    left.add_css_class("muted");

    let right = gtk::Label::new(Some(&format!(
        "GTK {}.{} · {} · 契约 v{}",
        gtk::major_version(),
        gtk::minor_version(),
        crate::theme::THEME_NAME,
        state.contract_version
    )));
    right.add_css_class("muted");

    bar.append(&left);
    bar.append(&right);
    bar
}
