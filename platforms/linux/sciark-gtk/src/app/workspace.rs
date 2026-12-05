//! 工作区窗口：左侧模块侧栏 + 右侧内容区。
//!
//! M1 只交付外壳：`研究工作台`（00）展示契约里的课题摘要与数据目录，
//! 其余模块按里程碑显示占位说明，避免在界面上复制 core 尚不存在的业务逻辑。

use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use super::AppState;
use crate::backend::ProjectSummary;
use crate::format;

/// 打开某个课题的工作区。每次打开都是独立窗口，便于并排对照。
/// 返回窗口句柄，截图模式据此直接取帧。
pub fn open(
    app: &gtk::Application,
    state: &Rc<AppState>,
    project: &ProjectSummary,
) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(format!("{} — 智研方舟 SciArk", display_title(project)))
        .default_width(1_180)
        .default_height(800)
        .build();
    window.add_css_class("sciark-window");

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    let back = gtk::Button::with_label("← 启动器");
    back.add_css_class("quiet");
    header.pack_start(&back);

    let title = gtk::Label::new(Some(display_title(project)));
    title.add_css_class("card-title");
    title.set_ellipsize(pango::EllipsizeMode::End);
    header.set_title_widget(Some(&title));

    let stage = format::stage(&project.stage);
    let badge = gtk::Label::new(Some(stage.label));
    badge.add_css_class("chip");
    badge.add_css_class(stage.css);
    header.pack_end(&super::window_controls(window.upcast_ref()));
    header.pack_end(&badge);
    window.set_titlebar(Some(&header));

    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(140);
    for info in format::MODULES {
        let page = module_page(state, project, &window, info);
        stack.add_named(&page, Some(info.code));
    }

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("sidebar-list");
    list.set_widget_name("module-list");
    let mut first_row = None;
    for info in format::MODULES {
        let row = module_row(&info);
        list.append(&row);
        if first_row.is_none() {
            first_row = Some(row);
        }
    }
    if let Some(row) = first_row.as_ref() {
        list.select_row(Some(row));
    }

    let sidebar = build_sidebar(project, &list);

    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_position(320);
    paned.set_resize_start_child(false);
    paned.set_shrink_start_child(false);
    paned.set_start_child(Some(&sidebar));
    paned.set_end_child(Some(&stack));
    paned.set_vexpand(true);
    window.set_child(Some(&paned));

    list.connect_row_selected({
        let stack = stack.clone();
        move |_, row| {
            if let Some(row) = row {
                let info = format::module(&row.widget_name());
                stack.set_visible_child_name(info.code);
            }
        }
    });

    back.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    window.present();
    window
}

fn display_title(project: &ProjectSummary) -> &str {
    if project.title.trim().is_empty() {
        "未命名课题"
    } else {
        &project.title
    }
}

fn build_sidebar(project: &ProjectSummary, list: &gtk::ListBox) -> gtk::Box {
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add_css_class("sidebar");
    sidebar.set_size_request(320, -1);
    sidebar.set_hexpand(false);

    let header = gtk::Box::new(gtk::Orientation::Vertical, 10);
    header.set_margin_top(24);
    header.set_margin_bottom(18);
    header.set_margin_start(18);
    header.set_margin_end(18);

    let eyebrow = gtk::Label::new(Some("WORKSPACE / 工作区"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    header.append(&eyebrow);

    let title = gtk::Label::new(Some(display_title(project)));
    title.add_css_class("sidebar-project");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_lines(2);
    title.set_ellipsize(pango::EllipsizeMode::End);
    header.append(&title);

    let field = if project.field.trim().is_empty() {
        "未标注方向"
    } else {
        &project.field
    };
    let meta = gtk::Label::new(Some(&format!(
        "{} · {}",
        field,
        format::research_type(&project.research_type)
    )));
    meta.add_css_class("muted");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    header.append(&meta);

    let stage = format::stage(&project.stage);
    let chips = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let stage_chip = gtk::Label::new(Some(stage.label));
    stage_chip.add_css_class("chip");
    stage_chip.add_css_class(stage.css);
    let when = gtk::Label::new(Some(&format::updated_label(&project.updated_at)));
    when.add_css_class("faint");
    chips.append(&stage_chip);
    chips.append(&when);
    header.append(&chips);

    sidebar.append(&header);
    sidebar.append(&hairline());

    let modules_label = gtk::Label::new(Some("模块"));
    modules_label.add_css_class("faint");
    modules_label.set_xalign(0.0);
    modules_label.set_margin_top(14);
    modules_label.set_margin_bottom(6);
    modules_label.set_margin_start(20);
    modules_label.set_margin_end(20);
    sidebar.append(&modules_label);

    let list_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_width(false)
        .vexpand(true)
        .child(list)
        .build();
    list_scroll.set_has_frame(false);
    sidebar.append(&list_scroll);

    sidebar.append(&hairline());
    let note = gtk::Label::new(Some(
        "M1 启动器与工作区、M2 文献雷达与已收入文献库、M3 写作舱、M4 计算任务与协作网络均已接入 native core；后续模块按 M4–M5 接入。",
    ));
    note.add_css_class("faint");
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_margin_top(14);
    note.set_margin_bottom(18);
    note.set_margin_start(20);
    note.set_margin_end(20);
    sidebar.append(&note);

    sidebar
}

fn module_row(info: &format::ModuleInfo) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("module-row");
    row.set_activatable(true);
    row.set_widget_name(info.code);

    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    inner.set_margin_top(4);
    inner.set_margin_bottom(4);
    inner.set_margin_start(20);
    inner.set_margin_end(14);

    let code = gtk::Label::new(Some(info.code));
    code.add_css_class("module-number");
    code.set_valign(gtk::Align::Center);
    inner.append(&code);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(info.name));
    name.add_css_class("module-name");
    name.set_xalign(0.0);
    name.set_ellipsize(pango::EllipsizeMode::End);
    let desc = gtk::Label::new(Some(info.desc));
    desc.add_css_class("module-desc");
    desc.set_xalign(0.0);
    desc.set_ellipsize(pango::EllipsizeMode::End);
    text.append(&name);
    text.append(&desc);
    inner.append(&text);

    if info.live {
        let live = gtk::Label::new(Some("可用"));
        live.add_css_class("chip");
        live.add_css_class("chip-live");
        live.set_valign(gtk::Align::Center);
        inner.append(&live);
    } else {
        let milestone = gtk::Label::new(Some(info.milestone));
        milestone.add_css_class("module-milestone");
        milestone.set_valign(gtk::Align::Center);
        inner.append(&milestone);
    }

    row.set_child(Some(&inner));
    row
}

fn module_page(
    state: &Rc<AppState>,
    project: &ProjectSummary,
    window: &gtk::ApplicationWindow,
    info: format::ModuleInfo,
) -> gtk::ScrolledWindow {
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 13);
    inner.set_margin_top(26);
    inner.set_margin_bottom(26);
    inner.set_margin_start(34);
    inner.set_margin_end(34);

    let head = gtk::Box::new(gtk::Orientation::Vertical, 5);
    let eyebrow = gtk::Label::new(Some(&format!(
        "MODULE {} · {}",
        info.code,
        info.name_en.to_uppercase()
    )));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    let title = gtk::Label::new(Some(info.name));
    title.add_css_class("workspace-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    let desc = gtk::Label::new(Some(info.desc));
    desc.add_css_class("muted");
    desc.set_xalign(0.0);
    desc.set_wrap(true);
    head.append(&eyebrow);
    head.append(&title);
    head.append(&desc);
    inner.append(&head);
    inner.append(&hairline());

    if info.code == "02" {
        super::literature::build(state, project, window, &inner);
    } else if info.code == "06" {
        super::writing::build(state, project, &inner);
    } else if info.code == "10" {
        super::jobs::build(state, project, window, &inner);
    } else if info.code == "12" {
        super::lan::build(state, project, &inner);
    } else if info.code == "13" {
        super::trace::build(state, project, &inner);
    } else if info.code == "14" {
        super::ft::build(state, project, &inner);
    } else if info.code == "15" {
        super::ed::build(state, project, &inner);
    } else if info.code == "16" {
        super::an::build(state, project, &inner);
    } else if info.code == "17" {
        super::gv::build(state, project, &inner);
    } else if info.live {
        build_workbench(state, project, window, &inner);
    } else {
        build_placeholder(&info, &inner);
    }

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .child(&inner)
        .build();
    scroll.set_has_frame(false);
    scroll.set_widget_name(&format!("module-scroll-{}", info.code));
    scroll
}

fn build_workbench(
    state: &Rc<AppState>,
    project: &ProjectSummary,
    window: &gtk::ApplicationWindow,
    parent: &gtk::Box,
) {
    let stage = format::stage(&project.stage);
    let metrics = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    metrics.append(&metric("当前阶段", stage.label, stage.css));
    metrics.append(&metric(
        "研究类型",
        format::research_type(&project.research_type),
        "",
    ));
    metrics.append(&metric(
        "最近更新",
        &format::timestamp_label(&project.updated_at),
        "",
    ));
    parent.append(&metrics);

    let summary = card();
    let card_title = gtk::Label::new(Some("课题摘要"));
    card_title.add_css_class("card-title");
    card_title.set_xalign(0.0);
    summary.append(&card_title);

    summary.append(&detail_row("研究方向", &or_dash(&project.field)));
    summary.append(&detail_row("核心问题", &or_dash(&project.question)));
    summary.append(&detail_row("一句话摘要", &or_dash(&project.summary)));
    summary.append(&detail_row("课题 ID", &project.id));
    summary.append(&detail_row(
        "工程文件",
        project.file_path.as_deref().unwrap_or("尚未登记文件"),
    ));
    summary.append(&detail_row(
        "契约时间",
        &format::timestamp_label(&project.updated_at),
    ));
    parent.append(&summary);

    let capabilities = card();
    let cap_title = gtk::Label::new(Some("M1 已接通的能力"));
    cap_title.add_css_class("card-title");
    cap_title.set_xalign(0.0);
    capabilities.append(&cap_title);
    for line in [
        "启动器：最近课题列表、载入样例、打开已登记课题",
        "新建课题表单：标题、方向、问题、摘要、类型、阶段",
        "工作区外壳：模块侧栏与课题摘要（只读契约数据）",
        "全部读写都经 JSON envelope 与 native core 契约；界面不做业务判断",
    ] {
        let item = gtk::Label::new(Some(line));
        item.add_css_class("muted");
        item.set_xalign(0.0);
        item.set_wrap(true);
        capabilities.append(&item);
    }
    parent.append(&capabilities);

    let backend = card();
    let backend_title = gtk::Label::new(Some("数据后端"));
    backend_title.add_css_class("card-title");
    backend_title.set_xalign(0.0);
    backend.append(&backend_title);
    backend.append(&detail_row("后端", state.backend_label()));
    backend.append(&detail_row("说明", &state.backend_detail()));
    backend.append(&detail_row("数据目录", &state.data_dir));
    let core_label = if state.core_version.version.trim().is_empty() {
        "未接入".to_string()
    } else {
        format!(
            "{} · 契约 v{}",
            state.core_version.version, state.core_version.contract
        )
    };
    backend.append(&detail_row("core 版本", &core_label));
    backend.append(&detail_row(
        "界面偏好",
        &format!("{} · {}", state.settings.locale, state.settings.theme),
    ));
    let hint = gtk::Label::new(Some(
        "core/ crate 以 `native-core` feature 接入后，这一栏会显示本地课题库路径与 core 版本；界面代码无需改动。",
    ));
    hint.add_css_class("faint");
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    backend.append(&hint);
    parent.append(&backend);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    let reload = gtk::Button::with_label("刷新课题列表");
    reload.add_css_class("quiet");
    let close = gtk::Button::with_label("关闭工作区");
    close.add_css_class("primary");
    actions.append(&reload);
    actions.append(&close);
    parent.append(&actions);

    reload.connect_clicked({
        let state = state.clone();
        let window = window.clone();
        move |_| match state.reload_projects() {
            Ok(()) => state.refresh_ui(),
            Err(error) => super::alert(Some(&window), "刷新课题列表失败", &error.user_message()),
        }
    });
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
}

fn build_placeholder(info: &format::ModuleInfo, parent: &gtk::Box) {
    let grid = gtk::Box::new(gtk::Orientation::Vertical, 8);
    grid.add_css_class("placeholder-grid");
    grid.set_halign(gtk::Align::Start);
    grid.set_size_request(420, -1);

    let code = gtk::Label::new(Some(info.code));
    code.add_css_class("placeholder-code");
    code.set_xalign(0.0);
    let title = gtk::Label::new(Some(info.name));
    title.add_css_class("placeholder-title");
    title.set_xalign(0.0);
    let planned = gtk::Label::new(Some(&format!("计划于 {} 接入", info.milestone)));
    planned.add_css_class("faint");
    planned.set_xalign(0.0);
    grid.append(&code);
    grid.append(&title);
    grid.append(&planned);
    parent.append(&grid);

    let note = gtk::Label::new(Some(&format!(
        "{} 属于 {} 里程碑。M1 只交付启动器、新建课题与工作区外壳，模块内容会在 native core 提供对应方法后接入；\
         数据仍由 core 写入，Linux 客户端只负责呈现与调用。",
        info.name, info.milestone
    )));
    note.add_css_class("muted");
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_max_width_chars(76);
    parent.append(&note);
}

fn metric(label: &str, value: &str, extra_css: &str) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("metric-card");
    card.set_hexpand(true);

    let key = gtk::Label::new(Some(label));
    key.add_css_class("faint");
    key.set_xalign(0.0);
    let value = gtk::Label::new(Some(value));
    value.add_css_class("metric-value");
    if !extra_css.is_empty() {
        value.add_css_class(extra_css);
        value.add_css_class("metric-chip");
        value.set_halign(gtk::Align::Start);
    }
    value.set_xalign(0.0);
    value.set_ellipsize(pango::EllipsizeMode::End);

    card.append(&key);
    card.append(&value);
    card
}

fn card() -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 9);
    card.add_css_class("panel");
    card
}

fn detail_row(key: &str, value: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let key_label = gtk::Label::new(Some(key));
    key_label.add_css_class("detail-key");
    key_label.set_xalign(0.0);
    key_label.set_size_request(96, -1);
    let value_label = gtk::Label::new(Some(value));
    value_label.add_css_class("detail-value");
    value_label.set_xalign(0.0);
    value_label.set_wrap(true);
    value_label.set_hexpand(true);
    row.append(&key_label);
    row.append(&value_label);
    row
}

fn hairline() -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Vertical, 0);
    line.add_css_class("hairline");
    line
}

fn or_dash(value: &str) -> String {
    if value.trim().is_empty() {
        "—".to_string()
    } else {
        value.to_string()
    }
}
