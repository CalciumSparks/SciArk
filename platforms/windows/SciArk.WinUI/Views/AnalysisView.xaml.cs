using System;
using System.Collections.ObjectModel;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 13 「结构化分析 Analysis」 (M8): a read-only analysis card for one paper plus the
/// project-wide topic coverage statement. The rule engine runs inside the core; the only write
/// this panel triggers is <c>analysis.run</c>, which stores the analysis in the project.
/// </summary>
public sealed partial class AnalysisView : UserControl
{
    private readonly ObservableCollection<AnalysisPaperItem> _papers = [];
    private readonly ObservableCollection<AnalysisLabelItem> _labels = [];
    private readonly ObservableCollection<AnalysisSectionItem> _sections = [];
    private readonly ObservableCollection<CoverageTopicItem> _topics = [];
    private readonly ObservableCollection<CoverageGapItem> _gaps = [];

    private ProjectSummary? _project;
    private bool _busy;
    private bool _fillingSelection;
    private int _loadToken;

    public AnalysisView()
    {
        InitializeComponent();
        PaperList.ItemsSource = _papers;
        LabelList.ItemsSource = _labels;
        SectionList.ItemsSource = _sections;
        CoverageRowsList.ItemsSource = _topics;
        CoverageGapsList.ItemsSource = _gaps;
        ShowEmptyState(
            "选择一篇文献",
            "左侧选中的文献还没有结构化分析。点右上角「运行规则分析」，规则引擎会从题录与摘要生成一份并写入本课题。");
    }

    /// <summary>Loads the paper list, the stored analyses and the coverage report.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        ArgumentNullException.ThrowIfNull(project);
        _project = project;
        await RefreshAsync();
    }

    /// <summary>Surfaces a load failure in the header (used by the workspace shell).</summary>
    public void ShowPanelError(string message) => PanelStatusText.Text = message;

    private async void OnRefreshClick(object sender, RoutedEventArgs e) => await RefreshAsync();

    private async void OnRunClick(object sender, RoutedEventArgs e) => await RunAsync();

    private async void OnPaperSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_busy || _fillingSelection || _project is null)
        {
            return;
        }

        if (PaperList.SelectedItem is AnalysisPaperItem item)
        {
            await LoadAnalysisAsync(item);
        }
        else
        {
            ShowEmptyState("选择一篇文献", "在左侧选择一篇文献查看它的结构化分析。");
        }
    }

    private async Task RefreshAsync()
    {
        if (_project is null || _busy)
        {
            return;
        }

        var projectId = _project.Id;
        var previousId = (PaperList.SelectedItem as AnalysisPaperItem)?.PaperId;
        _busy = true;
        RefreshButton.IsEnabled = false;
        RunButton.IsEnabled = false;
        PanelStatusText.Text = "正在读取本课题的文献、分析与主题覆盖…";
        try
        {
            var papers = await Task.Run(() => App.Core.ListPapers(projectId, 200, 0));
            var analyses = await Task.Run(() => App.Core.AnalysisList(projectId, 100));
            var coverage = await Task.Run(() => App.Core.AnalysisCoverage(projectId));

            var stored = analyses.Records.ToDictionary(record => record.PaperId, record => record, StringComparer.Ordinal);

            _fillingSelection = true;
            try
            {
                _papers.Clear();
                foreach (var paper in papers.Papers)
                {
                    stored.TryGetValue(paper.Id, out var record);
                    _papers.Add(new AnalysisPaperItem(paper.Id, paper.Title, record));
                }
            }
            finally
            {
                _fillingSelection = false;
            }

            PaperMetaText.Text = papers.Total == 0
                ? "还没有文献。"
                : $"共 {papers.Total} 篇文献 · 已分析 {analyses.Total} 篇 · 列表最多显示 200 篇。";
            PaperEmptyText.Visibility = _papers.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            PaperList.Visibility = _papers.Count == 0 ? Visibility.Collapsed : Visibility.Visible;

            ApplyCoverage(coverage);
            PanelStatusText.Text =
                $"{coverage.Schema} · {papers.Total} 篇文献 · 已分析 {coverage.Analyzed} · 未分析 {coverage.MissingAnalysis} · 无摘要 {coverage.NoAbstract}";

            if (_papers.Count == 0)
            {
                ShowEmptyState(
                    "还没有文献",
                    "先在「文献雷达」检索并收入文献，再回到这里运行规则分析。");
                return;
            }

            var index = previousId is null
                ? -1
                : _papers.ToList().FindIndex(item => string.Equals(item.PaperId, previousId, StringComparison.Ordinal));
            if (index < 0)
            {
                index = 0;
            }

            PaperList.SelectedIndex = index;
            await LoadAnalysisAsync(_papers[index]);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowPanelError("当前原生核心不支持结构化分析（需要 core 0.18.0）。请更新 sciark_core.dll 后重试。");
        }
        catch (Exception ex)
        {
            ShowPanelError($"读取失败：{ex.Message}");
        }
        finally
        {
            _busy = false;
            RefreshButton.IsEnabled = true;
            RunButton.IsEnabled = PaperList.SelectedItem is AnalysisPaperItem;
        }
    }

    private async Task LoadAnalysisAsync(AnalysisPaperItem item)
    {
        if (_project is null)
        {
            return;
        }

        var projectId = _project.Id;
        var token = ++_loadToken;
        PanelStatusText.Text = $"正在读取《{item.Title}》的分析…";
        try
        {
            var result = await Task.Run(() => App.Core.AnalysisGet(projectId, item.PaperId));
            if (token != _loadToken)
            {
                return;
            }

            if (result.Analysis is null)
            {
                AnalysisTitleText.Text = item.Title;
                AnalysisMetaText.Text = $"{item.ShortId} · 尚未分析";
                ShowEmptyState(
                    "这篇文献还没有结构化分析",
                    "点右上角「运行规则分析」，规则引擎会从题录与摘要生成问题、设计、样本、方向、证据、可复现性与标签，并把结果写入本课题。");
                PanelStatusText.Text = $"{item.Title} · 尚未分析";
                return;
            }

            RenderAnalysis(result.Analysis);
            PanelStatusText.Text =
                $"{result.Analysis.PaperTitle} · {AnalysisLabels.Engine(result.Analysis.Analysis.Engine)} · 更新于 {AnalysisLabels.LocalTime(result.Analysis.UpdatedAt)}";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowPanelError("当前原生核心不支持结构化分析（需要 core 0.18.0）。请更新 sciark_core.dll 后重试。");
        }
        catch (Exception ex)
        {
            if (token != _loadToken)
            {
                return;
            }

            ShowPanelError($"读取分析失败：{ex.Message}");
            ShowEmptyState("分析读取失败", "详情没有加载成功。点「刷新」重试，或换一篇文献。");
        }
    }

    private void RenderAnalysis(StoredAnalysisRecord stored)
    {
        var analysis = stored.Analysis;
        AnalysisTitleText.Text = string.IsNullOrWhiteSpace(stored.PaperTitle)
            ? $"文献 {stored.PaperId}"
            : stored.PaperTitle;
        AnalysisMetaText.Text = AnalysisLabels.Engine(analysis.Engine)
            + (string.IsNullOrWhiteSpace(analysis.Model) ? string.Empty : $" · {analysis.Model}")
            + $" · 置信度 {AnalysisLabels.Confidence(analysis.Confidence)}"
            + $" · 更新于 {AnalysisLabels.LocalTime(stored.UpdatedAt)}";

        QuestionText.Text = Value(analysis.Question);
        DesignText.Text = AnalysisLabels.Design(analysis.Design);
        SampleText.Text = Value(analysis.Sample);
        StanceText.Text = AnalysisLabels.Stance(analysis.Stance);
        EvidenceText.Text = AnalysisLabels.Evidence(analysis.Evidence);
        ReplicabilityText.Text = AnalysisLabels.Replicability(analysis.Replicability);
        ConfidenceText.Text = AnalysisLabels.Confidence(analysis.Confidence);

        _labels.Clear();
        foreach (var label in analysis.Labels)
        {
            _labels.Add(new AnalysisLabelItem(label));
        }

        LabelList.Visibility = _labels.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        LabelEmptyText.Visibility = _labels.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        _sections.Clear();
        _sections.Add(new AnalysisSectionItem("方法", analysis.Methods));
        _sections.Add(new AnalysisSectionItem("发现", analysis.Findings));
        _sections.Add(new AnalysisSectionItem("局限", analysis.Limitations));
        _sections.Add(new AnalysisSectionItem("缺失", analysis.Missing));

        EmptyPanel.Visibility = Visibility.Collapsed;
        DetailPanel.Visibility = Visibility.Visible;
    }

    private void ShowEmptyState(string title, string detail)
    {
        EmptyTitleText.Text = title;
        EmptyDetailText.Text = detail;
        EmptyPanel.Visibility = Visibility.Visible;
        DetailPanel.Visibility = Visibility.Collapsed;
        _labels.Clear();
        _sections.Clear();
    }

    private void ApplyCoverage(CoverageReportRecord coverage)
    {
        _topics.Clear();
        foreach (var row in coverage.Rows)
        {
            _topics.Add(new CoverageTopicItem(row));
        }

        _gaps.Clear();
        foreach (var gap in coverage.Gaps)
        {
            _gaps.Add(new CoverageGapItem(gap));
        }

        CoverageMetaText.Text = $"{coverage.Schema} · 共 {coverage.TotalPapers} 篇 · 已分析 {coverage.Analyzed}"
            + $" · 未分析 {coverage.MissingAnalysis} · 无摘要 {coverage.NoAbstract}"
            + (string.IsNullOrWhiteSpace(coverage.GeneratedAt)
                ? string.Empty
                : $" · 生成于 {AnalysisLabels.LocalTime(coverage.GeneratedAt)}");

        CoverageRowsList.Visibility = _topics.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        CoverageEmptyText.Visibility = _topics.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        CoverageGapsList.Visibility = _gaps.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        CoverageGapsEmptyText.Text = _gaps.Count == 0 ? "没有发现覆盖缺口。" : string.Empty;
        CoverageGapsEmptyText.Visibility = _gaps.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        CoverageMarkdownText.Text = string.IsNullOrWhiteSpace(coverage.Markdown)
            ? "（核心没有返回覆盖声明。）"
            : coverage.Markdown;
    }

    private async Task RunAsync()
    {
        if (_project is null || _busy)
        {
            return;
        }

        if (PaperList.SelectedItem is not AnalysisPaperItem item)
        {
            PanelStatusText.Text = "先在左侧选择一篇文献，再运行规则分析。";
            return;
        }

        var projectId = _project.Id;
        _busy = true;
        RunButton.IsEnabled = false;
        RefreshButton.IsEnabled = false;
        RunButton.Content = "分析中…";
        PanelStatusText.Text = $"正在对《{item.Title}》运行规则分析…";
        try
        {
            var stored = await Task.Run(() => App.Core.AnalysisRun(projectId, item.PaperId));
            _busy = false;
            await RefreshAsync();
            PanelStatusText.Text = $"规则分析完成：{stored.PaperTitle}"
                + $"（{AnalysisLabels.Design(stored.Analysis.Design)} · {AnalysisLabels.Stance(stored.Analysis.Stance)}"
                + $" · 置信度 {AnalysisLabels.Confidence(stored.Analysis.Confidence)}）";
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            ShowPanelError("这篇文献已不在本课题里。点「刷新」重新读取后再运行。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowPanelError("当前原生核心不支持结构化分析（需要 core 0.18.0）。请更新 sciark_core.dll 后重试。");
        }
        catch (Exception ex)
        {
            ShowPanelError($"运行分析失败：{ex.Message}");
        }
        finally
        {
            _busy = false;
            RunButton.Content = "运行规则分析";
            RefreshButton.IsEnabled = true;
            RunButton.IsEnabled = PaperList.SelectedItem is AnalysisPaperItem;
        }
    }

    private static string Value(string value) => string.IsNullOrWhiteSpace(value) ? "未记录" : value.Trim();
}

