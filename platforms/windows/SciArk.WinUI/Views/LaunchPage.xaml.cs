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
    private bool _bootstrapOk;
    private bool _storageVisible;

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
            case "radar":
            case "writing":
                var preview = Environment.GetEnvironmentVariable("SCIARK_WINUI_PREVIEW");
                NavigateToWorkspace(
                    new ProjectSummary
                    {
                        Id = "preview-project",
                        Title = "城市河流微塑料的沉降通量",
                        Field = "环境科学 · 城市水环境",
                        Question = "城市河段的微塑料沉降通量如何随降雨事件变化？",
                        Summary = "以三条城市河段为对象，结合降雨前后采样与沉积物通量估算。",
                        ResearchType = "empirical",
                        Stage = "data",
                        UpdatedAt = DateTimeOffset.Now.AddHours(-3).ToString("O")
                    },
                    initialModuleNumber: preview switch
                    {
                        "radar" => "02",
                        "writing" => "06",
                        _ => null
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
        HideStorageBanner();
        _cards.Clear();
        _bootstrapOk = false;

        try
        {
            _status = await Task.Run(() => App.Core.Probe());
            ApplyStatus(_status);

            if (_status.IsReady)
            {
                try
                {
                    var bootstrap = await Task.Run(() => App.Core.Bootstrap());
                    var ordered = bootstrap.Projects
                        .OrderByDescending(project => ParseTimestamp(project.UpdatedAt))
                        .ThenBy(project => project.Title, StringComparer.CurrentCulture);
                    foreach (var project in ordered)
                    {
                        _cards.Add(new ProjectCardItem(project));
                    }

                    _bootstrapOk = true;
                    EmptyStateTitle.Text = "还没有课题";
                    DataDirText.Text = bootstrap.DataDir;
                    ContractText.Text = $"contract {_status.Version?.Contract.ToString() ?? "?"} · core {_status.Version?.Version ?? "?"}";
                    ProjectCountText.Text = $"{_cards.Count} 个";
                }
                catch (NativeCoreException ex) when (ex.IsStorageError)
                {
                    // The database is the one thing the client cannot paper over: keep the launcher
                    // usable (core is loaded) and offer an explicit, retryable recovery path.
                    ShowStorageError(ex);
                }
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
            EmptyStateTitle.Text = "还没有课题";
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
        EmptyStateTitle.Text = "NativeCore 尚未就绪";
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

        if (_storageVisible)
        {
            // The banner explains the failure; the empty state must still say why the list is
            // empty instead of looking like a brand-new library.
            EmptyState.Visibility = hasCards ? Visibility.Collapsed : Visibility.Visible;
            if (!hasCards)
            {
                EmptyStateTitle.Text = "课题库暂时无法读取";
                EmptyStateText.Text = "请按上方提示选择一个可写的数据目录后重试。";
                ProjectCountText.Text = "—";
            }

            return;
        }

        EmptyState.Visibility = hasCards ? Visibility.Collapsed : Visibility.Visible;

        if (_status.IsReady && _bootstrapOk)
        {
            ProjectCountText.Text = $"{_cards.Count} 个";
        }
        else if (_status.IsReady && !hasCards)
        {
            EmptyStateText.Text = "课题库暂时无法读取。请查看上方错误后重试。";
        }
    }

    private void ShowStorageError(NativeCoreException exception)
    {
        var info = exception.StorageInfo;
        var fallback = DataDirectoryPreference.DescribeCurrentTarget();
        var dataDir = FirstNonEmpty(info?.DataDir, fallback.DataDir);
        var dbPath = FirstNonEmpty(info?.DbPath, fallback.DbPath);
        var storage = info?.Storage;

        StorageDataDirText.Text = dataDir;
        StorageDbPathText.Text = dbPath;
        StorageKindText.Text = storage?.Kind switch
        {
            "permission_denied" => "权限被拒绝",
            "open_failed" => "无法打开数据库",
            "schema_missing" => "数据库结构缺失",
            "query_failed" => "查询失败",
            _ => "存储错误"
        };

        var writableText = storage?.Writable switch
        {
            true => "可写",
            false => "不可写",
            _ => "未知（核心未提供 error.data）"
        };
        var dbExistsText = storage?.DbExists switch
        {
            true => "数据库文件已存在",
            false => "数据库文件尚未创建",
            _ => string.Empty
        };
        StorageWritableText.Text = string.IsNullOrEmpty(dbExistsText)
            ? writableText
            : $"{writableText} · {dbExistsText}";

        var detail = string.IsNullOrWhiteSpace(exception.Message)
            ? "核心没有返回更多细节。"
            : exception.Message;
        StorageDetailText.Text = info is null
            ? $"{detail}\n（该核心未返回结构化 error.data，路径按当前 SCIARK_DATA_DIR / SCIARK_DB_PATH 推导。）"
            : $"{detail}\n（来自核心 error.data）";

        StorageExplanationText.Text = storage?.Kind == "permission_denied"
            ? "核心没有写入该目录的权限。常见原因是受控文件夹访问（Windows 安全中心）、OneDrive 同步或目录 ACL；请选择一个可写目录后重试，不需要重启应用。"
            : "核心无法打开或写入本地 SQLite 数据库。这通常来自目录权限、受控文件夹访问（Windows 安全中心）或磁盘占用；请选择一个可写目录后重试，不需要重启应用。";

        var saved = DataDirectoryPreference.LoadSaved();
        StorageChoiceNote.Text = saved is null
            ? $"所选目录会记录在 {DataDirectoryPreference.PreferenceFilePath}，并通过 SCIARK_DATA_DIR 交给核心。"
            : $"已记住的目录：{saved}\n记录位置：{DataDirectoryPreference.PreferenceFilePath}";
        ResetStorageButton.Visibility = DataDirectoryPreference.HasSavedPreference
            ? Visibility.Visible
            : Visibility.Collapsed;

        var fallbackProjects = info?.Projects ?? [];
        if (fallbackProjects.Count > 0)
        {
            // Recent records from the project index stay visible even when SQLite cannot open;
            // opening one surfaces the same actionable storage error instead of an empty page.
            _cards.Clear();
            foreach (var project in fallbackProjects)
            {
                _cards.Add(new ProjectCardItem(project, recentFallback: true));
            }

            RecentList.Visibility = Visibility.Visible;
            EmptyState.Visibility = Visibility.Collapsed;

            var titles = string.Join("、", fallbackProjects.Take(5).Select(project => project.Title));
            StorageFallbackText.Text = fallbackProjects.Count > 5
                ? $"最近记录中还有 {fallbackProjects.Count} 个课题：{titles} 等。数据库恢复后会重新出现。"
                : $"最近记录中还有 {fallbackProjects.Count} 个课题：{titles}。数据库恢复后会重新出现。";
            StorageFallbackText.Visibility = Visibility.Visible;
            ProjectCountText.Text = $"{fallbackProjects.Count} 个（最近记录）";
        }
        else
        {
            StorageFallbackText.Visibility = Visibility.Collapsed;
            ProjectCountText.Text = "—";
        }

        DataDirText.Text = dataDir;
        ContractText.Text = $"contract {_status.Version?.Contract.ToString() ?? "?"} · 存储需处理";
        _storageVisible = true;
        StorageBanner.Visibility = Visibility.Visible;
        EmptyState.Visibility = Visibility.Collapsed;
    }

    private void HideStorageBanner()
    {
        _storageVisible = false;
        StorageBanner.Visibility = Visibility.Collapsed;
        StorageFallbackText.Visibility = Visibility.Collapsed;
    }

    private static string FirstNonEmpty(string? first, string second)
    {
        return string.IsNullOrWhiteSpace(first) ? second : first;
    }

    private void SetBusy(bool busy)
    {
        _busy = busy;
        // Creating/opening stays available even when the core is missing: the action explains the
        // problem inline (and the banner lists the paths) instead of leaving a dead button behind.
        NewProjectButton.IsEnabled = !busy;
        OpenProjectButton.IsEnabled = !busy;
        RetryButton.IsEnabled = !busy;
        ChooseDataDirButton.IsEnabled = !busy;
        RetryStorageButton.IsEnabled = !busy;
        ResetStorageButton.IsEnabled = !busy;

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

    private async void OnChooseDataDirClick(object sender, RoutedEventArgs e)
    {
        if (_busy)
        {
            return;
        }

        HideOperationError();

        try
        {
            if (App.MainWindow is null)
            {
                ShowOperationError("窗口尚未就绪，无法打开目录选择器。");
                return;
            }

            var picker = new FolderPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

            var folder = await picker.PickSingleFolderAsync();
            if (folder is null)
            {
                return;
            }

            if (!DataDirectoryPreference.TryValidateWritable(folder.Path, out var validationError))
            {
                ShowOperationError($"无法使用该目录：{validationError}");
                return;
            }

            var saved = DataDirectoryPreference.TrySave(folder.Path, out var saveError);
            DataDirectoryPreference.Apply(folder.Path);

            // The core resolves SCIARK_DATA_DIR on every call, so a fresh probe + bootstrap is enough.
            App.Core.Probe();
            await RefreshAsync();

            if (!saved)
            {
                ShowOperationError($"已切换到该目录，但偏好未能保存（{saveError}）；下次启动需要重新选择。");
            }
        }
        catch (Exception ex)
        {
            ShowOperationError($"选择数据目录失败：{ex.Message}");
        }
    }

    private async void OnResetStorageClick(object sender, RoutedEventArgs e)
    {
        if (_busy)
        {
            return;
        }

        if (!DataDirectoryPreference.TryClear(out var clearError))
        {
            ShowOperationError($"无法清除已记住的目录：{clearError}");
            return;
        }

        DataDirectoryPreference.ResetEnvironment();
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
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowFormError("课题数据库当前不可写，课题未创建。请关闭表单，在启动页选择可写数据目录后重试。");
            ShowStorageError(ex);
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
            catch (NativeCoreException ex) when (ex.IsStorageError)
            {
                ShowStorageError(ex);
                ShowOperationError("课题数据库无法打开，课题未打开。请先选择可写数据目录后重试。");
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
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowStorageError(ex);
            ShowOperationError("课题数据库无法打开，课题未打开。请先选择可写数据目录后重试。");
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

    private void NavigateToWorkspace(ProjectSummary project, string? descriptorPath = null, string? initialModuleNumber = null)
    {
        Frame.Navigate(typeof(ResearchDeskPage), new WorkspaceNavigationArgs(project, descriptorPath, initialModuleNumber));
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
