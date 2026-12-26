using System.Collections.ObjectModel;
using System.Diagnostics;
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
    private string _dataDir = string.Empty;

    private const string DefaultWorkspaceDirHint =
        "留空则使用默认目录 <数据目录>/projects/<课题ID>（数据目录见启动页「核心与数据」卡片）。这里保存本课题的导出文件、附件与任务产物；文件夹不存在时会在创建课题时自动创建。";

    // 0.24.0 GitHub Release updates: auto-check runs at most once per process (the page is not
    // cached, so returning from a project reloads settings but keeps the last check result out of
    // the way until the user asks again).
    private static bool _autoCheckedThisProcess;
    private const string OlderCoreUpdateHint = "原生内核尚未包含 GitHub Release 更新检查（需要 0.24.0）。";
    private const string NoDownloadUrlMessage = "该更新源未提供下载地址（仅 GitHub Release 来源支持下载）。";
    private bool _updateSupported;
    private bool _updateChecking;
    private bool _updateDownloading;
    private bool _updateInstalling;
    private bool _updateCanDownload;
    private bool _updateInstallReady;
    private UpdateCheckResult? _updateResult;
    private UpdateDownloadResult? _downloadedUpdate;
    private string? _updateReleaseUrl;

    public LaunchPage()
    {
        InitializeComponent();
    }

    public ObservableCollection<ProjectCardItem> Cards => _cards;

    protected override async void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        await RefreshAsync();
        await InitializeUpdateAsync();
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
        _legacyProject = null;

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
                    _legacyProject = ordered.FirstOrDefault();

                    _bootstrapOk = true;
                    EmptyStateTitle.Text = "还没有课题";
                    _dataDir = bootstrap.DataDir;
                    DataDirText.Text = bootstrap.DataDir;
                    WorkspaceDirHintText.Text = BuildWorkspaceDirHint();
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
                _dataDir = string.Empty;
                WorkspaceDirHintText.Text = BuildWorkspaceDirHint();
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
        _dataDir = dataDir;
        WorkspaceDirHintText.Text = BuildWorkspaceDirHint();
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

        var workspaceDir = WorkspaceDirBox.Text.Trim();
        if (workspaceDir.Length > 0 && !Path.IsPathFullyQualified(workspaceDir))
        {
            ShowFormError("项目文件夹必须是绝对路径");
            WorkspaceDirBox.Focus(FocusState.Programmatic);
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
            Stage = SelectedTag(StageBox, "question"),
            WorkspaceDir = workspaceDir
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
            _legacyProject = project;
            if (LegacyWorkspaceButton is not null)
            {
                ToolTipService.SetToolTip(LegacyWorkspaceButton, LegacyWorkspaceTooltip(project));
            }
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
    // Updates (0.24.0): GitHub Release source, verified download and staged install.
    //
    // The core owns manifest parsing, source resolution and the version comparison; this page
    // streams the asset, verifies size + SHA-256 in UpdateDownloader, extracts it inside the
    // staging root (UpdateStaging) and only starts the new executable after explicit consent.
    // ---------------------------------------------------------------------------------------

    private async Task InitializeUpdateAsync()
    {
        _updateSupported = false;
        _updateResult = null;
        _downloadedUpdate = null;
        _updateReleaseUrl = null;
        _updateCanDownload = false;
        _updateInstallReady = false;
        UpdateCard.Visibility = Visibility.Visible;
        HideUpdateError();
        SetUpdateStatus(string.Empty);
        UpdateProgressBar.Visibility = Visibility.Collapsed;
        UpdateMetaText.Visibility = Visibility.Collapsed;
        UpdateAssetText.Visibility = Visibility.Collapsed;
        UpdateNotesBorder.Visibility = Visibility.Collapsed;
        UpdateDownloadButton.Visibility = Visibility.Collapsed;
        UpdateInstallButton.Visibility = Visibility.Collapsed;
        UpdateOpenReleaseButton.Visibility = Visibility.Collapsed;

        if (!App.Core.Status.IsReady)
        {
            try
            {
                App.Core.Probe();
            }
            catch (Exception)
            {
                // The status card already explains a missing core; the update card stays idle.
            }
        }

        if (!App.Core.Status.IsReady)
        {
            UpdateHeadlineText.Text = "核心尚未就绪，暂时无法检查更新。";
            SetUpdateButtonsEnabled();
            return;
        }

        // A ready core may still predate the update RPCs (core < 0.15.0); GetUpdateSettingsAsync
        // below answers unknown_method in that case, so mark supported only after it succeeds.
        var settings = UpdateSettings.CreateDefault();
        try
        {
            settings = await App.Core.GetUpdateSettingsAsync();
            _updateSupported = true;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            UpdateHeadlineText.Text = OlderCoreUpdateHint;
            SetUpdateButtonsEnabled();
            return;
        }
        catch (Exception ex)
        {
            UpdateHeadlineText.Text = "无法读取更新设置。";
            ShowUpdateError("读取更新设置失败：" + ex.Message);
            SetUpdateButtonsEnabled();
            return;
        }

        ApplyUpdateSettings(settings);
        UpdateHeadlineText.Text = "尚未检查更新";
        SetUpdateButtonsEnabled();

        if (settings.AutoCheck && !_autoCheckedThisProcess)
        {
            _autoCheckedThisProcess = true;
            await RunUpdateCheckAsync(automatic: true, autoDownload: settings.AutoUpdate);
        }
    }

    private void ApplyUpdateSettings(UpdateSettings settings)
    {
        // 空仓库在 UI 上以默认仓库占位；保存时把默认仓库显式存入 core，后续检查即可省略。
        UpdateGithubRepoBox.Text = settings.NormalizedGithubRepo.Length == 0
            ? UpdateDownloadRules.DefaultGithubRepo
            : settings.NormalizedGithubRepo;
        UpdateManifestBox.Text = settings.NormalizedManifestUrl;
        UpdateAutoCheckBox.IsChecked = settings.AutoCheck;
        UpdateAutoUpdateBox.IsChecked = settings.AutoUpdate;
    }

    private string SelectedGithubRepo()
    {
        var text = UpdateGithubRepoBox.Text.Trim();
        return text.Length == 0 ? UpdateDownloadRules.DefaultGithubRepo : text;
    }

    private async void OnUpdateSaveSettingsClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await SaveUpdateSettingsAsync(showConfirmation: true);
        }
        catch (NativeCoreUnavailableException ex)
        {
            ShowUpdateError(ex.Message);
        }
        catch (Exception ex)
        {
            ShowUpdateError("保存更新设置失败：" + ex.Message);
        }
    }

    private async Task<bool> SaveUpdateSettingsAsync(bool showConfirmation)
    {
        if (!_updateSupported)
        {
            return false;
        }

        var repo = UpdateGithubRepoBox.Text.Trim();
        if (UpdateDownloadRules.ValidateGithubRepo(repo) is { } repoError)
        {
            ShowUpdateError(repoError);
            return false;
        }

        var manifest = UpdateManifestBox.Text.Trim();
        if (manifest.Length > UpdateSettings.MaxManifestUrlLength)
        {
            ShowUpdateError($"更新源地址最长 {UpdateSettings.MaxManifestUrlLength} 个字符。");
            return false;
        }

        HideUpdateError();
        try
        {
            var request = new UpdateSettingsRequest
            {
                ManifestUrl = manifest,
                GithubRepo = repo,
                AutoCheck = UpdateAutoCheckBox.IsChecked == true,
                AutoUpdate = UpdateAutoUpdateBox.IsChecked == true
            };
            var saved = await App.Core.SaveUpdateSettingsAsync(request);
            ApplyUpdateSettings(saved);
            if (showConfirmation)
            {
                SetUpdateStatus("更新设置已保存。");
            }

            return true;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowUpdateError(OlderCoreUpdateHint);
            return false;
        }
        catch (NativeCoreException ex)
        {
            ShowUpdateError("保存更新设置失败：" + ex.Message);
            return false;
        }
        catch (NativeCoreInvocationException ex)
        {
            ShowUpdateError("保存更新设置失败：" + ex.Message);
            return false;
        }
    }

    private async void OnUpdateCheckClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await RunUpdateCheckAsync(automatic: false, autoDownload: UpdateAutoUpdateBox.IsChecked == true);
        }
        catch (Exception ex)
        {
            ShowUpdateError("检查更新失败：" + ex.Message);
        }
    }

    private async Task RunUpdateCheckAsync(bool automatic, bool autoDownload)
    {
        if (!_updateSupported || _updateChecking || _updateDownloading || _updateInstalling)
        {
            return;
        }

        _updateChecking = true;
        HideUpdateError();
        _updateResult = null;
        _downloadedUpdate = null;
        _updateCanDownload = false;
        _updateInstallReady = false;
        _updateReleaseUrl = null;
        UpdateDownloadButton.Visibility = Visibility.Collapsed;
        UpdateInstallButton.Visibility = Visibility.Collapsed;
        UpdateOpenReleaseButton.Visibility = Visibility.Collapsed;
        UpdateMetaText.Visibility = Visibility.Collapsed;
        UpdateAssetText.Visibility = Visibility.Collapsed;
        UpdateNotesBorder.Visibility = Visibility.Collapsed;
        UpdateHeadlineText.Text = automatic ? "正在后台检查更新…" : "正在检查更新…";
        UpdateProgressBar.IsIndeterminate = true;
        UpdateProgressBar.Value = 0;
        UpdateProgressBar.Visibility = Visibility.Visible;
        SetUpdateButtonsEnabled();

        var manifest = UpdateManifestBox.Text.Trim();
        var repo = SelectedGithubRepo();
        try
        {
            var result = await App.Core.CheckUpdateAsync(manifest, "windows", "auto", refresh: false, githubRepo: repo);
            _updateResult = result;
            ShowUpdateResult(result);

            if (result.Available && autoDownload)
            {
                var downloadIssue = DescribeDownloadEligibility(result);
                if (downloadIssue is null)
                {
                    _updateChecking = false;
                    SetUpdateButtonsEnabled();
                    await StartUpdateDownloadAsync(result);
                    return;
                }

                SetUpdateStatus($"发现新版本，但无法自动下载：{downloadIssue}");
            }
            else if (!result.Available)
            {
                SetUpdateStatus(string.Empty);
            }
            else
            {
                SetUpdateStatus(result.Asset is null
                    ? "发现新版本，但发布清单没有 Windows 安装包。"
                    : "发现新版本，点击「下载更新包」开始下载并校验。");
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            UpdateHeadlineText.Text = OlderCoreUpdateHint;
            ShowUpdateError(OlderCoreUpdateHint);
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params"
                                                    && ex.Message.Contains("manifestUrl", StringComparison.Ordinal))
        {
            UpdateHeadlineText.Text = "尚未配置更新源";
            ShowUpdateError("没有可用的更新源：请填写 GitHub 仓库（owner/repo）或自定义清单地址后重试。");
        }
        catch (NativeCoreException ex) when (ex.Code == "network" || ex.Code == "network_error")
        {
            UpdateHeadlineText.Text = "检查更新失败（网络）";
            ShowUpdateError($"无法连接更新源：{ex.Message}");
        }
        catch (NativeCoreException ex)
        {
            UpdateHeadlineText.Text = "检查更新失败";
            ShowUpdateError($"检查更新失败（{ex.Code}）：{ex.Message}");
        }
        catch (NativeCoreInvocationException ex)
        {
            UpdateHeadlineText.Text = "检查更新失败";
            ShowUpdateError(ex.Message);
        }
        catch (NativeCoreUnavailableException ex)
        {
            UpdateHeadlineText.Text = "核心尚未就绪";
            ShowUpdateError(ex.Message);
        }
        catch (Exception ex)
        {
            UpdateHeadlineText.Text = "检查更新失败";
            ShowUpdateError($"检查更新失败：{ex.Message}");
        }
        finally
        {
            _updateChecking = false;
            UpdateProgressBar.IsIndeterminate = false;
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            SetUpdateButtonsEnabled();
        }
    }

    private void ShowUpdateResult(UpdateCheckResult result)
    {
        if (result.Available)
        {
            UpdateHeadlineText.Text = $"发现新版本 {NullDash(result.Latest)}（当前 {NullDash(result.Current)}）";
        }
        else
        {
            UpdateHeadlineText.Text = $"已是最新版本 {NullDash(result.Current)}";
        }

        var meta = new List<string>();
        if (!string.IsNullOrWhiteSpace(result.Source))
        {
            meta.Add(result.Source.Trim() == "github" ? "来源 GitHub Release" : "来源 发布清单");
        }

        if (!string.IsNullOrWhiteSpace(result.Channel))
        {
            meta.Add("通道 " + result.Channel.Trim());
        }

        if (!string.IsNullOrWhiteSpace(result.CheckedAt))
        {
            meta.Add("检查于 " + result.CheckedAt.Trim());
        }

        if (!string.IsNullOrWhiteSpace(result.SourceNote))
        {
            meta.Add(result.SourceNote.Trim());
        }

        UpdateMetaText.Text = string.Join(" · ", meta);
        UpdateMetaText.Visibility = meta.Count == 0 ? Visibility.Collapsed : Visibility.Visible;

        UpdateAssetText.Text = result.Asset is { } asset
            ? $"Windows 产物 {NullDash(asset.File)} · {asset.SizeLabel} · SHA-256 {NullDash(asset.Sha256)}"
            : "该清单没有提供 Windows 产物。";
        UpdateAssetText.Visibility = Visibility.Visible;

        var notes = (result.Notes ?? string.Empty).Trim();
        if (notes.Length > 0)
        {
            UpdateNotesText.Text = notes;
            UpdateNotesBorder.Visibility = Visibility.Visible;
        }

        _updateReleaseUrl = string.IsNullOrWhiteSpace(result.ReleaseUrl) ? null : result.ReleaseUrl.Trim();
        UpdateOpenReleaseButton.Visibility = _updateReleaseUrl is null ? Visibility.Collapsed : Visibility.Visible;

        if (result.Available && result.Asset is { } availableAsset && DescribeDownloadEligibility(result) is null)
        {
            _updateCanDownload = true;
            UpdateDownloadButton.Visibility = Visibility.Visible;

            // 上次已下载并通过校验的包直接复用，不必重复下载。
            if (result.Asset.Bytes is { } bytes
                && result.Asset.Sha256 is { } sha
                && result.Latest is { Length: > 0 } latestVersion
                && UpdateDownloadRules.ValidateAssetFileName(availableAsset.File, "windows") is null)
            {
                var target = UpdateStaging.TargetPath(latestVersion, availableAsset.File!);
                if (UpdateDownloader.IsVerifiedFile(target, bytes, sha))
                {
                    _downloadedUpdate = new UpdateDownloadResult
                    {
                        Path = target,
                        Bytes = bytes,
                        Sha256 = UpdateDownloadRules.NormalizeSha256(sha) ?? sha,
                        Version = latestVersion,
                        FileName = availableAsset.File!.Trim(),
                    };
                    _updateInstallReady = true;
                    UpdateDownloadButton.Visibility = Visibility.Collapsed;
                    UpdateInstallButton.Visibility = Visibility.Visible;
                    SetUpdateStatus($"已缓存并通过 SHA-256 校验：{availableAsset.File}");
                }
            }
        }

        UpdateCard.Visibility = Visibility.Visible;
    }

    private static string? DescribeDownloadEligibility(UpdateCheckResult result)
    {
        if (!result.Available)
        {
            return "当前没有可用的新版本。";
        }

        if (result.Asset is not { } asset)
        {
            return "发布清单没有 Windows 产物。";
        }

        if (UpdateDownloadRules.ValidateAssetFileName(asset.File, "windows") is { } fileError)
        {
            return fileError;
        }

        if (string.IsNullOrWhiteSpace(result.Latest))
        {
            return "发布清单缺少版本号。";
        }

        if (asset.Bytes is not { } bytes || bytes is < 1 or > UpdateDownloader.MaxAssetBytes)
        {
            return $"更新包大小无效（需在 1 字节至 {UpdateDownloader.MaxAssetBytes} 字节之间）。";
        }

        if (UpdateDownloadRules.NormalizeSha256(asset.Sha256) is null)
        {
            return "发布清单缺少有效的 SHA-256。";
        }

        if (string.IsNullOrWhiteSpace(result.DownloadUrl))
        {
            return NoDownloadUrlMessage;
        }

        if (!UpdateDownloadRules.IsAllowedDownloadUrl(result.DownloadUrl))
        {
            return "更新包下载地址不是允许的 HTTPS 地址。";
        }

        return null;
    }

    private async void OnUpdateDownloadClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await StartUpdateDownloadAsync(_updateResult);
        }
        catch (Exception ex)
        {
            ShowUpdateError("下载更新包失败：" + ex.Message);
        }
    }

    private async Task StartUpdateDownloadAsync(UpdateCheckResult? result)
    {
        if (!_updateSupported || _updateChecking || _updateDownloading || _updateInstalling || result is null)
        {
            return;
        }

        var eligibility = DescribeDownloadEligibility(result);
        if (eligibility is not null)
        {
            ShowUpdateError(eligibility);
            return;
        }

        var asset = result.Asset!;
        var version = result.Latest!.Trim();
        var fileName = asset.File!.Trim();
        var expectedBytes = asset.Bytes!.Value;
        var expectedSha = UpdateDownloadRules.NormalizeSha256(asset.Sha256)!;
        var url = result.DownloadUrl!.Trim();

        string target;
        try
        {
            target = UpdateStaging.TargetPath(version, fileName);
        }
        catch (UpdateDownloadException ex)
        {
            ShowUpdateError(ex.Message);
            return;
        }

        HideUpdateError();
        _updateDownloading = true;
        _updateCanDownload = false;
        _updateInstallReady = false;
        _downloadedUpdate = null;
        UpdateDownloadButton.Visibility = Visibility.Collapsed;
        UpdateInstallButton.Visibility = Visibility.Collapsed;
        SetUpdateButtonsEnabled();
        UpdateProgressBar.IsIndeterminate = false;
        UpdateProgressBar.Value = 0;
        UpdateProgressBar.Visibility = Visibility.Visible;

        if (UpdateDownloader.IsVerifiedFile(target, expectedBytes, expectedSha))
        {
            CompleteDownload(new UpdateDownloadResult
            {
                Path = target,
                Bytes = expectedBytes,
                Sha256 = expectedSha,
                Version = version,
                FileName = fileName,
            });
            _updateDownloading = false;
            SetUpdateButtonsEnabled();
            return;
        }

        SetUpdateStatus($"正在下载 {fileName}（{UpdateAsset.FormatBytes(expectedBytes)}）…");

        var progress = new Progress<UpdateDownloadProgress>(item =>
        {
            DispatcherQueue.TryEnqueue(() => ApplyUpdateProgress(item));
        });

        try
        {
            var download = await Task.Run(() => UpdateDownloader.DownloadAndVerifyAsync(
                url,
                expectedBytes,
                expectedSha,
                target,
                progress,
                CancellationToken.None,
                handler: null,
                version: version));

            _updateDownloading = false;
            CompleteDownload(download);
        }
        catch (UpdateDownloadException ex)
        {
            _updateDownloading = false;
            SetUpdateStatus(string.Empty);
            ShowUpdateError(ex.Message);
            _updateCanDownload = true;
            UpdateDownloadButton.Visibility = Visibility.Visible;
        }
        catch (Exception ex)
        {
            _updateDownloading = false;
            SetUpdateStatus(string.Empty);
            ShowUpdateError($"下载更新包失败：{ex.Message}");
            _updateCanDownload = true;
            UpdateDownloadButton.Visibility = Visibility.Visible;
        }
        finally
        {
            _updateDownloading = false;
            UpdateProgressBar.IsIndeterminate = false;
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            SetUpdateButtonsEnabled();
        }
    }

    private void ApplyUpdateProgress(UpdateDownloadProgress progress)
    {
        if (!_updateDownloading)
        {
            return;
        }

        if (progress.TotalBytes > 0)
        {
            var percent = Math.Clamp(progress.DownloadedBytes * 100.0 / progress.TotalBytes, 0, 100);
            UpdateProgressBar.Value = percent;
        }

        if (progress.Stage == "verifying")
        {
            SetUpdateStatus("正在校验 SHA-256…");
        }
        else if (progress.Stage == "verified")
        {
            SetUpdateStatus("校验通过。");
        }
        else if (progress.TotalBytes > 0)
        {
            SetUpdateStatus(
                $"正在下载 {UpdateAsset.FormatBytes(progress.DownloadedBytes)} / {UpdateAsset.FormatBytes(progress.TotalBytes)}");
        }
    }

    private void CompleteDownload(UpdateDownloadResult download)
    {
        _downloadedUpdate = download;
        _updateDownloading = false;
        _updateCanDownload = false;
        _updateInstallReady = true;
        UpdateProgressBar.IsIndeterminate = false;
        UpdateProgressBar.Value = 100;
        UpdateProgressBar.Visibility = Visibility.Collapsed;
        UpdateDownloadButton.Visibility = Visibility.Collapsed;
        UpdateInstallButton.Visibility = Visibility.Visible;
        UpdateCard.Visibility = Visibility.Visible;
        SetUpdateStatus($"更新已下载并通过 SHA-256 校验：{download.FileName}");
    }

    private async void OnUpdateOpenReleaseClick(object sender, RoutedEventArgs e)
    {
        await OpenUpdateReleasePageAsync();
    }

    private async Task OpenUpdateReleasePageAsync()
    {
        if (string.IsNullOrWhiteSpace(_updateReleaseUrl))
        {
            return;
        }

        if (!UpdateDownloadRules.IsAllowedDownloadUrl(_updateReleaseUrl))
        {
            ShowUpdateError("发布页地址无效，已拒绝打开。");
            return;
        }

        try
        {
            await Windows.System.Launcher.LaunchUriAsync(new Uri(_updateReleaseUrl));
        }
        catch (Exception ex)
        {
            ShowUpdateError("无法打开发布页：" + ex.Message);
        }
    }

    private async void OnUpdateInstallClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await InstallUpdateAsync();
        }
        catch (Exception ex)
        {
            _updateInstalling = false;
            SetUpdateButtonsEnabled();
            ShowUpdateError("安装更新失败：" + ex.Message);
        }
    }

    private async Task InstallUpdateAsync()
    {
        if (!_updateInstallReady || _updateInstalling || _updateDownloading || _updateChecking
            || _downloadedUpdate is not { } download)
        {
            return;
        }

        var version = string.IsNullOrWhiteSpace(download.Version)
            ? _updateResult?.Latest?.Trim() ?? string.Empty
            : download.Version.Trim();
        if (version.Length == 0)
        {
            ShowUpdateError("缺少要安装的版本号。");
            return;
        }

        _updateInstalling = true;
        _updateInstallReady = false;
        HideUpdateError();
        SetUpdateButtonsEnabled();
        UpdateProgressBar.IsIndeterminate = true;
        UpdateProgressBar.Value = 0;
        UpdateProgressBar.Visibility = Visibility.Visible;
        SetUpdateStatus($"正在解压并校验 SciArk {version} 的安装文件…");

        UpdateReadyInfo readyInfo;
        try
        {
            readyInfo = await Task.Run(() => UpdateStaging.ExtractVerifiedZip(download.Path, version, null, download.Sha256));
        }
        catch (UpdateDownloadException ex)
        {
            _updateInstalling = false;
            UpdateProgressBar.IsIndeterminate = false;
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            SetUpdateStatus(string.Empty);
            ShowUpdateError("解压更新包失败：" + ex.Message);
            return;
        }
        catch (Exception ex)
        {
            _updateInstalling = false;
            UpdateProgressBar.IsIndeterminate = false;
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            SetUpdateStatus(string.Empty);
            ShowUpdateError("解压更新包失败：" + ex.Message);
            return;
        }

        UpdateProgressBar.IsIndeterminate = false;
        UpdateProgressBar.Value = 100;
        UpdateProgressBar.Visibility = Visibility.Collapsed;
        SetUpdateStatus($"SciArk {version} 已解压并通过校验，等待确认安装。");

        if (!File.Exists(readyInfo.ExePath))
        {
            _updateInstalling = false;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            ShowUpdateError("更新包解压后缺少 SciArk.WinUI.exe，已放弃安装。");
            return;
        }

        var root = XamlRoot;
        if (root is null)
        {
            _updateInstalling = false;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            ShowUpdateError("窗口尚未就绪，无法确认安装。");
            return;
        }

        var dialog = new ContentDialog
        {
            Title = $"安装 SciArk {version}",
            Content = new TextBlock
            {
                Text = $"新版本已下载、解压并通过 SHA-256 校验。\n\n将启动 SciArk {version} 并退出当前窗口；未保存内容已自动保存。",
                TextWrapping = TextWrapping.Wrap
            },
            PrimaryButtonText = "安装并重启",
            CloseButtonText = "稍后",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = root
        };

        ContentDialogResult choice;
        try
        {
            choice = await dialog.ShowAsync();
        }
        catch (Exception ex)
        {
            _updateInstalling = false;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            ShowUpdateError("无法显示安装确认对话框：" + ex.Message);
            return;
        }

        if (choice != ContentDialogResult.Primary)
        {
            _updateInstalling = false;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            SetUpdateStatus($"SciArk {version} 已准备好，可随时点击「安装更新并重启」。");
            return;
        }

        try
        {
            if (!UpdateStaging.TryWriteAppliedMarker(version, DateTimeOffset.Now, out var markerError))
            {
                ShowUpdateError($"无法记录已安装版本（{markerError}），但仍会启动新版本。");
            }

            Process.Start(new ProcessStartInfo
            {
                FileName = readyInfo.ExePath,
                WorkingDirectory = readyInfo.AppDir,
                UseShellExecute = true
            });

            SetUpdateStatus($"已启动 SciArk {version}，正在退出当前窗口…");
            Application.Current.Exit();
        }
        catch (Exception ex)
        {
            _updateInstalling = false;
            _updateInstallReady = true;
            SetUpdateButtonsEnabled();
            ShowUpdateError("启动新版本失败：" + ex.Message + "。已解压的目录：" + readyInfo.AppDir);
        }
    }

    private void SetUpdateButtonsEnabled()
    {
        var busy = _updateChecking || _updateDownloading || _updateInstalling;
        var supported = _updateSupported && !busy;

        UpdateSaveSettingsButton.IsEnabled = supported;
        UpdateCheckButton.IsEnabled = supported;
        UpdateFooterCheckButton.IsEnabled = supported;
        UpdateGithubRepoBox.IsEnabled = supported;
        UpdateManifestBox.IsEnabled = supported;
        UpdateAutoCheckBox.IsEnabled = supported;
        UpdateAutoUpdateBox.IsEnabled = supported;

        UpdateDownloadButton.IsEnabled = !busy && _updateCanDownload && _updateResult is { Available: true };
        UpdateInstallButton.IsEnabled = !busy && _updateInstallReady && _downloadedUpdate is not null;
        UpdateOpenReleaseButton.IsEnabled = !busy && _updateReleaseUrl is not null;
    }

    private void SetUpdateStatus(string message)
    {
        if (string.IsNullOrWhiteSpace(message))
        {
            UpdateStatusText.Text = string.Empty;
            UpdateStatusText.Visibility = Visibility.Collapsed;
            return;
        }

        UpdateStatusText.Text = message;
        UpdateStatusText.Foreground = ResourceBrush("MutedBrush");
        UpdateStatusText.Visibility = Visibility.Visible;
    }

    private void ShowUpdateError(string message)
    {
        UpdateErrorText.Text = message;
        UpdateErrorText.Visibility = Visibility.Visible;
    }

    private void HideUpdateError()
    {
        UpdateErrorText.Text = string.Empty;
        UpdateErrorText.Visibility = Visibility.Collapsed;
    }

    private static string NullDash(string? value) =>
        string.IsNullOrWhiteSpace(value) ? "—" : value.Trim();

    // ---------------------------------------------------------------------------------------
    // Navigation and form helpers
    // ---------------------------------------------------------------------------------------

    private void NavigateToWorkspace(ProjectSummary project, string? descriptorPath = null, string? initialModuleNumber = null)
    {
        Frame.Navigate(typeof(ResearchDeskPage), new WorkspaceNavigationArgs(project, descriptorPath, initialModuleNumber));
    }

    // Phase 6 (0.29.0): explicit legacy entry boundary. The launcher leads to the research desk by
    // default; the compatibility workspace (v1 campus/compute/LAN/versions modules) is reachable
    // only through this labelled entry with the currently selected project.
    private async void OnOpenLegacyWorkspaceClick(object sender, RoutedEventArgs e)
    {
        if (_legacyProject is null)
        {
            ShowOperationError("请先在最近课题中选择一个课题，再打开旧版工作区（兼容）。");
            return;
        }

        HideOperationError();
        try
        {
            var project = await Task.Run(() => App.Core.OpenProject(_legacyProject.Id));
            Frame.Navigate(typeof(WorkspacePage), new WorkspaceNavigationArgs(project));
        }
        catch (NativeCoreUnavailableException)
        {
            ApplyMissingCore();
            ShowOperationError("找不到原生核心 sciark_core.dll。");
        }
        catch (Exception ex)
        {
            ShowOperationError($"打开旧版工作区失败：{ex.Message}");
        }
    }

    private ProjectSummary? _legacyProject;

    private static string LegacyWorkspaceTooltip(ProjectSummary? project) =>
        project is null
            ? "旧版工作区（兼容）：选择一个课题后可用"
            : $"旧版工作区（兼容）· {project.Title}";

    private async void OnWorkspaceDirPickClick(object sender, RoutedEventArgs e)
    {
        if (_creating)
        {
            return;
        }

        HideFormError();
        try
        {
            if (App.MainWindow is null)
            {
                ShowFormError("窗口尚未就绪，无法打开文件夹选择器。");
                return;
            }

            var picker = new FolderPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            picker.FileTypeFilter.Add("*");
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

            var folder = await picker.PickSingleFolderAsync();
            if (folder is null)
            {
                return;
            }

            if (string.IsNullOrWhiteSpace(folder.Path) || !Path.IsPathFullyQualified(folder.Path))
            {
                ShowFormError("所选文件夹没有可用的本地绝对路径，请重新选择。");
                return;
            }

            WorkspaceDirBox.Text = folder.Path;
        }
        catch (Exception ex)
        {
            ShowFormError($"选择项目文件夹失败：{ex.Message}");
        }
    }

    private string BuildWorkspaceDirHint()
    {
        return string.IsNullOrWhiteSpace(_dataDir)
            ? DefaultWorkspaceDirHint
            : $"留空则使用默认目录 {_dataDir.TrimEnd('\\', '/')}/projects/<课题ID>。这里保存本课题的导出文件、附件与任务产物；文件夹不存在时会在创建课题时自动创建。";
    }

    private void ResetCreateForm()
    {
        TitleBox.Text = string.Empty;
        FieldBox.Text = string.Empty;
        QuestionBox.Text = string.Empty;
        WorkspaceDirBox.Text = string.Empty;
        WorkspaceDirHintText.Text = BuildWorkspaceDirHint();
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
        WorkspaceDirBox.IsEnabled = !creating;
        WorkspaceDirPickButton.IsEnabled = !creating;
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

    private void OnUpdateSettingsToggleClick(object sender, RoutedEventArgs e)
    {
        var expanded = UpdateSettingsExpanderPanel.Visibility == Visibility.Visible;
        UpdateSettingsExpanderPanel.Visibility = expanded ? Visibility.Collapsed : Visibility.Visible;
        UpdateSettingsToggleButton.Content = expanded ? "更新设置 ▾" : "收起设置 ▴";
    }

    private async void OnSeedAndOpenSandboxClick(object sender, RoutedEventArgs e)
    {
        if (_busy)
        {
            return;
        }
        SetBusy(true);
        HideOperationError();
        try
        {
            var result = await Task.Run(() =>
                App.Core.Invoke<System.Text.Json.JsonElement>("sandbox.seedDemo", new Dictionary<string, object?>()));
            var projectId = result.TryGetProperty("projectId", out var pidProp) ? pidProp.GetString() : null;
            if (!string.IsNullOrWhiteSpace(projectId))
            {
                var project = await Task.Run(() => App.Core.OpenProject(projectId));
                NavigateToWorkspace(project);
                return;
            }
            ShowOperationError("已创建离线示范课题，请从下方课题列表打开。");
        }
        catch (NativeCoreUnavailableException)
        {
            ApplyMissingCore();
            ShowOperationError("找不到原生核心 sciark_core.dll，无法创建离线示范课题。");
        }
        catch (Exception ex)
        {
            ShowOperationError($"创建离线示范课题失败：{ex.Message}");
        }
        finally
        {
            SetBusy(false);
        }
    }

    private async void OnLaunchTourClick(object sender, RoutedEventArgs e)
    {
        await ShowConceptTourDialogAsync();
    }

    private async Task ShowConceptTourDialogAsync()
    {
        var slides = OnboardingRules.ConceptSlides;
        if (slides.Count == 0)
        {
            return;
        }

        var index = 0;
        var container = new StackPanel { Spacing = 12, MinWidth = 460 };
        var dotsPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var eyebrow = new TextBlock
        {
            Style = (Style)Application.Current.Resources["EyebrowTextStyle"],
        };
        var title = new TextBlock
        {
            FontSize = 18,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            Foreground = ResourceBrush("InkBrush"),
            TextWrapping = TextWrapping.Wrap,
        };
        var summary = new TextBlock
        {
            Style = (Style)Application.Current.Resources["BodyTextStyle"],
            TextWrapping = TextWrapping.Wrap,
        };
        var bullets = new StackPanel { Spacing = 6 };
        var navRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 6, 0, 0) };
        var prevBtn = new Button { Content = "← 上一页", Style = (Style)Application.Current.Resources["SecondaryButtonStyle"] };
        var nextBtn = new Button { Content = "下一页 →", Style = (Style)Application.Current.Resources["PrimaryButtonStyle"] };
        var counter = new TextBlock
        {
            Style = (Style)Application.Current.Resources["CaptionTextStyle"],
            VerticalAlignment = VerticalAlignment.Center,
        };
        navRow.Children.Add(prevBtn);
        navRow.Children.Add(nextBtn);
        navRow.Children.Add(counter);

        container.Children.Add(dotsPanel);
        container.Children.Add(eyebrow);
        container.Children.Add(title);
        container.Children.Add(summary);
        container.Children.Add(new Border
        {
            Background = ResourceBrush("SurfaceAltBrush"),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(14, 12, 14, 12),
            Child = bullets,
        });
        container.Children.Add(navRow);

        void Render()
        {
            var slide = slides[index];
            eyebrow.Text = $"{slide.Number} · {slide.Badge}";
            title.Text = slide.Title;
            summary.Text = slide.Summary;
            counter.Text = $"{index + 1} / {slides.Count}";
            prevBtn.IsEnabled = index > 0;
            nextBtn.IsEnabled = index < slides.Count - 1;
            nextBtn.Content = index < slides.Count - 1 ? "下一页 →" : "已到最后";

            dotsPanel.Children.Clear();
            for (var i = 0; i < slides.Count; i++)
            {
                var captured = i;
                var active = i == index;
                var dot = new Button
                {
                    Content = slides[i].Number,
                    Padding = new Thickness(10, 4, 10, 4),
                    CornerRadius = new CornerRadius(999),
                    FontSize = 11,
                    Background = active ? ResourceBrush("PrimarySoftBrush") : ResourceBrush("SurfaceAltBrush"),
                    Foreground = active ? ResourceBrush("PrimaryDeepBrush") : ResourceBrush("MutedBrush"),
                    BorderBrush = active ? ResourceBrush("PrimarySoftStrongBrush") : ResourceBrush("LineSoftBrush"),
                    BorderThickness = new Thickness(1),
                };
                dot.Click += (_, _) =>
                {
                    index = captured;
                    Render();
                };
                dotsPanel.Children.Add(dot);
            }

            bullets.Children.Clear();
            foreach (var line in slide.Highlights)
            {
                var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                row.Children.Add(new TextBlock
                {
                    Text = "•",
                    Foreground = ResourceBrush("PrimaryBrush"),
                    FontWeight = Microsoft.UI.Text.FontWeights.Bold,
                });
                row.Children.Add(new TextBlock
                {
                    Text = line,
                    Style = (Style)Application.Current.Resources["BodyTextStyle"],
                    TextWrapping = TextWrapping.Wrap,
                    MaxWidth = 420,
                });
                bullets.Children.Add(row);
            }
        }

        prevBtn.Click += (_, _) => { if (index > 0) { index--; Render(); } };
        nextBtn.Click += (_, _) => { if (index < slides.Count - 1) { index++; Render(); } };
        Render();

        var dialog = new ContentDialog
        {
            Title = "SciArk · 新手 60 秒概念速览",
            Content = container,
            CloseButtonText = "知道了",
            XamlRoot = XamlRoot,
        };
        await dialog.ShowAsync();
    }
}
