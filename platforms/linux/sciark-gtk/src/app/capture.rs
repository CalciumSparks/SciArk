//! `--capture <dir>`：在无截图工具的 WSLg 环境里用 GTK 自身把窗口渲染成 PNG。
//!
//! 路径：`WidgetPaintable` 把窗口画进 `gtk::Snapshot`，`GSK renderer` 把
//! `RenderNode` 变成 `gdk::Texture`，再 `save_to_png`。不依赖外部截图程序。

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, graphene};
use webkit6::prelude::*;

use super::{create_dialog, library, storage, workspace, AppState};

/// 依次截取启动器、新建表单与工作区，然后退出（`--keep-open` 时保留窗口）。
///
/// 设置 `SCIARK_CAMPUS_CAPTURE=1` 时只截 M2.3.2 校园登录窗口（需要 native core：
/// fixture 后端不提供 `campus.*` 数据）。可用 `SCIARK_CAMPUS_URL` 指定入口，
/// `SCIARK_CAMPUS_WAIT_MS` 调整等待页面加载的时间（默认 18000）。
pub fn orchestrate(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    if let Err(error) = std::fs::create_dir_all(&dir) {
        eprintln!("截图失败：无法创建目录 {}：{error}", dir.display());
        app.quit();
        return;
    }
    if std::env::var_os("SCIARK_CAMPUS_CAPTURE").is_some() {
        capture_campus(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    eprintln!(
        "截图模式：等待 {delay_ms} ms 让窗口完成首帧，输出到 {}",
        dir.display()
    );

    let dir = Rc::new(dir);
    let app = app.clone();
    let state = state.clone();
    let launch = launch.clone();

    glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
        let launch_path = dir.join("launch.png");
        report(
            "启动器",
            capture_window(&launch, &launch_path).map(|()| launch_path),
        );

        // 空课题库（例如 native core 的全新数据目录）也走一遍新建表单：
        // 截图完成后用表单真实创建一个课题，工作区与文献雷达才有内容可展示。
        let seed = state.project_count() == 0;
        let dialog = create_dialog::present(&launch, state.clone(), |_| {});
        let app_after_dialog = app.clone();
        let dir_after_dialog = dir.clone();
        let state_after_dialog = state.clone();
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            let dialog_path = dir_after_dialog.join("create-project.png");
            report(
                "新建表单",
                capture_window(&dialog, &dialog_path).map(|()| dialog_path),
            );
            if seed {
                if let Some(entry) = find_widget(dialog.upcast_ref(), "create-title")
                    .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
                {
                    entry.set_text("数字转型与创新生态");
                }
                if let Some(button) = find_widget(dialog.upcast_ref(), "create-submit")
                    .and_then(|widget| widget.downcast::<gtk::Button>().ok())
                {
                    button.emit_clicked();
                }
            } else {
                dialog.close();
            }

            let app_ws = app_after_dialog.clone();
            let dir_ws = dir_after_dialog.clone();
            let state_ws = state_after_dialog.clone();
            glib::timeout_add_local_once(Duration::from_millis(1_400), move || {
                if dialog.is_visible() {
                    dialog.close();
                }
                let project = state_ws.projects.borrow().first().cloned();
                let Some(project) = project else {
                    eprintln!("没有可打开的课题，跳过工作区截图");
                    maybe_quit(&app_ws, quit_after);
                    return;
                };
                let window = workspace::open(&app_ws, &state_ws, &project);
                let app_shot = app_ws.clone();
                let dir_shot = dir_ws.clone();
                glib::timeout_add_local_once(Duration::from_millis(1_200), move || {
                    let path = dir_shot.join("workspace.png");
                    report("工作区", capture_window(&window, &path).map(|()| path));

                    // 切到 02 文献雷达并真的发起一次检索，截取原生结果页。
                    select_module(&window, "02");
                    let app_lit = app_shot.clone();
                    let dir_lit = dir_shot.clone();
                    let window_lit = window.clone();
                    let state_lit = state_ws.clone();
                    glib::timeout_add_local_once(Duration::from_millis(600), move || {
                        if let Some(entry) = find_widget(window_lit.upcast_ref(), "lit-query")
                            .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
                        {
                            entry.set_text("digital transformation innovation");
                        }
                        if let Some(button) = find_widget(window_lit.upcast_ref(), "lit-search")
                            .and_then(|widget| widget.downcast::<gtk::Button>().ok())
                        {
                            button.emit_clicked();
                        }
                        let state_done = state_lit.clone();
                        let app_done = app_lit.clone();
                        let dir_done = dir_lit.clone();
                        glib::timeout_add_local_once(Duration::from_millis(16_000), move || {
                            let path = dir_done.join("literature.png");
                            report(
                                "文献雷达",
                                capture_window(&window_lit, &path).map(|()| path),
                            );

                            // 勾选第一条结果并真正走一次 papers.import，截取入库后的状态。
                            if let Some(check) =
                                find_widget(window_lit.upcast_ref(), "lit-select-0")
                                .and_then(|widget| widget.downcast::<gtk::CheckButton>().ok())
                            {
                                check.set_active(true);
                            }
                            if let Some(button) = find_widget(window_lit.upcast_ref(), "lit-import")
                                .and_then(|widget| widget.downcast::<gtk::Button>().ok())
                            {
                                button.emit_clicked();
                            }
                            let app_import = app_done.clone();
                            let dir_import = dir_done.clone();
                            let state_import = state_done.clone();
                            glib::timeout_add_local_once(Duration::from_millis(1_800), move || {
                                eprintln!(
                                    "文献库计数（导入后，papers.list）：{}",
                                    widget_text(&window_lit, "papers-count")
                                        .unwrap_or_else(|| "（未找到）".into())
                                );
                                eprintln!(
                                    "导入状态：{}",
                                    widget_text(&window_lit, "lit-import-status")
                                        .unwrap_or_else(|| "（未找到）".into())
                                );
                                // 先滚到页尾，让导入计数状态出现在截图里。
                                scroll_module(&window_lit, "02", true);
                                let app_imported = app_import.clone();
                                let dir_imported = dir_import.clone();
                                let window_imported = window_lit.clone();
                                let state_imported = state_import.clone();
                                glib::timeout_add_local_once(
                                    Duration::from_millis(500),
                                    move || {
                                    let path = dir_imported.join("literature-imported.png");
                                    report(
                                        "文献入库",
                                        capture_window(&window_imported, &path).map(|()| path),
                                    );

                                    // 关闭并重开课题页：papers.list 是全新的一次读取，
                                    // library.png 因此是“重新打开课题后的文献库”证据。
                                    window_imported.close();
                                        let project =
                                            state_imported.projects.borrow().first().cloned();
                                    let Some(project) = project else {
                                        eprintln!("重开课题时没有课题，跳过文献库截图");
                                        maybe_quit(&app_imported, quit_after);
                                        return;
                                    };

                                    // M2.2：先用与界面「导入 PDF」完全相同的代码路径
                                    // 入库一份样例 PDF，再打开课题页——这样 library.png
                                    // 是真实读取 papers.list 的结果（含 PDF 徽标与打开按钮）。
                                    let sample_pdf = dir_imported.join("数字转型田野笔记.pdf");
                                    match write_sample_pdf(&sample_pdf) {
                                        Ok(()) => match library::import_pdf_path(
                                            &state_imported,
                                            &project.id,
                                            &sample_pdf,
                                        ) {
                                            Ok(imported) => eprintln!(
                                                "PDF 入库（papers.importPdf）：标题={} · {} 字节 · duplicate={}",
                                                imported.title, imported.pdf_size, imported.duplicate
                                            ),
                                            Err(error) => {
                                                eprintln!("PDF 入库失败：{error:?}")
                                            }
                                        },
                                        Err(error) => {
                                            eprintln!("无法写出样例 PDF {}：{error}", sample_pdf.display())
                                        }
                                    }

                                        // M2.3a：用与界面「导入 RIS」完全相同的代码路径入库
                                        // 两条样例记录；关闭重开课题后 library.png 是真实
                                        // papers.importRis + papers.list 的结果。core 0.6.x
                                        // 没有该方法时只打日志，截图保持原有内容。
                                        let sample_ris = dir_imported.join("校园数据库导出.ris");
                                        let mut ris_summary = None;
                                        match write_sample_ris(&sample_ris) {
                                            Ok(()) => match library::import_ris_path(
                                                &state_imported,
                                                &project.id,
                                                &sample_ris,
                                            ) {
                                                Ok(summary) => {
                                                    eprintln!(
                                                    "RIS 入库（papers.importRis）：新增 {} · 重复 {}",
                                                    summary.imported, summary.duplicates
                                                );
                                                    ris_summary = Some(summary);
                                                }
                                                Err(message) => {
                                                    eprintln!("RIS 入库失败：{message}")
                                                }
                                            },
                                            Err(error) => eprintln!(
                                                "无法写出样例 RIS {}：{error}",
                                                sample_ris.display()
                                            ),
                                        }

                                        let library_window = workspace::open(
                                            &app_imported,
                                            &state_imported,
                                            &project,
                                        );
                                    select_module(&library_window, "02");
                                        // 先渲染 RIS 状态行：set_visible 后窗口需要重新布局，
                                        // 必须等一帧再截图，否则 WidgetPaintable 会拿到空快照。
                                        // core 缺少该方法时保持隐藏，不伪造成功文案。
                                        if ris_summary.is_some() {
                                            let status_window = library_window.clone();
                                            glib::timeout_add_local_once(
                                                Duration::from_millis(300),
                                                move || {
                                                    if let Some(summary) = &ris_summary {
                                                        if let Some(status) = find_widget(
                                                            status_window.upcast_ref(),
                                                            "papers-ris-status",
                                                        )
                                                        .and_then(|widget| {
                                                            widget.downcast::<gtk::Label>().ok()
                                                        }) {
                                                            library::show_ris_result(
                                                                &status,
                                                                summary.imported,
                                                                summary.duplicates,
                                                            );
                                                            eprintln!(
                                                                "RIS 状态：{}",
                                                                widget_text(
                                                                    &status_window,
                                                                    "papers-ris-status"
                                                                )
                                                                .unwrap_or_else(
                                                                    || "（未找到）".into()
                                                                )
                                                            );
                                                        }
                                                    }
                                                },
                                            );
                                        }
                                        glib::timeout_add_local_once(
                                            Duration::from_millis(2_500),
                                            move || {
                                        eprintln!(
                                            "文献库计数（重开课题后，papers.list）：{}",
                                            widget_text(&library_window, "papers-count")
                                                .unwrap_or_else(|| "（未找到）".into())
                                        );
                                        eprintln!(
                                            "文献库状态：{}",
                                            widget_text(&library_window, "papers-status")
                                                .unwrap_or_else(|| "（未找到）".into())
                                        );
                                                eprintln!(
                                                    "文献库窗口诊断：mapped={} · realized={} · native={} · 尺寸={}×{}",
                                                    library_window.is_mapped(),
                                                    library_window.is_realized(),
                                                    library_window.native().is_some(),
                                                    library_window.width(),
                                                    library_window.height()
                                                );
                                        let path = dir_imported.join("library.png");
                                        report(
                                            "已收入文献",
                                            capture_window(&library_window, &path)
                                                .map(|()| path),
                                        );

                                        // M2.2：「打开 PDF」放到整个脚本的最后再点。拉起系统
                                        // 查看器（WSLg 里是 Chromium）会阻塞主循环，紧接着
                                        // 截图只能拿到空快照；而且这里马上要切到写作舱。
                                        // 末尾回到文献库再点、等一帧再截。
                                                if find_widget_by_prefix(
                                                    library_window.upcast_ref(),
                                                    "paper-pdf-",
                                                )
                                            .is_none()
                                        {
                                            eprintln!(
                                                "文献库没有「打开 PDF」按钮：PDF 入库可能失败，跳过 library-pdf.png"
                                            );
                                        }

                                        // M3 写作舱：新课题没有草稿，页面打开时会自动
                                        // 落一份空白骨架草稿；这里填标题/LaTeX/章节正文
                                        // 并真正走一次 drafts.save，再截保存后的界面。
                                        select_module(&library_window, "06");
                                        let app_writing = app_imported.clone();
                                        let dir_writing = dir_imported.clone();
                                        let window_writing = library_window.clone();
                                        glib::timeout_add_local_once(
                                            Duration::from_millis(600),
                                            move || {
                                                eprintln!(
                                                    "写作舱载入状态：{}",
                                                            widget_text(
                                                                &window_writing,
                                                                "draft-save-status"
                                                            )
                                                        .unwrap_or_else(|| "（未找到）".into())
                                                );
                                                eprintln!(
                                                    "写作舱载入字数：{}",
                                                            widget_text(
                                                                &window_writing,
                                                                "draft-wordcount"
                                                            )
                                                        .unwrap_or_else(|| "（未找到）".into())
                                                );
                                                eprintln!(
                                                    "写作舱载入草稿数：{}",
                                                    widget_list_count(
                                                        &window_writing,
                                                        "draft-list"
                                                    )
                                                    .map(|count| count.to_string())
                                                    .unwrap_or_else(|| "（未找到）".into())
                                                );
                                                eprintln!(
                                                    "写作舱载入章节数：{}",
                                                    widget_list_count(
                                                        &window_writing,
                                                        "section-list"
                                                    )
                                                    .map(|count| count.to_string())
                                                    .unwrap_or_else(|| "（未找到）".into())
                                                );
                                                set_entry_text(
                                                    &window_writing,
                                                    "draft-title",
                                                    "数字转型与创新生态（初稿）",
                                                );
                                                set_text_view_text(
                                                    &window_writing,
                                                    "draft-latex",
                                                    LATEX_SAMPLE,
                                                );
                                                set_entry_text(
                                                    &window_writing,
                                                    "draft-section-title",
                                                    "引言",
                                                );
                                                set_text_view_text(
                                                    &window_writing,
                                                    "draft-section",
                                                    SECTION_SAMPLE,
                                                );
                                                if let Some(button) = find_widget(
                                                    window_writing.upcast_ref(),
                                                    "draft-save",
                                                )
                                                .and_then(|widget| {
                                                    widget.downcast::<gtk::Button>().ok()
                                                        }) {
                                                    button.emit_clicked();
                                                }
                                                glib::timeout_add_local_once(
                                                    Duration::from_millis(1_200),
                                                    move || {
                                                        eprintln!(
                                                            "写作舱保存状态：{}",
                                                            widget_text(
                                                                &window_writing,
                                                                "draft-save-status"
                                                            )
                                                                    .unwrap_or_else(
                                                                        || "（未找到）".into()
                                                                    )
                                                        );
                                                        eprintln!(
                                                            "写作舱保存后字数：{}",
                                                            widget_text(
                                                                &window_writing,
                                                                "draft-wordcount"
                                                            )
                                                                    .unwrap_or_else(
                                                                        || "（未找到）".into()
                                                                    )
                                                        );
                                                        eprintln!(
                                                            "写作舱标题字段：{}",
                                                            widget_entry_text(
                                                                &window_writing,
                                                                "draft-title"
                                                            )
                                                                    .unwrap_or_else(
                                                                        || "（未找到）".into()
                                                                    )
                                                        );
                                                        eprintln!(
                                                            "写作舱草稿数：{}",
                                                            widget_list_count(
                                                                &window_writing,
                                                                "draft-list"
                                                            )
                                                            .map(|count| count.to_string())
                                                                    .unwrap_or_else(
                                                                        || "（未找到）".into()
                                                                    )
                                                        );
                                                        eprintln!(
                                                            "写作舱章节数：{}",
                                                            widget_list_count(
                                                                &window_writing,
                                                                "section-list"
                                                            )
                                                            .map(|count| count.to_string())
                                                                    .unwrap_or_else(
                                                                        || "（未找到）".into()
                                                                    )
                                                                );
                                                                scroll_module(
                                                                    &window_writing,
                                                                    "06",
                                                                    false,
                                                        );
                                                        let path =
                                                            dir_writing.join("writing.png");
                                                        report(
                                                            "写作舱",
                                                            capture_window(
                                                                &window_writing,
                                                                &path,
                                                            )
                                                            .map(|()| path),
                                                        );
                                                        // M3.2：先截版本历史（真的建一个快照），再截模板与
                                                        // 引用对话框，最后照旧走 M3.1 的编译预览。
                                                        capture_writing_m32(
                                                            window_writing.clone(),
                                                            (*dir_writing).clone(),
                                                            app_writing.clone(),
                                                            quit_after,
                                                        );
                                                    },
                                                );
                                            },
                                        );
                                            },
                                        );
                                    },
                                );
                            });
                        });
                    });
                });
            });
        });
    });
}

/// M2.3.2 校园登录截图：打开应用内 WebKitGTK 窗口，等待页面加载后再截图。
///
/// `WidgetPaintable` 只能画 GTK 自己的绘制树，WebKit 的合成层可能截不到，
/// 因此额外用 `WebView::snapshot()` 截一张页面本体，两张都保存。
fn capture_campus(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    let wait_ms: u64 = std::env::var("SCIARK_CAMPUS_WAIT_MS")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(18_000);
    let start_url = std::env::var("SCIARK_CAMPUS_URL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    // 可选动作：先点按钮再截图，用于演示「我已登录」「分析页面结构」「提取文献」的真实结果。
    let action = std::env::var("SCIARK_CAMPUS_ACTION")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    eprintln!(
        "校园截图模式：等待 {delay_ms} ms 首帧、{wait_ms} ms 页面加载；输出到 {}",
        dir.display()
    );

    let dir = Rc::new(dir);
    let browser = super::campus_browser::open(
        state,
        None,
        Some("campus-db-1"),
        start_url.as_deref(),
        launch,
    );

    // 截图分两步：整窗（含工具栏/状态行）+ WebKit 页面本体。
    let shoot: Rc<dyn Fn()> = {
        let dir = dir.clone();
        let browser = browser.clone();
        let app = app.clone();
        Rc::new(move || {
            let window_path = dir.join("m2_3_2-campus-login.png");
            report(
                "校园登录窗口",
                capture_window(&browser, &window_path).map(|()| window_path),
            );

            // WebKit 页面本体：snapshot 是异步的，回调里再收尾，另加保险定时器。
            let page_path = dir.join("m2_3_2-campus-login-page.png");
            let app_snapshot = app.clone();
            let app_guard = app.clone();
            glib::timeout_add_local_once(Duration::from_secs(8), move || {
                maybe_quit(&app_guard, quit_after);
            });
            let view = find_widget(browser.upcast_ref(), "campus-webview")
                .and_then(|widget| widget.downcast::<webkit6::WebView>().ok());
            match view {
                Some(view) => {
                    let app_done = app_snapshot.clone();
                    view.snapshot(
                        webkit6::SnapshotRegion::Visible,
                        webkit6::SnapshotOptions::NONE,
                        None::<&gtk::gio::Cancellable>,
                        move |result| {
                            match result {
                                Ok(texture) => report(
                                    "校园登录页面",
                                    texture
                                        .save_to_png(&page_path)
                                        .map(|()| page_path.clone())
                                        .map_err(|error| format!("保存 PNG 失败：{error}")),
                                ),
                                Err(error) => report(
                                    "校园登录页面",
                                    Err(format!("WebKit snapshot 失败：{error}")),
                                ),
                            }
                            maybe_quit(&app_done, quit_after);
                        },
                    );
                }
                None => {
                    report(
                        "校园登录页面",
                        Err("窗口里找不到 campus-webview".to_string()),
                    );
                    maybe_quit(&app_snapshot, quit_after);
                }
            }
        })
    };

    let shoot_after_action = shoot.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + wait_ms), move || {
        match action.as_deref() {
            None => shoot(),
            Some(name) => {
                eprintln!("校园截图模式：点击 {name}");
                click_button(&browser, name);
                glib::timeout_add_local_once(Duration::from_millis(2_600), move || {
                    shoot_after_action();
                });
            }
        }
    });
}

/// 写作舱截图用的真实 LaTeX 草稿（含中文标题与三节正文）。
const LATEX_SAMPLE: &str = r#"\documentclass{article}
\usepackage{ctex}
\title{数字转型与创新生态：一个研究框架}
\author{SciArk}
\begin{document}
\maketitle
\begin{abstract}
本文讨论数字转型如何重塑企业创新生态，并提出可检验的研究命题。
\end{abstract}
\section{引言}
数字技术改变了组织获取、整合与再利用知识的方式。
\section{方法}
采用多案例比较与面板数据回归识别生态协同机制。
\section{结论}
数字转型通过生态协同放大创新绩效，但依赖组织吸收能力。
\end{document}
"#;

const SECTION_SAMPLE: &str = "数字转型不是单一技术采纳，而是组织能力、数据资产与外部生态的协同演化。本文据此提出三个研究命题，并在后续章节给出识别策略与稳健性检验。";

/// 截图自动化：给 Entry 填入文本。
fn set_entry_text(window: &gtk::ApplicationWindow, name: &str, text: &str) {
    if let Some(entry) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
    {
        entry.set_text(text);
    }
}

/// 截图自动化：给 TextView 的 buffer 填入文本。
fn set_text_view_text(window: &gtk::ApplicationWindow, name: &str, text: &str) {
    if let Some(view) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::TextView>().ok())
    {
        view.buffer().set_text(text);
    }
}

fn widget_entry_text(window: &gtk::ApplicationWindow, name: &str) -> Option<String> {
    find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
        .map(|entry| entry.text().to_string())
}

fn widget_list_count(window: &gtk::ApplicationWindow, name: &str) -> Option<u32> {
    find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
        .map(|list| list.observe_children().n_items())
}

/// 截图自动化：切换写作舱编辑器标签页（0 源码 / 1 章节 / 2 编译预览）。
fn select_editor_tab(window: &gtk::ApplicationWindow, page: u32) {
    if let Some(notebook) = find_widget(window.upcast_ref(), "draft-editor-tabs")
        .and_then(|widget| widget.downcast::<gtk::Notebook>().ok())
    {
        notebook.set_current_page(Some(page));
    }
}

/// 截图自动化：触发指定按钮的 clicked 信号。
fn click_button(window: &gtk::ApplicationWindow, name: &str) {
    if let Some(button) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Button>().ok())
    {
        button.emit_clicked();
    }
}

/// 截图自动化：选中 ListBox 的第 index 行（会触发 row-selected）。
fn select_list_row(window: &gtk::ApplicationWindow, name: &str, index: i32) {
    if let Some(list) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
    {
        if let Some(row) = list.row_at_index(index) {
            list.select_row(Some(&row));
        }
    }
}

/// 截图自动化：把 TextView 光标放到文末，模拟用户在正文末尾点一下再插入引用。
fn place_cursor_at_end(window: &gtk::ApplicationWindow, name: &str) {
    if let Some(view) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::TextView>().ok())
    {
        let buffer = view.buffer();
        let end = buffer.end_iter();
        buffer.place_cursor(&end);
    }
}

fn widget_text_view_text(window: &gtk::ApplicationWindow, name: &str) -> Option<String> {
    find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::TextView>().ok())
        .map(|view| {
            let buffer = view.buffer();
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string()
        })
}

fn expand_widget(window: &gtk::ApplicationWindow, name: &str) {
    if let Some(expander) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Expander>().ok())
    {
        expander.set_expanded(true);
    }
}

/// M3.2 截图序列：版本历史（含真实快照）→ 模板对话框 → 引用对话框 →
/// 交回 M3.1 的编译预览。对话框是独立 toplevel，必须按标题单独截取。
fn capture_writing_m32(
    window: gtk::ApplicationWindow,
    dir: PathBuf,
    app: gtk::Application,
    quit_after: bool,
) {
    // 自动保存探针：改完不点「保存草稿」，只靠 1.5 秒防抖写回 core，
    // 把「编辑后 / 防抖后」两个状态都打出来，证明定时器真的生效而不是摆设。
    select_editor_tab(&window, 0);
    let current = widget_text_view_text(&window, "draft-latex").unwrap_or_default();
    let edited =
        format!("{current}\n\n自动保存探针：这一段没有点「保存草稿」，只靠 1.5 秒防抖写回 core。");
    set_text_view_text(&window, "draft-latex", &edited);
    eprintln!(
        "写作舱编辑后自动保存状态：{} · {}",
        widget_text(&window, "draft-autosave-state").unwrap_or_else(|| "（未找到）".into()),
        widget_text(&window, "draft-save-status").unwrap_or_else(|| "（未找到）".into())
    );
    glib::timeout_add_local_once(Duration::from_millis(2400), move || {
        eprintln!(
            "写作舱 1.5 秒防抖后自动保存状态：{} · {}",
            widget_text(&window, "draft-autosave-state").unwrap_or_else(|| "（未找到）".into()),
            widget_text(&window, "draft-save-status").unwrap_or_else(|| "（未找到）".into())
        );
        eprintln!(
            "写作舱防抖后字数：{}",
            widget_text(&window, "draft-wordcount").unwrap_or_else(|| "（未找到）".into())
        );
        capture_writing_history(window, dir, app, quit_after);
    });
}

/// 版本历史（含真实快照）→ 模板对话框 → BibTeX 引用对话框 → M3.3 结构化
/// 引用页 → 交回 M3.1 的编译预览。
fn capture_writing_history(
    window: gtk::ApplicationWindow,
    dir: PathBuf,
    app: gtk::Application,
    quit_after: bool,
) {
    select_editor_tab(&window, 3);
    set_entry_text(&window, "draft-snapshot-label", "M3.2 截图快照");
    glib::timeout_add_local_once(Duration::from_millis(400), move || {
        // 真的走一次 drafts.snapshot，让截图里是 core 返回的真实版本行。
        click_button(&window, "draft-snapshot");
        glib::timeout_add_local_once(Duration::from_millis(900), move || {
            eprintln!(
                "写作舱快照状态：{}",
                widget_text(&window, "draft-save-status").unwrap_or_else(|| "（未找到）".into())
            );
            eprintln!(
                "写作舱版本计数：{}",
                widget_text(&window, "draft-version-count").unwrap_or_else(|| "（未找到）".into())
            );
            eprintln!(
                "写作舱版本列表条数：{}",
                widget_list_count(&window, "draft-version-list")
                    .map(|count| count.to_string())
                    .unwrap_or_else(|| "（未找到）".into())
            );
            capture_window(&window, &dir.join("writing-versions.png")).map_or_else(
                |error| eprintln!("写作舱版本历史截图失败：{error}"),
                |()| {
                    eprintln!(
                        "写作舱版本历史截图已保存：{}",
                        dir.join("writing-versions.png").display()
                    )
                },
            );

            click_button(&window, "draft-new-template");
            glib::timeout_add_local_once(Duration::from_millis(900), move || {
                capture_titled_window(
                    &dir,
                    "从模板新建草稿",
                    "写作舱模板对话框",
                    "writing-template.png",
                );
                close_titled_window("从模板新建草稿");
                glib::timeout_add_local_once(Duration::from_millis(400), move || {
                    click_button(&window, "draft-cite");
                    glib::timeout_add_local_once(Duration::from_millis(900), move || {
                        capture_titled_window(
                            &dir,
                            "插入引用",
                            "写作舱引用对话框",
                            "writing-citation.png",
                        );
                        close_titled_window("插入引用");
                        glib::timeout_add_local_once(Duration::from_millis(400), move || {
                            capture_writing_citations(window, dir, app, quit_after);
                        });
                    });
                });
            });
        });
    });
}

/// M3.3 截图序列：结构化引用页 → 选一篇已入库文献 → 插入 [P1]（真的走
/// drafts.saveCitation）→ 回源码页确认正文里多了 [P1] → 删除节点（证明列表按
/// core 返回刷新，且正文标记失去节点时页面会给提示）→ 交回 M3.1 的编译预览。
fn capture_writing_citations(
    window: gtk::ApplicationWindow,
    dir: PathBuf,
    app: gtk::Application,
    quit_after: bool,
) {
    select_editor_tab(&window, 4);
    glib::timeout_add_local_once(Duration::from_millis(600), move || {
        eprintln!(
            "结构化引用页：计数={} · 文献条数={} · 状态={}",
            widget_text(&window, "citation-count").unwrap_or_else(|| "（未找到）".into()),
            widget_list_count(&window, "citation-paper-list")
                .map(|count| count.to_string())
                .unwrap_or_else(|| "（未找到）".into()),
            widget_text(&window, "citation-status").unwrap_or_else(|| "（未找到）".into())
        );
        select_list_row(&window, "citation-paper-list", 0);
        set_entry_text(&window, "citation-locator", "p. 12");
        set_entry_text(&window, "citation-prefix", "see ");
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            capture_writing_citation_insert(window, dir, app, quit_after);
        });
    });
}

fn capture_writing_citation_insert(
    window: gtk::ApplicationWindow,
    dir: PathBuf,
    app: gtk::Application,
    quit_after: bool,
) {
    // 光标放到文末，模拟用户在正文末尾点一下再插入引用。
    place_cursor_at_end(&window, "draft-latex");
    click_button(&window, "citation-insert");
    glib::timeout_add_local_once(Duration::from_millis(1200), move || {
        eprintln!(
            "结构化引用插入后：计数={} · 列表条数={} · 状态={}",
            widget_text(&window, "citation-count").unwrap_or_else(|| "（未找到）".into()),
            widget_list_count(&window, "citation-list")
                .map(|count| count.to_string())
                .unwrap_or_else(|| "（未找到）".into()),
            widget_text(&window, "citation-status").unwrap_or_else(|| "（未找到）".into())
        );
        capture_window(&window, &dir.join("writing-citations.png")).map_or_else(
            |error| eprintln!("写作舱结构化引用截图失败：{error}"),
            |()| {
                eprintln!(
                    "写作舱结构化引用截图已保存：{}",
                    dir.join("writing-citations.png").display()
                )
            },
        );
        // 切回源码页：截图里能看到光标处的 [P1]，证明标记真的写进了正文。
        select_editor_tab(&window, 0);
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            eprintln!(
                "结构化引用源码页末尾：{}",
                widget_text_view_text(&window, "draft-latex")
                    .map(|text| {
                        let tail: String = {
                            let chars: Vec<char> = text.chars().collect();
                            let start = chars.len().saturating_sub(40);
                            chars[start..].iter().collect()
                        };
                        tail
                    })
                    .unwrap_or_else(|| "（未找到）".into())
            );
            capture_window(&window, &dir.join("writing-citations-source.png")).map_or_else(
                |error| eprintln!("写作舱结构化引用源码截图失败：{error}"),
                |()| {
                    eprintln!(
                        "写作舱结构化引用源码截图已保存：{}",
                        dir.join("writing-citations-source.png").display()
                    )
                },
            );
            select_editor_tab(&window, 4);
            glib::timeout_add_local_once(Duration::from_millis(400), move || {
                // 删掉刚插入的节点：正文里的 [P1] 还在，页面必须明确提示
                // 「引用列表为空，但正文里还有 1 个没有节点的标记」，而不是让列表静默少一行。
                click_button(&window, "citation-delete-0");
                glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                    capture_writing_citation_deleted(window, dir, app, quit_after);
                });
            });
        });
    });
}

fn capture_writing_citation_deleted(
    window: gtk::ApplicationWindow,
    dir: PathBuf,
    app: gtk::Application,
    quit_after: bool,
) {
    eprintln!(
        "结构化引用删除后：计数={} · 列表条数={} · 状态={}",
        widget_text(&window, "citation-count").unwrap_or_else(|| "（未找到）".into()),
        widget_list_count(&window, "citation-list")
            .map(|count| count.to_string())
            .unwrap_or_else(|| "（未找到）".into()),
        widget_text(&window, "citation-status").unwrap_or_else(|| "（未找到）".into())
    );
    capture_window(&window, &dir.join("writing-citations-deleted.png")).map_or_else(
        |error| eprintln!("写作舱结构化引用删除后截图失败：{error}"),
        |()| {
            eprintln!(
                "写作舱结构化引用删除后截图已保存：{}",
                dir.join("writing-citations-deleted.png").display()
            )
        },
    );
    // M3.1：切到「编译预览」，调用 core 的 latex.compile，等终态后截第二张图；失败也照实截图。
    select_editor_tab(&window, 2);
    glib::timeout_add_local_once(Duration::from_millis(500), move || {
        eprintln!(
            "写作舱排版引擎状态：{}",
            widget_text(&window, "latex-status").unwrap_or_else(|| "（未找到）".into())
        );
        click_button(&window, "latex-compile");
        wait_for_compile(&window, &dir, &app, quit_after, 0);
    });
}

/// 按标题找独立 toplevel 窗口（对话框不在主窗口的 widget 树里）。
fn find_toplevel(title: &str) -> Option<gtk::Window> {
    gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
        .find(|window| window.title().as_deref() == Some(title))
}

fn capture_titled_window(dir: &PathBuf, title: &str, name: &str, file: &str) {
    let Some(window) = find_toplevel(title) else {
        eprintln!("{name}截图失败：没有标题为「{title}」的窗口");
        return;
    };
    let path = dir.join(file);
    report(name, capture_window(&window, &path).map(|()| path));
}

fn close_titled_window(title: &str) -> bool {
    match find_toplevel(title) {
        Some(window) => {
            window.close();
            true
        }
        None => false,
    }
}

/// 轮询编译状态，直到 core 返回终态（成功/失败/引擎不可用）或超时；
/// 然后记录真实状态、错误与 PDF 路径，并截 `writing-compile.png`。
fn wait_for_compile(
    window: &gtk::ApplicationWindow,
    dir: &PathBuf,
    app: &gtk::Application,
    quit_after: bool,
    ticks: u32,
) {
    let status = widget_text(window, "latex-status").unwrap_or_default();
    let terminal = [
        "已编译",
        "编译失败",
        "排版引擎不可用",
        "排版服务不可用",
        "未编译",
    ]
        .iter()
        .any(|prefix| status.starts_with(prefix));
    if terminal || ticks >= 200 {
        if ticks >= 200 {
            eprintln!("写作舱编译等待超时：{status}");
        }
        // 展开日志以便截图中能看到 Tectonic 原始输出；正常使用时默认折叠。
        expand_widget(window, "latex-log-expander");
        eprintln!("写作舱编译状态：{status}");
        eprintln!(
            "写作舱编译错误：{}",
            widget_text(window, "latex-error").unwrap_or_else(|| "（无）".into())
        );
        eprintln!(
            "写作舱 PDF 路径：{}",
            widget_text(window, "latex-pdf-path").unwrap_or_else(|| "（无）".into())
        );
        eprintln!(
            "写作舱编译错误明细：{}",
            widget_text(window, "latex-errors").unwrap_or_else(|| "（无）".into())
        );
        eprintln!(
            "写作舱编译日志：{}",
            widget_text_view_text(window, "latex-log")
                .map(|text| text.chars().take(600).collect::<String>())
                .unwrap_or_else(|| "（无）".into())
        );
        let path = dir.join("writing-compile.png");
        let window_capture = window.clone();
        let app_capture = app.clone();
        let dir_pdf = dir.clone();
        // 展开日志后布局会变化，等一帧再截图，避免 WidgetPaintable 抓到空快照。
        glib::timeout_add_local_once(Duration::from_millis(500), move || {
            report(
                "写作舱编译预览",
                capture_window(&window_capture, &path).map(|()| path),
            );

            // M2.2 收尾：回到文献库点「打开 PDF」，等系统查看器起来、窗口重绘一帧
            // 之后再截「外部查看器」状态。放在最后是因为拉起 Chromium 会阻塞主循环，
            // 之前拿到的都是空快照。
            select_module(&window_capture, "02");
            let app_pdf = app_capture.clone();
            let window_pdf = window_capture.clone();
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                let Some(pdf_button) = find_widget_by_prefix(window_pdf.upcast_ref(), "paper-pdf-")
                else {
                    eprintln!("文献库没有「打开 PDF」按钮：跳过 library-pdf.png");
                    maybe_quit(&app_pdf, quit_after);
                    return;
                };
                click_button(&window_pdf, pdf_button.widget_name().as_str());
                eprintln!(
                    "PDF 打开状态：{}",
                    widget_text(&window_pdf, "papers-pdf-status")
                        .unwrap_or_else(|| "（未找到）".into())
                );
                let app_shot = app_pdf.clone();
                glib::timeout_add_local_once(Duration::from_millis(600), move || {
                    let path = dir_pdf.join("library-pdf.png");
                    report(
                        "PDF 外部查看器",
                        capture_window(&window_pdf, &path).map(|()| path),
                    );
                    maybe_quit(&app_shot, quit_after);
                });
            });
        });
        return;
    }
    let window = window.clone();
    let dir = dir.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(500), move || {
        wait_for_compile(&window, &dir, &app, quit_after, ticks + 1);
    });
}

/// 存储错误截图：用 core 返回的真实 `storage_error` 数据渲染恢复窗口。
pub fn capture_storage_error(
    app: &gtk::Application,
    error: &crate::backend::CoreError,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    if let Err(create_error) = std::fs::create_dir_all(&dir) {
        eprintln!("截图失败：无法创建目录 {}：{create_error}", dir.display());
        app.quit();
        return;
    }
    let browser = std::rc::Rc::new(|| {});
    let window = storage::present(app, error, browser);
    let app = app.clone();
    let path = dir.join("storage-error.png");
    glib::timeout_add_local_once(Duration::from_millis(delay_ms.max(900)), move || {
        report("存储恢复", capture_window(&window, &path).map(|()| path));
        maybe_quit(&app, quit_after);
    });
}

/// 非存储类启动错误：没有可渲染的主界面，只记录日志。
pub fn capture_fatal(app: &gtk::Application, error: &crate::backend::CoreError, _dir: PathBuf) {
    eprintln!(
        "启动失败（截图模式下没有可渲染窗口）：{}",
        error.user_message()
    );
    app.quit();
}

/// 在侧栏 ListBox 中选中指定模块。
fn select_module(window: &gtk::ApplicationWindow, code: &str) {
    let Some(list) = find_widget(window.upcast_ref(), "module-list")
        .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
    else {
        return;
    };
    let mut child = list.first_child();
    while let Some(row) = child {
        if row.widget_name() == code {
            if let Ok(row) = row.downcast::<gtk::ListBoxRow>() {
                list.select_row(Some(&row));
            }
            return;
        }
        child = row.next_sibling();
    }
}

/// 把模块页滚到顶部或底部（截图自动化用）。
fn scroll_module(window: &gtk::ApplicationWindow, code: &str, to_end: bool) {
    let Some(scroll) = find_widget(window.upcast_ref(), &format!("module-scroll-{code}"))
        .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok())
    else {
        return;
    };
    let adjustment = scroll.vadjustment();
    let value = if to_end {
        (adjustment.upper() - adjustment.page_size()).max(adjustment.lower())
    } else {
        adjustment.lower()
    };
    adjustment.set_value(value);
}

/// 读取用于证据的 Label 文本。
fn widget_text(window: &gtk::ApplicationWindow, name: &str) -> Option<String> {
    find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Label>().ok())
        .map(|label| label.text().to_string())
}

/// 按 GTK widget name 深度优先找控件（截图自动化用，正式交互不依赖它）。
fn find_widget(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(current) = child {
        if let Some(found) = find_widget(&current, name) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// 按 widget name 前缀找控件；「打开 PDF」按钮的索引随导入顺序变化，不能写死 0。
fn find_widget_by_prefix(root: &gtk::Widget, prefix: &str) -> Option<gtk::Widget> {
    if root.widget_name().starts_with(prefix) {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(current) = child {
        if let Some(found) = find_widget_by_prefix(&current, prefix) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

fn maybe_quit(app: &gtk::Application, quit_after: bool) {
    if quit_after {
        eprintln!("截图完成，退出。");
        app.quit();
    } else {
        eprintln!("截图完成，窗口保持打开（--keep-open）。");
    }
}

fn report(name: &str, result: Result<PathBuf, String>) {
    match result {
        Ok(path) => eprintln!("{name}截图已保存：{}", path.display()),
        Err(error) => eprintln!("{name}截图失败：{error}"),
    }
}

/// 给截图脚本用：生成一页结构完整的最小 PDF，不依赖任何外部工具。
///
/// 只用于 `--capture` 里的 M2.2 附件演示；xref 偏移按实际字节位置计算，
/// 因此生成的文件是合法的 PDF（Chromium、evince 等都能打开）。
fn write_sample_pdf(path: &Path) -> std::io::Result<()> {
    let content = "BT /F1 24 Tf 72 760 Td (SciArk PDF attachment sample) Tj ET\n";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];

    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref
        )
        .as_bytes(),
    );
    std::fs::write(path, out)
}

/// 给截图脚本用：生成两条校园数据库风格的 RIS 记录（含 DOI / 关键词 / ER）。
fn write_sample_ris(path: &Path) -> std::io::Result<()> {
    let content = concat!(
        "TY  - JOUR\r\n",
        "TI  - 数字转型中的科研数据治理\r\n",
        "AU  - 陈, 明\r\n",
        "AU  - Wang, Lei\r\n",
        "PY  - 2025\r\n",
        "JO  - 科研管理\r\n",
        "DO  - 10.1000/sciark.ris.2025.001\r\n",
        "AB  - 讨论高校科研数据治理的组织与技术路径。\r\n",
        "KW  - 科研数据\r\n",
        "KW  - 数字转型\r\n",
        "ER  - \r\n\r\n",
        "TY  - JOUR\r\n",
        "TI  - 开放科学基础设施的可持续运营\r\n",
        "AU  - Li, Na\r\n",
        "PY  - 2024\r\n",
        "JO  - 图书情报工作\r\n",
        "DO  - 10.1000/sciark.ris.2024.002\r\n",
        "ER  - \r\n\r\n",
    );
    std::fs::write(path, content)
}

#[cfg(test)]
mod tests {
    use super::{write_sample_pdf, write_sample_ris};

    #[test]
    fn sample_ris_has_two_complete_records() {
        let path =
            std::env::temp_dir().join(format!("sciark-gtk-sample-ris-{}.ris", std::process::id()));
        write_sample_ris(&path).expect("生成样例 RIS");
        let text = std::fs::read_to_string(&path).expect("读取样例 RIS");
        assert_eq!(text.matches("TY  - JOUR").count(), 2, "应有两条 JOUR 记录");
        assert_eq!(text.matches("ER  - ").count(), 2, "每条记录都应以 ER 结束");
        assert!(text.contains("10.1000/sciark.ris.2025.001"), "缺少 DOI");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sample_pdf_is_a_valid_single_page_document() {
        let path =
            std::env::temp_dir().join(format!("sciark-gtk-sample-pdf-{}.pdf", std::process::id()));
        write_sample_pdf(&path).expect("生成样例 PDF");
        let bytes = std::fs::read(&path).expect("读取样例 PDF");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"), "缺少 PDF 头");
        assert!(text.contains("/Type /Page "), "缺少页面对象");
        assert!(text.contains("startxref"), "缺少 xref 入口");
        assert!(text.trim_end().ends_with("%%EOF"), "缺少文件结尾");
        // xref 里的偏移必须真的指向对象起始位置，否则查看器会重建/报错。
        let start: usize = text
            .rsplit("startxref\n")
            .next()
            .and_then(|tail| tail.split('\n').next())
            .and_then(|offset| offset.trim().parse().ok())
            .expect("startxref 偏移");
        assert_eq!(&bytes[start..start + 4], b"xref");
        let _ = std::fs::remove_file(&path);
    }
}

/// 用 GSK 把窗口当前帧渲染为 PNG。
fn capture_window<W: IsA<gtk::Window> + IsA<gtk::Widget>>(
    window: &W,
    path: &Path,
) -> Result<(), String> {
    let width = if window.width() > 0 {
        window.width()
    } else {
        window.default_width()
    };
    let height = if window.height() > 0 {
        window.height()
    } else {
        window.default_height()
    };
    if width <= 0 || height <= 0 {
        return Err(format!("窗口尺寸无效：{width}×{height}"));
    }

    let native = window
        .native()
        .ok_or("窗口尚未映射到 GDK surface，无法取 renderer")?;
    let renderer = native.renderer().ok_or("GDK surface 没有 GSK renderer")?;

    let paintable = gtk::WidgetPaintable::new(Some(window));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, width as f64, height as f64);
    let node = snapshot
        .to_node()
        .ok_or("窗口快照为空（WidgetPaintable 没有记录到绘制内容）")?;

    let viewport = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(&node, Some(&viewport));
    texture
        .save_to_png(path)
        .map_err(|error| format!("写入 PNG 失败：{error}"))
}
