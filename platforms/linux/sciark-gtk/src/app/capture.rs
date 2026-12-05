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
use crate::backend::{DraftSaveInput, DraftSection};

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
    if std::env::var_os("SCIARK_M34_CAPTURE").is_some() {
        capture_m34(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_AI_CAPTURE").is_some() {
        capture_ai(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_JOBS_CAPTURE").is_some() {
        capture_jobs(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_LAN_CAPTURE").is_some() {
        capture_lan(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_UPDATE_CAPTURE").is_some() {
        capture_update(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_TRACE_CAPTURE").is_some() {
        capture_trace(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_FT_CAPTURE").is_some() {
        capture_ft(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_AN_CAPTURE").is_some() {
        capture_an(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_ED_CAPTURE").is_some() {
        capture_ed(app, state, launch, dir, delay_ms, quit_after);
        return;
    }
    if std::env::var_os("SCIARK_GV_CAPTURE").is_some() {
        capture_gv(app, state, launch, dir, delay_ms, quit_after);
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

/// M3.4 截图：应用内 PDF 阅读器（含预置标注）、导出对话框、参考文献页签。
///
/// 需要 native core：阅读器要真实 `papers.annotations` / `papers.saveAnnotation`，
/// 参考文献页要真实 `drafts.bibliography`。core 0.10.0 还没有 M3.4 的两个方法时，
/// 页签会照实显示「需要 sciark-core 0.11.0」的中文提示，同样截图并如实记录。
fn capture_m34(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M3.4 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);

    let Some(project) = m34_project(state, launch) else {
        eprintln!("M3.4 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    // 1) 真实走 papers.importPdf：生成两页样例 PDF 并入库。
    let sample_pdf = dir.join("m3_4-标注样例.pdf");
    if let Err(error) = write_sample_pdf_pages(&sample_pdf, 2) {
        eprintln!("M3.4 截图：无法写出样例 PDF：{error}");
        maybe_quit(app, quit_after);
        return;
    }
    match library::import_pdf_path(state, &project.id, &sample_pdf) {
        Ok(imported) => eprintln!(
            "M3.4 截图：PDF 入库（papers.importPdf）标题={} · {} 字节 · duplicate={}",
            imported.title, imported.pdf_size, imported.duplicate
        ),
        Err(error) => eprintln!("M3.4 截图：PDF 入库失败：{error}"),
    }

    // 2) 真实走 papers.saveAnnotation：先落四条标注，阅读器打开时读回来。
    let paper_id = state
        .client
        .list_papers(&project.id, 50, 0)
        .ok()
        .and_then(|list| list.papers.into_iter().find(|paper| paper.has_pdf))
        .map(|paper| paper.id);
    let Some(paper_id) = paper_id else {
        eprintln!("M3.4 截图：课题里没有带 PDF 的文献，跳过");
        maybe_quit(app, quit_after);
        return;
    };
    m34_seed_annotations(state, &project.id, &paper_id);

    // 2b) 端到端验证 papers.annotatedPdf：先只导第 1 页（带备注），再导全文。
    //     这一步不点对话框，直接读 core 的返回，日志里留下 path / includedPages。
    for (label, pages) in [("全文", Vec::new()), ("第 1 页", vec![1_u32])] {
        match state
            .client
            .paper_annotated_pdf(&project.id, &paper_id, &pages, true)
        {
            Ok(export) => eprintln!(
                "M3.4 截图：annotatedPdf（{label}）→ {} · pages={} · annotations={} · includedPages={:?}",
                export.path, export.pages, export.annotations, export.included_pages
            ),
            Err(error) => eprintln!(
                "M3.4 截图：annotatedPdf（{label}）失败：{}",
                error.user_message()
            ),
        }
    }

    // 3) 打开课题页 → 文献雷达 → 「阅读标注」。
    let window = workspace::open(app, state, &project);
    select_module(&window, "02");
    let window_for_shot = window.clone();
    let dir_for_reader = dir.clone();
    let app_for_reader = app.clone();
    let state_for_reader = state.clone();
    let project_for_reader = project.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 1_200), move || {
        click_button(&window_for_shot, "paper-read-0");
        // 渲染线程要跑 pdfinfo + pdftoppm，两页 110 dpi 通常 1 秒内完成。
        glib::timeout_add_local_once(Duration::from_millis(2_400), move || {
            let Some(reader) = find_toplevel_prefix("PDF · ") else {
                eprintln!("M3.4 截图：没有找到 PDF 阅读器窗口（poppler 缺失或渲染失败？）");
                maybe_quit(&app_for_reader, quit_after);
                return;
            };
            let reader_path = dir_for_reader.join("m3_4-pdf-reader.png");
            report(
                "PDF 阅读器（含标注）",
                capture_window(&reader, &reader_path).map(|()| reader_path),
            );

            // 3b) 往下滚约四分之一，让第 1 页中下部的矩形与备注标记进画面
            //     （四类标注各自被截到一次）；滚到底会越过第 1 页，看不到它们。
            if let Some(scroll) = find_widget(reader.upcast_ref(), "pdf-scroll")
                .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok())
            {
                let adjustment = scroll.vadjustment();
                adjustment.set_value(
                    (adjustment.upper() - adjustment.page_size()).max(0.0) * 0.25,
                );
            }
            let dir_for_scrolled = dir_for_reader.clone();
            let app_for_scrolled = app_for_reader.clone();
            let state_for_scrolled = state_for_reader.clone();
            let project_for_scrolled = project_for_reader.clone();
            let reader_for_scrolled = reader.clone();
            glib::timeout_add_local_once(Duration::from_millis(400), move || {
                let scrolled_path = dir_for_scrolled.join("m3_4-pdf-reader-annotations.png");
                report(
                    "PDF 标注细节（矩形 / 备注）",
                    capture_window(&reader_for_scrolled, &scrolled_path)
                        .map(|()| scrolled_path),
                );

                // 4) 导出对话框：页码范围 + 是否包含备注。
                if let Some(export) =
                    find_widget(reader_for_scrolled.upcast_ref(), "pdf-export")
                        .and_then(|widget| widget.downcast::<gtk::Button>().ok())
                {
                    export.emit_clicked();
                }
                let dir_for_export = dir_for_scrolled.clone();
                let app_for_export = app_for_scrolled.clone();
                let state_for_export = state_for_scrolled.clone();
                let project_for_export = project_for_scrolled.clone();
                let reader_for_export = reader_for_scrolled.clone();
                glib::timeout_add_local_once(Duration::from_millis(900), move || {
                    capture_titled_window(
                        &dir_for_export,
                        "导出带标注的 PDF",
                        "M3.4 导出对话框",
                        "m3_4-pdf-export.png",
                    );
                    // 填一个真实页码范围再截一次，证明解析器在界面里生效。
                    if let Some(entry) = find_toplevel("导出带标注的 PDF")
                        .and_then(|window| find_widget(window.upcast_ref(), "pdf-export-pages"))
                        .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
                    {
                        entry.set_text("1");
                    }
                    let dir_for_pages = dir_for_export.clone();
                    let app_for_pages = app_for_export.clone();
                    let state_for_pages = state_for_export.clone();
                    let project_for_pages = project_for_export.clone();
                    let reader_for_pages = reader_for_export.clone();
                    glib::timeout_add_local_once(Duration::from_millis(500), move || {
                        capture_titled_window(
                            &dir_for_pages,
                            "导出带标注的 PDF",
                            "M3.4 导出页码范围",
                            "m3_4-pdf-export-pages.png",
                        );
                        close_titled_window("导出带标注的 PDF");
                        reader_for_pages.close();

                        // 5) 写作舱 → 结构化引用页 → 生成参考文献 / 重新编号。
                        capture_m34_writing(
                            app_for_pages.clone(),
                            state_for_pages.clone(),
                            project_for_pages.clone(),
                            dir_for_pages.clone(),
                            quit_after,
                        );
                    });
                });
            });
        });
    });
}

/// M3.4 截图第二段：写作舱的参考文献页签与重新编号确认框。
fn capture_m34_writing(
    app: gtk::Application,
    state: Rc<AppState>,
    project: crate::backend::ProjectSummary,
    dir: Rc<PathBuf>,
    quit_after: bool,
) {
    let window = workspace::open(&app, &state, &project);
    select_module(&window, "06");
    // 写作舱打开后会先跑 drafts.list → 无草稿则建一份空草稿 → 载入，等它落定。
    glib::timeout_add_local_once(Duration::from_millis(2_500), move || {
        // 正文里放 [P1]、[P3]（故意缺 [P2]），重新编号才有真实 mapping；
        // 两个 marker 指向同一篇文献，参考文献页应把它们合并成一条并进别名。
        let source = "\\documentclass{article}\n\\begin{document}\n\
                      数字转型重塑创新生态 [P1]，而吸收能力决定边界 [P3]。\n\
                      \\end{document}\n";
        let title = "数字转型与创新生态";
        set_entry_text(&window, "draft-title", title);
        set_text_view_text(&window, "draft-latex", source);
        click_button(&window, "draft-save");

        let window_for_cite = window.clone();
        let state_for_cite = state.clone();
        let project_for_cite = project.clone();
        let dir_for_cite = dir.clone();
        let app_for_cite = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1_100), move || {
            eprintln!(
                "M3.4 截图：保存后正文 {} 字符 · 状态 {}",
                widget_text_view_text(&window_for_cite, "draft-latex")
                    .map(|text| text.chars().count().to_string())
                    .unwrap_or_else(|| "（未找到）".into()),
                widget_text(&window_for_cite, "draft-save-status")
                    .unwrap_or_else(|| "（未找到）".into())
            );
            // 正文必须先存进 core：drafts.bibliography 读的是库里的草稿，不是编辑器缓冲。
            m34_seed_citations(&state_for_cite, &project_for_cite.id);
            click_button(&window_for_cite, "citation-refresh");
            select_editor_tab(&window_for_cite, 4);
            let window_for_shot = window_for_cite.clone();
            let dir_for_bib = dir_for_cite.clone();
            let app_for_bib = app_for_cite.clone();
            glib::timeout_add_local_once(Duration::from_millis(900), move || {
                click_button(&window_for_shot, "bibliography-build");
                let window_for_bib_shot = window_for_shot.clone();
                let dir_for_bib_shot = dir_for_bib.clone();
                glib::timeout_add_local_once(Duration::from_millis(1_400), move || {
                    eprintln!(
                        "M3.4 截图：参考文献状态 {}",
                        widget_text(&window_for_bib_shot, "bibliography-status")
                            .unwrap_or_else(|| "（未找到）".into())
                    );
                    // 引用页的上半部分是引用节点，参考文献在下面：先滚到底再截图。
                    scroll_widget_to_bottom(&window_for_bib_shot, "citation-page-scroll");
                    let window_for_bib_image = window_for_bib_shot.clone();
                    let dir_for_bib_image = dir_for_bib_shot.clone();
                    glib::timeout_add_local_once(Duration::from_millis(400), move || {
                        let path = dir_for_bib_image.join("m3_4-bibliography.png");
                        report(
                            "参考文献页签",
                            capture_window(&window_for_bib_image, &path).map(|()| path),
                        );

                        click_button(&window_for_bib_image, "citation-renumber");
                        let dir_for_dialog = dir_for_bib_image.clone();
                        glib::timeout_add_local_once(Duration::from_millis(900), move || {
                            capture_modal_window(
                                &dir_for_dialog,
                                "M3.4 重新编号确认框",
                                "m3_4-renumber.png",
                            );
                            maybe_quit(&app_for_bib, quit_after);
                        });
                    });
                });
            });
        });
    });
}

/// M4.1 截图：AI 设置页 + 连接测试结果。
///
/// 只使用 `127.0.0.1` 上的本地 stub（OpenAI 兼容）和假密钥 `sk-local-test`；
/// 密钥写进 `SCIARK_DATA_DIR` 指向的临时数据目录，绝不读取用户真实密钥，
/// 也绝不访问付费端点。要求运行时已设置 `SCIARK_DATA_DIR`，并保证 stub 在跑。
fn capture_ai(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M4.1 AI 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let app = app.clone();

    match crate::backend::ai::write_ai_key(&state.data_dir, "sk-local-test") {
        Ok(path) => eprintln!(
            "M4.1 截图：假密钥 sk-local-test 已写入 {}（0600；不是真实密钥）",
            path.display()
        ),
        Err(error) => eprintln!("M4.1 截图：写入假密钥失败：{error}"),
    }

    let window = super::settings::open(state, launch);
    if let Some(notebook) = find_widget(window.upcast_ref(), "settings-notebook")
        .and_then(|widget| widget.downcast::<gtk::Notebook>().ok())
    {
        notebook.set_current_page(Some(1));
    }
    if let Some(provider) = find_widget(window.upcast_ref(), "ai-provider")
        .and_then(|widget| widget.downcast::<gtk::DropDown>().ok())
    {
        // custom 允许填本地 stub；下拉顺序与 AI_PROVIDERS 一致。
        provider.set_selected(2);
    }
    set_entry_text(&window, "ai-base-url", "http://127.0.0.1:18765/v1");
    set_entry_text(&window, "ai-model", "stub-chat");
    if let Some(spin) = find_widget(window.upcast_ref(), "ai-temperature")
        .and_then(|widget| widget.downcast::<gtk::SpinButton>().ok())
    {
        spin.set_value(0.3);
    }
    if let Some(spin) = find_widget(window.upcast_ref(), "ai-max-tokens")
        .and_then(|widget| widget.downcast::<gtk::SpinButton>().ok())
    {
        spin.set_value(512.0);
    }
    if let Some(switch) = find_widget(window.upcast_ref(), "ai-enabled")
        .and_then(|widget| widget.downcast::<gtk::Switch>().ok())
    {
        switch.set_active(true);
    }
    // 真正走一次 ai.saveSettings（真实 core），截图上能看到“已保存”而不是默认值。
    click_button(&window, "ai-save-settings");

    let window_for_settings = window.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
        let settings_path = dir.join("m4_1-ai-settings.png");
        report(
            "AI 设置（本机 0600 密钥）",
            capture_window(&window_for_settings, &settings_path).map(|()| settings_path),
        );

        click_button(&window_for_settings, "ai-test");
        let window_for_test = window_for_settings.clone();
        glib::timeout_add_local_once(Duration::from_millis(1_600), move || {
            let test_path = dir.join("m4_1-ai-test.png");
            report(
                "AI 连接测试（127.0.0.1 stub）",
                capture_window(&window_for_test, &test_path).map(|()| test_path),
            );
            window_for_test.close();
            maybe_quit(&app, quit_after);
        });
    });
}

/// M5.1 截图：打开「更新」页，把清单地址指向截图目录里的本地发布清单，
/// 真实走一次 `app.saveUpdateSettings` + `app.checkUpdate`（不联网、不下载），
/// 截下版本对比与 Linux 资产行。清单版本取运行中的 GTK 版本 patch + 1，
/// 保证 `available` 为真。
fn capture_update(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M5.1 更新截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let app = app.clone();

    let mut parts = env!("CARGO_PKG_VERSION").split('.');
    let major = parts.next().unwrap_or("0");
    let minor = parts.next().unwrap_or("0");
    let patch: u64 = parts
        .next()
        .and_then(|part| part.split('-').next())
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    let latest = format!("{major}.{minor}.{}", patch + 1);
    let manifest = serde_json::json!({
        "schema": "sciark-release@1",
        "version": latest,
        "channel": "stable",
        "generatedAt": "2026-12-01T00:00:00Z",
        "notes": "M5.1 GTK 更新检查截图清单（本机文件，不联网）",
        "assets": {
            "linux": {
                "file": format!("sciark-gtk-{latest}-linux-x86_64.tar.gz"),
                "bytes": 42_123_456u64,
                "sha256": "b".repeat(64)
            }
        }
    });
    let manifest_path = dir.join("sciark-release-capture.json");
    if let Err(error) = std::fs::write(&manifest_path, manifest.to_string()) {
        eprintln!("M5.1 截图：写本地清单失败：{error}");
        maybe_quit(&app, quit_after);
        return;
    }
    eprintln!(
        "M5.1 截图：本地清单 {}（版本 {latest}，不联网）",
        manifest_path.display()
    );

    let window = super::settings::open(state, launch);
    if let Some(notebook) = find_widget(window.upcast_ref(), "settings-notebook")
        .and_then(|widget| widget.downcast::<gtk::Notebook>().ok())
    {
        // 页签顺序：通用 0、AI 1、更新 2。
        notebook.set_current_page(Some(2));
    }
    set_entry_text(
        &window,
        "update-manifest-url",
        &manifest_path.display().to_string(),
    );
    click_button(&window, "update-save");

    glib::timeout_add_local_once(Duration::from_millis(600), move || {
        click_button(&window, "update-check");
        let dir_shot = dir.clone();
        glib::timeout_add_local_once(Duration::from_millis(1_500), move || {
            let path = dir_shot.join("m5_1-update-check.png");
            report(
                "更新检查（本地发布清单）",
                capture_window(&window, &path).map(|()| path),
            );
            window.close();
            maybe_quit(&app, quit_after);
        });
    });
}

/// M6 截图：先用真实 RPC 写入一次运行轨迹与一条连接器事件，再打开
/// 「连接器与轨迹」页截取只读视图（不联网、不调用任何外部工具）。
fn capture_trace(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M6 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M6 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    let existing = state
        .client
        .trace_timeline(&project.id, 5)
        .map(|timeline| timeline.entries.len())
        .unwrap_or(0);
    if existing == 0 {
        let started = state.client.call(
            "run.start",
            serde_json::json!({
                "projectId": project.id,
                "kind": "connector",
                "title": "连接器目录巡检"
            }),
        );
        match started {
            Ok(value) => {
                if let Some(run_id) = value["run"]["runId"].as_str() {
                    let _ = state.client.call(
                        "run.frame",
                        serde_json::json!({
                            "projectId": project.id,
                            "runId": run_id,
                            "kind": "retrieval",
                            "title": "读取内置连接器目录",
                            "payload": "sciark-connectors@1 · 14 项 · 只读"
                        }),
                    );
                    let _ = state.client.call(
                        "run.finish",
                        serde_json::json!({
                            "projectId": project.id,
                            "runId": run_id,
                            "status": "succeeded",
                            "summary": "目录读取完成；未联网，未调用外部工具。"
                        }),
                    );
                }
            }
            Err(error) => eprintln!("M6 截图：run.start 失败：{}", error.user_message()),
        }
        let recorded = state.client.call(
            "connector.record",
            serde_json::json!({
                "projectId": project.id,
                "connectorId": "catalyzex",
                "action": "关联代码查看（仅登记）",
                "status": "skipped",
                "paramsSummary": "截图演示：记录一次只读连接器的跳过事件"
            }),
        );
        match recorded {
            Ok(_) => eprintln!("M6 截图：已记录一条 catalyzex 连接器事件"),
            Err(error) => eprintln!("M6 截图：connector.record 失败：{}", error.user_message()),
        }
    }

    let window = workspace::open(app, state, &project);
    select_module(&window, "13");
    let app = app.clone();
    let window_for_shot = window.clone();
    let dir_for_shot = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 900), move || {
        let path = dir_for_shot.join("m6-trace.png");
        let app_done = app.clone();
        let window_done = window_for_shot.clone();
        lan_capture_retry(
            window_for_shot,
            path,
            "连接器与轨迹（只读）",
            5,
            Rc::new(move || {
                window_done.close();
                maybe_quit(&app_done, quit_after);
            }),
        );
    });
}

/// M7 截图：数据目录里预先用 CLI 写入课题、文献与一条全文记录，这里只打开只读页。
fn capture_ft(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M7 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M7 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    let window = workspace::open(app, state, &project);
    select_module(&window, "14");
    let app = app.clone();
    let window_for_shot = window.clone();
    let dir_for_shot = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 900), move || {
        let path = dir_for_shot.join("m7-fulltext.png");
        let app_done = app.clone();
        let window_done = window_for_shot.clone();
        lan_capture_retry(
            window_for_shot,
            path,
            "全文获取与校验（只读）",
            5,
            Rc::new(move || {
                window_done.close();
                maybe_quit(&app_done, quit_after);
            }),
        );
    });
}

/// M8 截图：数据目录里预先用 CLI 写入课题、文献与结构化分析，这里只打开只读页。
fn capture_an(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M8 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M8 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    let window = workspace::open(app, state, &project);
    select_module(&window, "16");
    select_analysis_paper(&window, 3);
    let app = app.clone();
    let window_for_shot = window.clone();
    let dir_for_shot = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 900), move || {
        let path = dir_for_shot.join("m8-analysis.png");
        let app_done = app.clone();
        let window_done = window_for_shot.clone();
        lan_capture_retry(
            window_for_shot,
            path,
            "结构化分析与主题覆盖（只读）",
            5,
            Rc::new(move || {
                window_done.close();
                maybe_quit(&app_done, quit_after);
            }),
        );
    });
}

/// M9 截图：用真实 core 造一份含套语与长句的演示草稿，生成建议并接受一条，
/// 打开写作诊断页，让右栏同时出现已接受与待处理两种状态。
fn capture_ed(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M9 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M9 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    let existing = state
        .client
        .list_drafts(&project.id)
        .ok()
        .and_then(|list| {
            list.drafts
                .into_iter()
                .find(|draft| draft.title == "写作诊断演示")
        })
        .map(|draft| draft.id);
    let input = DraftSaveInput {
        id: existing,
        title: "写作诊断演示".into(),
        sections: vec![
            DraftSection::new(
                "intro",
                "引言",
                "综上所述，数字转型并不是单一技术的引入，而是组织流程、数据治理与人员能力在同一时间尺度上的重新编排，因此这一节先交代研究对象与问题边界。\n\n在研究设计上，本文把创新生态视为由高校、企业、政府与中介机构共同构成的网络，并尝试回答三个问题：网络位置如何影响知识流动，知识流动又如何反过来塑造主体的协作策略，以及在资源约束条件下哪些机制最值得优先投入，这些问题需要同时考虑时间维度与空间维度，不能只依赖横截面数据做静态比较，也不能把相关性直接当作因果证据。\n\n值得注意的是，既有研究已经积累了大量案例证据，但跨区域比较仍然有限。",
            ),
            DraftSection::new("method", "方法", "本节说明样本、变量与识别策略。"),
        ],
        latex_source: String::new(),
        template_id: None,
    };
    let draft = match state.client.save_draft(&project.id, &input) {
        Ok(draft) => draft,
        Err(error) => {
            eprintln!("M9 截图：保存演示草稿失败：{error}");
            maybe_quit(app, quit_after);
            return;
        }
    };
    if let Err(error) = state
        .client
        .editor_suggest(&project.id, &draft.id, "intro")
    {
        eprintln!("M9 截图：生成规则建议失败：{error}");
    }
    if let Ok(list) =
        state
            .client
            .editor_list_suggestions(&project.id, &draft.id, Some("pending"))
    {
        if let Some(first) = list.suggestions.first() {
            if let Err(error) =
                state
                    .client
                    .editor_decide(&project.id, &draft.id, &first.id, "accept")
            {
                eprintln!("M9 截图：接受首条建议失败：{error}");
            }
        }
    }

    let window = workspace::open(app, state, &project);
    window.set_size_request(1180, 800);
    // 截图环境里交叉淡入会停在半帧，截图前关掉过渡，保证抓到完整页面。
    if let Some(stack) = window
        .child()
        .and_then(|child| child.downcast::<gtk::Paned>().ok())
        .and_then(|paned| paned.end_child())
        .and_then(|child| child.downcast::<gtk::Stack>().ok())
    {
        stack.set_transition_type(gtk::StackTransitionType::None);
    }
    select_module(&window, "15");
    let app = app.clone();
    let window_for_shot = window.clone();
    let dir_for_shot = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 1200), move || {
        let path = dir_for_shot.join("m9-editor.png");
        let app_done = app.clone();
        let window_done = window_for_shot.clone();
        lan_capture_retry(
            window_for_shot,
            path,
            "写作诊断与建议（M9）",
            5,
            Rc::new(move || {
                window_done.close();
                maybe_quit(&app_done, quit_after);
            }),
        );
    });
}

/// M10 截图：用真实 core 初始化仓库、提交两版草稿，再打开版本控制页。
fn capture_gv(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M10 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = gv_project(state, launch) else {
        eprintln!("M10 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    match state.client.vcs_status(&project.id) {
        Ok(status) if status.initialized => {}
        Ok(_) => {
            if let Err(error) = state.client.vcs_init(&project.id) {
                eprintln!("M10 截图：初始化版本库失败：{}", error.user_message());
            }
        }
        Err(error) => eprintln!("M10 截图：读取版本状态失败：{}", error.user_message()),
    }

    let existing = state
        .client
        .list_drafts(&project.id)
        .ok()
        .and_then(|list| {
            list.drafts
                .into_iter()
                .find(|draft| draft.title == "版本控制演示")
        })
        .map(|draft| draft.id);
    let first = DraftSaveInput {
        id: existing,
        title: "版本控制演示".into(),
        sections: vec![
            DraftSection::new(
                "intro",
                "引言",
                "本文关注数字转型与创新生态之间的关系，先交代研究对象、数据来源与问题边界，\
                 并说明为什么把组织能力与外部协作同时纳入分析框架。",
            ),
            DraftSection::new(
                "method",
                "方法",
                "样本覆盖 2018—2025 年的区域面板，识别策略采用双向固定效应，\
                 并在附录给出稳健性检验。",
            ),
        ],
        latex_source: String::new(),
        template_id: None,
    };
    let draft = match state.client.save_draft(&project.id, &first) {
        Ok(draft) => draft,
        Err(error) => {
            eprintln!("M10 截图：保存演示草稿失败：{}", error.user_message());
            maybe_quit(app, quit_after);
            return;
        }
    };
    if let Err(error) = state.client.vcs_commit(&project.id, "写作诊断后的第一版") {
        eprintln!("M10 截图：第一次提交失败：{}", error.user_message());
    }

    let second = DraftSaveInput {
        id: Some(draft.id.clone()),
        title: "版本控制演示".into(),
        sections: vec![
            DraftSection::new(
                "intro",
                "引言",
                "本文关注数字转型与创新生态之间的关系，先交代研究对象、数据来源与问题边界，\
                 并说明为什么把组织能力与外部协作同时纳入分析框架。",
            ),
            DraftSection::new(
                "method",
                "方法",
                "样本覆盖 2018—2025 年的区域面板，识别策略采用双向固定效应，\
                 并在附录给出稳健性检验。",
            ),
            DraftSection::new(
                "results",
                "结果",
                "基准回归显示，数字能力与外部协作的交互项显著为正；分样本结果在制造业\
                 与生产性服务业中一致，说明协同效应并非由单一行业驱动。",
            ),
        ],
        latex_source: String::new(),
        template_id: None,
    };
    if let Err(error) = state.client.save_draft(&project.id, &second) {
        eprintln!("M10 截图：补充结果段失败：{}", error.user_message());
    }
    if let Err(error) = state.client.vcs_commit(&project.id, "补充结果段") {
        eprintln!("M10 截图：第二次提交失败：{}", error.user_message());
    }

    let window = workspace::open(app, state, &project);
    window.set_size_request(1180, 900);
    if let Some(stack) = window
        .child()
        .and_then(|child| child.downcast::<gtk::Paned>().ok())
        .and_then(|paned| paned.end_child())
        .and_then(|child| child.downcast::<gtk::Stack>().ok())
    {
        stack.set_transition_type(gtk::StackTransitionType::None);
    }
    select_module(&window, "17");
    let app = app.clone();
    let window_for_shot = window.clone();
    let dir_for_shot = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 1200), move || {
        select_list_row(&window_for_shot, "gv-history", 0);
        click_button(&window_for_shot, "gv-diff");
        let app_done = app.clone();
        let window_done = window_for_shot.clone();
        let path = dir_for_shot.join("m10-vcs.png");
        glib::timeout_add_local_once(Duration::from_millis(500), move || {
            let app_final = app_done.clone();
            let window_final = window_done.clone();
            lan_capture_retry(
                window_done,
                path,
                "版本控制（M10）",
                5,
                Rc::new(move || {
                    window_final.close();
                    maybe_quit(&app_final, quit_after);
                }),
            );
        });
    });
}

/// M10 截图用的课题：优先复用同名演示课题，没有就新建一个。
fn gv_project(
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
) -> Option<crate::backend::ProjectSummary> {
    if let Some(project) = state
        .projects
        .borrow()
        .iter()
        .find(|project| project.title == "版本控制演示")
        .cloned()
    {
        return Some(project);
    }
    let input = crate::backend::CreateProjectInput {
        title: "版本控制演示".to_string(),
        field: "研究基础设施".to_string(),
        question: "课题级 Git 如何保存草稿快照，并支持查看差异与恢复旧版本？".to_string(),
        summary: "M10 版本控制 GTK 截图用课题".to_string(),
        research_type: "empirical".to_string(),
        stage: "writing".to_string(),
    };
    match state.client.create_project(&input) {
        Ok(project) => {
            let _ = state.reload_projects();
            eprintln!("M10 截图：新建课题 {}（{}）", project.title, project.id);
            Some(project)
        }
        Err(error) => {
            eprintln!("M10 截图：新建课题失败：{}", error.user_message());
            let _ = launch;
            None
        }
    }
}

/// M4.2 截图：用真实 core 跑一个 Python 任务，依次截下表单、运行中与完成态。
fn capture_jobs(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M4.2 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M4.2 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    let project_dir = super::jobs::project_dir(&project, &state.data_dir);
    let script = project_dir.join("jobs").join("m4_2-demo.py");
    if let Some(parent) = script.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!("M4.2 截图：无法创建脚本目录：{error}");
            maybe_quit(app, quit_after);
            return;
        }
    }
    if let Err(error) = std::fs::write(&script, M4_2_SAMPLE_SCRIPT) {
        eprintln!("M4.2 截图：无法写入样例脚本：{error}");
        maybe_quit(app, quit_after);
        return;
    }
    eprintln!("M4.2 截图：样例脚本 {}", script.display());

    let window = workspace::open(app, state, &project);
    select_module(&window, "10");
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 2_600), move || {
        set_entry_text(&window, "jobs-title", "清洗问卷数据（示例）");
        set_entry_text(&window, "jobs-script", "jobs/m4_2-demo.py");
        set_entry_text(&window, "jobs-args", "--demo");
        if let Some(spin) = find_widget(window.upcast_ref(), "jobs-timeout")
            .and_then(|widget| widget.downcast::<gtk::SpinButton>().ok())
        {
            spin.set_value(60.0);
        }
        let page_path = dir.join("m4_2-jobs-page.png");
        let next: Rc<dyn Fn()> = {
            let window = window.clone();
            let app = app.clone();
            let dir = dir.clone();
            Rc::new(move || {
                click_button(&window, "jobs-start");
                let window_running = window.clone();
                let dir_running = dir.clone();
                let app_running = app.clone();
                glib::timeout_add_local_once(Duration::from_millis(1_500), move || {
                    let running_path = dir_running.join("m4_2-jobs-running.png");
                    report(
                        "计算任务（运行中，日志分批写入）",
                        capture_window(&window_running, &running_path).map(|()| running_path),
                    );
                    let window_done = window_running.clone();
                    let dir_done = dir_running.clone();
                    let app_done = app_running.clone();
                    glib::timeout_add_local_once(Duration::from_millis(4_500), move || {
                        let done_path = dir_done.join("m4_2-jobs-finished.png");
                        report(
                            "计算任务（已完成，产物已登记）",
                            capture_window(&window_done, &done_path).map(|()| done_path),
                        );
                        maybe_quit(&app_done, quit_after);
                    });
                });
            })
        };
        capture_page_then(window.clone(), page_path, 4, next);
    });
}

/// 样例脚本刻意分步输出并写入 CSV，便于截图展示日志分批与产物登记。
const M4_2_SAMPLE_SCRIPT: &str = r##"#!/usr/bin/env python3
"""M4.2 截图用样例：模拟问卷清洗，输出日志并生成两个产物。"""
import csv
import time

print("开始清洗问卷数据", flush=True)
rows = [["样本", "数值"], ["A", 1.0], ["B", 2.0], ["C", 3.5]]
for step in range(1, 4):
    print(f"第 {step} 步：校验 {step * 400} 行", flush=True)
    time.sleep(1.4)
with open("result.csv", "w", newline="", encoding="utf-8") as handle:
    csv.writer(handle).writerows(rows)
with open("summary.md", "w", encoding="utf-8") as handle:
    handle.write("# 清洗摘要\n\n- 样本：3\n- 缺失：0\n")
print("产物已写入 result.csv 与 summary.md", flush=True)
"##;

/// M4.3 截图：真实 core 写身份与邀请，再走一次本机回环配对，展示身份、
/// 邀请码、授权与只读摘要。配对也经过与真实主机相同的 HTTP + HMAC 路径。
fn capture_lan(
    app: &gtk::Application,
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
    dir: PathBuf,
    delay_ms: u64,
    quit_after: bool,
) {
    eprintln!(
        "M4.3 截图模式：等待 {delay_ms} ms 首帧；输出到 {}",
        dir.display()
    );
    let dir = Rc::new(dir);
    let Some(project) = m34_project(state, launch) else {
        eprintln!("M4.3 截图：拿不到课题，跳过");
        maybe_quit(app, quit_after);
        return;
    };

    // 让只读摘要里有真实内容：先入库一篇带标注的文献，再截图。
    // 这不是伪造计数——走的是和用户一样的 papers.importPdf / papers.saveAnnotation。
    let sample_pdf = dir.join("m4_3-协同样例.pdf");
    if let Err(error) = write_sample_pdf_pages(&sample_pdf, 1) {
        eprintln!("M4.3 截图：无法写出样例 PDF：{error}");
    } else {
        match library::import_pdf_path(state, &project.id, &sample_pdf) {
            Ok(imported) => eprintln!(
                "M4.3 截图：PDF 入库（papers.importPdf）标题={} · {} 字节 · duplicate={}",
                imported.title, imported.pdf_size, imported.duplicate
            ),
            Err(error) => eprintln!("M4.3 截图：PDF 入库失败：{error}"),
        }
        let paper_id = state
            .client
            .list_papers(&project.id, 50, 0)
            .ok()
            .and_then(|list| list.papers.into_iter().find(|paper| paper.has_pdf))
            .map(|paper| paper.id);
        if let Some(paper_id) = paper_id {
            m34_seed_annotations(state, &project.id, &paper_id);
        }
    }

    let window = workspace::open(app, state, &project);
    select_module(&window, "12");
    let app = app.clone();
    let state = state.clone();
    let project_title = project.title.clone();
    let window = window.clone();
    let dir = dir.clone();
    glib::timeout_add_local_once(Duration::from_millis(delay_ms + 2_000), move || {
        set_entry_text(&window, "lan-device-name", "GTK 协作主机");
        click_button(&window, "lan-device-save");
        set_entry_text(&window, "lan-email", "gtk-host@example.com");
        set_entry_text(&window, "lan-display-name", "GTK 桌面");
        click_button(&window, "lan-account-save");
        if let Some(spin) = find_widget(window.upcast_ref(), "lan-ttl")
            .and_then(|widget| widget.downcast::<gtk::SpinButton>().ok())
        {
            spin.set_value(10.0);
        }
        click_button(&window, "lan-invite-create");

        let window = window.clone();
        let dir = dir.clone();
        let app = app.clone();
        let state = state.clone();
        let project_title = project_title.clone();
        glib::timeout_add_local_once(Duration::from_millis(1_200), move || {
            scroll_lan(&window, 0.0);
            let window = window.clone();
            let dir = dir.clone();
            let app = app.clone();
            let state = state.clone();
            let project_title = project_title.clone();
            glib::timeout_add_local_once(Duration::from_millis(600), move || {
                let overview = dir.join("m4_3-overview.png");
                let window_code = window.clone();
                let dir_code = dir.clone();
                let app_code = app.clone();
                let state_code = state.clone();
                let project_code = project_title.clone();
                lan_capture_retry(
                    window.clone(),
                    overview,
                    "协作网络（身份与发现）",
                    6,
                    Rc::new(move || {
                        let code = label_text(&window_code, "lan-invite-code").unwrap_or_default();
                        let port = label_text(&window_code, "lan-host-port")
                            .and_then(|text| text.split_whitespace().last()?.parse::<u16>().ok())
                            .unwrap_or(0);
                        scroll_lan(&window_code, 430.0);
                        let window_pair = window_code.clone();
                        let dir_pair = dir_code.clone();
                        let app_pair = app_code.clone();
                        let state_pair = state_code.clone();
                        let project_pair = project_code.clone();
                        glib::timeout_add_local_once(Duration::from_millis(600), move || {
                            let invite = dir_pair.join("m4_3-invite.png");
                            let window_start = window_pair.clone();
                            let dir_start = dir_pair.clone();
                            let app_start = app_pair.clone();
                            let state_start = state_pair.clone();
                            let project_start = project_pair.clone();
                            let code = code.clone();
                            lan_capture_retry(
                                window_pair.clone(),
                                invite,
                                "协作网络（邀请码与主机端口）",
                                6,
                                Rc::new(move || {
                                    if code.len() != 8 || port == 0 {
                                        eprintln!(
                                            "M4.3 截图：邀请码 {code:?} 或端口 {port} 不可用，跳过回环配对"
                                        );
                                        maybe_quit(&app_start, quit_after);
                                        return;
                                    }
                                    start_loopback_pairing(
                                        window_start.clone(),
                                        dir_start.clone(),
                                        app_start.clone(),
                                        state_start.clone(),
                                        project_start.clone(),
                                        port,
                                        code.clone(),
                                        quit_after,
                                    );
                                }),
                            );
                        });
                    }),
                );
            });
        });
    });
}

/// 截图失败时按固定间隔重试，让 GTK 在两次尝试之间正常画帧。
fn lan_capture_retry(
    window: gtk::ApplicationWindow,
    path: PathBuf,
    label: &'static str,
    attempts_left: u32,
    then: Rc<dyn Fn()>,
) {
    match capture_window(&window, &path) {
        Ok(()) => {
            report(label, Ok(path));
            then();
        }
        Err(error) if attempts_left > 1 => {
            eprintln!("{label}：{error}，重试");
            glib::timeout_add_local_once(Duration::from_millis(500), move || {
                lan_capture_retry(window, path, label, attempts_left - 1, then);
            });
        }
        Err(error) => {
            report(label, Err(error));
            then();
        }
    }
}

/// 主机把自己当访客走一次真实配对，随后截图授权与签名摘要。
fn start_loopback_pairing(
    window: gtk::ApplicationWindow,
    dir: Rc<PathBuf>,
    app: gtk::Application,
    state: Rc<AppState>,
    project_title: String,
    port: u16,
    code: String,
    quit_after: bool,
) {
    let request = crate::lan::PairRequest {
        code,
        device: crate::lan::PairDevice {
            device_id: format!("gtk-guest-{}", crate::lan::unix_now()),
            name: "GTK 回环访客".into(),
        },
        account: Some(crate::lan::PairAccount {
            email: "gtk-guest@example.com".into(),
            display_name: "回环访客".into(),
        }),
    };
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = crate::lan::http_pair(
            "127.0.0.1",
            port,
            &request,
            crate::lan::HTTP_TIMEOUT,
        );
        let _ = sender.send(result);
    });
    let attempts = Rc::new(std::cell::Cell::new(0u32));
    let window_poll = window.clone();
    let dir_poll = dir.clone();
    let app_poll = app.clone();
    let state_poll = state.clone();
    let project_poll = project_title.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        match receiver.try_recv() {
            Ok(result) => {
                match result {
                    Ok(response) => lan_after_pair(
                        window_poll.clone(),
                        dir_poll.clone(),
                        app_poll.clone(),
                        state_poll.clone(),
                        project_poll.clone(),
                        port,
                        response,
                        quit_after,
                    ),
                    Err(error) => {
                        eprintln!("M4.3 截图：回环配对失败：{error}");
                        maybe_quit(&app_poll, quit_after);
                    }
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                let attempt = attempts.get() + 1;
                attempts.set(attempt);
                if attempt > 70 {
                    eprintln!("M4.3 截图：回环配对超时");
                    maybe_quit(&app_poll, quit_after);
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                eprintln!("M4.3 截图：回环配对线程提前退出");
                maybe_quit(&app_poll, quit_after);
                glib::ControlFlow::Break
            }
        }
    });
}

fn lan_after_pair(
    window: gtk::ApplicationWindow,
    dir: Rc<PathBuf>,
    app: gtk::Application,
    state: Rc<AppState>,
    project_title: String,
    port: u16,
    response: crate::lan::PairResponse,
    quit_after: bool,
) {
    if let Err(error) = crate::lan::save_secret(&state.data_dir, &response.grant_id, &response.secret)
    {
        eprintln!("M4.3 截图：密钥落盘失败：{error}");
        maybe_quit(&app, quit_after);
        return;
    }
    let _ = crate::lan::save_endpoint(
        &state.data_dir,
        &response.grant_id,
        &crate::lan::PeerEndpoint { host: "127.0.0.1".into(), port },
    );
    let grant = crate::backend::LanImportGrant {
        grant_id: response.grant_id.clone(),
        project_id: response.project_id.clone(),
        role: if response.role.is_empty() {
            crate::backend::LAN_ROLE_PARTICIPANT.to_string()
        } else {
            response.role.clone()
        },
        host_device_id: response.host_device.device_id.clone(),
        host_name: response.host_device.name.clone(),
        peer_email: Some("gtk-guest@example.com".into()),
    };
    if let Err(error) = state
        .client
        .lan_import_grant(&response.project_id, &project_title, &grant)
    {
        eprintln!("M4.3 截图：导入访客授权失败：{}", error.user_message());
        maybe_quit(&app, quit_after);
        return;
    }
    click_button(&window, "lan-refresh");

    let window = window.clone();
    let dir = dir.clone();
    let app = app.clone();
    glib::timeout_add_local_once(Duration::from_millis(800), move || {
        if let Some(list) = find_widget(window.upcast_ref(), "lan-grant-list")
            .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
        {
            if let Some(row) = list.row_at_index(0) {
                list.select_row(Some(&row));
            }
        }
        click_button(&window, "lan-summary-fetch");
        let window = window.clone();
        let dir = dir.clone();
        let app = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(1_600), move || {
            scroll_lan(&window, 780.0);
            // 滚动之后要等一帧真正画完，否则快照为空。
            let window = window.clone();
            let dir = dir.clone();
            let app = app.clone();
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                let path = dir.join("m4_3-grants-summary.png");
                report(
                    "协作网络（授权与只读摘要）",
                    capture_window(&window, &path).map(|()| path),
                );
                maybe_quit(&app, quit_after);
            });
        });
    });
}

fn scroll_lan(window: &gtk::ApplicationWindow, value: f64) {
    if let Some(scroll) = find_widget(window.upcast_ref(), "module-scroll-12")
        .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok())
    {
        scroll.vadjustment().set_value(value);
    }
}

fn label_text(window: &gtk::ApplicationWindow, name: &str) -> Option<String> {
    find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::Label>().ok())
        .map(|label| label.text().to_string())
}

/// 给 M3.4 截图准备引用账本：[P1] 与 [P3] 指向同一篇已入库文献，
/// 参考文献随后应把两个标记合并为一条（[P3] 进别名），重新编号把 [P3] 收到 [P2]。
fn m34_seed_citations(state: &Rc<AppState>, project_id: &str) {
    use crate::backend::CitationNode;

    let papers = match state.client.list_papers(project_id, 20, 0) {
        Ok(list) => list.papers,
        Err(error) => {
            eprintln!("M3.4 截图：读取文献失败：{}", error.user_message());
            return;
        }
    };
    let Some(paper) = papers.iter().find(|paper| paper.has_pdf) else {
        eprintln!("M3.4 截图：没有带 PDF 的文献，跳过引用账本准备");
        return;
    };
    let drafts = match state.client.list_drafts(project_id) {
        Ok(list) => list.drafts,
        Err(error) => {
            eprintln!("M3.4 截图：读取草稿失败：{}", error.user_message());
            return;
        }
    };
    let Some(draft) = drafts.first() else {
        eprintln!("M3.4 截图：还没有草稿，跳过引用账本准备");
        return;
    };
    for marker in ["[P1]", "[P3]"] {
        match state
            .client
            .save_citation(project_id, &draft.id, &CitationNode::for_paper(&paper.id, marker))
        {
            Ok(saved) => eprintln!(
                "M3.4 截图：引用 {marker} 入库，当前共 {} 条",
                saved.citations.len()
            ),
            Err(error) => eprintln!(
                "M3.4 截图：引用 {marker} 入库失败：{}",
                error.user_message()
            ),
        }
    }
}

/// M3.4 截图用的课题：优先复用启动器已载入的课题，其次创建一个。
fn m34_project(
    state: &Rc<AppState>,
    launch: &gtk::ApplicationWindow,
) -> Option<crate::backend::ProjectSummary> {
    if let Some(project) = state.projects.borrow().first().cloned() {
        return Some(project);
    }
    let input = crate::backend::CreateProjectInput {
        title: "M3.4 标注与参考文献".to_string(),
        field: "研究基础设施".to_string(),
        question: "应用内标注与参考文献如何衔接 core 的标注层与引用账本？".to_string(),
        summary: "M3.4 GTK 截图用课题".to_string(),
        research_type: "empirical".to_string(),
        stage: "writing".to_string(),
    };
    match state.client.create_project(&input) {
        Ok(project) => {
            let _ = state.reload_projects();
            eprintln!("M3.4 截图：新建课题 {}（{}）", project.title, project.id);
            Some(project)
        }
        Err(error) => {
            eprintln!("M3.4 截图：新建课题失败：{}", error.user_message());
            let _ = launch;
            None
        }
    }
}

/// 预置四条标注（荧光笔 / 墨迹 / 矩形 / 备注），全部走真实的 papers.saveAnnotation。
fn m34_seed_annotations(state: &Rc<AppState>, project_id: &str, paper_id: &str) {
    use crate::backend::{NormPoint, NormRect, PaperAnnotation};

    let mut highlight = PaperAnnotation::draft(paper_id, 1, "highlight");
    highlight.rect = Some(NormRect::new(0.14, 0.16, 0.62, 0.045));
    highlight.quads = vec![
        NormRect::new(0.14, 0.161, 0.30, 0.044),
        NormRect::new(0.46, 0.161, 0.30, 0.044),
    ];
    highlight.quote = "数字转型并不只是技术采纳".to_string();
    highlight.note = String::new();

    let mut ink = PaperAnnotation::draft(paper_id, 1, "ink");
    ink.color = "#3f7fbf".to_string();
    ink.stroke_width = 0.004;
    ink.points = vec![
        NormPoint::new(0.20, 0.46),
        NormPoint::new(0.32, 0.50),
        NormPoint::new(0.44, 0.44),
        NormPoint::new(0.56, 0.49),
    ];

    let mut rect = PaperAnnotation::draft(paper_id, 1, "rect");
    rect.color = "#e8743b".to_string();
    rect.opacity = 0.28;
    rect.rect = Some(NormRect::new(0.55, 0.62, 0.30, 0.10));

    let mut note = PaperAnnotation::draft(paper_id, 1, "note");
    note.color = "#8c5bb5".to_string();
    note.rect = Some(NormRect::new(0.16, 0.72, 0.02, 0.02));
    note.note = "这里需要补一个对照实验：生态协同的识别策略还没说清。".to_string();

    for annotation in [highlight, ink, rect, note] {
        match state
            .client
            .save_paper_annotation(project_id, paper_id, &annotation)
        {
            Ok(saved) => eprintln!(
                "M3.4 截图：标注 {} 入库，当前共 {} 条",
                annotation.kind,
                saved.annotations.len()
            ),
            Err(error) => eprintln!(
                "M3.4 截图：标注 {} 入库失败：{}",
                annotation.kind,
                error.user_message()
            ),
        }
    }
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

/// 把命名的 `ScrolledWindow` 滚到底部（截图前让下半页内容进入可视区）。
fn scroll_widget_to_bottom(window: &gtk::ApplicationWindow, name: &str) {
    let Some(scroll) = find_widget(window.upcast_ref(), name)
        .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok())
    else {
        eprintln!("滚动失败：没有名为「{name}」的 ScrolledWindow");
        return;
    };
    let adjustment = scroll.vadjustment();
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
}

/// 按标题前缀找窗口：阅读器的标题是 `PDF · <文献标题> — 智研方舟 SciArk`。
fn find_toplevel_prefix(prefix: &str) -> Option<gtk::Window> {
    gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
        .find(|window| {
            window
                .title()
                .as_deref()
                .is_some_and(|title| title.starts_with(prefix))
        })
}

/// 截取当前可见的模态窗口（`gtk::AlertDialog` 自己没有标题）。
fn capture_modal_window(dir: &Path, name: &str, file: &str) {
    let window = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
        .find(|window| window.is_visible() && window.is_modal());
    match window {
        Some(window) => {
            let path = dir.join(file);
            report(name, capture_window(&window, &path).map(|()| path));
        }
        None => eprintln!("{name}截图失败：没有可见的模态窗口"),
    }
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
/// 选中结构化分析页面里的某一行（截图自动化用）。
fn select_analysis_paper(window: &gtk::ApplicationWindow, index: i32) {
    let Some(list) = find_widget(window.upcast_ref(), "an-paper-list")
        .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
    else {
        return;
    };
    if let Some(row) = list.row_at_index(index) {
        list.select_row(Some(&row));
    }
}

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

/// 给 M3.4 截图用：生成 `pages` 页的合法样例 PDF（每页一行可读文本）。
fn write_sample_pdf_pages(path: &Path, pages: usize) -> std::io::Result<()> {
    let pages = pages.clamp(1, 8);
    let font_object = 3 + pages * 2;
    let kids: Vec<String> = (0..pages)
        .map(|index| format!("{} 0 R", 3 + index * 2))
        .collect();
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            kids.join(" ")
        ),
    ];
    for index in 0..pages {
        let content = format!(
            "BT /F1 20 Tf 72 760 Td (SciArk M3.4 annotation sample - page {}) Tj ET\n",
            index + 1
        );
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
             /Resources << /Font << /F1 {font_object} 0 R >> >> /Contents {} 0 R >>",
            4 + index * 2
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content
        ));
    }
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());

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

/// 窗口刚打开时 WidgetPaintable 可能还没记录到绘制内容（Xvfb/无窗管下尤其常见），
/// 截图失败就隔几帧重试，成功或次数用尽后再执行后续步骤。
fn capture_page_then(
    window: gtk::ApplicationWindow,
    path: PathBuf,
    attempts_left: u32,
    next: Rc<dyn Fn()>,
) {
    match capture_window(&window, &path) {
        Ok(()) => {
            report("计算任务页（运行时探测与表单）", Ok(path));
            next();
        }
        Err(_) if attempts_left > 1 => {
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                capture_page_then(window, path, attempts_left - 1, next);
            });
        }
        Err(error) => {
            report("计算任务页（运行时探测与表单）", Err(error));
            next();
        }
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


