using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 12 「全文获取 Full text」 (M7): a read-only view of the core's per-source acquisition
/// capabilities and the project's full-text ledger. Fetching and archiving run in a desktop
/// workflow; this panel never touches the network and writes nothing.
/// </summary>
public sealed partial class FullTextView : UserControl
{
    private readonly ObservableCollection<FullTextSourceItem> _sources = [];
    private readonly ObservableCollection<FullTextRecordItem> _records = [];
    private readonly ObservableCollection<FullTextAttemptItem> _attempts = [];

    private ProjectSummary? _project;
    private bool _busy;
    private bool _fillingSelection;

    public FullTextView()
    {
        InitializeComponent();
        CapabilityList.ItemsSource = _sources;
        RecordList.ItemsSource = _records;
        AttemptList.ItemsSource = _attempts;
    }

    /// <summary>Loads the capability matrix and the project ledger.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        ArgumentNullException.ThrowIfNull(project);
        _project = project;
        await RefreshAsync();
    }

    /// <summary>Surfaces a load failure in the header (used by the workspace shell).</summary>
    public void ShowPanelError(string message) => StatusText.Text = message;

    private async void OnRefreshClick(object sender, RoutedEventArgs e) => await RefreshAsync();

    private async void OnRecordSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_busy || _fillingSelection || _project is null)
        {
            return;
        }

        if (RecordList.SelectedItem is FullTextRecordItem item)
        {
            await LoadAttemptsAsync(_project.Id, item);
        }
    }

    private async Task LoadAttemptsAsync(string projectId, FullTextRecordItem item)
    {
        var paperId = item.Record.PaperId;
        _attempts.Clear();
        AttemptEmptyText.Text = "正在读取尝试记录…";
        AttemptEmptyText.Visibility = Visibility.Visible;
        try
        {
            var attempts = await Task.Run(() => App.Core.FullTextAttempts(projectId, paperId, 20));
            _attempts.Clear();
            foreach (var attempt in attempts)
            {
                _attempts.Add(new FullTextAttemptItem(attempt));
            }
            AttemptEmptyText.Text = _attempts.Count == 0 ? "这篇文献还没有尝试记录。" : string.Empty;
            AttemptEmptyText.Visibility = _attempts.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        catch (Exception ex)
        {
            AttemptEmptyText.Text = $"读取尝试记录失败：{ex.Message}";
            AttemptEmptyText.Visibility = Visibility.Visible;
        }
    }

    private async Task RefreshAsync()
    {
        if (_project is null || _busy)
        {
            return;
        }

        var projectId = _project.Id;
        _busy = true;
        RefreshButton.IsEnabled = false;
        StatusText.Text = "正在读取全文能力矩阵与记录…";
        try
        {
            var capabilities = await Task.Run(() => App.Core.FullTextCapabilities());
            var records = await Task.Run(() => App.Core.FullTextList(projectId, 100));
            var papers = await Task.Run(() => App.Core.ListPapers(projectId, 200, 0));

            var titles = papers.Papers.ToDictionary(paper => paper.Id, paper => paper.Title);
            var open = capabilities.Sources.Count(source => source.Access == "full");
            var hybrid = capabilities.Sources.Count(source => source.Access == "hybrid");
            var metadata = capabilities.Sources.Count(source => source.Access == "metadata");

            _sources.Clear();
            foreach (var source in capabilities.Sources)
            {
                _sources.Add(new FullTextSourceItem(source));
            }

            _fillingSelection = true;
            _records.Clear();
            foreach (var record in records)
            {
                var title = titles.TryGetValue(record.PaperId, out var stored) ? stored : string.Empty;
                _records.Add(new FullTextRecordItem(record, title));
            }
            _fillingSelection = false;

            CapabilityMetaText.Text =
                $"{capabilities.Schema} · 至少 {capabilities.MinChars:N0} 字 · 上限 {capabilities.MaxChars:N0} 字";
            StatusText.Text =
                $"{capabilities.Sources.Count} 个来源（开放全文 {open} · 混合 {hybrid} · 仅题录 {metadata}）；本课题 {_records.Count} 条全文记录，{papers.Total} 篇文献。";
            RecordMetaText.Text = _records.Count == 0
                ? "还没有记录。"
                : $"最近 {_records.Count} 条，最新更新在上。";
            RecordEmptyText.Visibility = _records.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

            _attempts.Clear();
            AttemptEmptyText.Text = "选择一条记录查看尝试。";
            AttemptEmptyText.Visibility = Visibility.Visible;

            if (_records.Count > 0)
            {
                RecordList.SelectedIndex = 0;
                await LoadAttemptsAsync(projectId, _records[0]);
            }
        }
        catch (Exception ex)
        {
            StatusText.Text = $"读取失败：{ex.Message}";
        }
        finally
        {
            _busy = false;
            _fillingSelection = false;
            RefreshButton.IsEnabled = true;
        }
    }
}
