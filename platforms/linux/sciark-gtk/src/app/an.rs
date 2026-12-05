//! 结构化分析页（M8）。
//!
//! 左栏是课题文献与是否已有分析，右栏是单篇的规则分析卡。底部是
//! `analysis.coverage` 的主题覆盖表、缺口与覆盖率声明。页面只读：
//! 生成动作只有「运行规则分析」一个，其余数据都由 core 重新读取。

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use gtk::prelude::*;

use super::AppState;
use crate::backend::{
    AnalysisPaperInput, CoverageGap, CoverageReport, CoverageRow, ProjectSummary, StoredAnalysis,
    StoredPaper,
};
use crate::format;

const PAPER_LIMIT: u32 = 200;
const ANALYSIS_LIMIT: u32 = 100;

#[derive(Clone)]
struct Page {
    state: Rc<AppState>,
    project_id: String,
    counts: gtk::Label,
    list: gtk::ListBox,
    detail: gtk::Box,
    status: gtk::Label,
    coverage_summary: gtk::Label,
    coverage_rows: gtk::ListBox,
    coverage_gaps: gtk::ListBox,
    coverage_markdown: gtk::TextView,
    papers: Rc<RefCell<Vec<StoredPaper>>>,
    selected_id: Rc<RefCell<Option<String>>>,
    busy: Rc<Cell<bool>>,
}

/// 页面入口。顶部计数，中间两栏，底部主题覆盖。
pub fn build(state: &Rc<AppState>, project: &ProjectSummary, parent: &gtk::Box) {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let counts = gtk::Label::new(Some("正在读取结构化分析…"));
    counts.add_css_class("muted");
    counts.set_xalign(0.0);
    counts.set_hexpand(true);
    counts.set_wrap(true);
    counts.set_widget_name("an-counts");
    let refresh_button = gtk::Button::with_label("刷新");
    refresh_button.add_css_class("quiet");
    refresh_button.set_widget_name("an-refresh");
    head.append(&counts);
    head.append(&refresh_button);
    parent.append(&head);

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 18);

    let left = gtk::Box::new(gtk::Orientation::Vertical, 12);
    left.set_width_request(310);
    left.set_hexpand(false);
    let left_title = gtk::Label::new(Some("课题文献"));
    left_title.add_css_class("card-title");
    left_title.set_xalign(0.0);
    let left_hint = gtk::Label::new(Some("papers.list 前 200 篇；行尾标记是否已有结构化分析。"));
    left_hint.add_css_class("muted");
    left_hint.set_xalign(0.0);
    left_hint.set_wrap(true);
    left_hint.set_max_width_chars(32);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("sidebar-list");
    list.set_widget_name("an-paper-list");
    let left_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(360)
        .child(&list)
        .build();
    left.append(&left_title);
    left.append(&left_hint);
    left.append(&left_scroll);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 12);
    right.set_hexpand(false);
    right.set_halign(gtk::Align::Start);
    right.set_width_request(430);
    let right_title = gtk::Label::new(Some("结构化分析"));
    right_title.add_css_class("card-title");
    right_title.set_xalign(0.0);
    let detail = gtk::Box::new(gtk::Orientation::Vertical, 12);
    detail.set_widget_name("an-detail");
    let status = gtk::Label::new(None);
    status.add_css_class("muted");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_widget_name("an-status");
    let boundary = gtk::Label::new(Some("分析由规则引擎从题录与摘要生成；不代表对全文结论的判定。"));
    boundary.add_css_class("muted");
    boundary.set_xalign(0.0);
    boundary.set_wrap(true);
    boundary.set_widget_name("an-boundary");
    right.append(&right_title);
    right.append(&boundary);
    right.append(&detail);
    right.append(&status);

    columns.append(&left);
    columns.append(&right);
    parent.append(&columns);

    let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    separator.set_margin_top(8);
    separator.set_margin_bottom(4);
    parent.append(&separator);

    let coverage_head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let coverage_title = gtk::Label::new(Some("主题覆盖"));
    coverage_title.add_css_class("card-title");
    coverage_title.set_xalign(0.0);
    let coverage_summary = gtk::Label::new(Some("正在读取覆盖报告…"));
    coverage_summary.add_css_class("muted");
    coverage_summary.set_xalign(0.0);
    coverage_summary.set_hexpand(true);
    coverage_summary.set_wrap(true);
    coverage_summary.set_widget_name("an-coverage-summary");
    coverage_head.append(&coverage_title);
    coverage_head.append(&coverage_summary);
    parent.append(&coverage_head);

    let coverage_rows = gtk::ListBox::new();
    coverage_rows.set_selection_mode(gtk::SelectionMode::None);
    coverage_rows.set_widget_name("an-coverage-rows");
    parent.append(&coverage_rows);

    let gaps_title = gtk::Label::new(Some("覆盖缺口"));
    gaps_title.add_css_class("card-title");
    gaps_title.set_xalign(0.0);
    parent.append(&gaps_title);
    let coverage_gaps = gtk::ListBox::new();
    coverage_gaps.set_selection_mode(gtk::SelectionMode::None);
    coverage_gaps.set_widget_name("an-coverage-gaps");
    parent.append(&coverage_gaps);

    let markdown_title = gtk::Label::new(Some("覆盖率声明（只读）"));
    markdown_title.add_css_class("card-title");
    markdown_title.set_xalign(0.0);
    parent.append(&markdown_title);
    let coverage_markdown = gtk::TextView::new();
    coverage_markdown.set_editable(false);
    coverage_markdown.set_cursor_visible(false);
    coverage_markdown.set_wrap_mode(gtk::WrapMode::WordChar);
    coverage_markdown.set_widget_name("an-coverage-markdown");
    let markdown_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_height(180)
        .max_content_height(340)
        .propagate_natural_height(true)
        .child(&coverage_markdown)
        .build();
    parent.append(&markdown_scroll);

    let page = Page {
        state: state.clone(),
        project_id: project.id.clone(),
        counts: counts.clone(),
        list: list.clone(),
        detail: detail.clone(),
        status: status.clone(),
        coverage_summary: coverage_summary.clone(),
        coverage_rows: coverage_rows.clone(),
        coverage_gaps: coverage_gaps.clone(),
        coverage_markdown: coverage_markdown.clone(),
        papers: Rc::new(RefCell::new(Vec::new())),
        selected_id: Rc::new(RefCell::new(None)),
        busy: Rc::new(Cell::new(false)),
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

    refresh_all(&page);

}

fn refresh_all(page: &Page) {
    let coverage = match page.state.client.analysis_coverage(&page.project_id) {
        Ok(report) => Some(report),
        Err(error) => {
            set_status(
                &page.status,
                &format!("覆盖报告读取失败：{}", error.user_message()),
                true,
            );
            None
        }
    };

    let analyzed = match page
        .state
        .client
        .analysis_list(&page.project_id, Some(ANALYSIS_LIMIT))
    {
        Ok(result) => Some(
            result
                .records
                .iter()
                .map(|record| record.paper_id.clone())
                .collect::<HashSet<_>>(),
        ),
        Err(error) => {
            set_status(
                &page.status,
                &format!("分析记录读取失败：{}", error.user_message()),
                true,
            );
            None
        }
    };

    render_coverage(page, coverage.as_ref());

    let previous = page.selected_id.borrow().clone();
    clear_list(&page.list);
    page.papers.borrow_mut().clear();

    match page
        .state
        .client
        .list_papers(&page.project_id, PAPER_LIMIT, 0)
    {
        Ok(result) => {
            let paper_count = result.papers.len() as i64;
            let analyzed_count = analyzed.as_ref().map(|set| set.len() as i64);
            let line = match coverage.as_ref() {
                Some(report) => counts_line(
                    report.total_papers,
                    report.analyzed,
                    report.missing_analysis,
                ),
                None => {
                    let done = analyzed_count.unwrap_or(0);
                    counts_line(paper_count, done, paper_count - done)
                }
            };
            page.counts.set_text(&line);

            if result.papers.is_empty() {
                page.list
                    .append(&hint_row("课题还没有入库文献，先去文献雷达收入。"));
                clear_detail(page);
                page.selected_id.borrow_mut().take();
                page.detail
                    .append(&detail_hint("选择左侧文献查看结构化分析。"));
                return;
            }
            {
                let mut papers = page.papers.borrow_mut();
                for paper in &result.papers {
                    papers.push(paper.clone());
                    let status = analyzed.as_ref().map(|set| set.contains(&paper.id));
                    page.list.append(&paper_row(paper, status));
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
            } else {
                refresh_detail(page, &page.papers.borrow()[0].clone());
            }
        }
        Err(error) => {
            page.counts
                .set_text(&format!("文献读取失败：{}", error.user_message()));
            clear_detail(page);
            page.selected_id.borrow_mut().take();
            page.list
                .append(&hint_row(&format!("文献读取失败：{}", error.user_message())));
            page.detail
                .append(&detail_hint(&format!("文献读取失败：{}", error.user_message())));
        }
    }
}

fn counts_line(total: i64, analyzed: i64, missing: i64) -> String {
    format!(
        "{total} 篇文献 · {analyzed} 篇已分析 · 未分析 {}",
        missing.max(0)
    )
}

fn paper_row(paper: &StoredPaper, analyzed: Option<bool>) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    body.set_margin_start(4);
    body.set_margin_end(4);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 3);
    text.set_hexpand(true);
    let title_text = if paper.title.trim().is_empty() {
        "无标题文献".to_string()
    } else {
        paper.title.clone()
    };
    let title = gtk::Label::new(Some(&title_text));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(28);
    title.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
    text.append(&title);

    let mut parts = vec![super::literature::source_name(&paper.source).to_string()];
    parts.push(
        paper
            .year
            .map(|year| year.to_string())
            .unwrap_or_else(|| "年份未知".to_string()),
    );
    let meta = gtk::Label::new(Some(&parts.join(" · ")));
    meta.add_css_class("faint");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    text.append(&meta);

    let chip = gtk::Label::new(Some(match analyzed {
        Some(true) => "已分析",
        Some(false) => "未分析",
        None => "状态未知",
    }));
    chip.add_css_class("chip");
    chip.add_css_class(match analyzed {
        Some(true) => "chip-live",
        _ => "chip-outline",
    });
    chip.set_valign(gtk::Align::Center);
    body.append(&text);
    body.append(&chip);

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
    label.set_margin_top(12);
    label.set_margin_bottom(12);
    label.set_margin_start(4);
    label.set_margin_end(4);
    row.set_child(Some(&label));
    row
}

fn refresh_detail(page: &Page, paper: &StoredPaper) {
    clear_detail(page);
    match page.state.client.analysis_get(AnalysisPaperInput {
        project_id: &page.project_id,
        paper_id: &paper.id,
    }) {
        Ok(result) => match result.analysis {
            Some(stored) => append_analysis(page, paper, &stored),
            None => append_empty(page, paper),
        },
        Err(error) => {
            page.detail.append(&detail_error(&format!(
                "分析读取失败：{}",
                error.user_message()
            )));
        }
    }
}

fn append_empty(page: &Page, paper: &StoredPaper) {
    let title = gtk::Label::new(Some(if paper.title.trim().is_empty() {
        "无标题文献"
    } else {
        paper.title.trim()
    }));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(56);
    title.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
    page.detail.append(&title);

    let head = gtk::Label::new(Some("还没有结构化分析"));
    head.add_css_class("workspace-title");
    head.set_xalign(0.0);
    page.detail.append(&head);
    page.detail.append(&detail_hint(
        "规则引擎会从题录与摘要生成研究设计、方向、证据等级、可复现性与标签。",
    ));

    let run = gtk::Button::with_label("运行规则分析");
    run.add_css_class("primary");
    run.set_widget_name("an-run");
    run.set_halign(gtk::Align::Start);
    run.connect_clicked({
        let page = page.clone();
        let paper = paper.clone();
        move |_| run_analysis(&page, &paper)
    });
    page.detail.append(&run);
}

fn append_analysis(page: &Page, paper: &StoredPaper, stored: &StoredAnalysis) {
    let analysis = &stored.analysis;
    let paper_title = if stored.paper_title.trim().is_empty() {
        paper.title.trim()
    } else {
        stored.paper_title.trim()
    };
    let title = gtk::Label::new(Some(if paper_title.is_empty() {
        "无标题文献"
    } else {
        paper_title
    }));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(56);
    title.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
    page.detail.append(&title);

    let chips = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let engine = gtk::Label::new(Some(match analysis.engine.as_str() {
        "rule" => "规则分析",
        "manual" => "手工分析",
        other if other.is_empty() => "来源未知",
        other => other,
    }));
    engine.add_css_class("chip");
    engine.add_css_class("chip-live");
    let confidence = gtk::Label::new(Some(&format!(
        "置信度 {}",
        confidence_percent(analysis.confidence)
    )));
    confidence.add_css_class("chip");
    confidence.add_css_class("chip-outline");
    chips.append(&engine);
    chips.append(&confidence);
    if !stored.updated_at.trim().is_empty() {
        let updated = gtk::Label::new(Some(&format!(
            "更新于 {}",
            format::timestamp_label(&stored.updated_at)
        )));
        updated.add_css_class("faint");
        updated.set_valign(gtk::Align::Center);
        chips.append(&updated);
    }
    page.detail.append(&chips);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(4);
    grid.set_column_spacing(14);
    let mut row = 0i32;
    fact(&grid, &mut row, "研究设计", design_label(&analysis.design));
    fact(&grid, &mut row, "样本", &dash(&analysis.sample));
    fact(&grid, &mut row, "方向", stance_label(&analysis.stance));
    fact(&grid, &mut row, "证据等级", evidence_label(&analysis.evidence));
    fact(
        &grid,
        &mut row,
        "可复现性",
        replicability_label(&analysis.replicability),
    );
    fact(&grid, &mut row, "研究问题", &dash(&analysis.question));
    page.detail.append(&grid);

    if !analysis.labels.is_empty() {
        page.detail.append(&sub_title("标签"));
        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(3);
        flow.set_halign(gtk::Align::Start);
        flow.set_row_spacing(4);
        flow.set_column_spacing(4);
        flow.set_homogeneous(false);
        for label in &analysis.labels {
            let chip = gtk::Label::new(Some(if label.label.trim().is_empty() {
                "未命名"
            } else {
                label.label.trim()
            }));
            chip.add_css_class("chip");
            chip.add_css_class("chip-outline");
            chip.set_tooltip_text(Some(&format!(
                "{} · 置信度 {} · {}",
                axis_label(&label.axis),
                confidence_percent(label.confidence),
                label.source
            )));
            flow.insert(&chip, -1);
        }
        page.detail.append(&flow);
    }

    append_items(page, "方法", &analysis.methods, "未提取到方法句。");
    append_items(page, "发现", &analysis.findings, "未提取到发现句。");
    append_items(page, "局限", &analysis.limitations, "未提取到局限句。");
    append_items(page, "缺失项", &analysis.missing, "没有标记缺失项。");

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let rerun = gtk::Button::with_label("重新运行规则分析");
    rerun.add_css_class("quiet");
    rerun.set_widget_name("an-rerun");
    rerun.connect_clicked({
        let page = page.clone();
        let paper = paper.clone();
        move |_| run_analysis(&page, &paper)
    });
    actions.append(&rerun);
    page.detail.append(&actions);
}

fn fact(grid: &gtk::Grid, row: &mut i32, key: &str, value: &str) {
    let key_label = gtk::Label::new(Some(key));
    key_label.add_css_class("detail-key");
    key_label.set_xalign(0.0);
    key_label.set_valign(gtk::Align::Start);
    let value_label = gtk::Label::new(Some(value));
    value_label.add_css_class("detail-value");
    value_label.set_xalign(0.0);
    value_label.set_wrap(true);
    value_label.set_max_width_chars(40);
    value_label.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
    value_label.set_hexpand(true);
    grid.attach(&key_label, 0, *row, 1, 1);
    grid.attach(&value_label, 1, *row, 1, 1);
    *row += 1;
}

fn append_items(page: &Page, heading: &str, items: &[String], empty: &str) {
    page.detail.append(&sub_title(heading));
    if items.is_empty() {
        page.detail.append(&detail_hint(empty));
        return;
    }
    for item in items {
        let text = item.trim();
        if text.is_empty() {
            continue;
        }
        let label = gtk::Label::new(Some(&format!("• {text}")));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_max_width_chars(52);
        label.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
        page.detail.append(&label);
    }
}

fn sub_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("card-title");
    label.set_xalign(0.0);
    label
}

fn detail_hint(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("muted");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(52);
    label.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
    label
}

fn detail_error(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("library-status-error");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

fn dash(value: &str) -> String {
    let text = value.trim();
    if text.is_empty() {
        "未提取".to_string()
    } else {
        text.to_string()
    }
}

fn run_analysis(page: &Page, paper: &StoredPaper) {
    if page.busy.get() {
        return;
    }
    page.busy.set(true);
    set_status(&page.status, "正在运行规则分析…", false);
    let result = page.state.client.analysis_run(AnalysisPaperInput {
        project_id: &page.project_id,
        paper_id: &paper.id,
    });
    page.busy.set(false);
    match result {
        Ok(stored) => {
            refresh_all(page);
            set_status(
                &page.status,
                &format!(
                    "已生成结构化分析：{} · 置信度 {}。",
                    design_label(&stored.analysis.design),
                    confidence_percent(stored.analysis.confidence)
                ),
                false,
            );
        }
        Err(error) => set_status(
            &page.status,
            &format!("规则分析失败：{}", error.user_message()),
            true,
        ),
    }
}

fn render_coverage(page: &Page, coverage: Option<&CoverageReport>) {
    clear_list(&page.coverage_rows);
    clear_list(&page.coverage_gaps);
    let buffer = page.coverage_markdown.buffer();
    match coverage {
        Some(report) => {
            let generated = if report.generated_at.trim().is_empty() {
                String::new()
            } else {
                format!(" · 生成于 {}", format::timestamp_label(&report.generated_at))
            };
            page.coverage_summary.set_text(&format!(
                "共 {} 篇 · 已分析 {} · 未分析 {} · 无摘要 {}{}",
                report.total_papers,
                report.analyzed,
                report.missing_analysis,
                report.no_abstract,
                generated
            ));
            if report.rows.is_empty() {
                page.coverage_rows
                    .append(&hint_row("还没有可汇总的主题标签；先运行几篇结构化分析。"));
            } else {
                for row in &report.rows {
                    page.coverage_rows.append(&coverage_row(row));
                }
            }
            if report.gaps.is_empty() {
                page.coverage_gaps.append(&hint_row("未发现覆盖缺口。"));
            } else {
                for gap in &report.gaps {
                    page.coverage_gaps.append(&gap_row(gap));
                }
            }
            buffer.set_text(&report.markdown);
        }
        None => {
            page.coverage_summary.set_text("覆盖报告不可用。");
            page.coverage_rows
                .append(&hint_row("覆盖报告读取失败，稍后刷新重试。"));
            page.coverage_gaps.append(&hint_row("缺口列表不可用。"));
            buffer.set_text("");
        }
    }
}

fn coverage_row(row: &CoverageRow) -> gtk::ListBoxRow {
    let list_row = gtk::ListBoxRow::new();
    list_row.set_activatable(false);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    body.set_margin_start(4);
    body.set_margin_end(4);

    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let topic = gtk::Label::new(Some(if row.topic.trim().is_empty() {
        "未命名主题"
    } else {
        row.topic.trim()
    }));
    topic.add_css_class("card-title");
    topic.set_xalign(0.0);
    topic.set_size_request(180, -1);
    topic.set_wrap(true);
    let metrics = gtk::Label::new(Some(&format!(
        "篇数 {} · 支持 {} · 混合 {} · 否定 {} · 不明确 {} · 未分析 {}",
        row.total, row.supports, row.mixed, row.refutes, row.unclear, row.missing_analysis
    )));
    metrics.add_css_class("muted");
    metrics.set_xalign(0.0);
    metrics.set_wrap(true);
    metrics.set_max_width_chars(48);
    metrics.set_hexpand(true);
    line.append(&topic);
    line.append(&metrics);
    body.append(&line);

    let designs = if row.designs.is_empty() {
        "设计：未识别".to_string()
    } else {
        let names: Vec<&str> = row.designs.iter().map(|design| design_label(design)).collect();
        format!("设计：{}", names.join("、"))
    };
    let designs_label = gtk::Label::new(Some(&designs));
    designs_label.add_css_class("faint");
    designs_label.set_xalign(0.0);
    designs_label.set_wrap(true);
    body.append(&designs_label);

    list_row.set_child(Some(&body));
    list_row
}

fn gap_row(gap: &CoverageGap) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    let label = gtk::Label::new(Some(&format!(
        "{}（{}）：{}",
        if gap.topic.trim().is_empty() {
            "全部"
        } else {
            gap.topic.trim()
        },
        gap_kind_label(&gap.kind),
        gap.detail.trim()
    )));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(64);
    label.set_margin_top(6);
    label.set_margin_bottom(6);
    label.set_margin_start(4);
    label.set_margin_end(4);
    row.set_child(Some(&label));
    row
}

fn clear_detail(page: &Page) {
    clear_box(&page.detail);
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

fn set_status(label: &gtk::Label, text: &str, error: bool) {
    label.set_text(text);
    label.remove_css_class("library-status-error");
    label.remove_css_class("library-status-warning");
    if error {
        label.add_css_class("library-status-error");
    }
}

/// 置信度按 0–1 存储；异常值不放大，直接显示为百分数。
fn confidence_percent(confidence: f64) -> String {
    if !confidence.is_finite() {
        return "未知".to_string();
    }
    let percent = if (0.0..=1.0).contains(&confidence) {
        confidence * 100.0
    } else {
        confidence
    };
    format!("{:.0}%", percent.clamp(0.0, 100.0))
}

fn design_label(design: &str) -> &'static str {
    match design {
        "meta_analysis" => "元分析",
        "systematic_review" => "系统综述",
        "rct" => "随机对照试验",
        "cohort" => "队列研究",
        "case_control" => "病例对照",
        "cross_sectional" => "横断面研究",
        "experiment" => "实验研究",
        "qualitative" => "质性研究",
        "review" => "综述",
        "theoretical" => "理论研究",
        _ => "未知设计",
    }
}

fn stance_label(stance: &str) -> &'static str {
    match stance {
        "supports" => "支持",
        "mixed" => "混合",
        "refutes" => "否定",
        "unclear" => "不明确",
        _ => "不明确",
    }
}

fn evidence_label(evidence: &str) -> &'static str {
    match evidence {
        "high" => "高",
        "moderate" => "中",
        "low" => "低",
        _ => "未知",
    }
}

fn replicability_label(replicability: &str) -> &'static str {
    match replicability {
        "high" => "高",
        "medium" => "中",
        "low" => "低",
        _ => "未知",
    }
}

fn axis_label(axis: &str) -> &'static str {
    match axis {
        "design" => "设计",
        "topic" => "主题",
        "direction" => "方向",
        "population" => "人群",
        "evidence" => "证据",
        "method" => "方法",
        _ => "标签",
    }
}

fn gap_kind_label(kind: &str) -> &'static str {
    match kind {
        "thin" => "证据偏薄",
        "no_support" => "没有支持性证据",
        "weak_design" => "设计强度不足",
        "missing_analysis" => "有文献未分析",
        "no_abstract" => "缺少摘要",
        _ => "覆盖缺口",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn design_and_stance_labels_cover_contract() {
        let designs = [
            ("meta_analysis", "元分析"),
            ("systematic_review", "系统综述"),
            ("rct", "随机对照试验"),
            ("cohort", "队列研究"),
            ("case_control", "病例对照"),
            ("cross_sectional", "横断面研究"),
            ("experiment", "实验研究"),
            ("qualitative", "质性研究"),
            ("review", "综述"),
            ("theoretical", "理论研究"),
            ("unknown", "未知设计"),
        ];
        for (value, expected) in designs {
            assert_eq!(design_label(value), expected, "{value}");
        }
        assert_eq!(design_label("invented"), "未知设计");
        assert_eq!(stance_label("supports"), "支持");
        assert_eq!(stance_label("mixed"), "混合");
        assert_eq!(stance_label("refutes"), "否定");
        assert_eq!(stance_label("unclear"), "不明确");
        assert_eq!(stance_label("invented"), "不明确");
        assert_eq!(evidence_label("moderate"), "中");
        assert_eq!(replicability_label("medium"), "中");
        assert_eq!(gap_kind_label("weak_design"), "设计强度不足");
        assert_eq!(confidence_percent(0.74), "74%");
        assert_eq!(confidence_percent(74.0), "74%");
        assert_eq!(confidence_percent(f64::NAN), "未知");
    }

    #[test]
    fn analysis_labels_and_gaps_decode() {
        let label: crate::backend::AnalysisLabel = serde_json::from_value(json!({
            "axis": "topic",
            "label": "数字转型",
            "confidence": 0.8
        }))
        .expect("标签应解码");
        assert_eq!(axis_label(&label.axis), "主题");
        assert_eq!(label.source, "rule");
        assert_eq!(confidence_percent(label.confidence), "80%");

        let gap: CoverageGap = serde_json::from_value(json!({
            "topic": "数字转型",
            "kind": "missing_analysis",
            "detail": "3 篇尚未分析"
        }))
        .expect("缺口应解码");
        assert_eq!(gap_kind_label(&gap.kind), "有文献未分析");
    }

    #[test]
    fn coverage_rows_and_markdown_decode() {
        let report: CoverageReport = serde_json::from_value(json!({
            "schema": "sciark-analysis@1",
            "projectId": "p-1",
            "totalPapers": 8,
            "analyzed": 6,
            "missingAnalysis": 2,
            "noAbstract": 1,
            "rows": [{
                "topic": "数字转型",
                "total": 5,
                "supports": 3,
                "mixed": 1,
                "refutes": 0,
                "unclear": 1,
                "missingAnalysis": 1,
                "designs": ["rct", "cohort"]
            }],
            "gaps": [{ "topic": "数字转型", "kind": "thin", "detail": "只有 5 篇" }],
            "markdown": "## 主题覆盖声明",
            "generatedAt": "2026-12-01T08:00:00Z"
        }))
        .expect("覆盖报告应解码");
        assert_eq!(
            counts_line(report.total_papers, report.analyzed, report.missing_analysis),
            "8 篇文献 · 6 篇已分析 · 未分析 2"
        );
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0].designs.len(), 2);
        assert_eq!(design_label(&report.rows[0].designs[0]), "随机对照试验");
        assert_eq!(gap_kind_label(&report.gaps[0].kind), "证据偏薄");
        assert!(report.markdown.contains("主题覆盖声明"));
    }
}
