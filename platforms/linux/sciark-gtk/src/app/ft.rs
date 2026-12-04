//! 全文获取页（M7）。
//!
//! 左栏是课题文献账本，右栏是单篇文献的抓取状态与尝试记录。抓取只在
//! GTK 主线程之外发生：网络请求、PDF 校验与文本提取在线程里完成，结果
//! 通过 mpsc 回到主线程，再写回 native core 的全文账本。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use sha2::{Digest, Sha256};
use soup::prelude::SessionExt;

use super::AppState;
use crate::backend::{
    FullTextAttempt, FullTextBeginInput, FullTextFinishInput, FullTextRecord, ProjectSummary,
    StoredPaper,
};
use crate::format;

const PAPER_LIMIT: u32 = 100;
const ATTEMPT_LIMIT: u32 = 50;
const MIN_TEXT_CHARS: u32 = 200;
const MAX_TEXT_CHARS: usize = 2_000_000;
const MAX_DOWNLOAD_BYTES: usize = 40 * 1024 * 1024;
const HTTP_TIMEOUT_SECONDS: u32 = 30;
const POLL_MILLIS: u64 = 60;
const STATE_QUERY_ALL: &str = "";

#[derive(Clone)]
struct Page {
    state: Rc<AppState>,
    project_id: String,
    counts: gtk::Label,
    list: gtk::ListBox,
    detail: gtk::Box,
    attempts: gtk::ListBox,
    download: gtk::Button,
    import: gtk::Button,
    status: gtk::Label,
    papers: Rc<RefCell<Vec<StoredPaper>>>,
    selected_id: Rc<RefCell<Option<String>>>,
    busy: Rc<Cell<bool>>,
    min_chars: Rc<Cell<u32>>,
}

/// 页面入口。布局与 trace.rs 保持一致：顶部计数，下面两栏。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let counts = gtk::Label::new(Some("正在读取全文能力…"));
    counts.add_css_class("muted");
    counts.set_xalign(0.0);
    counts.set_hexpand(true);
    counts.set_widget_name("ft-counts");
    let refresh_button = gtk::Button::with_label("刷新");
    refresh_button.add_css_class("quiet");
    refresh_button.set_widget_name("ft-refresh");
    head.append(&counts);
    head.append(&refresh_button);
    parent.append(&head);

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    columns.set_vexpand(true);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 8);
    left.set_hexpand(true);
    left.set_vexpand(true);
    let left_title = gtk::Label::new(Some("课题文献"));
    left_title.add_css_class("card-title");
    left_title.set_xalign(0.0);
    let left_hint = gtk::Label::new(Some("papers.list 前 100 篇；行尾是全文账本里的状态。"));
    left_hint.add_css_class("muted");
    left_hint.set_xalign(0.0);
    left_hint.set_wrap(true);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("sidebar-list");
    list.set_widget_name("ft-paper-list");
    let list_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&list)
        .build();
    left.append(&left_title);
    left.append(&left_hint);
    left.append(&list_scroll);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 8);
    right.set_hexpand(true);
    right.set_vexpand(true);
    let right_title = gtk::Label::new(Some("全文状态"));
    right_title.add_css_class("card-title");
    right_title.set_xalign(0.0);
    let detail = gtk::Box::new(gtk::Orientation::Vertical, 4);
    detail.set_widget_name("ft-detail");
    let attempts_title = gtk::Label::new(Some("尝试记录"));
    attempts_title.add_css_class("card-title");
    attempts_title.set_xalign(0.0);
    let attempts = gtk::ListBox::new();
    attempts.set_selection_mode(gtk::SelectionMode::None);
    attempts.set_widget_name("ft-attempt-list");
    let attempts_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&attempts)
        .build();

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let download = gtk::Button::with_label("下载并解析");
    download.add_css_class("primary");
    download.set_widget_name("ft-download");
    download.set_sensitive(false);
    let import = gtk::Button::with_label("从本地文件登记");
    import.add_css_class("quiet");
    import.set_widget_name("ft-import");
    import.set_sensitive(false);
    actions.append(&download);
    actions.append(&import);

    let status = gtk::Label::new(Some("选择左侧文献后可以抓取或登记全文。"));
    status.add_css_class("muted");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_widget_name("ft-status");

    right.append(&right_title);
    right.append(&detail);
    right.append(&attempts_title);
    right.append(&attempts_scroll);
    right.append(&actions);
    right.append(&status);

    columns.append(&left);
    columns.append(&right);
    parent.append(&columns);

    let page = Page {
        state: state.clone(),
        project_id: project.id.clone(),
        counts: counts.clone(),
        list: list.clone(),
        detail: detail.clone(),
        attempts: attempts.clone(),
        download: download.clone(),
        import: import.clone(),
        status: status.clone(),
        papers: Rc::new(RefCell::new(Vec::new())),
        selected_id: Rc::new(RefCell::new(None)),
        busy: Rc::new(Cell::new(false)),
        min_chars: Rc::new(Cell::new(MIN_TEXT_CHARS)),
    };

    refresh_button.connect_clicked({
        let page = page.clone();
        move |_| refresh_all(&page)
    });

    list.connect_row_selected({
        let page = page.clone();
        move |_, row| {
            let Some(row) = row else { return };
            let index = row.index();
            if index < 0 {
                return;
            }
            let paper = page.papers.borrow().get(index as usize).cloned();
            let Some(paper) = paper else { return };
            *page.selected_id.borrow_mut() = Some(paper.id.clone());
            refresh_detail(&page, &paper);
        }
    });

    download.connect_clicked({
        let page = page.clone();
        move |_| {
            let Some(paper) = selected_paper(&page) else { return };
            start_download(&page, &paper);
        }
    });

    import.connect_clicked({
        let page = page.clone();
        move |_| {
            let Some(paper) = selected_paper(&page) else { return };
            present_import_chooser(&page, &paper);
        }
    });

    refresh_all(&page);
}

fn selected_paper(page: &Page) -> Option<StoredPaper> {
    let id = page.selected_id.borrow().clone()?;
    page.papers.borrow().iter().find(|paper| paper.id == id).cloned()
}

fn refresh_all(page: &Page) {
    match page.state.client.fulltext_capabilities() {
        Ok(capabilities) => {
            let min = resolve_min_chars(capabilities.min_chars);
            page.min_chars.set(min);
            let mut full = 0usize;
            let mut hybrid = 0usize;
            let mut metadata = 0usize;
            for source in &capabilities.sources {
                match source.access.as_str() {
                    "full" => full += 1,
                    "hybrid" => hybrid += 1,
                    _ => metadata += 1,
                }
            }
            page.counts.set_text(&format!(
                "开放全文 {full} · 混合 {hybrid} · 仅题录 {metadata} · 至少 {min} 字"
            ));
        }
        Err(error) => page
            .counts
            .set_text(&format!("全文能力读取失败：{}", error.user_message())),
    }

    let records = match page
        .state
        .client
        .fulltext_list(&page.project_id, STATE_QUERY_ALL, PAPER_LIMIT)
    {
        Ok(result) => {
            let mut map = HashMap::new();
            for record in result.records {
                map.insert(record.paper_id, record.state);
            }
            Some(map)
        }
        Err(error) => {
            set_status(
                &page.status,
                &format!("全文记录读取失败：{}", error.user_message()),
                true,
            );
            None
        }
    };

    let previous = page.selected_id.borrow().clone();
    clear_list(&page.list);
    page.papers.borrow_mut().clear();

    match page
        .state
        .client
        .list_papers(&page.project_id, PAPER_LIMIT, 0)
    {
        Ok(result) => {
            if result.papers.is_empty() {
                page.list
                    .append(&hint_row("课题还没有入库文献，先去文献雷达收入。"));
                clear_detail(page);
                page.selected_id.borrow_mut().take();
                page.detail
                    .append(&detail_hint("选择左侧文献查看全文状态。"));
                return;
            }
            {
                let mut papers = page.papers.borrow_mut();
                for paper in &result.papers {
                    papers.push(paper.clone());
                    page.list.append(&paper_row(paper, records.as_ref()));
                }
            }
            let target = {
                let papers = page.papers.borrow();
                previous
                    .and_then(|id| papers.iter().position(|paper| paper.id == id))
                    .unwrap_or(0)
            };
            if let Some(row) = page.list.row_at_index(target as i32) {
                page.list.select_row(Some(&row));
            }
        }
        Err(error) => {
            clear_detail(page);
            page.selected_id.borrow_mut().take();
            page.list
                .append(&hint_row(&format!("文献读取失败：{}", error.user_message())));
            page.detail
                .append(&detail_hint(&format!("文献读取失败：{}", error.user_message())));
        }
    }
}

fn paper_row(paper: &StoredPaper, records: Option<&HashMap<String, String>>) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    body.set_margin_start(4);
    body.set_margin_end(4);

    let title_text = if paper.title.trim().is_empty() {
        "无标题文献".to_string()
    } else {
        paper.title.clone()
    };
    let title = gtk::Label::new(Some(&title_text));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_hexpand(true);
    body.append(&title);

    let mut parts = vec![super::literature::source_name(&paper.source).to_string()];
    parts.push(
        paper
            .year
            .map(|year| year.to_string())
            .unwrap_or_else(|| "年份未知".to_string()),
    );
    let state = records
        .and_then(|map| map.get(&paper.id))
        .map(|state| state_label(state))
        .unwrap_or("全文状态未知");
    parts.push(state.to_string());
    let meta = gtk::Label::new(Some(&parts.join(" · ")));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    body.append(&meta);

    row.set_child(Some(&body));
    row
}

fn hint_row(text: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_margin_top(16);
    label.set_margin_bottom(16);
    label.set_margin_start(4);
    label.set_margin_end(4);
    row.set_child(Some(&label));
    row
}

fn refresh_detail(page: &Page, paper: &StoredPaper) {
    clear_detail(page);
    let has_doi = doi_of(paper).is_some();
    match page.state.client.fulltext_get(&page.project_id, &paper.id) {
        Ok(result) => match result.record {
            None => append_state_heading(page, "还没有抓取过", "chip-outline"),
            Some(record) => append_record(page, &record),
        },
        Err(error) => page.detail.append(&detail_error(&format!(
            "全文记录读取失败：{}",
            error.user_message()
        ))),
    }
    if !has_doi {
        page.detail
            .append(&detail_hint("没有 DOI，请手动下载后登记"));
    }
    page.download.set_sensitive(has_doi && !page.busy.get());
    page.import.set_sensitive(!page.busy.get());
    refresh_attempts(page, paper);
}

fn append_record(page: &Page, record: &FullTextRecord) {
    append_state_heading(page, state_label(&record.state), state_class(&record.state));
    page.detail.append(&detail_stat(&format!(
        "页数 {} · 字符 {} · 尝试 {} 次",
        record.pages, record.chars, record.attempts
    )));
    page.detail.append(&detail_stat(&format!(
        "SHA-256 {}",
        short_sha(&record.sha256)
    )));
    if let Some(fetched_at) = record
        .fetched_at
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        page.detail.append(&detail_stat(&format!(
            "抓取于 {}",
            format::timestamp_label(fetched_at)
        )));
    }
    let code = record.error_code.trim();
    let message = record.error_message.trim();
    if !code.is_empty() || !message.is_empty() {
        let text = match (code.is_empty(), message.is_empty()) {
            (false, false) => format!("{code}：{message}"),
            (false, true) => code.to_string(),
            (true, false) => message.to_string(),
            (true, true) => String::new(),
        };
        if !text.is_empty() {
            page.detail.append(&detail_error(&text));
        }
    }
}

fn append_state_heading(page: &Page, text: &str, class: &str) {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some("状态"));
    label.add_css_class("card-title");
    label.set_xalign(0.0);
    let chip = gtk::Label::new(Some(text));
    chip.add_css_class("chip");
    chip.add_css_class(class);
    head.append(&label);
    head.append(&chip);
    page.detail.append(&head);
}

fn detail_stat(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

fn detail_hint(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

fn detail_error(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("library-status-error");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

fn refresh_attempts(page: &Page, paper: &StoredPaper) {
    clear_list(&page.attempts);
    match page
        .state
        .client
        .fulltext_attempts(&page.project_id, &paper.id, ATTEMPT_LIMIT)
    {
        Ok(result) => {
            if result.attempts.is_empty() {
                page.attempts.append(&hint_row("还没有尝试记录。"));
                return;
            }
            for attempt in &result.attempts {
                page.attempts.append(&attempt_row(attempt));
            }
        }
        Err(error) => page.attempts.append(&hint_row(&format!(
            "尝试记录读取失败：{}",
            error.user_message()
        ))),
    }
}

fn attempt_row(attempt: &FullTextAttempt) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    body.set_margin_start(4);
    body.set_margin_end(4);

    let mut parts = vec![format!("第 {} 次", attempt.attempt), attempt.outcome.clone()];
    if let Some(status) = attempt.http_status {
        parts.push(format!("HTTP {status}"));
    }
    if !attempt.error_code.trim().is_empty() {
        parts.push(attempt.error_code.trim().to_string());
    }
    parts.push(format::timestamp_label(&attempt.created_at));
    let meta = gtk::Label::new(Some(&parts.join(" · ")));
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    body.append(&meta);

    if !attempt.note.trim().is_empty() {
        let note = gtk::Label::new(Some(attempt.note.trim()));
        note.add_css_class("faint");
        note.set_xalign(0.0);
        note.set_wrap(true);
        body.append(&note);
    }

    row.set_child(Some(&body));
    row
}

fn clear_detail(page: &Page) {
    clear_box(&page.detail);
    clear_list(&page.attempts);
    page.download.set_sensitive(false);
    page.import.set_sensitive(false);
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn clear_list(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

fn lock_buttons(page: &Page) {
    page.download.set_sensitive(false);
    page.import.set_sensitive(false);
}

fn set_status(label: &gtk::Label, text: &str, error: bool) {
    label.set_text(text);
    label.remove_css_class("library-status-error");
    label.remove_css_class("library-status-warning");
    if error {
        label.add_css_class("library-status-error");
    }
}

fn state_label(state: &str) -> &'static str {
    match state {
        "queued" => "排队中",
        "fetching" => "抓取中",
        "parsed" => "已入库",
        "needs_manual" => "需人工",
        "failed" => "失败",
        "cancelled" => "已取消",
        "" => "未抓取",
        _ => "未知",
    }
}

fn state_class(state: &str) -> &'static str {
    match state {
        "queued" | "fetching" => "stage-literature",
        "parsed" => "chip-live",
        "failed" => "stage-writing",
        "needs_manual" | "cancelled" => "chip-outline",
        _ => "chip-outline",
    }
}

fn resolve_min_chars(declared: u32) -> u32 {
    if declared == 0 {
        MIN_TEXT_CHARS
    } else {
        declared.max(MIN_TEXT_CHARS)
    }
}

fn short_sha(sha256: &str) -> String {
    let trimmed = sha256.trim();
    if trimmed.is_empty() {
        "—".to_string()
    } else {
        trimmed.chars().take(8).collect()
    }
}

fn doi_of(paper: &StoredPaper) -> Option<String> {
    paper
        .doi
        .as_deref()
        .map(str::trim)
        .filter(|doi| !doi.is_empty())
        .map(str::to_string)
}

fn arxiv_id(doi: &str) -> Option<String> {
    let trimmed = doi.trim();
    let prefix = "10.48550/arxiv.";
    if trimmed.len() <= prefix.len() {
        return None;
    }
    let (head, tail) = trimmed.split_at(prefix.len());
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let id = tail.trim();
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

fn direct_pdf_url(source: &str, doi: &str) -> Option<String> {
    if !source.eq_ignore_ascii_case("arxiv") {
        return None;
    }
    arxiv_id(doi).map(|id| format!("https://arxiv.org/pdf/{id}"))
}

fn encode_doi(doi: &str) -> String {
    let mut encoded = String::with_capacity(doi.len());
    for ch in doi.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '"' => encoded.push_str("%22"),
            '&' => encoded.push_str("%26"),
            '#' => encoded.push_str("%23"),
            '?' => encoded.push_str("%3F"),
            '+' => encoded.push_str("%2B"),
            ' ' => encoded.push_str("%20"),
            other => encoded.push(other),
        }
    }
    encoded
}

fn europepmc_search_url(doi: &str) -> String {
    format!(
        "https://www.ebi.ac.uk/europepmc/webservices/rest/search?query=DOI:%22{}%22&format=json&resultType=core",
        encode_doi(doi.trim())
    )
}

fn pdf_url_from_epmc(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let results = value.get("resultList")?.get("result")?.as_array()?;
    let first = results.first()?;
    let urls = first
        .get("fullTextUrlList")?
        .get("fullTextUrl")?
        .as_array()?;
    for entry in urls {
        if !json_text_contains(entry.get("documentStyle"), "pdf") {
            continue;
        }
        let availability = entry
            .get("availability")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        if !(availability.contains("open") || availability.contains("free")) {
            continue;
        }
        if let Some(url) = entry.get("url").and_then(serde_json::Value::as_str) {
            let url = url.trim();
            if !url.is_empty() {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn json_text_contains(value: Option<&serde_json::Value>, needle: &str) -> bool {
    match value {
        Some(serde_json::Value::String(text)) => text.to_lowercase().contains(needle),
        Some(serde_json::Value::Array(items)) => items.iter().any(|item| {
            item.as_str()
                .map(|text| text.to_lowercase().contains(needle))
                .unwrap_or(false)
        }),
        _ => false,
    }
}

fn looks_like_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut encoded, "{byte:02x}");
    }
    encoded
}

fn text_fits(text: &str, min_chars: u32) -> bool {
    let chars = text.chars().count();
    chars >= min_chars as usize && chars <= MAX_TEXT_CHARS
}

struct LookupFailure {
    code: &'static str,
    message: String,
    status: Option<i64>,
}

enum LookupOutcome {
    Found(String),
    Missing,
    Failed(LookupFailure),
}

struct FetchReport {
    state: &'static str,
    error_code: &'static str,
    error_message: String,
    sha256: String,
    bytes: i64,
    pages: i64,
    text: String,
    http_status: Option<i64>,
    notice: String,
    failed: bool,
}

impl FetchReport {
    fn failed(code: &'static str, message: String, http_status: Option<i64>) -> Self {
        Self {
            state: "failed",
            error_code: code,
            notice: format!("处理失败：{message}"),
            error_message: message,
            sha256: String::new(),
            bytes: 0,
            pages: 0,
            text: String::new(),
            http_status,
            failed: true,
        }
    }

    fn needs_manual(code: &'static str, message: &str, notice: &str) -> Self {
        Self {
            state: "needs_manual",
            error_code: code,
            error_message: message.to_string(),
            notice: notice.to_string(),
            sha256: String::new(),
            bytes: 0,
            pages: 0,
            text: String::new(),
            http_status: None,
            failed: false,
        }
    }
}

fn post_to_main<T: Send + 'static>(sender: mpsc::Sender<T>, value: T) {
    // invoke 的闭包必须是 Send，不能持有 GTK 控件或 Rc<AppState>；这里只把
    // 结果交回主上下文，控件更新由主线程上的 timeout 轮询完成。
    glib::MainContext::default().invoke(move || {
        let _ = sender.send(value);
    });
}

fn start_download(page: &Page, paper: &StoredPaper) {
    let Some(doi) = doi_of(paper) else {
        set_status(&page.status, "没有 DOI，请手动下载后登记", true);
        return;
    };
    if let Some(url) = direct_pdf_url(&paper.source, &doi) {
        begin_download(page, paper, url);
        return;
    }

    let search_url = europepmc_search_url(&doi);
    page.busy.set(true);
    lock_buttons(page);
    set_status(&page.status, "正在查询 Europe PMC 的开放获取链接…", false);
    let (sender, receiver) = mpsc::channel::<LookupOutcome>();
    std::thread::spawn(move || {
        post_to_main(sender, lookup_pdf_url(&doi));
    });
    glib::timeout_add_local(Duration::from_millis(POLL_MILLIS), {
        let page = page.clone();
        let paper = paper.clone();
        move || match receiver.try_recv() {
            Ok(LookupOutcome::Found(url)) => {
                begin_download(&page, &paper, url);
                glib::ControlFlow::Break
            }
            Ok(LookupOutcome::Missing) => {
                let report = FetchReport::needs_manual(
                    "no_open_access",
                    "Europe PMC 没有返回开放获取的 PDF 链接。",
                    "没有找到开放获取 PDF，已标记为需人工。",
                );
                begin_then_settle(&page, &paper, "oa_lookup", &search_url, report);
                glib::ControlFlow::Break
            }
            Ok(LookupOutcome::Failed(error)) => {
                let report = FetchReport::failed(error.code, error.message, error.status);
                begin_then_settle(&page, &paper, "oa_lookup", &search_url, report);
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                let report = FetchReport::failed("worker_error", "查询线程意外结束。".to_string(), None);
                begin_then_settle(&page, &paper, "oa_lookup", &search_url, report);
                glib::ControlFlow::Break
            }
        }
    });
}

fn lookup_pdf_url(doi: &str) -> LookupOutcome {
    let url = europepmc_search_url(doi);
    match http_get(&url, "application/json") {
        Ok((bytes, _status)) => {
            let body = String::from_utf8_lossy(&bytes);
            match pdf_url_from_epmc(&body) {
                Some(found) => LookupOutcome::Found(found),
                None => LookupOutcome::Missing,
            }
        }
        Err(error) => LookupOutcome::Failed(error),
    }
}

fn begin_download(page: &Page, paper: &StoredPaper, url: String) {
    page.busy.set(true);
    lock_buttons(page);
    set_status(&page.status, "正在下载 PDF…", false);
    match page.state.client.fulltext_begin(FullTextBeginInput {
        project_id: &page.project_id,
        paper_id: &paper.id,
        acquisition: "oa_lookup",
        source: &paper.source,
        url: &url,
    }) {
        Ok(_) => {
            let data_dir = page.state.data_dir.clone();
            let project_id = page.project_id.clone();
            let paper_id = paper.id.clone();
            let min_chars = page.min_chars.get();
            let download_url = url.clone();
            let (sender, receiver) = mpsc::channel::<FetchReport>();
            std::thread::spawn(move || {
                let report =
                    download_report(&download_url, &data_dir, &project_id, &paper_id, min_chars);
                post_to_main(sender, report);
            });
            poll_report(page, paper, "oa_lookup", url, receiver);
        }
        Err(error) => {
            page.busy.set(false);
            set_status(
                &page.status,
                &format!("无法开始抓取：{}", error.user_message()),
                true,
            );
            refresh_detail(page, paper);
        }
    }
}

fn begin_then_settle(
    page: &Page,
    paper: &StoredPaper,
    acquisition: &'static str,
    url: &str,
    report: FetchReport,
) {
    page.busy.set(true);
    lock_buttons(page);
    match page.state.client.fulltext_begin(FullTextBeginInput {
        project_id: &page.project_id,
        paper_id: &paper.id,
        acquisition,
        source: &paper.source,
        url,
    }) {
        Ok(_) => settle_report(page, paper, acquisition, url, report),
        Err(error) => {
            page.busy.set(false);
            set_status(
                &page.status,
                &format!("无法写入抓取记录：{}", error.user_message()),
                true,
            );
            refresh_detail(page, paper);
        }
    }
}

fn poll_report(
    page: &Page,
    paper: &StoredPaper,
    acquisition: &'static str,
    url: String,
    receiver: mpsc::Receiver<FetchReport>,
) {
    glib::timeout_add_local(Duration::from_millis(POLL_MILLIS), {
        let page = page.clone();
        let paper = paper.clone();
        move || match receiver.try_recv() {
            Ok(report) => {
                settle_report(&page, &paper, acquisition, &url, report);
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                let report = FetchReport::failed("worker_error", "下载线程意外结束。".to_string(), None);
                settle_report(&page, &paper, acquisition, &url, report);
                glib::ControlFlow::Break
            }
        }
    });
}

fn settle_report(page: &Page, paper: &StoredPaper, acquisition: &str, url: &str, report: FetchReport) {
    let result = page
        .state
        .client
        .fulltext_finish(FullTextFinishInput {
            project_id: &page.project_id,
            paper_id: &paper.id,
            state: report.state,
            acquisition,
            source: &paper.source,
            url,
            sha256: &report.sha256,
            bytes: report.bytes,
            pages: report.pages,
            text: &report.text,
            error_code: report.error_code,
            error_message: &report.error_message,
            http_status: report.http_status,
        });
    page.busy.set(false);
    match result {
        Ok(_) => set_status(&page.status, &report.notice, report.failed),
        Err(error) => set_status(
            &page.status,
            &format!("{}（账本写入失败：{}）", report.notice, error.user_message()),
            true,
        ),
    }
    refresh_all(page);
}

fn present_import_chooser(page: &Page, paper: &StoredPaper) {
    if page.busy.get() {
        return;
    }
    let dialog = gtk::FileDialog::builder()
        .title("登记本地 PDF")
        .accept_label("登记")
        .modal(true)
        .build();
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("PDF 文档（*.pdf）"));
    filter.add_mime_type("application/pdf");
    filter.add_pattern("*.pdf");
    filter.add_pattern("*.PDF");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));
    let parent = page.status.root().and_downcast::<gtk::Window>();
    let page = page.clone();
    let paper = paper.clone();
    dialog.open(parent.as_ref(), None::<&gtk::gio::Cancellable>, move |result| {
        let file = match result {
            Ok(file) => file,
            Err(error) => {
                if !chooser_cancelled(&error) {
                    set_status(&page.status, &format!("没有选择 PDF：{error}"), true);
                }
                return;
            }
        };
        let Some(path) = file.path() else {
            set_status(&page.status, "选中的文件没有本地路径。", true);
            return;
        };
        begin_import(&page, &paper, path);
    });
}

fn chooser_cancelled(error: &glib::Error) -> bool {
    error.matches(gtk::gio::IOErrorEnum::Cancelled) || error.to_string().contains("Dismissed")
}

fn begin_import(page: &Page, paper: &StoredPaper, path: PathBuf) {
    if !path.is_file() {
        set_status(&page.status, "选中的文件不存在。", true);
        return;
    }
    let url = path.display().to_string();
    page.busy.set(true);
    lock_buttons(page);
    set_status(&page.status, "正在解析本地 PDF…", false);
    match page.state.client.fulltext_begin(FullTextBeginInput {
        project_id: &page.project_id,
        paper_id: &paper.id,
        acquisition: "manual",
        source: &paper.source,
        url: &url,
    }) {
        Ok(_) => {
            let data_dir = page.state.data_dir.clone();
            let project_id = page.project_id.clone();
            let paper_id = paper.id.clone();
            let min_chars = page.min_chars.get();
            let (sender, receiver) = mpsc::channel::<FetchReport>();
            std::thread::spawn(move || {
                let report = local_report(&path, &data_dir, &project_id, &paper_id, min_chars);
                post_to_main(sender, report);
            });
            poll_report(page, paper, "manual", url, receiver);
        }
        Err(error) => {
            page.busy.set(false);
            set_status(
                &page.status,
                &format!("无法写入登记记录：{}", error.user_message()),
                true,
            );
            refresh_detail(page, paper);
        }
    }
}

fn download_report(
    url: &str,
    data_dir: &str,
    project_id: &str,
    paper_id: &str,
    min_chars: u32,
) -> FetchReport {
    let (bytes, http_status) = match http_get(url, "application/pdf") {
        Ok(pair) => pair,
        Err(error) => return FetchReport::failed(error.code, error.message, error.status),
    };
    let mut report = analyze_pdf(&bytes, min_chars, data_dir, project_id, paper_id);
    if report.http_status.is_none() {
        report.http_status = http_status;
    }
    report
}

fn local_report(
    path: &Path,
    data_dir: &str,
    project_id: &str,
    paper_id: &str,
    min_chars: u32,
) -> FetchReport {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return FetchReport::failed("read_error", format!("读取文件失败：{error}"), None)
        }
    };
    analyze_pdf(&bytes, min_chars, data_dir, project_id, paper_id)
}

fn analyze_pdf(
    bytes: &[u8],
    min_chars: u32,
    data_dir: &str,
    project_id: &str,
    paper_id: &str,
) -> FetchReport {
    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return FetchReport::failed(
            "too_large",
            format!("文件 {} 字节，超过 40 MB 上限。", bytes.len()),
            None,
        );
    }
    if !looks_like_pdf(bytes) {
        return FetchReport::needs_manual(
            "not_pdf",
            "文件内容不是 PDF（缺少 %PDF- 开头）。",
            "文件不是有效的 PDF，已标记为需人工。",
        );
    }
    let temp = temp_pdf_path();
    let report = analyze_pdf_file(bytes, &temp, min_chars, data_dir, project_id, paper_id);
    let _ = fs::remove_file(&temp);
    report
}

fn analyze_pdf_file(
    bytes: &[u8],
    temp: &Path,
    min_chars: u32,
    data_dir: &str,
    project_id: &str,
    paper_id: &str,
) -> FetchReport {
    if let Err(error) = fs::write(temp, bytes) {
        return FetchReport::failed(
            "write_error",
            format!("写临时文件失败：{error}"),
            None,
        );
    }
    let pages = match pdf_pages(temp) {
        Ok(pages) => pages,
        Err(message) => return FetchReport::failed("pdfinfo_failed", message, None),
    };
    let text = match pdf_text(temp) {
        Ok(text) => text,
        Err(message) => return FetchReport::failed("pdftotext_failed", message, None),
    };
    let sha256 = sha256_hex(bytes);
    let byte_count = bytes.len() as i64;
    let archive = archive_path(data_dir, project_id, paper_id);
    if let Err(error) = archive_pdf(bytes, &archive) {
        return FetchReport::failed("archive_error", format!("归档失败：{error}"), None);
    }

    let chars = text.chars().count();
    if chars > MAX_TEXT_CHARS {
        return FetchReport {
            state: "failed",
            error_code: "text_too_large",
            error_message: format!("正文 {chars} 字符，超过 {MAX_TEXT_CHARS} 字符上限。"),
            notice: format!("正文过长（{chars} 字符），已记为失败。"),
            sha256,
            bytes: byte_count,
            pages: pages as i64,
            text: String::new(),
            http_status: None,
            failed: true,
        };
    }
    if !text_fits(&text, min_chars) {
        return FetchReport {
            state: "failed",
            error_code: "empty_text",
            error_message: format!("正文只有 {chars} 字符，低于 {min_chars} 字符下限。"),
            notice: format!("正文不足（{chars} 字符），已记为失败。"),
            sha256,
            bytes: byte_count,
            pages: pages as i64,
            text,
            http_status: None,
            failed: true,
        };
    }
    FetchReport {
        state: "parsed",
        error_code: "",
        error_message: String::new(),
        notice: format!("已入库：{pages} 页 · {chars} 字符。"),
        sha256,
        bytes: byte_count,
        pages: pages as i64,
        text,
        http_status: None,
        failed: false,
    }
}

fn pdf_pages(path: &Path) -> Result<u32, String> {
    let output = Command::new("pdfinfo").arg(path).output().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            super::pdf_reader::missing_tool_message("pdfinfo")
        } else {
            format!("启动 pdfinfo 失败：{error}")
        }
    })?;
    if !output.status.success() {
        return Err(format!(
            "pdfinfo 解析失败：{}",
            one_line(&String::from_utf8_lossy(&output.stderr), 300)
        ));
    }
    super::pdf_reader::parse_pdfinfo_pages(&String::from_utf8_lossy(&output.stdout))
        .filter(|pages| *pages > 0)
        .ok_or_else(|| "pdfinfo 没有给出有效页数。".to_string())
}

fn pdf_text(path: &Path) -> Result<String, String> {
    let output = Command::new("pdftotext").arg(path).arg("-").output().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            super::pdf_reader::missing_tool_message("pdftotext")
        } else {
            format!("启动 pdftotext 失败：{error}")
        }
    })?;
    if !output.status.success() {
        return Err(format!(
            "pdftotext 解析失败：{}",
            one_line(&String::from_utf8_lossy(&output.stderr), 300)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn archive_path(data_dir: &str, project_id: &str, paper_id: &str) -> PathBuf {
    Path::new(data_dir)
        .join("fulltext")
        .join(project_id)
        .join(format!("{paper_id}.pdf"))
}

fn archive_pdf(bytes: &[u8], path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

fn temp_pdf_path() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sciark-ft-{}-{stamp}.pdf", std::process::id()))
}

fn http_get(url: &str, accept: &str) -> Result<(Vec<u8>, Option<i64>), LookupFailure> {
    let message = soup::Message::new("GET", url).map_err(|error| LookupFailure {
        code: "network_error",
        message: format!("无法构造请求：{error}"),
        status: None,
    })?;
    if let Some(headers) = message.request_headers() {
        let _ = headers.append("Accept", accept);
        let _ = headers.append("User-Agent", "SciArk-GTK/0.17");
    }
    let session = soup::Session::new();
    session.set_timeout(HTTP_TIMEOUT_SECONDS);
    let bytes = session
        .send_and_read(&message, None::<&gio::Cancellable>)
        .map_err(|error| LookupFailure {
            code: "network_error",
            message: format!("网络请求失败：{}", one_line(&error.to_string(), 300)),
            status: None,
        })?;
    let status = message.status_code() as i64;
    if !(200..300).contains(&status) {
        return Err(LookupFailure {
            code: "http_error",
            message: format!("HTTP {status}"),
            status: Some(status),
        });
    }
    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return Err(LookupFailure {
            code: "too_large",
            message: format!("响应 {} 字节，超过 40 MB 上限。", bytes.len()),
            status: Some(status),
        });
    }
    Ok((bytes.as_ref().to_vec(), Some(status)))
}

fn one_line(text: &str, limit: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= limit {
        return collapsed;
    }
    let mut clipped: String = collapsed.chars().take(limit).collect();
    clipped.push('…');
    clipped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fulltext_state_labels_cover_the_contract() {
        assert_eq!(state_label("queued"), "排队中");
        assert_eq!(state_label("fetching"), "抓取中");
        assert_eq!(state_label("parsed"), "已入库");
        assert_eq!(state_label("needs_manual"), "需人工");
        assert_eq!(state_label("failed"), "失败");
        assert_eq!(state_label("cancelled"), "已取消");
        assert_eq!(state_label(""), "未抓取");
        assert_eq!(state_label("other"), "未知");
    }

    #[test]
    fn sha256_is_lowercase_hex_and_short_form_keeps_eight() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(short_sha("ba7816bf8f01cfea"), "ba7816bf");
        assert_eq!(short_sha("abc"), "abc");
        assert_eq!(short_sha(""), "—");
        assert_eq!(short_sha("  "), "—");
    }

    #[test]
    fn arxiv_dois_resolve_to_pdf_urls() {
        assert_eq!(
            arxiv_id("10.48550/arXiv.2401.12345").as_deref(),
            Some("2401.12345")
        );
        assert_eq!(
            arxiv_id("10.48550/arxiv.2401.12345v2").as_deref(),
            Some("2401.12345v2")
        );
        assert_eq!(arxiv_id("10.1000/xyz"), None);
        assert_eq!(arxiv_id(""), None);
        assert_eq!(
            direct_pdf_url("arxiv", "10.48550/arXiv.2401.12345").as_deref(),
            Some("https://arxiv.org/pdf/2401.12345")
        );
        assert_eq!(
            direct_pdf_url("arXiv", "10.48550/arXiv.2401.12345").as_deref(),
            Some("https://arxiv.org/pdf/2401.12345")
        );
        assert_eq!(
            direct_pdf_url("crossref", "10.48550/arXiv.2401.12345"),
            None
        );
    }

    #[test]
    fn europepmc_picks_the_first_open_pdf_url() {
        let payload = r#"{
            "resultList": {
                "result": [{
                    "fullTextUrlList": {
                        "fullTextUrl": [
                            {"availability": "Subscription", "documentStyle": "pdf", "url": "https://example.org/sub.pdf"},
                            {"availability": "Open access", "documentStyle": "html", "url": "https://example.org/article"},
                            {"availability": "Free", "documentStyle": "pdf", "url": "https://example.org/free.pdf"},
                            {"availability": "Open access", "documentStyle": "pdf", "url": "https://example.org/open.pdf"}
                        ]
                    }
                }]
            }
        }"#;
        assert_eq!(
            pdf_url_from_epmc(payload).as_deref(),
            Some("https://example.org/free.pdf")
        );
        assert_eq!(
            pdf_url_from_epmc(r#"{"resultList":{"result":[]}}"#),
            None
        );
        assert_eq!(pdf_url_from_epmc("not json"), None);
        assert_eq!(
            pdf_url_from_epmc(
                r#"{"resultList":{"result":[{"fullTextUrlList":{"fullTextUrl":[{"availability":"Open access","documentStyle":["pdf"],"url":"https://example.org/array-style.pdf"}]}}]}}"#
            )
            .as_deref(),
            Some("https://example.org/array-style.pdf")
        );
    }

    #[test]
    fn pdf_header_and_text_bounds_gate_parsing() {
        assert!(looks_like_pdf(b"%PDF-1.7\n"));
        assert!(!looks_like_pdf(b"%PD"));
        assert!(!looks_like_pdf(b"<html>"));
        assert_eq!(resolve_min_chars(0), 200);
        assert_eq!(resolve_min_chars(200), 200);
        assert_eq!(resolve_min_chars(500), 500);
        assert!(!text_fits(&"x".repeat(199), 200));
        assert!(text_fits(&"x".repeat(200), 200));
        assert!(text_fits(&"x".repeat(MAX_TEXT_CHARS), 200));
        assert!(!text_fits(&"x".repeat(MAX_TEXT_CHARS + 1), 200));
    }

    #[test]
    fn europepmc_query_url_encodes_doi_delimiters() {
        assert_eq!(
            europepmc_search_url("10.1000/a&b"),
            "https://www.ebi.ac.uk/europepmc/webservices/rest/search?query=DOI:%2210.1000/a%26b%22&format=json&resultType=core"
        );
    }
}
