//! 新建课题表单。字段与 `projects.create` 的参数一一对应，校验交给 core 契约，
//! 这里只拦下明显为空的标题以免发出无意义请求。

use std::rc::Rc;

use gtk::prelude::*;

use super::AppState;
use crate::backend::{CreateProjectInput, ProjectSummary};
use crate::format;

/// 打开模态表单。创建成功后回调拿到契约返回的 `ProjectSummary`。
/// 返回窗口句柄，截图模式据此直接取帧。
pub fn present<F: Fn(ProjectSummary) + 'static>(
    parent: &impl IsA<gtk::Window>,
    state: Rc<AppState>,
    on_created: F,
) -> gtk::Window {
    let window = gtk::Window::builder()
        .title("新建研究课题")
        .modal(true)
        .transient_for(parent)
        .default_width(640)
        .default_height(760)
        .build();
    window.add_css_class("sciark-window");

    let submit = gtk::Button::with_label("创建课题");
    submit.add_css_class("primary");
    submit.set_widget_name("create-submit");

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    let header_title = gtk::Label::new(Some("新建研究课题"));
    header_title.add_css_class("card-title");
    header.set_title_widget(Some(&header_title));
    let cancel = gtk::Button::with_label("取消");
    cancel.add_css_class("quiet");
    header.pack_start(&cancel);
    header.pack_end(&submit);
    window.set_titlebar(Some(&header));

    let form = gtk::Box::new(gtk::Orientation::Vertical, 14);
    form.set_margin_top(20);
    form.set_margin_bottom(24);
    form.set_margin_start(24);
    form.set_margin_end(24);

    let intro = gtk::Label::new(Some(
        "给课题一个可检索的名字。标题、方向与阶段都写进 native core 契约，桌面与移动端共用同一份数据。",
    ));
    intro.add_css_class("muted");
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    form.append(&intro);

    let title_entry = gtk::Entry::new();
    title_entry.set_placeholder_text(Some("例如：城市热岛与夜间降温的耦合机制"));
    title_entry.set_max_length(120);
    title_entry.set_widget_name("create-title");
    form.append(&field("课题标题  *", "创建后显示在最近课题列表。", &title_entry));

    let field_entry = gtk::Entry::new();
    field_entry.set_placeholder_text(Some("例如：城市气候 / 生态学"));
    form.append(&field(
        "研究方向",
        "没有确定方向可以留空，之后在课题档案里补。",
        &field_entry,
    ));

    let question_view = text_view();
    form.append(&field(
        "核心问题",
        "这一课题要回答什么？一句话即可，避免写成背景介绍。",
        &question_view,
    ));

    let summary_view = text_view();
    form.append(&field(
        "一句话摘要",
        "研究对象、方法与预期贡献。",
        &summary_view,
    ));

    let type_labels = format::research_type_labels();
    let type_refs: Vec<&str> = type_labels.iter().map(String::as_str).collect();
    let type_dropdown = gtk::DropDown::from_strings(&type_refs);
    type_dropdown.set_selected(0);

    let stage_labels = format::stage_labels();
    let stage_refs: Vec<&str> = stage_labels.iter().map(String::as_str).collect();
    let stage_dropdown = gtk::DropDown::from_strings(&stage_refs);
    stage_dropdown.set_selected(0);

    let selects = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    selects.append(&field("研究类型", "对应 researchType。", &type_dropdown));
    selects.append(&field("初始阶段", "对应 stage，可在工作区调整。", &stage_dropdown));
    form.append(&selects);

    let error_label = gtk::Label::new(None);
    error_label.add_css_class("warning-label");
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    form.append(&error_label);

    let notice = gtk::Label::new(Some(
        "core/ 接入后，课题由 core 写入本地课题库；当前样例后端只在本会话内保留新课题，重启即恢复内嵌样例。",
    ));
    notice.add_css_class("notice");
    notice.set_wrap(true);
    notice.set_xalign(0.0);
    form.append(&notice);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&form)
        .build();
    scroll.set_has_frame(false);
    window.set_child(Some(&scroll));

    let on_created = Rc::new(on_created);
    submit.connect_clicked({
        let window = window.clone();
        let state = state.clone();
        let error_label = error_label.clone();
        let title_entry = title_entry.clone();
        let on_created = on_created.clone();
        move |submit| {
            error_label.set_visible(false);
            let title = title_entry.text().trim().to_string();
            if title.is_empty() {
                error_label.set_text("课题标题不能为空。");
                error_label.set_visible(true);
                title_entry.grab_focus();
                return;
            }

            let research_type = format::RESEARCH_TYPE_LABELS[type_dropdown.selected() as usize]
                .0
                .to_string();
            let stage = format::STAGE_INFO[stage_dropdown.selected() as usize]
                .code
                .to_string();
            let input = CreateProjectInput {
                title,
                field: field_entry.text().trim().to_string(),
                question: buffer_text(&question_view),
                summary: buffer_text(&summary_view),
                research_type,
                stage,
            };

            submit.set_sensitive(false);
            match state.client.create_project(&input) {
                Ok(project) => {
                    state.projects.borrow_mut().insert(0, project.clone());
                    window.close();
                    on_created.as_ref()(project);
                }
                Err(error) => {
                    submit.set_sensitive(true);
                    error_label.set_text(&error.user_message());
                    error_label.set_visible(true);
                }
            }
        }
    });

    cancel.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    window.set_default_widget(Some(&submit));
    window.present();
    title_entry.grab_focus();
    window
}

fn field(
    title: &str,
    hint: &str,
    widget: &impl IsA<gtk::Widget>,
) -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 5);
    container.set_hexpand(true);

    let label = gtk::Label::new(Some(title));
    label.add_css_class("detail-key");
    label.set_xalign(0.0);

    let hint = gtk::Label::new(Some(hint));
    hint.add_css_class("muted");
    hint.set_xalign(0.0);
    hint.set_wrap(true);

    container.append(&label);
    container.append(widget);
    container.append(&hint);
    container
}

fn text_view() -> gtk::TextView {
    let view = gtk::TextView::new();
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_accepts_tab(false);
    view.set_top_margin(6);
    view.set_bottom_margin(6);
    view.set_left_margin(8);
    view.set_right_margin(8);
    view.set_size_request(-1, 78);
    view
}

fn buffer_text(view: &gtk::TextView) -> String {
    let buffer = view.buffer();
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .trim()
        .to_string()
}
