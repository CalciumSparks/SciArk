using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// LG-1 long-form planning: the chapter skeleton, its evidence budgets, and the digest ledger the
/// core stores per project. Everything here is a plan edit; prose stays in the draft.
/// </summary>
public sealed partial class LongformView : UserControl
{
    private const int MaxDigestWords = 2_000_000;
    private const int MaxSummaryChars = 2000;
    private const int DigestPageSize = 20;

    private readonly ObservableCollection<LongformVolumeItem> _volumes = new();
    private readonly ObservableCollection<LongformChapterItem> _chapters = new();
    private readonly ObservableCollection<LongformDigestItem> _digests = new();
    private readonly Dictionary<string, string> _chapterTitles = new(StringComparer.Ordinal);

    private ProjectSummary? _project;
    private LongformBlueprint? _blueprint;
    private LongformProgress? _progress;
    private bool _busy;
    private int _loadToken;

    public LongformView()
    {
        InitializeComponent();
        VolumeList.ItemsSource = _volumes;
        ChapterList.ItemsSource = _chapters;
        DigestList.ItemsSource = _digests;
        SelectedChapterText.Text = "未选择章节。先在左侧选一章，再开始写作或添加摘要。";
    }

    /// <summary>Loads the plan for the project the workspace opened.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        _project = project;
        await RefreshAsync();
    }

    /// <summary>Closes the working surface and shows the failure in place.</summary>
    public void ShowPanelError(string message)
    {
        _volumes.Clear();
        _chapters.Clear();
        _digests.Clear();
        _chapterTitles.Clear();
        _blueprint = null;
        _progress = null;
        BodyPanel.Visibility = Visibility.Collapsed;
        EmptyPanel.Visibility = Visibility.Collapsed;
        ProgressPanel.Visibility = Visibility.Collapsed;
        PanelStatusText.Text = message;
        PanelStatusText.Visibility = Visibility.Visible;
        SetBusy(false);
    }

    private async Task RefreshAsync(string? note = null)
    {
        if (_project is null)
        {
            return;
        }

        var projectId = _project.Id;
        var keepId = (ChapterList.SelectedItem as LongformChapterItem)?.ChapterId;
        var token = ++_loadToken;
        SetBusy(true);
        PanelStatusText.Text = "正在读取长文蓝图…";
        PanelStatusText.Visibility = Visibility.Visible;

        try
        {
            var loaded = await Task.Run(() =>
            {
                var blueprint = App.Core.LongformGet(projectId);
                var progress = App.Core.LongformProgress(projectId);
                var digests = App.Core.LongformDigests(projectId, null, DigestPageSize);
                return (Blueprint: blueprint, Progress: progress, Digests: digests);
            });

            if (token != _loadToken)
            {
                return;
            }

            _blueprint = loaded.Blueprint.Blueprint;
            _progress = loaded.Progress;

            var chapters = _blueprint?.Chapters ?? new List<LongformChapter>();
            _volumes.Clear();
            foreach (var volume in _blueprint?.Volumes ?? new List<LongformVolume>())
            {
                _volumes.Add(new LongformVolumeItem(
                    volume,
                    chapters.Count(chapter => string.Equals(
                        chapter.VolumeId, volume.Id, StringComparison.Ordinal))));
            }

            _chapterTitles.Clear();
            _chapters.Clear();
            foreach (var chapter in chapters)
            {
                _chapterTitles[chapter.Id] = LongformText.Title(chapter.Title, chapter.Order);
                _chapters.Add(new LongformChapterItem(
                    chapter,
                    ResourceBrush(LongformText.StatusBrushKey(chapter.Status))));
            }

            _digests.Clear();
            foreach (var digest in loaded.Digests.Digests)
            {
                var title = _chapterTitles.TryGetValue(digest.ChapterId, out var known) ? known : "其他章节";
                _digests.Add(new LongformDigestItem(digest, title));
            }

            Render();
            RestoreSelection(keepId);

            if (note is not null)
            {
                PanelStatusText.Text = note;
                PanelStatusText.Visibility = Visibility.Visible;
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (token == _loadToken)
            {
                ShowPanelError("当前原生核心不支持长文规划（需要 core 0.21.0），请先更新 SciArk.Core。");
            }
        }
        catch (NativeCoreException ex)
        {
            if (token == _loadToken)
            {
                ShowPanelError($"读取长文蓝图失败：{ex.Message}");
            }
        }
        catch (Exception ex)
        {
            if (token == _loadToken)
            {
                ShowPanelError($"读取长文蓝图失败：{ex.Message}");
            }
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private void Render()
    {
        var built = _blueprint?.Chapters.Count is > 0;
        BodyPanel.Visibility = built ? Visibility.Visible : Visibility.Collapsed;
        EmptyPanel.Visibility = built ? Visibility.Collapsed : Visibility.Visible;
        ProgressPanel.Visibility = built ? Visibility.Visible : Visibility.Collapsed;

        ProgressText.Text = LongformText.ProgressText(_progress);
        NextChapterText.Text = LongformText.NextChapterText(_progress);
        ProgressBarControl.Value = LongformText.PercentValue(_progress);

        ChapterCountText.Text = $"{_chapters.Count} 章";
        DigestCountText.Text = _digests.Count > 0 ? $"{_digests.Count} 条" : string.Empty;
        EmptyDigestText.Visibility = _digests.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        if (built)
        {
            PanelStatusText.Text = string.Empty;
            PanelStatusText.Visibility = Visibility.Collapsed;
        }
        else if (_project is not null)
        {
            PanelStatusText.Text = "还没有蓝图。生成蓝图后，章节会按草稿的节出现。";
            PanelStatusText.Visibility = Visibility.Visible;
        }

        UpdateSelectionHints();
    }

    private void RestoreSelection(string? chapterId)
    {
        if (chapterId is null)
        {
            ChapterList.SelectedItem = null;
            return;
        }

        ChapterList.SelectedItem = _chapters.FirstOrDefault(item =>
            string.Equals(item.ChapterId, chapterId, StringComparison.Ordinal));
        if (ChapterList.SelectedItem is null)
        {
            UpdateSelectionHints();
        }
    }

    private void OnRefreshClick(object sender, RoutedEventArgs e) => _ = RefreshAsync();

    private async void OnBuildClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        var projectId = _project.Id;
        SetBusy(true);
        PanelStatusText.Text = "正在生成长文蓝图…";
        PanelStatusText.Visibility = Visibility.Visible;

        try
        {
            var built = await Task.Run(() => App.Core.LongformBuild(projectId));
            var count = built.Blueprint?.Chapters.Count ?? 0;
            SetBusy(false);
            await RefreshAsync(count > 0
                ? $"已生成蓝图：{count} 章。"
                : "已生成蓝图，但草稿里还没有可派生的章节。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetBusy(false);
            ShowPanelError("当前原生核心不支持长文规划（需要 core 0.21.0），请先更新 SciArk.Core。");
        }
        catch (Exception ex)
        {
            SetBusy(false);
            ShowPanelError($"生成长文蓝图失败：{ex.Message}");
        }
    }

    private void OnChapterSelectionChanged(object sender, SelectionChangedEventArgs e) => UpdateSelectionHints();

    private void UpdateSelectionHints()
    {
        var selected = (ChapterList.SelectedItem as LongformChapterItem)?.Chapter;
        if (selected is null)
        {
            SelectedChapterText.Text = _chapters.Count == 0
                ? "还没有章节。"
                : "未选择章节。先在左侧选一章，再开始写作或添加摘要。";
            AddDigestButton.IsEnabled = false;
            StartWritingButton.IsEnabled = false;
            return;
        }

        var title = LongformText.Title(selected.Title, selected.Order);
        SelectedChapterText.Text =
            $"{title} · {LongformText.StatusLabel(selected.Status)} · "
            + LongformText.WordsText(selected.TargetWords, selected.Words);
        AddDigestButton.IsEnabled = !_busy;
        StartWritingButton.IsEnabled = !_busy
            && string.Equals(selected.Status, "planned", StringComparison.Ordinal);
        if (!_busy)
        {
            MarkDoneBox.IsChecked = string.Equals(selected.Status, "done", StringComparison.Ordinal);
        }
    }

    private async void OnStartWritingClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        var chapter = (ChapterList.SelectedItem as LongformChapterItem)?.Chapter;
        if (chapter is null)
        {
            return;
        }

        var projectId = _project.Id;
        var title = LongformText.Title(chapter.Title, chapter.Order);
        SetBusy(true);
        try
        {
            await Task.Run(() => App.Core.LongformChapter(projectId, chapter.Id, "drafting"));
            SetBusy(false);
            await RefreshAsync($"「{title}」已标记为写作中。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetBusy(false);
            ShowPanelError("当前原生核心不支持长文规划（需要 core 0.21.0），请先更新 SciArk.Core。");
        }
        catch (Exception ex)
        {
            SetBusy(false);
            ShowPanelError($"更新章节状态失败：{ex.Message}");
        }
    }

    private async void OnAddDigestClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        var chapter = (ChapterList.SelectedItem as LongformChapterItem)?.Chapter;
        if (chapter is null)
        {
            PanelStatusText.Text = "先在左侧选择章节，再添加摘要。";
            PanelStatusText.Visibility = Visibility.Visible;
            return;
        }

        var summary = SummaryBox.Text.Trim();
        if (summary.Length == 0)
        {
            PanelStatusText.Text = "摘要不能为空。";
            PanelStatusText.Visibility = Visibility.Visible;
            return;
        }

        if (summary.Length > MaxSummaryChars)
        {
            summary = summary[..MaxSummaryChars];
        }

        var projectId = _project.Id;
        var chapterId = chapter.Id;
        var title = LongformText.Title(chapter.Title, chapter.Order);
        var citations = NormalizeCount(CitationsBox.Value);
        var words = NormalizeCount(WordsBox.Value);
        var markDone = MarkDoneBox.IsChecked == true;

        SetBusy(true);
        try
        {
            await Task.Run(() =>
                App.Core.LongformDigest(projectId, chapterId, summary, citations, words, markDone));
            SummaryBox.Text = string.Empty;
            SetBusy(false);
            await RefreshAsync(markDone
                ? $"已添加摘要，「{title}」标记为已完成。"
                : $"已为「{title}」添加摘要。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetBusy(false);
            ShowPanelError("当前原生核心不支持长文规划（需要 core 0.21.0），请先更新 SciArk.Core。");
        }
        catch (Exception ex)
        {
            SetBusy(false);
            ShowPanelError($"添加摘要失败：{ex.Message}");
        }
    }

    private void SetBusy(bool busy)
    {
        _busy = busy;
        BuildButton.IsEnabled = !busy;
        RefreshButton.IsEnabled = !busy;
        EmptyBuildButton.IsEnabled = !busy;
        ChapterList.IsEnabled = !busy;
        SummaryBox.IsEnabled = !busy;
        CitationsBox.IsEnabled = !busy;
        WordsBox.IsEnabled = !busy;
        MarkDoneBox.IsEnabled = !busy;
        AddDigestButton.IsEnabled = !busy && ChapterList.SelectedItem is LongformChapterItem;
        StartWritingButton.IsEnabled = !busy
            && ChapterList.SelectedItem is LongformChapterItem { CanStartWriting: true };
    }

    /// <summary>NumberBox reports NaN for an empty box; the core wants a non-negative integer.</summary>
    private static int NormalizeCount(double value)
    {
        if (double.IsNaN(value) || value <= 0)
        {
            return 0;
        }

        var rounded = Math.Round(value, MidpointRounding.AwayFromZero);
        return (int)Math.Clamp(rounded, 0, MaxDigestWords);
    }

    private static Brush ResourceBrush(string key) => (Brush)Application.Current.Resources[key];
}
