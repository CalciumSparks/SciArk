//! 应用装配：命令行参数、后端选择、共享状态与窗口生命周期。

mod an;
mod campus;
mod campus_browser;
mod capture;
mod create_dialog;
mod ed;
mod ft;
mod gv;
mod launch;
mod library;
mod literature;
mod jobs;
mod lan;
mod pdf_reader;
mod settings;
mod storage;
mod trace;
mod workspace;
mod writing;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(feature = "native-core")]
use std::sync::mpsc::TryRecvError;
#[cfg(feature = "native-core")]
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};

use crate::backend::fixture::FixtureTransport;
#[cfg(feature = "native-core")]
use crate::backend::native::NativeTransport;
use crate::backend::{
    Bootstrap, CoreClient, CoreError, CoreVersion, LatexCompileResult, LiteratureSearch,
    ProjectSummary, Settings, Transport, UpdateCheck,
};
use crate::theme;

/// 后端实现：默认使用共享 core，`--fixture` 或未启用 `native-core` 特性时用样例。
pub enum Backend {
    #[cfg(feature = "native-core")]
    Native(NativeTransport),
    Fixture(FixtureTransport),
}

impl Transport for Backend {
    fn backend_label(&self) -> &'static str {
        match self {
            #[cfg(feature = "native-core")]
            Self::Native(inner) => inner.backend_label(),
            Self::Fixture(inner) => inner.backend_label(),
        }
    }

    fn backend_detail(&self) -> String {
        match self {
            #[cfg(feature = "native-core")]
            Self::Native(inner) => inner.backend_detail(),
            Self::Fixture(inner) => inner.backend_detail(),
        }
    }

    fn invoke(&self, request: &str) -> Result<String, CoreError> {
        match self {
            #[cfg(feature = "native-core")]
            Self::Native(inner) => inner.invoke(request),
            Self::Fixture(inner) => inner.invoke(request),
        }
    }
}

/// 整个进程共享的只读状态；课题列表可写，便于创建后立即刷新。
pub struct AppState {
    pub client: CoreClient<Backend>,
    pub contract_version: u32,
    pub core_version: CoreVersion,
    pub settings: Settings,
    pub data_dir: String,
    pub projects: RefCell<Vec<ProjectSummary>>,
    /// 启动器列表的刷新钩子；创建课题后由对话框触发。
    pub refresh_hook: RefCell<Option<Rc<dyn Fn()>>>,
}

impl AppState {
    pub fn backend_label(&self) -> &'static str {
        self.client.transport().backend_label()
    }

    pub fn backend_detail(&self) -> String {
        self.client.transport().backend_detail()
    }

    /// 重新拉取课题列表（“载入演示课题 / 刷新”按钮）。
    pub fn reload_projects(&self) -> Result<(), CoreError> {
        let projects = self.client.list_projects()?;
        *self.projects.borrow_mut() = projects;
        Ok(())
    }

    pub fn project_count(&self) -> usize {
        self.projects.borrow().len()
    }

    pub fn set_refresh_hook(&self, hook: Rc<dyn Fn()>) {
        *self.refresh_hook.borrow_mut() = Some(hook);
    }

    /// 通知界面重新渲染课题列表。
    pub fn refresh_ui(&self) {
        if let Some(hook) = self.refresh_hook.borrow().as_ref() {
            hook();
        }
    }
}

/// 命令行选项（只用于本机验证与演示，正式发行不暴露）。
#[derive(Debug, Clone)]
pub struct Options {
    pub capture_dir: Option<PathBuf>,
    pub capture_delay_ms: u64,
    pub quit_after_capture: bool,
    /// 显式样例文件；`None` 时使用 native core（若编译了该特性）。
    pub fixture: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            capture_dir: None,
            capture_delay_ms: 1_200,
            quit_after_capture: true,
            fixture: None,
        }
    }
}

impl Options {
    /// 解析 `--capture <dir>`、`--capture-delay <ms>`、`--fixture <path>`。
    /// `--fixture` 设置 `SCIARK_GTK_FIXTURE`，与样例后端的运行时覆盖共用一条路径。
    pub fn from_env() -> Self {
        let mut options = Options::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--capture" => options.capture_dir = args.next().map(PathBuf::from),
                "--capture-delay" => {
                    if let Some(value) = args.next() {
                        match value.parse::<u64>() {
                            Ok(ms) => options.capture_delay_ms = ms,
                            Err(_) => eprintln!("--capture-delay 需要毫秒整数，忽略「{value}」"),
                        }
                    }
                }
                "--fixture" => {
                    if let Some(path) = args.next() {
                        std::env::set_var("SCIARK_GTK_FIXTURE", &path);
                        options.fixture = Some(PathBuf::from(path));
                    }
                }
                "--keep-open" => options.quit_after_capture = false,
                "--help" | "-h" => {
                    print_help();
                    std::process::exit(0);
                }
                "--version" => {
                    println!("sciark-gtk {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                other => eprintln!("忽略未知参数「{other}」（用 --help 查看用法）"),
            }
        }
        options
    }
}

fn print_help() {
    println!(
        "sciark-gtk {version} — 智研方舟 Linux 原生客户端（GTK 4）

用法:
  sciark-gtk                         启动窗口（链接共享 core）
  sciark-gtk --fixture <file.json>   改用本地 JSON 样例数据启动
  sciark-gtk --capture <dir>         渲染启动器、新建表单与工作区截图后退出

选项:
  --capture <dir>       截图输出目录（launch.png / create-project.png / workspace.png）
  --capture-delay <ms>  截图前的等待毫秒数（默认 1200）
  --keep-open           截图后不退出，便于人工查看
  --fixture <path>      改用本地 JSON 样例（默认走 native core；也可用 SCIARK_GTK_FIXTURE）
  --help                显示本帮助
  --version             显示版本",
        version = env!("CARGO_PKG_VERSION")
    );
}

/// 构建后端与初始状态。样例数据损坏或契约不匹配时返回明确错误。
fn load_state(options: &Options) -> Result<AppState, CoreError> {
    let backend = select_backend(options)?;
    let client = CoreClient::new(backend);
    let core_version = client.version().unwrap_or_default();
    let bootstrap: Bootstrap = client.bootstrap()?;

    Ok(AppState {
        client,
        contract_version: core_version.contract.max(crate::backend::CONTRACT_VERSION),
        core_version,
        settings: bootstrap.settings,
        data_dir: bootstrap.data_dir,
        projects: RefCell::new(bootstrap.projects),
        refresh_hook: RefCell::new(None),
    })
}

fn select_backend(options: &Options) -> Result<Backend, CoreError> {
    #[cfg(feature = "native-core")]
    {
        if options.fixture.is_none() {
            return Ok(Backend::Native(NativeTransport::from_env()));
        }
        Ok(Backend::Fixture(FixtureTransport::load()?))
    }

    #[cfg(not(feature = "native-core"))]
    {
        if options.fixture.is_none() {
            eprintln!("本构建未启用 native-core 特性，改用内嵌样例数据。");
        }
        let _ = options;
        Ok(Backend::Fixture(FixtureTransport::load()?))
    }
}

pub fn run(options: Options) -> glib::ExitCode {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        eprintln!(
            "没有可用的图形会话：未检测到 WAYLAND_DISPLAY 或 DISPLAY。\n\
             Fedora WSL 请使用带 WSLg 的 Windows 终端，或在 X11 桌面会话中运行。"
        );
        return glib::ExitCode::FAILURE;
    }

    // 上次在存储恢复窗口选定的数据目录：必须在后端构造前生效。
    storage::restore_saved_data_dir();

    let options = Rc::new(options);
    let app = gtk::Application::builder()
        .application_id("dev.sciark.SciArk")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_startup(|_| {
        if !theme::install() {
            eprintln!("无法载入主题：没有默认 GDK display");
        }
    });

    app.connect_activate({
        let options = options.clone();
        move |app| {
            if let Some(window) = app.active_window() {
                window.present();
                return;
            }
            start_ui(app, &options);
        }
    });

    app.run_with_args::<&str>(&["sciark-gtk"])
}

/// 尝试载入 core 并显示启动器。存储错误走恢复窗口；其余错误走兜底窗口。
fn start_ui(app: &gtk::Application, options: &Rc<Options>) {
    match load_state(options) {
        Ok(state) => {
            let state = Rc::new(state);
            let launch = launch::present(app, &state);
            if let Some(dir) = options.capture_dir.clone() {
                capture::orchestrate(
                    app,
                    &state,
                    &launch,
                    dir,
                    options.capture_delay_ms,
                    options.quit_after_capture,
                );
            }
        }
        Err(error) if error.is_storage_error() => {
            if let Some(dir) = options.capture_dir.clone() {
                capture::capture_storage_error(
                    app,
                    &error,
                    dir,
                    options.capture_delay_ms,
                    options.quit_after_capture,
                );
            } else {
                let app_for_retry = app.clone();
                let options_for_retry = options.clone();
                let retry: Rc<dyn Fn()> = Rc::new(move || {
                    start_ui(&app_for_retry, &options_for_retry);
                });
                storage::present(app, &error, retry);
            }
        }
        Err(error) => {
            if let Some(dir) = options.capture_dir.clone() {
                capture::capture_fatal(app, &error, dir);
            } else {
                show_fatal(app, &error);
            }
        }
    }
}

/// 在后台线程调用 `literature.search`，避免 15 秒网络等待冻结 GTK 主循环。
///
/// native 后端会在工作线程里新建一条 core 连接（SQLite 允许并发连接，读操作
/// 由 core 自己的 busy timeout 保护）；样例后端是纯内存 JSON，直接同步调用。
pub fn search_literature(
    state: &Rc<AppState>,
    query: String,
    sources: Vec<String>,
    limit: u32,
    done: impl FnOnce(Result<LiteratureSearch, CoreError>) + 'static,
) {
    #[cfg(feature = "native-core")]
    let native = matches!(state.client.transport(), Backend::Native(_));
    #[cfg(not(feature = "native-core"))]
    let native = false;
    #[cfg(not(feature = "native-core"))]
    let _ = native;

    #[cfg(feature = "native-core")]
    if native {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let transport = NativeTransport::from_env();
            let client = CoreClient::new(transport);
            let _ = sender.send(client.literature_search(&query, &sources, limit));
        });

        let done = Rc::new(RefCell::new(Some(done)));
        glib::timeout_add_local(Duration::from_millis(40), move || {
            match receiver.try_recv() {
                Ok(result) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(result);
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(Err(CoreError::Transport(
                            "检索线程意外结束，请重试。".to_string(),
                        )));
                    }
                    glib::ControlFlow::Break
                }
            }
        });
        return;
    }

    done(state.client.literature_search(&query, &sources, limit));
}

/// 在后台线程调用 `latex.compile`（Tectonic 最长 75 秒），避免冻结 GTK 主循环。
///
/// 与文献检索相同，native 后端在工作线程新建一条 core 连接；样例后端直接同步
/// 返回诚实的 `engine_unavailable`。成功/失败都在主线程回调。
pub fn compile_latex(
    state: &Rc<AppState>,
    source: String,
    document_id: Option<String>,
    done: impl FnOnce(Result<LatexCompileResult, CoreError>) + 'static,
) {
    #[cfg(feature = "native-core")]
    let native = matches!(state.client.transport(), Backend::Native(_));
    #[cfg(not(feature = "native-core"))]
    let native = false;
    #[cfg(not(feature = "native-core"))]
    let _ = native;

    #[cfg(feature = "native-core")]
    if native {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let transport = NativeTransport::from_env();
            let client = CoreClient::new(transport);
            let _ = sender.send(client.latex_compile(&source, document_id.as_deref()));
        });

        let done = Rc::new(RefCell::new(Some(done)));
        glib::timeout_add_local(Duration::from_millis(120), move || {
            match receiver.try_recv() {
                Ok(result) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(result);
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(Err(CoreError::Transport(
                            "编译线程意外结束，请重试。".to_string(),
                        )));
                    }
                    glib::ControlFlow::Break
                }
            }
        });
        return;
    }

    done(state.client.latex_compile(&source, document_id.as_deref()));
}

/// 在后台线程调用 `app.checkUpdate`（http 清单最长 10 秒），避免冻结 GTK 主循环。
///
/// 与文献检索相同：native 后端在工作线程新建一条 core 连接，样例后端直接同步
/// 返回（fixture 没有更新方法，会得到可展示的 method_not_found）。检查本身只读，
/// 不下载资产、不写磁盘。
pub fn check_update(
    state: &Rc<AppState>,
    manifest_url: Option<String>,
    done: impl FnOnce(Result<UpdateCheck, CoreError>) + 'static,
) {
    #[cfg(feature = "native-core")]
    let native = matches!(state.client.transport(), Backend::Native(_));
    #[cfg(not(feature = "native-core"))]
    let native = false;
    #[cfg(not(feature = "native-core"))]
    let _ = native;

    #[cfg(feature = "native-core")]
    if native {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let transport = NativeTransport::from_env();
            let client = CoreClient::new(transport);
            let _ = sender.send(client.check_update(manifest_url.as_deref()));
        });

        let done = Rc::new(RefCell::new(Some(done)));
        glib::timeout_add_local(Duration::from_millis(50), move || {
            match receiver.try_recv() {
                Ok(result) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(result);
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    if let Some(done) = done.borrow_mut().take() {
                        done(Err(CoreError::Transport(
                            "更新检查线程意外结束，请重试。".to_string(),
                        )));
                    }
                    glib::ControlFlow::Break
                }
            }
        });
        return;
    }

    done(state.client.check_update(manifest_url.as_deref()));
}

/// 后端起不来时的兜底窗口：说明原因并允许退出。
fn show_fatal(app: &gtk::Application, error: &CoreError) {
    eprintln!("启动失败：{}", error.user_message());
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("智研方舟 SciArk — 启动失败")
        .default_width(560)
        .default_height(320)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 18);
    root.set_margin_top(28);
    root.set_margin_bottom(28);
    root.set_margin_start(28);
    root.set_margin_end(28);

    let eyebrow = gtk::Label::new(Some("SCIARK · LINUX"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    root.append(&eyebrow);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("error-card");
    let title = gtk::Label::new(Some("原生核心暂不可用"));
    title.add_css_class("error-title");
    title.set_xalign(0.0);
    let detail = gtk::Label::new(Some(&error.user_message()));
    detail.set_wrap(true);
    detail.set_xalign(0.0);
    card.append(&title);
    card.append(&detail);
    root.append(&card);

    let quit = gtk::Button::with_label("退出");
    quit.add_css_class("primary");
    quit.set_halign(gtk::Align::End);
    quit.connect_clicked(|_| std::process::exit(1));
    root.append(&quit);

    window.set_child(Some(&root));
    window.present();
}

/// 统一的提示对话框。
pub fn alert(parent: Option<&impl IsA<gtk::Window>>, message: &str, detail: &str) {
    let dialog = gtk::AlertDialog::builder()
        .message(message)
        .detail(detail)
        .modal(true)
        .build();
    dialog.show(parent);
}

/// 自绘窗口按钮：GTK 默认的 titlebutton 会带一层 Adwaita 圆角底板，
/// 与纸感主题不搭，这里换成与按钮体系一致的小方钮。
pub fn window_controls(window: &gtk::Window) -> gtk::Box {
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    controls.add_css_class("window-controls");

    let minimize = gtk::Button::with_label("─");
    minimize.add_css_class("win-control");
    minimize.set_tooltip_text(Some("最小化"));
    minimize.connect_clicked({
        let window = window.clone();
        move |_| window.minimize()
    });

    let maximize = gtk::Button::with_label("□");
    maximize.add_css_class("win-control");
    maximize.set_tooltip_text(Some("最大化 / 还原"));
    maximize.connect_clicked({
        let window = window.clone();
        move |_| {
            if window.is_maximized() {
                window.unmaximize();
            } else {
                window.maximize();
            }
        }
    });

    let close = gtk::Button::with_label("✕");
    close.add_css_class("win-control");
    close.add_css_class("win-close");
    close.set_tooltip_text(Some("关闭"));
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });

    controls.append(&minimize);
    controls.append(&maximize);
    controls.append(&close);
    controls
}
