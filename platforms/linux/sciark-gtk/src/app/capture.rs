//! `--capture <dir>`：在无截图工具的 WSLg 环境里用 GTK 自身把窗口渲染成 PNG。
//!
//! 路径：`WidgetPaintable` 把窗口画进 `gtk::Snapshot`，`GSK renderer` 把
//! `RenderNode` 变成 `gdk::Texture`，再 `save_to_png`。不依赖外部截图程序。

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, graphene};

use super::{create_dialog, workspace, AppState};

/// 依次截取启动器、新建表单与工作区，然后退出（`--keep-open` 时保留窗口）。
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

        if state.project_count() == 0 {
            eprintln!("课题库为空，跳过新建表单与工作区截图");
            maybe_quit(&app, quit_after);
            return;
        }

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
            dialog.close();

            let app_ws = app_after_dialog.clone();
            let dir_ws = dir_after_dialog.clone();
            let state_ws = state_after_dialog.clone();
            glib::timeout_add_local_once(Duration::from_millis(400), move || {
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
                    maybe_quit(&app_shot, quit_after);
                });
            });
        });
    });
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
