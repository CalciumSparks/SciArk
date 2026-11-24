//! 应用内 PDF 阅读器与标注层（M3.4）。
//!
//! 渲染走 poppler 的 `pdftoppm`（运行期依赖，见 README）：`pdfinfo` 取页数，
//! 再按页执行 `pdftoppm -r 110 -png -f N -l N -singlefile`，PNG 落到
//! `$XDG_RUNTIME_DIR`（没有就用 `std::env::temp_dir()`）下自建的临时目录，
//! 关闭窗口时整目录删除。渲染失败或缺少工具时给出中文提示，并保留
//! 「外部打开」作为回退路径。
//!
//! 原 PDF 只读；标注存在 core 的标注层（`papers.annotations` 一组方法）里，
//! 坐标一律是 0..1 的归一化比例（原点左上角），因此换渲染 DPI 或改窗口大小
//! 都不会让标注漂移。界面「回传收到的对象」，时间戳由 core 维护，不手工构造。

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{cairo, glib};

use super::{alert, window_controls, AppState};
use crate::backend::{CoreError, NormPoint, NormRect, PaperAnnotation, StoredPaper};

/// 标注五色（与 core 的 `DEFAULT_COLOR` 同为首色）。
pub const ANNOTATION_COLORS: [&str; 5] = ["#f2c14e", "#e8743b", "#4f9d6b", "#3f7fbf", "#8c5bb5"];
/// 五色的中文名，用于按钮 tooltip 与状态行。
pub const COLOR_NAMES: [&str; 5] = ["琥珀", "朱橙", "苔绿", "靛蓝", "紫罗兰"];

/// 渲染分辨率。110 dpi 下 A4 约 910×1286，屏幕阅读清晰且单页 PNG 只有几百 KB。
const RENDER_DPI: u32 = 110;
/// 渲染进度轮询间隔（与写作舱编译轮询同量级）。
const POLL_MS: u64 = 90;
/// 小于这个尺寸的拖动当成误触，不生成矩形类标注。
const MIN_RECT: f64 = 0.002;
/// 契约里 ink 最多 4000 个点。
const MAX_INK_POINTS: usize = 4000;
const MAX_NOTE_CHARS: usize = 2000;

thread_local! {
    /// 窗口的生命周期靠这张表持有 `Rc<Reader>`；关闭窗口时移除。
    static READERS: RefCell<Vec<Rc<Reader>>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Highlight,
    Ink,
    Rect,
    Note,
}

impl Tool {
    fn kind(self) -> &'static str {
        match self {
            Self::Select => "",
            Self::Highlight => "highlight",
            Self::Ink => "ink",
            Self::Rect => "rect",
            Self::Note => "note",
        }
    }
}

/// 正在拖动、尚未提交给 core 的形状。
#[derive(Clone, Debug)]
struct StrokeDraft {
    page: u32,
    tool: Tool,
    start: NormPoint,
    current: NormPoint,
    points: Vec<NormPoint>,
    color: String,
    opacity: f64,
    stroke_width: f64,
}

impl StrokeDraft {
    /// 拖动结束时把它变成一条契约标注；太小的误触返回 None。
    fn to_annotation(&self, paper_id: &str) -> Option<PaperAnnotation> {
        match self.tool {
            Tool::Highlight | Tool::Rect => {
                let rect = NormRect::from_corners(
                    self.start.x,
                    self.start.y,
                    self.current.x,
                    self.current.y,
                );
                if rect.w < MIN_RECT || rect.h < MIN_RECT {
                    return None;
                }
                let mut annotation =
                    PaperAnnotation::draft(paper_id, self.page, self.tool.kind());
                annotation.color = self.color.clone();
                annotation.opacity = self.opacity;
                annotation.stroke_width = self.stroke_width;
                annotation.quads = vec![rect];
                annotation.rect = Some(rect);
                Some(annotation)
            }
            Tool::Ink => {
                if self.points.len() < 2 {
                    return None;
                }
                let mut annotation =
                    PaperAnnotation::draft(paper_id, self.page, self.tool.kind());
                annotation.color = self.color.clone();
                annotation.opacity = self.opacity;
                annotation.stroke_width = self.stroke_width;
                annotation.points = self.points.clone();
                Some(annotation)
            }
            Tool::Select | Tool::Note => None,
        }
    }
}

/// 一页的绘制区域：`gtk::Picture` 显示渲染好的 PNG，标注画在它上面的
/// 透明 `DrawingArea` 里（两层由 `gtk::Overlay` 对齐到同一块矩形）。
struct PageView {
    area: gtk::DrawingArea,
    picture: gtk::Picture,
}

struct Reader {
    state: Rc<AppState>,
    project_id: String,
    paper: StoredPaper,
    pdf: PathBuf,
    window: gtk::Window,
    scroll: gtk::ScrolledWindow,
    pages_box: gtk::Box,
    page_views: RefCell<BTreeMap<u32, PageView>>,
    annotations: Rc<RefCell<Vec<PaperAnnotation>>>,
    selected: Rc<RefCell<Option<String>>>,
    draft: Rc<RefCell<Option<StrokeDraft>>>,
    tool: Cell<Tool>,
    color: RefCell<String>,
    page_count: Cell<u32>,
    current_page: Cell<u32>,
    status: gtk::Label,
    count_label: gtk::Label,
    page_label: gtk::Label,
    tool_buttons: RefCell<Vec<gtk::ToggleButton>>,
    color_buttons: RefCell<Vec<gtk::ToggleButton>>,
    undo_button: gtk::Button,
    clear_button: gtk::Button,
    delete_button: gtk::Button,
    rendering: Cell<bool>,
    _scratch: Rc<Scratch>,
}

/// 临时渲染目录：Drop 时整目录删除。
struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn create() -> Result<Self, String> {
        let base = scratch_base();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0);
        let dir = scratch_path(&base, std::process::id(), stamp);
        std::fs::create_dir_all(&dir)
            .map_err(|err| format!("无法创建临时渲染目录 {}：{err}", dir.display()))?;
        Ok(Self { dir })
    }

    fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // 尽力清理：worker 可能还在写，失败也不影响关闭。
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// 渲染目录的根：优先用 `$XDG_RUNTIME_DIR`（注销即清空），没有才退到临时目录。
fn scratch_base() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

fn scratch_path(base: &Path, pid: u32, stamp: u128) -> PathBuf {
    base.join(format!("sciark-pdf-{pid}-{stamp}"))
}

/// pdftoppm 的参数（不含程序名）。`-singlefile` 让每页只产出一个 PNG。
pub fn pdftoppm_args(pdf: &Path, prefix: &Path, page: u32) -> Vec<String> {
    vec![
        "-r".to_string(),
        RENDER_DPI.to_string(),
        "-png".to_string(),
        "-f".to_string(),
        page.to_string(),
        "-l".to_string(),
        page.to_string(),
        "-singlefile".to_string(),
        pdf.display().to_string(),
        prefix.display().to_string(),
    ]
}

/// `pdftoppm -singlefile` 对前缀 `page-0001` 写出的文件是 `page-0001.png`。
pub fn page_png_path(dir: &Path, page: u32) -> PathBuf {
    dir.join(format!("page-{page:04}")).with_extension("png")
}

fn page_prefix(dir: &Path, page: u32) -> PathBuf {
    dir.join(format!("page-{page:04}"))
}

/// 从 `pdfinfo` 的输出里取页数。找不到或不是数字时返回 None。
pub fn parse_pdfinfo_pages(stdout: &str) -> Option<u32> {
    stdout.lines().find_map(|line| {
        let rest = line.strip_prefix("Pages:")?;
        rest.trim().parse::<u32>().ok()
    })
}

/// 缺少 poppler 工具时的中文提示：装什么、还能怎么退。
pub fn missing_tool_message(tool: &str) -> String {
    format!(
        "未找到 {tool}：应用内 PDF 阅读依赖 poppler-utils。\
         请执行 `sudo dnf install poppler-utils`（Debian/Ubuntu 用 `poppler-utils` 包）后重试；\
         现在可以先点「外部打开」用系统查看器阅读。"
    )
}

/// 解析导出对话框里的页码范围。
///
/// 空输入返回空 Vec，表示「全部页」；否则返回排序去重后的 1 基页号。
/// 支持 `1-3,5`、`1、3`、`2~4` 这些常见的写法。
pub fn parse_page_range(input: &str, total: u32) -> Result<Vec<u32>, String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if total == 0 {
        return Err("页数未知，暂时不能按页码导出。".to_string());
    }
    let mut normalized = String::with_capacity(text.len());
    for ch in text.chars() {
        normalized.push(match ch {
            '，' | '、' | '；' | ';' => ',',
            '–' | '—' | '～' => if ch == '～' { '~' } else { '-' },
            ' ' | '\t' | '\n' => ' ',
            other => other,
        });
    }
    let mut pages: Vec<u32> = Vec::new();
    for raw in normalized.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let (start, end) = if token.contains('-') || token.contains('~') {
            let separator = if token.contains('-') { '-' } else { '~' };
            let (left, right) = token
                .split_once(separator)
                .ok_or_else(|| format!("页码「{token}」不是合法范围。"))?;
            let start = left
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("页码「{token}」不是合法范围。"))?;
            let end = right
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("页码「{token}」不是合法范围。"))?;
            (start, end)
        } else {
            let page = token
                .parse::<u32>()
                .map_err(|_| format!("页码「{token}」不是数字。"))?;
            (page, page)
        };
        if start == 0 || end == 0 {
            return Err("页码从 1 开始，没有第 0 页。".to_string());
        }
        if start > end {
            return Err(format!("页码「{token}」的起点大于终点。"));
        }
        if end > total {
            return Err(format!("页码「{token}」超出范围：这份 PDF 只有 {total} 页。"));
        }
        for page in start..=end {
            pages.push(page);
        }
    }
    if pages.is_empty() {
        return Err("没有解析出任何页码。".to_string());
    }
    pages.sort_unstable();
    pages.dedup();
    Ok(pages)
}

/// `#rrggbb` → cairo 的 0..1 三个通道；解析不了时退回琥珀色。
pub fn parse_hex_color(text: &str) -> (f64, f64, f64) {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return (0.95, 0.76, 0.31);
    }
    let channel = |offset: usize| {
        u8::from_str_radix(&hex[offset..offset + 2], 16)
            .map(|value| value as f64 / 255.0)
            .unwrap_or(0.5)
    };
    (channel(0), channel(2), channel(4))
}

/// 在应用内打开一篇已入库文献的 PDF。
///
/// 先把路径从 core 取出来（原 PDF 只读，不会被改写）；失败时返回中文原因，
/// 由文献列表写在状态行上，并保留外部的「打开 PDF」按钮。
pub fn open_in_reader(
    state: &Rc<AppState>,
    project_id: &str,
    paper: &StoredPaper,
) -> Result<(), String> {
    let file = state
        .client
        .paper_pdf(project_id, &paper.id)
        .map_err(|error| reader_error_text(&error))?;
    let pdf = PathBuf::from(&file.path);
    if !pdf.is_file() {
        return Err(format!(
            "标注附件不在磁盘上：{}（可能被移动或删除，可重新导入 PDF）",
            pdf.display()
        ));
    }
    let scratch = Rc::new(Scratch::create()?);
    let window = build_window(state, project_id, paper, &pdf, scratch.clone())?;
    window.present();
    Ok(())
}

fn reader_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => {
            "当前 native core 还没有 papers.annotations 标注层（需要 sciark-core 0.10.0+）。\
             应用内阅读暂不可用，请用「打开 PDF」的默认查看器。"
                .to_string()
        }
        Some("not_found") => "core 里找不到这篇文献的 PDF 附件。".to_string(),
        Some("unavailable") => format!(
            "PDF 附件需要 native core 才能读取（当前是样例后端）：{}",
            error.user_message()
        ),
        _ if error.is_storage_error() => format!(
            "读取 PDF 附件时读写数据目录失败：{}",
            error.user_message()
        ),
        _ => error.user_message(),
    }
}

fn annotation_error_text(error: &CoreError) -> String {
    match error.code() {
        Some("method_not_found") => {
            "当前 native core 还没有标注层方法（papers.saveAnnotation / papers.deleteAnnotation，\
             需要 sciark-core 0.10.0+），标注没有写入。"
                .to_string()
        }
        Some("not_found") => "标注或文献已经不存在，可能被其它窗口删掉了。".to_string(),
        Some("invalid_params") => format!("标注字段不符合契约：{}", error.user_message()),
        _ if error.is_storage_error() => {
            format!("标注写入数据目录失败：{}", error.user_message())
        }
        _ => error.user_message(),
    }
}

fn build_window(
    state: &Rc<AppState>,
    project_id: &str,
    paper: &StoredPaper,
    pdf: &Path,
    scratch: Rc<Scratch>,
) -> Result<gtk::Window, String> {
    let window = gtk::Window::builder()
        .title(format!("PDF · {} — 智研方舟 SciArk", paper.title))
        .default_width(1_020)
        .default_height(880)
        .build();
    window.add_css_class("sciark-window");

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    let title = gtk::Label::new(Some(if paper.title.trim().is_empty() {
        "未命名文献"
    } else {
        &paper.title
    }));
    title.add_css_class("card-title");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    header.set_title_widget(Some(&title));

    let page_label = gtk::Label::new(Some("第 1 页"));
    page_label.add_css_class("chip");
    page_label.set_widget_name("pdf-page-label");
    header.pack_end(&window_controls(window.upcast_ref()));
    header.pack_end(&page_label);
    window.set_titlebar(Some(&header));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(10);
    root.set_margin_bottom(10);
    root.set_margin_start(12);
    root.set_margin_end(12);

    // ---- 工具栏：工具 / 五色 / 撤销 / 清空 / 删除 ----
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    toolbar.add_css_class("pdf-toolbar");

    let tool_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    tool_row.add_css_class("linked");
    let mut tool_buttons = Vec::new();
    let mut group: Option<gtk::ToggleButton> = None;
    let tool_specs = [
        ("选择", Tool::Select, "点选标注后可删除"),
        ("荧光笔", Tool::Highlight, "拖动划出高亮块"),
        ("墨迹", Tool::Ink, "按住拖动自由勾画"),
        ("矩形", Tool::Rect, "拖动框出关注区域"),
        ("备注", Tool::Note, "点一下页面写下备注"),
    ];
    for (index, (label, tool, hint)) in tool_specs.iter().enumerate() {
        let button = gtk::ToggleButton::with_label(label);
        button.set_widget_name(&format!("pdf-tool-{index}"));
        button.set_tooltip_text(Some(hint));
        if let Some(first) = &group {
            button.set_group(Some(first));
        } else {
            group = Some(button.clone());
        }
        let active = *tool == Tool::Select;
        button.set_active(active);
        tool_row.append(&button);
        tool_buttons.push(button);
    }
    toolbar.append(&tool_row);
    let separator = gtk::Separator::new(gtk::Orientation::Vertical);
    separator.set_margin_start(4);
    separator.set_margin_end(4);
    toolbar.append(&separator);

    let color_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    color_row.add_css_class("linked");
    let mut color_buttons = Vec::new();
    let mut color_group: Option<gtk::ToggleButton> = None;
    for (index, (color, name)) in ANNOTATION_COLORS.iter().zip(COLOR_NAMES).enumerate() {
        let button = gtk::ToggleButton::new();
        button.set_widget_name(&format!("pdf-color-{index}"));
        button.set_tooltip_text(Some(&format!("{name}（{color}）")));
        button.add_css_class("pdf-color-button");
        button.add_css_class(&format!("pdf-color-{index}"));
        if let Some(first) = &color_group {
            button.set_group(Some(first));
        } else {
            color_group = Some(button.clone());
        }
        button.set_active(index == 0);
        color_row.append(&button);
        color_buttons.push(button);
    }
    toolbar.append(&color_row);
    let separator = gtk::Separator::new(gtk::Orientation::Vertical);
    separator.set_margin_start(4);
    separator.set_margin_end(4);
    toolbar.append(&separator);

    let undo_button = gtk::Button::with_label("撤销本页");
    undo_button.set_widget_name("pdf-undo");
    undo_button.set_tooltip_text(Some("删除当前页上最后添加的一条标注"));
    let clear_button = gtk::Button::with_label("清空本页");
    clear_button.set_widget_name("pdf-clear");
    clear_button.set_tooltip_text(Some("删除当前页的全部标注（会先确认）"));
    let delete_button = gtk::Button::with_label("删除选中");
    delete_button.set_widget_name("pdf-delete");
    delete_button.set_sensitive(false);
    toolbar.append(&undo_button);
    toolbar.append(&clear_button);
    toolbar.append(&delete_button);
    root.append(&toolbar);

    // ---- 页码导航 + 导出 ----
    let nav = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let prev = gtk::Button::with_label("◀ 上一页");
    prev.set_widget_name("pdf-prev");
    let next = gtk::Button::with_label("下一页 ▶");
    next.set_widget_name("pdf-next");
    let count_label = gtk::Label::new(Some("0 条标注"));
    count_label.add_css_class("chip");
    count_label.set_widget_name("pdf-annotation-count");
    let export = gtk::Button::with_label("导出带标注的 PDF…");
    export.set_widget_name("pdf-export");
    export.add_css_class("primary");
    let external = gtk::Button::with_label("外部打开");
    external.set_widget_name("pdf-external");
    external.set_tooltip_text(Some("用系统默认查看器打开原 PDF（回退路径）"));
    let hint = gtk::Label::new(Some(
        "原 PDF 只读；标注保存在 core 的标注层里（归一化坐标，换 DPI 不漂移）。",
    ));
    hint.add_css_class("pdf-hint");
    hint.set_xalign(0.0);
    nav.append(&prev);
    nav.append(&next);
    nav.append(&count_label);
    nav.append(&hint);
    nav.append(&export);
    nav.append(&external);
    // hint 需要换行占位，单独放到下一行更稳。
    nav.remove(&hint);
    root.append(&nav);
    let hint_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    hint_row.append(&hint);
    root.append(&hint_row);

    let status = gtk::Label::new(Some("正在准备渲染…"));
    status.add_css_class("library-status");
    status.set_widget_name("pdf-status");
    status.set_xalign(0.0);
    status.set_wrap(true);
    root.append(&status);

    let pages_box = gtk::Box::new(gtk::Orientation::Vertical, 14);
    pages_box.add_css_class("pdf-pages");
    let scroll = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&pages_box)
        .build();
    scroll.add_css_class("pdf-scroll");
    scroll.set_widget_name("pdf-scroll");
    root.append(&scroll);
    window.set_child(Some(&root));

    let reader = Rc::new(Reader {
        state: Rc::clone(state),
        project_id: project_id.to_string(),
        paper: paper.clone(),
        pdf: pdf.to_path_buf(),
        window: window.clone(),
        scroll,
        pages_box,
        page_views: RefCell::new(BTreeMap::new()),
        annotations: Rc::new(RefCell::new(Vec::new())),
        selected: Rc::new(RefCell::new(None)),
        draft: Rc::new(RefCell::new(None)),
        tool: Cell::new(Tool::Select),
        color: RefCell::new(ANNOTATION_COLORS[0].to_string()),
        page_count: Cell::new(0),
        current_page: Cell::new(1),
        status,
        count_label,
        page_label,
        tool_buttons: RefCell::new(tool_buttons),
        color_buttons: RefCell::new(color_buttons),
        undo_button,
        clear_button,
        delete_button,
        rendering: Cell::new(true),
        _scratch: scratch,
    });

    wire_controls(&reader);
    wire_window_close(&reader);
    load_annotations(&reader);

    READERS.with(|list| list.borrow_mut().push(Rc::clone(&reader)));
    start_render(&reader);
    Ok(window)
}

fn wire_controls(reader: &Rc<Reader>) {
    // 工具互斥由 ToggleButton 的 group 负责，这里只把选中项写回状态。
    for (index, button) in reader.tool_buttons.borrow().iter().enumerate() {
        let weak = Rc::downgrade(reader);
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            let Some(reader) = weak.upgrade() else {
                return;
            };
            let tool = match index {
                1 => Tool::Highlight,
                2 => Tool::Ink,
                3 => Tool::Rect,
                4 => Tool::Note,
                _ => Tool::Select,
            };
            reader.tool.set(tool);
            if tool != Tool::Select {
                clear_selection(&reader);
            }
            set_status(
                &reader,
                match tool {
                    Tool::Select => "选择工具：点中一条标注后可删除；取消选中会清除高亮框。",
                    Tool::Highlight => "荧光笔：在页面上按住拖动划出高亮块。",
                    Tool::Ink => "墨迹：按住拖动自由勾画，松手即保存。",
                    Tool::Rect => "矩形：按住拖动框出关注区域，松手即保存。",
                    Tool::Note => "备注：在页面上点一下，写下备注文本。",
                },
                false,
            );
        });
    }
    for (index, button) in reader.color_buttons.borrow().iter().enumerate() {
        let weak = Rc::downgrade(reader);
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            if let Some(reader) = weak.upgrade() {
                *reader.color.borrow_mut() = ANNOTATION_COLORS[index].to_string();
            }
        });
    }

    {
        let weak = Rc::downgrade(reader);
        reader.undo_button.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                undo_last(reader);
            }
        });
    }
    {
        let weak = Rc::downgrade(reader);
        reader.clear_button.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                confirm_clear_page(reader);
            }
        });
    }
    {
        let weak = Rc::downgrade(reader);
        reader.delete_button.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                let id = reader.selected.borrow().clone();
                match id {
                    Some(id) => delete_annotation(&reader, &id),
                    None => set_status(&reader, "还没有选中标注。", false),
                }
            }
        });
    }
    // 页码导航：找到页面对应的 DrawingArea 并滚到它。
    let nav_buttons = (
        find_widget(&reader.window, "pdf-prev").and_downcast::<gtk::Button>(),
        find_widget(&reader.window, "pdf-next").and_downcast::<gtk::Button>(),
    );
    if let Some(prev) = nav_buttons.0 {
        let weak = Rc::downgrade(reader);
        prev.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                step_page(&reader, -1);
            }
        });
    }
    if let Some(next) = nav_buttons.1 {
        let weak = Rc::downgrade(reader);
        next.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                step_page(&reader, 1);
            }
        });
    }
    let export = find_widget(&reader.window, "pdf-export").and_downcast::<gtk::Button>();
    if let Some(export) = export {
        let weak = Rc::downgrade(reader);
        export.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                present_export_dialog(Rc::clone(&reader));
            }
        });
    }
    let external = find_widget(&reader.window, "pdf-external").and_downcast::<gtk::Button>();
    if let Some(external) = external {
        let pdf = reader.pdf.clone();
        external.connect_clicked(move |_| match open_external(&pdf) {
            Ok(()) => {}
            Err(message) => eprintln!("外部打开 PDF 失败：{message}"),
        });
    }
}

fn wire_window_close(reader: &Rc<Reader>) {
    let window = reader.window.clone();
    window.connect_close_request(move |window| {
        READERS.with(|list| {
            list.borrow_mut()
                .retain(|reader| !(reader.window == *window));
        });
        glib::Propagation::Proceed
    });
}

fn find_widget(root: &impl IsA<gtk::Widget>, name: &str) -> Option<gtk::Widget> {
    if root.widget_name().as_str() == name {
        return Some(root.clone().upcast());
    }
    let mut child = root.first_child();
    while let Some(node) = child {
        if let Some(found) = find_widget(&node, name) {
            return Some(found);
        }
        child = node.next_sibling();
    }
    None
}

fn set_status(reader: &Reader, message: &str, error: bool) {
    reader.status.set_text(message);
    if error {
        reader.status.add_css_class("pdf-status-error");
    } else {
        reader.status.remove_css_class("pdf-status-error");
    }
}

fn update_counts(reader: &Reader) {
    let total = reader.annotations.borrow().len();
    reader
        .count_label
        .set_text(&format!("{total} 条标注"));
}

fn update_page_label(reader: &Reader) {
    let total = reader.page_count.get();
    let current = reader.current_page.get().clamp(1, total.max(1));
    reader.current_page.set(current);
    let text = if total > 0 {
        format!("第 {current} / {total} 页")
    } else {
        format!("第 {current} 页")
    };
    reader.page_label.set_text(&text);
}

fn refresh_all(reader: &Reader) {
    for view in reader.page_views.borrow().values() {
        view.area.queue_draw();
    }
}

fn clear_selection(reader: &Reader) {
    *reader.selected.borrow_mut() = None;
    reader.delete_button.set_sensitive(false);
    refresh_all(reader);
}

fn select_annotation(reader: &Reader, id: &str) {
    *reader.selected.borrow_mut() = Some(id.to_string());
    reader.delete_button.set_sensitive(true);
    refresh_all(reader);
}

fn load_annotations(reader: &Reader) {
    match reader
        .state
        .client
        .paper_annotations(&reader.project_id, &reader.paper.id)
    {
        Ok(list) => {
            *reader.annotations.borrow_mut() = list;
            update_counts(reader);
            if !reader.rendering.get() {
                set_status(
                    reader,
                    &format!(
                        "已载入 {} 条标注 · 拖动批注后自动保存。",
                        reader.annotations.borrow().len()
                    ),
                    false,
                );
            }
        }
        Err(error) => {
            set_status(reader, &annotation_error_text(&error), true);
            update_counts(reader);
        }
    }
}

// ---- 渲染线程 ----

enum RenderEvent {
    Pages(u32),
    Page { page: u32, bytes: Vec<u8> },
    Failed(String),
}

fn start_render(reader: &Rc<Reader>) {
    let (tx, rx) = mpsc::channel::<RenderEvent>();
    let pdf = reader.pdf.clone();
    let dir = reader._scratch.dir().to_path_buf();
    let weak = Rc::downgrade(reader);
    std::thread::spawn(move || render_pdf(pdf, dir, tx));
    glib::timeout_add_local(Duration::from_millis(POLL_MS), move || {
        let Some(reader) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(RenderEvent::Pages(total)) => {
                    reader.page_count.set(total);
                    update_page_label(&reader);
                    set_status(
                        &reader,
                        &format!("共 {total} 页，正在用 pdftoppm 渲染（110 dpi）…"),
                        false,
                    );
                }
                Ok(RenderEvent::Page { page, bytes }) => {
                    install_page(&reader, page, bytes);
                }
                Ok(RenderEvent::Failed(message)) => {
                    reader.rendering.set(false);
                    set_status(&reader, &message, true);
                    let parent = Some(reader.window.clone());
                    alert(
                        parent.as_ref(),
                        "应用内 PDF 渲染失败",
                        &format!(
                            "{message}\n\n仍然可以点「外部打开」用系统查看器阅读原 PDF。"
                        ),
                    );
                    finished = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            reader.rendering.set(false);
            if reader.page_count.get() > 0 {
                set_status(
                    &reader,
                    &format!(
                        "已渲染 {} 页 · {} 条标注 · 拖动即保存，原 PDF 只读。",
                        reader.page_count.get(),
                        reader.annotations.borrow().len()
                    ),
                    false,
                );
            }
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn render_pdf(pdf: PathBuf, dir: PathBuf, tx: mpsc::Sender<RenderEvent>) {
    let output = Command::new("pdfinfo")
        .arg(&pdf)
        .stdin(Stdio::null())
        .output();
    let output = match output {
        Ok(output) => output,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let _ = tx.send(RenderEvent::Failed(missing_tool_message("pdfinfo")));
            return;
        }
        Err(err) => {
            let _ = tx.send(RenderEvent::Failed(format!(
                "调用 pdfinfo 失败：{err}。请确认已安装 poppler-utils。"
            )));
            return;
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        let _ = tx.send(RenderEvent::Failed(format!(
            "pdfinfo 读不了这份 PDF：{}",
            if stderr.is_empty() {
                "（pdfinfo 没有输出原因）".to_string()
            } else {
                stderr
            }
        )));
        return;
    }
    let Some(total) = parse_pdfinfo_pages(&stdout) else {
        let _ = tx.send(RenderEvent::Failed(
            "pdfinfo 没有报出页数，可能不是有效的 PDF。".to_string(),
        ));
        return;
    };
    if total == 0 {
        let _ = tx.send(RenderEvent::Failed("这份 PDF 是空文档（0 页）。".to_string()));
        return;
    }
    let _ = tx.send(RenderEvent::Pages(total));
    for page in 1..=total {
        let prefix = page_prefix(&dir, page);
        let args = pdftoppm_args(&pdf, &prefix, page);
        let output = match Command::new("pdftoppm")
            .args(&args)
            .stdin(Stdio::null())
            .output()
        {
            Ok(output) => output,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let _ = tx.send(RenderEvent::Failed(missing_tool_message("pdftoppm")));
                return;
            }
            Err(err) => {
                let _ = tx.send(RenderEvent::Failed(format!(
                    "调用 pdftoppm 失败：{err}。请确认已安装 poppler-utils。"
                )));
                return;
            }
        };
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let _ = tx.send(RenderEvent::Failed(format!(
                "第 {page} 页渲染失败：{}",
                if stderr.is_empty() {
                    format!("pdftoppm 退出码 {}", output.status)
                } else {
                    stderr
                }
            )));
            return;
        }
        let png = page_png_path(&dir, page);
        match std::fs::read(&png) {
            Ok(bytes) => {
                if tx.send(RenderEvent::Page { page, bytes }).is_err() {
                    return;
                }
            }
            Err(err) => {
                let _ = tx.send(RenderEvent::Failed(format!(
                    "第 {page} 页 PNG 落在 {}，但读不出来：{err}",
                    png.display()
                )));
                return;
            }
        }
    }
}

fn ensure_page(reader: &Rc<Reader>, page: u32) {
    if reader.page_views.borrow().contains_key(&page) {
        return;
    }
    let area = gtk::DrawingArea::new();
    area.add_css_class("pdf-page-canvas");
    area.set_hexpand(false);
    area.set_vexpand(false);

    {
        let annotations = Rc::clone(&reader.annotations);
        let selected = Rc::clone(&reader.selected);
        let draft = Rc::clone(&reader.draft);
        area.set_draw_func(move |_area, cr, width, height| {
            draw_page(cr, width, height, page, &annotations, &selected, &draft);
        });
    }

    // 拖动：覆盖按下、移动、松开；Select / Note 只用按下。
    let start: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
    {
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        {
            let weak = Rc::downgrade(reader);
            let start = Rc::clone(&start);
            drag.connect_drag_begin(move |_gesture, x, y| {
                start.set((x, y));
                let Some(reader) = weak.upgrade() else {
                    return;
                };
                reader.current_page.set(page);
                update_page_label(&reader);
                on_press(&reader, page, x, y);
            });
        }
        {
            let weak = Rc::downgrade(reader);
            let start = Rc::clone(&start);
            drag.connect_drag_update(move |_gesture, offset_x, offset_y| {
                let Some(reader) = weak.upgrade() else {
                    return;
                };
                let (start_x, start_y) = start.get();
                on_drag(&reader, start_x + offset_x, start_y + offset_y);
            });
        }
        {
            let weak = Rc::downgrade(reader);
            drag.connect_drag_end(move |_gesture, _offset_x, _offset_y| {
                if let Some(reader) = weak.upgrade() {
                    on_release(&reader);
                }
            });
        }
        area.add_controller(drag);
    }

    let picture = gtk::Picture::new();
    picture.add_css_class("pdf-page-picture");
    picture.set_can_shrink(false);
    picture.set_content_fit(gtk::ContentFit::Contain);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&picture));
    overlay.add_overlay(&area);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("pdf-page-card");
    card.set_halign(gtk::Align::Center);
    let label = gtk::Label::new(Some(&format!("第 {page} 页")));
    label.add_css_class("pdf-page-label");
    label.set_xalign(0.0);
    card.append(&label);
    let frame = gtk::Frame::new(None);
    frame.add_css_class("pdf-page-frame");
    frame.set_child(Some(&overlay));
    card.append(&frame);
    reader.pages_box.append(&card);
    reader
        .page_views
        .borrow_mut()
        .insert(page, PageView { area, picture });
}

fn install_page(reader: &Rc<Reader>, page: u32, bytes: Vec<u8>) {
    ensure_page(reader, page);
    let texture = match gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)) {
        Ok(texture) => texture,
        Err(err) => {
            set_status(reader, &format!("第 {page} 页的 PNG 解码失败：{err}"), true);
            return;
        }
    };
    let width = texture.width();
    let height = texture.height();
    let view = reader
        .page_views
        .borrow()
        .get(&page)
        .map(|view| (view.area.clone(), view.picture.clone()));
    let Some((area, picture)) = view else {
        return;
    };
    picture.set_paintable(Some(&texture));
    picture.set_size_request(width, height);
    area.set_content_width(width);
    area.set_content_height(height);
    area.queue_draw();
    if reader.page_count.get() == 0 {
        reader.page_count.set(page);
        update_page_label(reader);
    }
}

// ---- 交互 ----

fn on_press(reader: &Rc<Reader>, page: u32, x: f64, y: f64) {
    let Some(area) = reader.page_views.borrow().get(&page).map(|view| view.area.clone()) else {
        return;
    };
    let (width, height) = (area.width() as f64, area.height() as f64);
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let point = NormPoint::new(x / width, y / height);
    let tool = reader.tool.get();
    match tool {
        Tool::Select => {
            let slack = (6.0 / width).clamp(0.002, 0.05);
            let hit = {
                let annotations = reader.annotations.borrow();
                annotations
                    .iter()
                    .filter(|annotation| annotation.page == page)
                    .rev()
                    .find(|annotation| annotation.hit(point.x, point.y, slack))
                    .map(|annotation| annotation.id.clone())
            };
            match hit {
                Some(id) if !id.is_empty() => {
                    let label = {
                        let annotations = reader.annotations.borrow();
                        annotations
                            .iter()
                            .find(|annotation| annotation.id == id)
                            .map(|annotation| {
                                format!(
                                    "已选中第 {} 页的{}标注（{}），可以点「删除选中」。",
                                    page,
                                    kind_label(&annotation.kind),
                                    annotation.color
                                )
                            })
                            .unwrap_or_default()
                    };
                    select_annotation(reader, &id);
                    set_status(reader, &label, false);
                }
                _ => {
                    clear_selection(reader);
                    set_status(reader, "这一页没有点中标注。", false);
                }
            }
        }
        Tool::Note => {
            present_note_dialog(Rc::clone(reader), page, point);
        }
        Tool::Highlight | Tool::Ink | Tool::Rect => {
            let color = reader.color.borrow().clone();
            let draft = StrokeDraft {
                page,
                tool,
                start: point,
                current: point,
                points: vec![point],
                color,
                opacity: 0.35,
                stroke_width: 0.003,
            };
            *reader.draft.borrow_mut() = Some(draft);
            clear_selection(reader);
            refresh_all(reader);
        }
    }
}

fn on_drag(reader: &Rc<Reader>, x: f64, y: f64) {
    let page = reader.draft.borrow().as_ref().map(|draft| draft.page);
    let Some(page) = page else {
        return;
    };
    let Some(area) = reader
        .page_views
        .borrow()
        .get(&page)
        .map(|view| view.area.clone())
    else {
        return;
    };
    let (width, height) = (area.width() as f64, area.height() as f64);
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let point = NormPoint::new(x / width, y / height);
    if let Some(draft) = reader.draft.borrow_mut().as_mut() {
        draft.current = point;
        if draft.tool == Tool::Ink && draft.points.len() < MAX_INK_POINTS {
            draft.points.push(point);
        }
    }
    refresh_all(reader);
}

fn on_release(reader: &Rc<Reader>) {
    let draft = reader.draft.borrow_mut().take();
    let Some(draft) = draft else {
        return;
    };
    let Some(annotation) = draft.to_annotation(&reader.paper.id) else {
        refresh_all(reader);
        set_status(reader, "拖动太短，没有生成标注（换个方向多拖一点）。", false);
        return;
    };
    submit_annotation(reader, annotation);
}

fn submit_annotation(reader: &Rc<Reader>, annotation: PaperAnnotation) {
    match reader.state.client.save_paper_annotation(
        &reader.project_id,
        &reader.paper.id,
        &annotation,
    ) {
        Ok(saved) => {
            *reader.annotations.borrow_mut() = saved.annotations.clone();
            *reader.draft.borrow_mut() = None;
            update_counts(reader);
            refresh_all(reader);
            set_status(
                reader,
                &format!(
                    "已保存{}标注 · 第 {} 页（本篇共 {} 条，原 PDF 未被修改）。",
                    kind_label(&annotation.kind),
                    annotation.page,
                    saved.annotations.len()
                ),
                false,
            );
        }
        Err(error) => {
            *reader.draft.borrow_mut() = None;
            refresh_all(reader);
            set_status(
                reader,
                &format!("标注保存失败：{}", annotation_error_text(&error)),
                true,
            );
        }
    }
}

fn delete_annotation(reader: &Rc<Reader>, id: &str) {
    match reader
        .state
        .client
        .delete_paper_annotation(&reader.project_id, &reader.paper.id, id)
    {
        Ok(result) => {
            *reader.annotations.borrow_mut() = result.annotations.clone();
            *reader.selected.borrow_mut() = None;
            reader.delete_button.set_sensitive(false);
            update_counts(reader);
            refresh_all(reader);
            let message = if result.deleted {
                format!("已删除 1 条标注（本篇还剩 {} 条）。", result.annotations.len())
            } else {
                "这条标注已经不存在了（可能被其它窗口删掉）。".to_string()
            };
            set_status(reader, &message, false);
        }
        Err(error) => set_status(
            reader,
            &format!("删除标注失败：{}", annotation_error_text(&error)),
            true,
        ),
    }
}

fn undo_last(reader: Rc<Reader>) {
    let page = reader.current_page.get();
    let id = {
        let annotations = reader.annotations.borrow();
        annotations
            .iter()
            .rev()
            .find(|annotation| annotation.page == page)
            .map(|annotation| annotation.id.clone())
    };
    match id {
        Some(id) if !id.is_empty() => delete_annotation(&reader, &id),
        _ => set_status(
            &reader,
            &format!("第 {page} 页没有可撤销的标注。"),
            false,
        ),
    }
}

fn confirm_clear_page(reader: Rc<Reader>) {
    let page = reader.current_page.get();
    let ids: Vec<String> = reader
        .annotations
        .borrow()
        .iter()
        .filter(|annotation| annotation.page == page && !annotation.id.is_empty())
        .map(|annotation| annotation.id.clone())
        .collect();
    if ids.is_empty() {
        set_status(
            &reader,
            &format!("第 {page} 页还没有标注，不需要清空。"),
            false,
        );
        return;
    }
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(format!("清空第 {page} 页的 {} 条标注？", ids.len()))
        .detail("只删除这一页的标注；原 PDF 和其它页的标注不受影响。")
        .buttons(["取消", "清空本页"])
        .cancel_button(0)
        .default_button(0)
        .build();
    let parent = Some(reader.window.clone());
    dialog.choose(
        parent.as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if !matches!(result, Ok(1)) {
                return;
            }
            let mut removed = 0_usize;
            for id in &ids {
                let outcome = reader.state.client.delete_paper_annotation(
                    &reader.project_id,
                    &reader.paper.id,
                    id,
                );
                match outcome {
                    Ok(result) => {
                        *reader.annotations.borrow_mut() = result.annotations.clone();
                        removed += 1;
                    }
                    Err(error) => {
                        set_status(
                            &reader,
                            &format!(
                                "清空中止：已删除 {removed} 条，剩下的失败原因：{}",
                                annotation_error_text(&error)
                            ),
                            true,
                        );
                        return;
                    }
                }
            }
            *reader.selected.borrow_mut() = None;
            reader.delete_button.set_sensitive(false);
            update_counts(&reader);
            refresh_all(&reader);
            set_status(
                &reader,
                &format!("已清空第 {page} 页的 {removed} 条标注。"),
                false,
            );
        },
    );
}

fn step_page(reader: &Reader, delta: i32) {
    let total = reader.page_count.get().max(1) as i32;
    let next = (reader.current_page.get() as i32 + delta).clamp(1, total) as u32;
    reader.current_page.set(next);
    update_page_label(reader);
    scroll_to_page(reader, next);
    set_status(
        reader,
        &format!(
            "当前第 {next} 页；撤销 / 清空作用于这一页。",
        ),
        false,
    );
}

fn scroll_to_page(reader: &Reader, page: u32) {
    let area = reader
        .page_views
        .borrow()
        .get(&page)
        .map(|view| view.area.clone());
    let Some(area) = area else {
        return;
    };
    if let Some(rect) = area.compute_bounds(&reader.pages_box) {
        let adjustment = reader.scroll.vadjustment();
        adjustment.set_value(f64::from(rect.y()) - 8.0);
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "highlight" => "荧光笔",
        "ink" => "墨迹",
        "rect" => "矩形",
        "note" => "备注",
        _ => "标注",
    }
}

// ---- 备注与导出对话框 ----

fn present_note_dialog(reader: Rc<Reader>, page: u32, point: NormPoint) {
    let window = gtk::Window::builder()
        .title(format!("添加备注 · 第 {page} 页"))
        .default_width(460)
        .default_height(300)
        .modal(true)
        .transient_for(&reader.window)
        .build();
    window.add_css_class("sciark-window");
    window.add_css_class("writing-dialog");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(16);
    root.set_margin_end(16);
    let hint = gtk::Label::new(Some(&format!(
        "备注会锚定在第 {page} 页的这个位置（归一化坐标 {:.3}, {:.3}）；\
         原 PDF 不会被修改，标注存在 core 的标注层里。",
        point.x, point.y
    )));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("pdf-hint");
    root.append(&hint);

    let text = gtk::TextView::new();
    text.set_wrap_mode(gtk::WrapMode::WordChar);
    text.set_widget_name("pdf-note-text");
    text.add_css_class("writing-log");
    let scroller = gtk::ScrolledWindow::builder()
        .child(&text)
        .vexpand(true)
        .hexpand(true)
        .build();
    root.append(&scroller);

    let error = gtk::Label::new(None);
    error.set_wrap(true);
    error.set_xalign(0.0);
    error.add_css_class("writing-error");
    error.set_visible(false);
    error.set_widget_name("pdf-note-error");
    root.append(&error);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("取消");
    cancel.set_widget_name("pdf-note-cancel");
    let save = gtk::Button::with_label("保存备注");
    save.set_widget_name("pdf-note-save");
    save.add_css_class("primary");
    buttons.append(&cancel);
    buttons.append(&save);
    root.append(&buttons);
    window.set_child(Some(&root));

    cancel.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
    save.connect_clicked({
        let window = window.clone();
        let reader = Rc::clone(&reader);
        let text = text.clone();
        let error = error.clone();
        move |_| {
            let buffer = text.buffer();
            let content = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .trim()
                .to_string();
            if content.is_empty() {
                error.set_text("备注不能为空。");
                error.set_visible(true);
                return;
            }
            let mut note = content;
            if note.chars().count() > MAX_NOTE_CHARS {
                note = note.chars().take(MAX_NOTE_CHARS).collect();
            }
            let mut annotation = PaperAnnotation::draft(&reader.paper.id, page, "note");
            annotation.color = reader.color.borrow().clone();
            annotation.opacity = 0.85;
            annotation.note = note;
            annotation.rect = Some(note_anchor(point));
            window.close();
            submit_annotation(&reader, annotation);
        }
    });
    window.present();
}

/// 备注锚点：以点击处为中心的小方块，越界时往页内收，保证 x+w <= 1。
fn note_anchor(point: NormPoint) -> NormRect {
    const W: f64 = 0.045;
    const H: f64 = 0.022;
    let x = point.x.clamp(0.0, 1.0 - W);
    let y = (point.y - H / 2.0).clamp(0.0, 1.0 - H);
    NormRect::new(x, y, W, H)
}

fn present_export_dialog(reader: Rc<Reader>) {
    let total = reader.page_count.get();
    let window = gtk::Window::builder()
        .title("导出带标注的 PDF")
        .default_width(520)
        .default_height(330)
        .modal(true)
        .transient_for(&reader.window)
        .build();
    window.add_css_class("sciark-window");
    window.add_css_class("writing-dialog");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(16);
    root.set_margin_end(16);
    let hint = gtk::Label::new(Some(&format!(
        "把标注压平成一份新的 PDF 副本（原 PDF 只读）。这份 PDF 共 {total} 页，\
         只导出你指定的页；页码留空表示全文。"
    )));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("pdf-hint");
    root.append(&hint);

    let form = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let pages_label = gtk::Label::new(Some("页码"));
    pages_label.add_css_class("library-meta");
    let pages_entry = gtk::Entry::new();
    pages_entry.set_widget_name("pdf-export-pages");
    pages_entry.set_placeholder_text(Some("留空 = 全部；支持 1-3,5"));
    pages_entry.set_hexpand(true);
    form.append(&pages_label);
    form.append(&pages_entry);
    root.append(&form);

    let include_notes = gtk::CheckButton::with_label("包含备注文本");
    include_notes.set_widget_name("pdf-export-notes");
    include_notes.set_active(true);
    root.append(&include_notes);

    let error = gtk::Label::new(None);
    error.set_wrap(true);
    error.set_xalign(0.0);
    error.add_css_class("writing-error");
    error.set_visible(false);
    error.set_widget_name("pdf-export-error");
    root.append(&error);

    let result = gtk::Label::new(None);
    result.set_wrap(true);
    result.set_xalign(0.0);
    result.add_css_class("library-status");
    result.set_visible(false);
    result.set_widget_name("pdf-export-result");
    root.append(&result);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("取消");
    cancel.set_widget_name("pdf-export-cancel");
    let reveal = gtk::Button::with_label("打开所在文件夹");
    reveal.set_widget_name("pdf-export-reveal");
    reveal.set_visible(false);
    let confirm = gtk::Button::with_label("导出");
    confirm.set_widget_name("pdf-export-confirm");
    confirm.add_css_class("primary");
    buttons.append(&reveal);
    buttons.append(&cancel);
    buttons.append(&confirm);
    root.append(&buttons);
    window.set_child(Some(&root));

    cancel.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
    let exported: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
    reveal.connect_clicked({
        let exported = Rc::clone(&exported);
        move |_| {
            let path = exported.borrow().clone();
            if let Some(parent) = path.and_then(|path| path.parent().map(Path::to_path_buf)) {
                if let Err(message) = open_folder(&parent) {
                    eprintln!("打开导出目录失败：{message}");
                }
            }
        }
    });
    confirm.connect_clicked({
        let window = window.clone();
        let reader = Rc::clone(&reader);
        let pages_entry = pages_entry.clone();
        let include_notes = include_notes.clone();
        let error = error.clone();
        let result = result.clone();
        let reveal = reveal.clone();
        let exported = Rc::clone(&exported);
        move |button| {
            let range = pages_entry.text().to_string();
            let pages = match parse_page_range(&range, reader.page_count.get()) {
                Ok(pages) => pages,
                Err(message) => {
                    error.set_text(&message);
                    error.set_visible(true);
                    return;
                }
            };
            error.set_visible(false);
            button.set_sensitive(false);
            let include = include_notes.is_active();
            match reader.state.client.paper_annotated_pdf(
                &reader.project_id,
                &reader.paper.id,
                &pages,
                include,
            ) {
                Ok(export) => {
                    let mut text = format!(
                        "已导出 {} 页、{} 条标注到：{}",
                        export.pages, export.annotations, export.path
                    );
                    if !pages.is_empty() {
                        if export.included_pages.is_empty() {
                            text.push_str(
                                "\n注意：当前 native core 没有返回 includedPages（需要 sciark-core 0.11.0），\
                                 页码范围没有被采纳，实际导出的是全文副本。",
                            );
                        } else {
                            let listed = export
                                .included_pages
                                .iter()
                                .map(u32::to_string)
                                .collect::<Vec<_>>()
                                .join(", ");
                            text.push_str(&format!("\n实际包含的页：{listed}"));
                        }
                    }
                    result.set_text(&text);
                    result.set_visible(true);
                    reveal.set_visible(true);
                    *exported.borrow_mut() = Some(PathBuf::from(&export.path));
                    set_status(
                        &reader,
                        &format!(
                            "已导出带标注的 PDF（{} 页 / {} 条标注）：{}",
                            export.pages, export.annotations, export.path
                        ),
                        false,
                    );
                    let detail = format!(
                        "{text}\n\n原 PDF 未被修改；导出的是一份新副本。"
                    );
                    alert(Some(&window), "导出完成", &detail);
                    window.close();
                }
                Err(core_error) => {
                    let message = match core_error.code() {
                        Some("method_not_found") => {
                            "当前 native core 还没有 papers.annotatedPdf（需要 sciark-core 0.10.0+），\
                             导出没有执行。"
                                .to_string()
                        }
                        _ => format!("导出失败：{}", core_error.user_message()),
                    };
                    error.set_text(&message);
                    error.set_visible(true);
                    button.set_sensitive(true);
                }
            }
        }
    });
    window.present();
}

// ---- 绘制 ----

fn draw_page(
    cr: &cairo::Context,
    width: i32,
    height: i32,
    page: u32,
    annotations: &Rc<RefCell<Vec<PaperAnnotation>>>,
    selected: &Rc<RefCell<Option<String>>>,
    draft: &Rc<RefCell<Option<StrokeDraft>>>,
) {
    let w = f64::from(width);
    let h = f64::from(height);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // DrawingArea 盖在 gtk::Picture 上，自身保持透明；页面纸面由 Picture 画。
    let selected_id = selected.borrow().clone();
    {
        let annotations = annotations.borrow();
        for annotation in annotations.iter().filter(|annotation| annotation.page == page) {
            let is_selected = selected_id.as_deref() == Some(annotation.id.as_str());
            draw_annotation(cr, w, h, annotation, is_selected);
        }
    }
    if let Some(draft) = draft.borrow().as_ref().filter(|draft| draft.page == page) {
        draw_draft(cr, w, h, draft);
    }
}

fn draw_annotation(
    cr: &cairo::Context,
    w: f64,
    h: f64,
    annotation: &PaperAnnotation,
    selected: bool,
) {
    let (red, green, blue) = parse_hex_color(&annotation.color);
    let opacity = annotation.opacity.clamp(0.05, 1.0);
    match annotation.kind.as_str() {
        "highlight" => {
            cr.set_source_rgba(red, green, blue, opacity);
            let quads = effective_quads(annotation);
            for quad in &quads {
                cr.rectangle(quad.x * w, quad.y * h, quad.w * w, quad.h * h);
                cr.fill().ok();
            }
        }
        "rect" => {
            let rect = annotation
                .rect
                .or_else(|| effective_quads(annotation).first().copied());
            let Some(rect) = rect else {
                return;
            };
            cr.set_source_rgba(red, green, blue, opacity.max(0.6));
            cr.set_line_width(2.0);
            cr.rectangle(
                rect.x * w + 1.0,
                rect.y * h + 1.0,
                (rect.w * w - 2.0).max(0.0),
                (rect.h * h - 2.0).max(0.0),
            );
            cr.stroke().ok();
        }
        "ink" => {
            if annotation.points.len() < 2 {
                return;
            }
            cr.set_source_rgba(red, green, blue, opacity.max(0.65));
            cr.set_line_width((annotation.stroke_width * w).clamp(1.0, 24.0));
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            let first = annotation.points[0];
            cr.move_to(first.x * w, first.y * h);
            for point in &annotation.points[1..] {
                cr.line_to(point.x * w, point.y * h);
            }
            cr.stroke().ok();
        }
        "note" => {
            if let Some(rect) = annotation.rect.as_ref() {
                let center_x = (rect.x + rect.w / 2.0) * w;
                let center_y = (rect.y + rect.h / 2.0) * h;
                cr.set_source_rgba(red, green, blue, opacity.max(0.7));
                cr.arc(center_x, center_y, 7.0, 0.0, std::f64::consts::TAU);
                cr.fill().ok();
                cr.set_source_rgba(0.16, 0.22, 0.20, 0.95);
                cr.arc(center_x, center_y, 3.0, 0.0, std::f64::consts::TAU);
                cr.fill().ok();
            }
        }
        _ => {}
    }
    if selected {
        if let Some(bounds) = annotation.bounds() {
            cr.set_source_rgba(0.13, 0.35, 0.30, 0.9);
            cr.set_line_width(1.5);
            cr.set_dash(&[4.0, 3.0], 0.0);
            cr.rectangle(
                bounds.x * w - 3.0,
                bounds.y * h - 3.0,
                bounds.w * w + 6.0,
                bounds.h * h + 6.0,
            );
            cr.stroke().ok();
            cr.set_dash(&[], 0.0);
        }
    }
}

fn draw_draft(cr: &cairo::Context, w: f64, h: f64, draft: &StrokeDraft) {
    let (red, green, blue) = parse_hex_color(&draft.color);
    match draft.tool {
        Tool::Highlight => {
            let rect = NormRect::from_corners(
                draft.start.x,
                draft.start.y,
                draft.current.x,
                draft.current.y,
            );
            cr.set_source_rgba(red, green, blue, 0.32);
            cr.rectangle(rect.x * w, rect.y * h, rect.w * w, rect.h * h);
            cr.fill().ok();
        }
        Tool::Rect => {
            let rect = NormRect::from_corners(
                draft.start.x,
                draft.start.y,
                draft.current.x,
                draft.current.y,
            );
            cr.set_source_rgba(red, green, blue, 0.9);
            cr.set_line_width(1.5);
            cr.set_dash(&[5.0, 3.0], 0.0);
            cr.rectangle(rect.x * w, rect.y * h, rect.w * w, rect.h * h);
            cr.stroke().ok();
            cr.set_dash(&[], 0.0);
        }
        Tool::Ink => {
            if draft.points.len() < 2 {
                return;
            }
            cr.set_source_rgba(red, green, blue, 0.9);
            cr.set_line_width((draft.stroke_width * w).clamp(1.0, 24.0));
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            let first = draft.points[0];
            cr.move_to(first.x * w, first.y * h);
            for point in &draft.points[1..] {
                cr.line_to(point.x * w, point.y * h);
            }
            cr.stroke().ok();
        }
        Tool::Select | Tool::Note => {}
    }
}

fn effective_quads(annotation: &PaperAnnotation) -> Vec<NormRect> {
    if !annotation.quads.is_empty() {
        return annotation.quads.clone();
    }
    annotation.rect.into_iter().collect()
}

// ---- 外部打开 ----

fn open_external(pdf: &Path) -> Result<(), String> {
    let uri = gtk::glib::filename_to_uri(pdf, None)
        .map_err(|err| format!("路径转 URI 失败：{err}"))?;
    gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
        .map_err(|err| format!("系统默认查看器打不开这份 PDF：{err}"))
}

fn open_folder(folder: &Path) -> Result<(), String> {
    let uri = gtk::glib::filename_to_uri(folder, None)
        .map_err(|err| format!("路径转 URI 失败：{err}"))?;
    gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
        .map_err(|err| format!("系统文件管理器打不开这个目录：{err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_color_reads_three_channels() {
        let (r, g, b) = parse_hex_color("#f2c14e");
        assert!((r - 0.949).abs() < 0.01, "red={r}");
        assert!((g - 0.757).abs() < 0.01, "green={g}");
        assert!((b - 0.306).abs() < 0.01, "blue={b}");
        // 大小写与省略 # 都要能读。
        assert_eq!(parse_hex_color("F2C14E"), parse_hex_color("#f2c14e"));
    }

    #[test]
    fn parse_hex_color_falls_back_on_garbage() {
        assert_eq!(parse_hex_color(""), (0.95, 0.76, 0.31));
        assert_eq!(parse_hex_color("#xyz"), (0.95, 0.76, 0.31));
        assert_eq!(parse_hex_color("#f2c14eaa"), (0.95, 0.76, 0.31));
        assert_eq!(parse_hex_color("#中文配色"), (0.95, 0.76, 0.31));
    }

    #[test]
    fn norm_point_clamps_out_of_page_drags() {
        let inside = NormPoint::new(0.25, 0.75);
        assert_eq!((inside.x, inside.y), (0.25, 0.75));
        let outside = NormPoint::new(-0.4, 1.9);
        assert_eq!((outside.x, outside.y), (0.0, 1.0));
        let nan = NormPoint::new(f64::NAN, 0.5);
        assert_eq!((nan.x, nan.y), (0.0, 0.5));
    }

    #[test]
    fn norm_rect_from_corners_orders_any_drag_direction() {
        let forward = NormRect::from_corners(0.2, 0.3, 0.6, 0.5);
        let backward = NormRect::from_corners(0.6, 0.5, 0.2, 0.3);
        assert_eq!(forward, backward);
        assert_eq!(forward.x, 0.2);
        assert_eq!(forward.y, 0.3);
        assert!((forward.w - 0.4).abs() < 1e-9);
        assert!((forward.h - 0.2).abs() < 1e-9);
        assert!(forward.contains(0.4, 0.4));
        assert!(!forward.contains(0.7, 0.4));
    }

    #[test]
    fn annotation_bounds_union_includes_quads_and_points() {
        let mut annotation = PaperAnnotation::draft("p1", 1, "highlight");
        annotation.rect = Some(NormRect::new(0.1, 0.1, 0.2, 0.1));
        annotation.quads = vec![NormRect::new(0.4, 0.2, 0.1, 0.05)];
        let bounds = annotation.bounds().expect("highlight 有外接框");
        assert!((bounds.x - 0.1).abs() < 1e-9);
        assert!((bounds.right() - 0.5).abs() < 1e-9);
        assert!((bounds.bottom() - 0.25).abs() < 1e-9);

        let mut ink = PaperAnnotation::draft("p1", 1, "ink");
        ink.points = vec![NormPoint::new(0.2, 0.4), NormPoint::new(0.5, 0.6)];
        let ink_bounds = ink.bounds().expect("ink 用点集包围盒");
        assert!((ink_bounds.w - 0.3).abs() < 1e-9);
        assert!((ink_bounds.h - 0.2).abs() < 1e-9);
    }

    #[test]
    fn annotation_hit_accepts_slack_for_thin_ink() {
        let mut ink = PaperAnnotation::draft("p1", 1, "ink");
        ink.points = vec![NormPoint::new(0.3, 0.3), NormPoint::new(0.31, 0.31)];
        // 细线本身只有 0.01 宽；给 0.01 的宽容度后应命中。
        assert!(ink.hit(0.305, 0.305, 0.01));
        assert!(!ink.hit(0.7, 0.7, 0.01));
        let empty = PaperAnnotation::draft("p1", 1, "ink");
        assert!(!empty.hit(0.5, 0.5, 0.02), "没有几何的标注不命中");
    }

    #[test]
    fn pdftoppm_args_render_one_page_at_110_dpi() {
        let args = pdftoppm_args(
            Path::new("/tmp/a b.pdf"),
            Path::new("/run/user/1000/sciark-pdf-1/page-0003"),
            3,
        );
        assert_eq!(
            args,
            vec![
                "-r",
                "110",
                "-png",
                "-f",
                "3",
                "-l",
                "3",
                "-singlefile",
                "/tmp/a b.pdf",
                "/run/user/1000/sciark-pdf-1/page-0003",
            ]
        );
        assert_eq!(args[1], RENDER_DPI.to_string());
    }

    #[test]
    fn page_png_path_uses_singlefile_naming() {
        let dir = Path::new("/run/user/1000/sciark-pdf-1");
        assert_eq!(page_png_path(dir, 1), dir.join("page-0001.png"));
        assert_eq!(page_png_path(dir, 12), dir.join("page-0012.png"));
        // 前缀与 -singlefile 的输出必须一致（否则读不到 PNG）。
        assert_eq!(
            page_prefix(dir, 7).with_extension("png"),
            page_png_path(dir, 7)
        );
    }

    #[test]
    fn page_range_parses_lists_ranges_and_dedupes() {
        assert_eq!(parse_page_range("1-3, 5", 8).unwrap(), vec![1, 2, 3, 5]);
        assert_eq!(parse_page_range("3、1～2", 8).unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_page_range("3、1", 8).unwrap(), vec![1, 3]);
        assert_eq!(parse_page_range("2~4", 8).unwrap(), vec![2, 3, 4]);
        assert_eq!(parse_page_range("1,1,2", 8).unwrap(), vec![1, 2]);
        assert_eq!(parse_page_range(" 1–2 ", 8).unwrap(), vec![1, 2]);
    }

    #[test]
    fn page_range_blank_means_all_pages() {
        assert!(parse_page_range("", 5).unwrap().is_empty());
        assert!(parse_page_range("   ", 5).unwrap().is_empty());
    }

    #[test]
    fn page_range_rejects_out_of_bounds_and_garbage() {
        assert!(parse_page_range("9", 8).unwrap_err().contains("超出范围"));
        assert!(parse_page_range("0", 8).unwrap_err().contains("从 1 开始"));
        assert!(parse_page_range("3-1", 8).unwrap_err().contains("起点大于终点"));
        assert!(parse_page_range("abc", 8).unwrap_err().contains("不是数字"));
        assert!(parse_page_range(", ,", 8).unwrap_err().contains("没有解析出"));
        assert!(parse_page_range("1", 0).unwrap_err().contains("页数未知"));
    }

    #[test]
    fn pdfinfo_page_count_reads_pages_line() {
        let output = "Title:          sample\nPages:          12\nPage size:      595 x 842 pts\n";
        assert_eq!(parse_pdfinfo_pages(output), Some(12));
        assert_eq!(parse_pdfinfo_pages("Title: x\nPages: nonsense\n"), None);
        assert_eq!(parse_pdfinfo_pages("没有页数"), None);
    }

    #[test]
    fn missing_tool_message_points_at_poppler_utils() {
        let message = missing_tool_message("pdftoppm");
        assert!(message.contains("pdftoppm"));
        assert!(message.contains("poppler-utils"));
        assert!(message.contains("外部打开"), "必须告诉用户还能退回外部查看器");
    }

    #[test]
    fn scratch_path_stays_under_base_and_names_pid() {
        let base = Path::new("/run/user/1000");
        let path = scratch_path(base, 4242, 1_700_000_000_123);
        assert!(path.starts_with(base));
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            "sciark-pdf-4242-1700000000123"
        );
        assert_ne!(path, scratch_path(base, 4242, 1_700_000_000_124));
    }

    #[test]
    fn stroke_draft_ignores_tiny_drags_and_builds_rect() {
        let draft = StrokeDraft {
            page: 2,
            tool: Tool::Rect,
            start: NormPoint::new(0.2, 0.2),
            current: NormPoint::new(0.6, 0.5),
            points: Vec::new(),
            color: ANNOTATION_COLORS[1].to_string(),
            opacity: 0.35,
            stroke_width: 0.003,
        };
        let annotation = draft.to_annotation("paper-1").expect("够大就该成标注");
        assert_eq!(annotation.kind, "rect");
        assert_eq!(annotation.page, 2);
        assert_eq!(annotation.paper_id, "paper-1");
        assert_eq!(annotation.color, "#e8743b");
        let rect = annotation.rect.expect("rect 类型必须有 rect");
        assert!((rect.w - 0.4).abs() < 1e-9);
        assert_eq!(annotation.quads, vec![rect]);

        let tiny = StrokeDraft {
            current: NormPoint::new(0.2001, 0.2001),
            ..draft
        };
        assert!(tiny.to_annotation("paper-1").is_none());
    }

    #[test]
    fn note_anchor_keeps_box_inside_the_page() {
        let corner = note_anchor(NormPoint::new(1.0, 0.0));
        assert!(corner.x + corner.w <= 1.0 + 1e-9);
        assert!(corner.y >= 0.0);
        assert!(corner.y + corner.h <= 1.0 + 1e-9);
        let middle = note_anchor(NormPoint::new(0.5, 0.5));
        assert!((middle.x - 0.5).abs() < 1e-9);
        assert!((middle.y - (0.5 - 0.011)).abs() < 1e-9);
        assert!(middle.w > 0.0 && middle.h > 0.0);
    }

    #[test]
    fn color_palette_and_names_stay_aligned() {
        assert_eq!(ANNOTATION_COLORS.len(), 5);
        assert_eq!(COLOR_NAMES.len(), 5);
        for color in ANNOTATION_COLORS {
            assert_eq!(color.len(), 7);
            assert!(color.starts_with('#'));
            let (r, g, b) = parse_hex_color(color);
            assert!((0.0..=1.0).contains(&r));
            assert!((0.0..=1.0).contains(&g));
            assert!((0.0..=1.0).contains(&b));
        }
        assert!(RENDER_DPI >= 72, "110 dpi 才能在 1x 屏上读清正文");
        assert_eq!(
            pdftoppm_args(
                Path::new("/tmp/a.pdf"),
                Path::new("/tmp/page-0003"),
                3
            )
            .iter()
            .filter(|item| item.as_str() == "-png")
            .count(),
            1
        );
    }
}
