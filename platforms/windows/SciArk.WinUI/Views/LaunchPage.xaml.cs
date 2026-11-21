using System.Collections.ObjectModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Pickers;

namespace SciArk.WinUI.Views;

/// <summary>
/// Launcher: recent projects, new-project form and <c>.sciarkproj</c> import. All core access is
/// marshalled to the thread pool so the UI stays responsive, and every failure is rendered in the
/// page (banner or inline error) instead of escaping as an unhandled exception.
/// </summary>
public sealed partial class LaunchPage : Page
{
    private readonly ObservableCollection<ProjectCardItem> _cards = new();
    private NativeCoreStatus _status = NativeCoreStatus.Unknown([]);
    private bool _busy;
    private bool _creating;

    public LaunchPage()
    {
        InitializeComponent();
    }

    public ObservableCollection<ProjectCardItem> Cards => _cards;

    protected override async void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        await RefreshAsync();
#if DEBUG
        await ApplyDesignPreviewAsync();
#endif
    }

#if DEBUG
    /// <summary>
    /// Debug-only design preview: the workspace shell and the new-project form can be inspected
    /// without a deployed <c>sciark_core.dll</c> (start with SCIARK_WINUI_PREVIEW=workspace|form).
    /// Never compiled into Release builds.
    /// </summary>
    private async Task ApplyDesignPreviewAsync()
    {
        switch (Environment.GetEnvironmentVariable("SCIARK_WINUI_PREVIEW"))
        {
            case "form":
                await OpenCreateFormAsync();
                break;
            case "workspace":
                NavigateToWorkspace(new ProjectSummary
                {
                    Id = "preview-project",
                    Title = "城市河流微塑料的沉降通量",
                    Field = "环境科学 · 城市水环境",
                    Question = "城市河段的微塑料沉降通量如何随降雨事件变化？",
                    Summary = "以三条城市河段为对象，结合降雨前后采样与沉积物通量估算。",
                    ResearchType = "empirical",
                    Stage = "data",
                    UpdatedAt = DateTimeOffset.Now.AddHours(-3).ToString("O")
                });
                break;
        }
    }
#endif

    // ---------------------------------------------------------------------------------------
    // Loading and core status
    // ---------------------------------------------------------------------------------------

    private async Task RefreshAsync()
    {
        if (_busy)
        {
            return;
        }

        SetBusy(true);
        HideOperationError();

        try
        {
            _status = await Task.Run(() => App.Core.Probe());
            ApplyStatus(_status);
            _cards.Clear();

            if (_status.IsReady)
            {
                var bootstrap = await Task.Run(() => App.Core.Bootstrap());
                var ordered = bootstrap.Projects
                    .OrderByDescending(project => ParseTimestamp(project.UpdatedAt))
                    .ThenBy(project => project.Title, StringComparer.CurrentCulture);
                foreach (var project in ordered)
                {
                    _cards.Add(new ProjectCardItem(project));
                }

                DataDirText.Text = bootstrap.DataDir;
                ContractText.Text = $"核心 {bootstrap.Settings.Theme} · locale {bootstrap.Settings.Locale}";
                ProjectCountText.Text = $"{_cards.Count} 个";
            }
            else
            {
                ProjectCountText.Text = "—";
                DataDirText.Text = string.Empty;
            }
        }
        catch (NativeCoreUnavailableException)
        {
            ApplyMissingCore();
            ShowOperationError("找不到原生核心 sciark_core.dll。请按 README 复制 DLL 后点击「重新检测核心」。");
        }
        catch (NativeCoreException ex)
        {
            ShowOperationError($"核心返回错误（{ex.Code}）：{ex.Message}");
        }
        catch (NativeCoreInvocationException ex)
        {
            ShowOperationError(ex.Message);
        }
        catch (Exception ex)
        {
            ShowOperationError($"读取课题列表失败：{ex.Message}");
        }
        finally
        {
            UpdateListState();
            SetBusy(false);
        }
    }

    private void ApplyStatus(NativeCoreStatus status)
    {
        StatusPillText.Text = status.ShortLabel;

        if (status.IsReady)
        {
            StatusPill.Background = ResourceBrush("PineSoftBrush");
            StatusDot.Fill = ResourceBrush("PineBrush");
            StatusPillText.Foreground = ResourceBrush("PineDeepBrush");
            CoreBanner.Visibility = Visibility.Collapsed;
            ContractText.Text = $"contract {status.Version?.Contract.ToString() ?? "?"} · core {status.Version?.Version ?? "?"}";
            EmptyStateText.Text = "新建一个课题，或打开现有的 .sciarkproj 文件。";
            return;
        }

        if (status.State == NativeCoreState.Failed)
        {
            StatusPill.Background = ResourceBrush("RedSoftBrush");
            StatusDot.Fill = ResourceBrush("RedBrush");
            StatusPillText.Foreground = ResourceBrush("RedBrush");
            CoreBannerTitle.Text = "NativeCore 加载失败";
        }
        else
        {
            StatusPill.Background = ResourceBrush("GoldSoftBrush");
            StatusDot.Fill = ResourceBrush("GoldBrush");
            StatusPillText.Foreground = ResourceBrush("InkSoftBrush");
            CoreBannerTitle.Text = "NativeCore 尚未就绪";
        }

        CoreBanner.Visibility = Visibility.Visible;
        CoreBannerMessage.Text = status.Message
                                 ?? "请构建 Rust 核心并把 sciark_core.dll 复制到应用目录。";
        CorePathsText.Text = string.Join(Environment.NewLine, status.SearchPaths.Select(path => $"· {path}"));
        ContractText.Text = "等待 NativeCore";
        EmptyStateText.Text = "课题列表需要 NativeCore。请先完成核心部署，再点击「重新检测核心」。";
    }

    private void ApplyMissingCore()
    {
        _status = App.Core.Status;
        ApplyStatus(_status);
    }

    private void UpdateListState()
    {
        var hasCards = _cards.Count > 0;
        RecentList.Visibility = hasCards ? Visibility.Visible : Visibility.Collapsed;
        EmptyState.Visibility = hasCards ? Visibility.Collapsed : Visibility.Visible;

        if (_status.IsReady)
        {
            ProjectCountText.Text = $"{_cards.Count} 个";
        }
    }

    private void SetBusy(bool busy)
    {
        _busy = busy;
        // Creating/opening stays available even when the core is missing: the action explains the
        // problem inline (and the banner lists the paths) instead of leaving a dead button behind.
        NewProjectButton.IsEnabled = !busy;
        OpenProjectButton.IsEnabled = !busy;
        RetryButton.IsEnabled = !busy;

        if (busy)
        {
            StatusPillText.Text = "正在连接 NativeCore…";
        }
    }

    private static DateTimeOffset ParseTimestamp(string? value)
    {
        return DateTimeOffset.TryParse(value, out var parsed) ? parsed : DateTimeOffset.MinValue;
    }

    // ---------------------------------------------------------------------------------------
    // Actions
    // ---------------------------------------------------------------------------------------

    private async void OnRetryClick(object sender, RoutedEventArgs e)
    {
        // Reset before probing so a DLL copied after the first attempt can be picked up.
        App.Core.Probe();
        await RefreshAsync();
    }

    private async void OnNewProjectClick(object sender, RoutedEventArgs e)
    {
        await OpenCreateFormAsync();
    }

    private async Task OpenCreateFormAsync()
    {
        ResetCreateForm();
        NewProjectOverlay.Visibility = Visibility.Visible;
        await Task.Yield();
        TitleBox.Focus(FocusState.Programmatic);
    }

    private void OnCancelCreateClick(object sender, RoutedEventArgs e)
    {
        if (_creating)
        {
            return;
        }

        HideNewProjectOverlay();
    }

    private async void OnCreateProjectClick(object sender, RoutedEventArgs e)
    {
        if (_creating)
        {
            return;
        }

        var title = TitleBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(title))
        {
            ShowFormError("请先填写课题标题。");
            TitleBox.Focus(FocusState.Programmatic);
            return;
        }

        HideFormError();
        SetCreating(true);

        var request = new CreateProjectRequest
        {
            Title = title,
            Field = FieldBox.Text.Trim(),
            Question = QuestionBox.Text.Trim(),
            Summary = string.Empty,
            ResearchType = SelectedTag(ResearchTypeBox, "empirical"),
            Stage = SelectedTag(StageBox, "question")
        };

        try
        {
            var project = await Task.Run(() => App.Core.CreateProject(request));
            HideNewProjectOverlay();
            _cards.Insert(0, new ProjectCardItem(project));
            UpdateListState();
            NavigateToWorkspace(project);
        }
        catch (NativeCoreUnavailableException)
        {
            ShowFormError("找不到原生核心 sciark_core.dll，课题未创建。");
            ApplyMissingCore();
        }
        catch (NativeCoreException ex)
        {
            ShowFormError($"核心返回错误（{ex.Code}）：{ex.Message}");
        }
        catch (NativeCoreInvocationException ex)
        {
            ShowFormError(ex.Message);
        }
        catch (Exception ex)
        {
            ShowFormError($"创建课题失败：{ex.Message}");
        }
        finally
        {
            SetCreating(false);
        }
    }

    private async void OnOpenProjectFileClick(object sender, RoutedEventArgs e)
    {
        HideOperationError();

        try
        {
            var picker = new FileOpenPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            picker.FileTypeFilter.Add(ProjectFileDescriptor.FileExtension);

            if (App.MainWindow is null)
            {
                ShowOperationError("窗口尚未就绪，无法打开文件选择器。");
                return;
            }

            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

            var file = await picker.PickSingleFileAsync();
            if (file is null)
            {
                return;
            }

            var descriptor = ProjectFileReader.Read(file.Path);
            SetBusy(true);

            try
            {
                var project = await Task.Run(() => App.Core.OpenProject(descriptor.Project.Id));
                NavigateToWorkspace(project, file.Path);
            }
            catch (NativeCoreException ex) when (ex.Code == "not_found")
            {
                ShowOperationError(
                    $"课题文件「{descriptor.Project.Title}」有效，但本地核心数据库里没有这个课题。请先在原应用中打开一次以完成迁移，或新建一个课题。");
            }
        }
        catch (ProjectFileException ex)
        {
            ShowOperationError(ex.Message);
        }
        catch (NativeCoreUnavailableException)
        {
            ApplyMissingCore();
            ShowOperationError("找不到原生核心 sciark_core.dll。请按 README 复制 DLL 后重新检测。");
        }
        catch (NativeCoreException ex)
        {
            ShowOperationError($"核心返回错误（{ex.Code}）：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowOperationError($"打开课题文件失败：{ex.Message}");
        }
        finally
        {
            SetBusy(false);
        }
    }

    private async void OnProjectCardClick(object sender, RoutedEventArgs e)
    {
        if (_busy || sender is not Button { DataContext: ProjectCardItem item })
        {
            return;
        }

        HideOperationError();
        SetBusy(true);
        try
        {
            var project = await Task.Run(() => App.Core.OpenProject(item.Id));
            NavigateToWorkspace(project);
        }
        catch (NativeCoreUnavailableException)
        {
            ApplyMissingCore();
            ShowOperationError("找不到原生核心 sciark_core.dll。");
        }
        catch (NativeCoreException ex)
        {
            ShowOperationError($"无法打开课题（{ex.Code}）：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowOperationError($"打开课题失败：{ex.Message}");
        }
        finally
        {
            SetBusy(false);
        }
    }

    private void OnCopyPathsClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var package = new DataPackage();
            package.SetText(string.Join(Environment.NewLine, _status.SearchPaths));
            Clipboard.SetContent(package);
            ShowOperationError("搜索路径已复制到剪贴板。");
        }
        catch (Exception ex)
        {
            ShowOperationError($"复制失败：{ex.Message}");
        }
    }

    // ---------------------------------------------------------------------------------------
    // Navigation and form helpers
    // ---------------------------------------------------------------------------------------

    private void NavigateToWorkspace(ProjectSummary project, string? descriptorPath = null)
    {
        Frame.Navigate(typeof(WorkspacePage), new WorkspaceNavigationArgs(project, descriptorPath));
    }

    private void ResetCreateForm()
    {
        TitleBox.Text = string.Empty;
        FieldBox.Text = string.Empty;
        QuestionBox.Text = string.Empty;
        ResearchTypeBox.SelectedIndex = 0;
        StageBox.SelectedIndex = 0;
        HideFormError();
        SetCreating(false);
    }

    private void HideNewProjectOverlay()
    {
        NewProjectOverlay.Visibility = Visibility.Collapsed;
    }

    private void SetCreating(bool creating)
    {
        _creating = creating;
        CreateButton.IsEnabled = !creating;
        CancelCreateButton.IsEnabled = !creating;
        TitleBox.IsEnabled = !creating;
        FieldBox.IsEnabled = !creating;
        QuestionBox.IsEnabled = !creating;
        ResearchTypeBox.IsEnabled = !creating;
        StageBox.IsEnabled = !creating;
        CreateProgress.IsActive = creating;
        CreateProgress.Visibility = creating ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ShowFormError(string message)
    {
        FormErrorText.Text = message;
        FormErrorText.Visibility = Visibility.Visible;
    }

    private void HideFormError()
    {
        FormErrorText.Visibility = Visibility.Collapsed;
    }

    private void ShowOperationError(string message)
    {
        OpErrorText.Text = message;
        OpErrorBar.Visibility = Visibility.Visible;
    }

    private void HideOperationError()
    {
        OpErrorBar.Visibility = Visibility.Collapsed;
    }

    private static string SelectedTag(ComboBox comboBox, string fallback)
    {
        return comboBox.SelectedItem is ComboBoxItem { Tag: string tag } && !string.IsNullOrWhiteSpace(tag)
            ? tag
            : fallback;
    }

    private static Microsoft.UI.Xaml.Media.Brush ResourceBrush(string key)
    {
        return (Microsoft.UI.Xaml.Media.Brush)Application.Current.Resources[key];
    }
}
