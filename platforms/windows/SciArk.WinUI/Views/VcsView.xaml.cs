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
/// Module 15 / GV-1: project-level local Git. The core owns the repository and every write;
/// this view renders status, history, patch text and the event log, and gates restore behind a
/// ContentDialog because the core requires an explicit <c>confirm: true</c>.
/// </summary>
public sealed partial class VcsView : UserControl
{
    private readonly ObservableCollection<VcsCommitItem> _commits = [];
    private readonly ObservableCollection<VcsEventItem> _events = [];

    private ProjectSummary? _project;
    private bool _busy;
    private int _loadToken;

    public VcsView()
    {
        InitializeComponent();
        HistoryList.ItemsSource = _commits;
        EventList.ItemsSource = _events;
    }

    /// <summary>Entry point used by the workspace: load the repository of the selected project.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        _project = project;
        DiffText.Text = "在历史里选择一条提交，点「查看差异」。";
        DiffMetaText.Text = string.Empty;
        await RefreshAsync();
    }

    /// <summary>Single-line error shown when the workspace hands over a load failure.</summary>
    public void ShowPanelError(string message)
    {
        PanelStatusText.Text = message;
        BodyScroll.Visibility = Visibility.Collapsed;
    }

    // ---------------------------------------------------------------------------------------
    // Load
    // ---------------------------------------------------------------------------------------

    private async void OnRefreshClick(object sender, RoutedEventArgs e)
    {
        await RefreshAsync();
    }

    private async Task RefreshAsync()
    {
        if (_project is null)
        {
            ShowPanelError("尚未选择课题。");
            return;
        }

        if (_busy)
        {
            return;
        }

        var token = ++_loadToken;
        var projectId = _project.Id;
        SetBusy(true);
        PanelStatusText.Text = "正在读取版本库状态…";

        try
        {
            var status = await Task.Run(() => App.Core.VcsStatus(projectId));
            if (token != _loadToken)
            {
                return;
            }

            ApplyStatus(status);

            if (status.Initialized)
            {
                var log = await Task.Run(() => App.Core.VcsLog(projectId, 50));
                var events = await Task.Run(() => App.Core.VcsEvents(projectId, 20));
                if (token != _loadToken)
                {
                    return;
                }

                FillHistory(log.Commits.Select(entry => new VcsCommitItem(entry)));
                FillEvents(events.Events.Select(entry => new VcsEventItem(entry)));
            }
            else
            {
                FillHistory([]);
                FillEvents([]);
            }

            BodyScroll.Visibility = Visibility.Visible;
            PanelStatusText.Text = !status.GitAvailable
                ? "本机没有可用的 git，版本控制功能暂不可用。"
                : status.Initialized
                    ? $"版本库已就绪：{VcsText.ShortHash(status.Head)} · {status.Commits} 个提交 · {(status.Dirty ? "有未提交的变更" : "工作区干净")}。"
                    : "这个课题还没有版本库。点击「初始化版本库」创建本机仓库并写入首个提交。";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowPanelError("当前原生核心不支持版本控制（需要 core 0.20.0）。请把 sciark_core.dll 更新到 0.20.0 后重试。");
        }
        catch (NativeCoreException ex)
        {
            ShowPanelError($"读取版本库失败：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowPanelError($"读取版本库失败：{ex.Message}");
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private void ApplyStatus(VcsStatus status)
    {
        var view = VcsStatusView.From(status);
        RepoPathText.Text = view.RepoPathText;
        StateChipText.Text = view.StateText;
        BranchValueText.Text = view.BranchText;
        HeadValueText.Text = view.HeadText;
        DirtyValueText.Text = view.DirtyText;
        CountValueText.Text = view.CountsText;

        StateChip.Background = ResourceBrush(
            view.GitAvailable && view.IsInitialized
                ? (status.Dirty ? "GoldSoftBrush" : "PineSoftBrush")
                : "PaperWarmBrush");

        HeadMessageText.Text = view.HeadMessageText;
        HeadMessageText.Visibility = view.HeadMessageText.Length > 0 ? Visibility.Visible : Visibility.Collapsed;

        GitWarningText.Text = status.GitAvailable
            ? string.Empty
            : "没有找到 git 可执行文件。安装 Git for Windows 后刷新即可启用版本控制。";
        GitWarningText.Visibility = status.GitAvailable ? Visibility.Collapsed : Visibility.Visible;

        InitPanel.Visibility = status.GitAvailable && !view.IsInitialized ? Visibility.Visible : Visibility.Collapsed;
        CommitPanel.Visibility = status.GitAvailable && view.IsInitialized ? Visibility.Visible : Visibility.Collapsed;
    }

    private void FillHistory(IEnumerable<VcsCommitItem> commits)
    {
        _commits.Clear();
        foreach (var commit in commits)
        {
            _commits.Add(commit);
        }

        HistoryCountText.Text = $"{_commits.Count} 条";
        HistoryEmptyText.Visibility = _commits.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void FillEvents(IEnumerable<VcsEventItem> events)
    {
        _events.Clear();
        foreach (var entry in events)
        {
            _events.Add(entry);
        }

        EventsCountText.Text = $"{_events.Count} 条";
        EventsEmptyText.Visibility = _events.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    // ---------------------------------------------------------------------------------------
    // Init / commit
    // ---------------------------------------------------------------------------------------

    private async void OnInitClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        var projectId = _project.Id;
        SetBusy(true);
        PanelStatusText.Text = "正在创建版本库…";

        try
        {
            var status = await Task.Run(() => App.Core.VcsInit(projectId));
            PanelStatusText.Text = $"版本库已初始化：{VcsText.ShortHash(status.Head)} · {status.Commits} 个提交。";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持版本控制（需要 core 0.20.0）。";
            SetBusy(false);
            return;
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"初始化版本库失败：{ex.Message}";
            SetBusy(false);
            return;
        }

        SetBusy(false);
        await RefreshAsync();
    }

    private async void OnCommitClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        var projectId = _project.Id;
        var message = CommitMessageBox.Text.Trim();
        SetBusy(true);
        PanelStatusText.Text = "正在提交草稿…";

        try
        {
            var result = await Task.Run(() => App.Core.VcsCommit(projectId, message));
            if (result.Created && result.Commit is not null)
            {
                PanelStatusText.Text = $"已提交 {VcsText.ShortHash(result.Commit.ShortHash)}：{VcsText.CommitMessage(result.Commit.Message)}";
                CommitMessageBox.Text = string.Empty;
            }
            else if (result.Commit is not null)
            {
                PanelStatusText.Text = $"没有新变更，仍停留在 {VcsText.ShortHash(result.Commit.ShortHash)}。";
            }
            else
            {
                PanelStatusText.Text = "没有新变更，未创建提交。";
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持版本控制（需要 core 0.20.0）。";
            SetBusy(false);
            return;
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"提交失败：{ex.Message}";
            SetBusy(false);
            return;
        }

        SetBusy(false);
        await RefreshAsync();
    }

    // ---------------------------------------------------------------------------------------
    // Diff / restore
    // ---------------------------------------------------------------------------------------

    private async void OnDiffClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        if (sender is not FrameworkElement { DataContext: VcsCommitItem item })
        {
            return;
        }

        var projectId = _project.Id;
        SetBusy(true);
        DiffMetaText.Text = $"正在读取 {item.HashShort} 的差异…";

        try
        {
            var diff = await Task.Run(() => App.Core.VcsDiff(projectId, item.Hash));
            DiffText.Text = string.IsNullOrWhiteSpace(diff.Patch) ? "这条提交没有可显示的差异。" : diff.Patch;
            DiffMetaText.Text = diff.Truncated
                ? $"{VcsText.ShortHash(diff.Hash)} · 差异过大，已截断"
                : $"{VcsText.ShortHash(diff.Hash)} · 完整差异";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            DiffText.Text = "当前原生核心不支持版本控制（需要 core 0.20.0）。";
            DiffMetaText.Text = string.Empty;
        }
        catch (Exception ex)
        {
            DiffText.Text = $"读取差异失败：{ex.Message}";
            DiffMetaText.Text = string.Empty;
        }
        finally
        {
            SetBusy(false);
        }
    }

    private async void OnRestoreClick(object sender, RoutedEventArgs e)
    {
        if (_project is null || _busy)
        {
            return;
        }

        if (sender is not FrameworkElement { DataContext: VcsCommitItem item })
        {
            return;
        }

        var dialog = new ContentDialog
        {
            XamlRoot = this.XamlRoot,
            Title = "恢复到历史版本？",
            Content = $"将把课题草稿恢复到 {item.HashShort}「{item.Message}」。\n\n"
                + "恢复前会先给当前状态做一次安全提交，所以现在的草稿不会丢失；恢复也不会删除后来新增的草稿。",
            PrimaryButtonText = "恢复",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
        };

        if (await dialog.ShowAsync() != ContentDialogResult.Primary)
        {
            return;
        }

        var projectId = _project.Id;
        SetBusy(true);
        PanelStatusText.Text = $"正在恢复到 {item.HashShort}…";

        try
        {
            var result = await Task.Run(() => App.Core.VcsRestore(projectId, item.Hash));
            if (!result.Restored)
            {
                PanelStatusText.Text = $"{VcsText.ShortHash(item.Hash)} 没有需要恢复的变化。";
                SetBusy(false);
                return;
            }

            var safety = result.SafetyCommit is null
                ? string.Empty
                : $" 恢复前的状态已存入 {VcsText.ShortHash(result.SafetyCommit.Hash)}。";
            PanelStatusText.Text = $"已恢复到 {VcsText.ShortHash(result.Hash)}，写回 {result.Drafts} 篇草稿。{safety}";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持版本控制（需要 core 0.20.0）。";
            SetBusy(false);
            return;
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"恢复失败：{ex.Message}";
            SetBusy(false);
            return;
        }

        SetBusy(false);
        await RefreshAsync();
    }

    // ---------------------------------------------------------------------------------------
    // Shared
    // ---------------------------------------------------------------------------------------

    private void SetBusy(bool busy)
    {
        _busy = busy;
        RefreshButton.IsEnabled = !busy;
        InitButton.IsEnabled = !busy;
        CommitButton.IsEnabled = !busy;
        CommitMessageBox.IsEnabled = !busy;
    }

    private static Brush ResourceBrush(string key) =>
        (Brush)Application.Current.Resources[key];
}
