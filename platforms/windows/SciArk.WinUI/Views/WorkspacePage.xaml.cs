using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.Storage.Pickers;
using Windows.System;

namespace SciArk.WinUI.Views;

/// <summary>
/// Workspace shell: a 248px module sidebar (00–09, matching the legacy desktop reference) and a content
/// area. Module 00 shows the project archive read from NativeCore; the rest are explicit
/// placeholders until their milestone lands.
/// </summary>
public sealed partial class WorkspacePage : Page
{
    private readonly Dictionary<string, NavEntry> _nav = new();
    private readonly ObservableCollection<LiteratureItem> _literatureResults = new();
    private WorkspaceNavigationArgs? _args;
    private WorkspaceModule? _active;
    private bool _literatureBusy;
    private bool _sourcesLoaded;
    private bool _aiBusy;
    private bool _updateBusy;

    // M4.2 compute: the panel resolves project folders against the data dir the core reported.
    private string? _dataDir;
    private int _literatureImportedTotal;

    // Stored library (`papers.list`): loaded when a project opens and refreshed after every import.
    private const int StoredPapersPageSize = 200;
    private readonly ObservableCollection<StoredPaperItem> _storedPapers = new();
    private bool _storedPapersLoaded;
    private bool _storedPapersLoading;
    private int _storedPaperTotal;

    // M2.2 PDF import/open: the import button is disabled while a picker or core call is in flight;
    // the viewer is a page-level overlay so it can cover the whole workspace without navigating.
    private bool _pdfImportBusy;
    private bool _pdfViewerVisible;

    // M3.3 reader tabs: "标注阅读" renders pages through Windows.Data.Pdf so a XAML canvas can take
    // pointer input; "原始 PDF" keeps the WebView2 viewer for fidelity. `_pdfReady` means the core
    // resolved a real file, so tab switches never show a stale pane after an error.
    private bool _pdfReady;
    private bool _pdfTabAnnotate = true;
    private string _pdfMetaBase = "本机附件副本";

    // M2.3a RIS handoff: campus exports are read locally, then handed to `papers.importRis` as text.
    private const string RisSource = "campus";
    private const long RisMaxBytes = 10L * 1024 * 1024;
    private static readonly string[] RisTags = ["Campus"];
    private bool _risImportBusy;

    public WorkspacePage()
    {
        InitializeComponent();
        LiteratureResultsList.ItemsSource = _literatureResults;
        StoredPapersList.ItemsSource = _storedPapers;

        // WebView2 runtime failures surface here instead of silently leaving an empty black pane.
        PdfViewerWebView.CoreWebView2Initialized += (_, args) =>
        {
            if (args.Exception is not null && _pdfViewerVisible && !_pdfTabAnnotate)
            {
                ShowPdfViewerError("WebView2 运行时不可用，无法显示 PDF：" + args.Exception.Message);
            }
        };

        PdfAnnotator.AnnotationsChanged += (_, _) => RefreshPdfMeta();
        PdfViewerOverlay.SizeChanged += (_, _) => DispatcherQueue.TryEnqueue(SizePdfSurface);
    }

    protected override async void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);

        _args = e.Parameter as WorkspaceNavigationArgs;
        if (_args is null)
        {
            Frame.Navigate(typeof(LaunchPage));
            return;
        }

        BuildSidebar();
        ApplyProject(_args);
        SelectModule(WorkspaceModules.All[0]);
        if (!string.IsNullOrEmpty(_args.InitialModuleNumber))
        {
            var initial = WorkspaceModules.All.FirstOrDefault(module => module.Number == _args.InitialModuleNumber);
            if (initial is not null)
            {
                SelectModule(initial);
            }
        }

        await LoadCoreDetailsAsync();
        await LoadAiSettingsAsync();
        await LoadUpdateSettingsAsync();

        // Reload the project's stored library on every open; it is independent of the active module.
        await LoadStoredPapersAsync();
    }

    // ---------------------------------------------------------------------------------------
    // Sidebar
    // ---------------------------------------------------------------------------------------

    private void BuildSidebar()
    {
        NavPanel.Children.Clear();
        _nav.Clear();

        AddSectionLabel("研究航程 / VOYAGE");
        foreach (var module in WorkspaceModules.All.Take(7))
        {
            AddNavButton(module);
        }

        AddSectionLabel("知识协作 / INTELLIGENCE");
        foreach (var module in WorkspaceModules.All.Skip(7))
        {
            AddNavButton(module);
        }
    }

    private void AddSectionLabel(string text)
    {
        NavPanel.Children.Add(new TextBlock
        {
            Text = text,
            Style = (Style)Application.Current.Resources["EyebrowTextStyle"],
            FontSize = 10,
            Margin = new Thickness(8, 14, 6, 5)
        });
    }

    private void AddNavButton(WorkspaceModule module)
    {
        var number = new TextBlock
        {
            Text = module.Number,
            FontFamily = (FontFamily)Application.Current.Resources["MonoFontFamily"],
            FontSize = 10.5,
            Foreground = ResourceBrush("MutedBrush"),
            VerticalAlignment = VerticalAlignment.Center
        };

        var name = new TextBlock
        {
            Text = module.Name,
            FontSize = 13,
            Foreground = ResourceBrush("InkSoftBrush"),
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis
        };

        var layout = new Grid();
        layout.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(26) });
        layout.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        Grid.SetColumn(name, 1);
        layout.Children.Add(number);
        layout.Children.Add(name);

        var button = new Button
        {
            Content = layout,
            Tag = module,
            Style = (Style)Application.Current.Resources["NavButtonStyle"],
            Margin = new Thickness(0, 1, 0, 1),
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        button.Click += OnNavClick;

        NavPanel.Children.Add(button);
        _nav[module.Number] = new NavEntry(module, button, name, number);
    }

    private void OnNavClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: WorkspaceModule module })
        {
            SelectModule(module);
        }
    }

    private void SelectModule(WorkspaceModule module)
    {
        _active = module;

        foreach (var entry in _nav.Values)
        {
            var selected = entry.Module.Number == module.Number;
            entry.Button.Background = ResourceBrush(selected ? "PineSoftBrush" : "TransparentBrush");
            entry.NameText.Foreground = ResourceBrush(selected ? "PineDeepBrush" : "InkSoftBrush");
            entry.NameText.FontWeight = selected ? FontWeights.SemiBold : FontWeights.Normal;
            entry.NumberText.Foreground = ResourceBrush(selected ? "PineBrush" : "MutedBrush");
        }

        var isWorkbench = module.Number == "00";
        var isLiterature = module.Number == "02";
        var isWriting = module.Number == "06";
        var isLan = module.Number == "08";
        var isCompute = module.Number == "10";
        var isTrace = module.Number == "11";
        var isFullText = module.Number == "12";
        var isAnalysis = module.Number == "13";
        var isEditor = module.Number == "14";
        var isVcs = module.Number == "15";
        var isLongform = module.Number == "16";
        WorkbenchPanel.Visibility = isWorkbench ? Visibility.Visible : Visibility.Collapsed;
        LiteraturePanel.Visibility = isLiterature ? Visibility.Visible : Visibility.Collapsed;
        WritingPanel.Visibility = isWriting ? Visibility.Visible : Visibility.Collapsed;
        LanPanel.Visibility = isLan ? Visibility.Visible : Visibility.Collapsed;
        ComputeJobsPanel.Visibility = isCompute ? Visibility.Visible : Visibility.Collapsed;
        TracePanel.Visibility = isTrace ? Visibility.Visible : Visibility.Collapsed;
        FullTextPanel.Visibility = isFullText ? Visibility.Visible : Visibility.Collapsed;
        AnalysisPanel.Visibility = isAnalysis ? Visibility.Visible : Visibility.Collapsed;
        EditorPanel.Visibility = isEditor ? Visibility.Visible : Visibility.Collapsed;
        VcsPanel.Visibility = isVcs ? Visibility.Visible : Visibility.Collapsed;
        LongformPanel.Visibility = isLongform ? Visibility.Visible : Visibility.Collapsed;
        PlaceholderPanel.Visibility = isWorkbench || isLiterature || isWriting || isLan || isCompute || isTrace || isFullText || isAnalysis || isEditor || isVcs || isLongform
            ? Visibility.Collapsed
            : Visibility.Visible;

        HeaderModuleText.Text = isWorkbench ? "研究工作台" : module.Name;
        HeaderMetaText.Text = _args is null
            ? module.English
            : $"{module.English} · {_args.Project.Title}";

        ApplyLegacyModuleHint(module);

        if (isLiterature)
        {
            _ = EnsureLiteratureSourcesAsync();
            _ = CampusSection.EnsureInitializedAsync();
            if (!_storedPapersLoaded)
            {
                _ = LoadStoredPapersAsync();
            }
        }

        if (isWriting && _args is not null)
        {
            // Loading starts on first selection; reopening the module for the same project keeps
            // unsaved edits instead of silently reloading over them.
            _ = WritingPanel.OpenProjectAsync(_args.Project.Id);
        }

        if (isCompute)
        {
            // The data dir may still be unknown during the initial navigation; LoadCoreDetailsAsync
            // re-opens the panel once the core reports it.
            _ = OpenComputePanelAsync();
        }

        if (isLan)
        {
            _ = OpenLanPanelAsync();
        }

        if (isTrace)
        {
            _ = OpenTracePanelAsync();
        }

        if (isFullText)
        {
            _ = OpenFullTextPanelAsync();
        }

        if (isAnalysis)
        {
            _ = OpenAnalysisPanelAsync();
        }

        if (isEditor)
        {
            _ = OpenEditorPanelAsync();
        }

        if (isVcs)
        {
            _ = OpenVcsPanelAsync();
        }

        if (isLongform)
        {
            _ = OpenLongformPanelAsync();
        }

        if (!isWorkbench && !isLiterature && !isWriting && !isLan && !isCompute && !isTrace && !isFullText && !isAnalysis && !isEditor && !isVcs && !isLongform)
        {
            PlaceholderEyebrow.Text = $"MODULE {module.Number} / {module.English.ToUpperInvariant()}";
            PlaceholderNumberText.Text = module.Number;
            PlaceholderTitleText.Text = module.Name;
            PlaceholderDescriptionText.Text = module.Description;
            PlaceholderMilestoneText.Text = module.IsAvailable ? "已接通" : $"{module.Milestone} 计划";
            PlaceholderMilestoneChip.Visibility = module.IsAvailable ? Visibility.Collapsed : Visibility.Visible;
        }

        ContentScroll.ChangeView(null, 0, null, true);
    }

    /// <summary>
    /// Legacy modules 06 (写作舱), 14 (写作诊断), 16 (长文规划) and 02 (文献雷达) have a recommended
    /// path in the research desk; show the convergence notice and a direct button for them.
    /// </summary>
    private void ApplyLegacyModuleHint(WorkspaceModule module)
    {
        var hasDeskEquivalent = module.Number is "02" or "06" or "14" or "16";
        LegacyModuleHintPanel.Visibility = hasDeskEquivalent ? Visibility.Visible : Visibility.Collapsed;
        if (!hasDeskEquivalent)
        {
            return;
        }

        _legacyHintTab = module.Number switch
        {
            "02" => "discover",
            "14" => "write",
            _ => "write",
        };
        LegacyModuleHintText.Text = module.Number switch
        {
            "02" => "旧版兼容入口：该能力的推荐路径在「研究工作台」→「发现」（聚合检索与文献库）。",
            "14" => "旧版兼容入口：该能力的推荐路径在「研究工作台」→「成稿 / 综合 / 复核」。",
            "16" => "旧版兼容入口：该能力的推荐路径在「研究工作台」→「成稿」（长文蓝图与章节审计）。",
            _ => "旧版兼容入口：该能力的推荐路径在「研究工作台」→「成稿 / 综合 / 复核」。",
        };
        LegacyModuleHintButton.Content = module.Number == "02" ? "去研究工作台 · 发现" : "去研究工作台";
    }

    private string _legacyHintTab = "write";

    private void OnOpenResearchDeskClick(object sender, RoutedEventArgs e)
    {
        if (_args is null)
        {
            return;
        }

        Frame.Navigate(
            typeof(ResearchDeskPage),
            new WorkspaceNavigationArgs(_args.Project, _args.DescriptorPath));
    }

    private void OnLegacyModuleHintClick(object sender, RoutedEventArgs e)
    {
        if (_args is null)
        {
            return;
        }

        Frame.Navigate(
            typeof(ResearchDeskPage),
            new WorkspaceNavigationArgs(_args.Project, _args.DescriptorPath, _legacyHintTab));
    }

    // ---------------------------------------------------------------------------------------
    // Project data
    // ---------------------------------------------------------------------------------------

    /// <summary>Opens the compute panel for the current project; failures surface inside the panel.</summary>
    private async Task OpenComputePanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await ComputeJobsPanel.OpenProjectAsync(_args.Project, _dataDir);
        }
        catch (Exception ex)
        {
            ComputeJobsPanel.ShowPanelError($"计算任务面板加载失败：{ex.Message}");
        }
    }

    /// <summary>Opens the LAN collaboration panel; pairing/identity failures surface inside it.</summary>
    private async Task OpenLanPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await LanPanel.OpenProjectAsync(_args.Project, _dataDir);
        }
        catch (Exception ex)
        {
            LanPanel.ShowPanelError($"局域网协作面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenTracePanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await TracePanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            TracePanel.ShowPanelError($"连接器与轨迹面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenFullTextPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await FullTextPanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            FullTextPanel.ShowPanelError($"全文获取面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenAnalysisPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await AnalysisPanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            AnalysisPanel.ShowPanelError($"结构化分析面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenEditorPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await EditorPanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            EditorPanel.ShowPanelError($"写作诊断面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenVcsPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await VcsPanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            VcsPanel.ShowPanelError($"版本控制面板加载失败：{ex.Message}");
        }
    }

    private async Task OpenLongformPanelAsync()
    {
        if (_args is null)
        {
            return;
        }

        try
        {
            await LongformPanel.OpenProjectAsync(_args.Project);
        }
        catch (Exception ex)
        {
            LongformPanel.ShowPanelError($"长文规划面板加载失败：{ex.Message}");
        }
    }

    private void ApplyProject(WorkspaceNavigationArgs args)
    {
        var project = args.Project;
        var title = string.IsNullOrWhiteSpace(project.Title) ? "未命名课题" : project.Title;

        SidebarProjectTitle.Text = title;
        SidebarFieldText.Text = string.IsNullOrWhiteSpace(project.Field) ? "未填写研究领域" : project.Field;
        SidebarStageText.Text = UiText.StageLabel(project.Stage);
        SidebarCoreText.Text = "core …";
        HeaderStageText.Text = UiText.StageLabel(project.Stage);
        HeaderCoreText.Text = "NativeCore 读取中";

        ArchiveQuestionText.Text = string.IsNullOrWhiteSpace(project.Question)
            ? "还没有写下研究问题。"
            : project.Question;
        ArchiveFieldText.Text = string.IsNullOrWhiteSpace(project.Field) ? "—" : project.Field;
        ArchiveTypeText.Text = UiText.ResearchTypeLabel(project.ResearchType);
        ArchiveStageText.Text = UiText.StageLabel(project.Stage);
        ArchiveTimeText.Text = DescribeUpdated(project.UpdatedAt);
        ArchiveUpdatedText.Text = $"更新于 {UiText.UpdatedLabel(project.UpdatedAt)}";

        var filePath = !string.IsNullOrWhiteSpace(args.DescriptorPath)
            ? args.DescriptorPath
            : project.FilePath;
        ArchiveFileText.Text = string.IsNullOrWhiteSpace(filePath) ? "未关联 .sciarkproj 文件" : filePath;
        ArchiveIdText.Text = project.Id;

        CoreVersionText.Text = "—";
        ContractVersionText.Text = "—";
        DataDirText.Text = "—";
        LibraryPathText.Text = "—";
    }

    private async Task LoadCoreDetailsAsync()
    {
        try
        {
            var status = await Task.Run(() => App.Core.Probe());
            BootstrapResult? bootstrap = null;
            NativeCoreException? storageError = null;
            if (status.IsReady)
            {
                try
                {
                    bootstrap = await Task.Run(() => App.Core.Bootstrap());
                }
                catch (NativeCoreException ex) when (ex.IsStorageError)
                {
                    storageError = ex;
                }
            }

            if (status.IsReady)
            {
                var version = status.Version?.Version ?? "?";
                var contract = status.Version?.Contract.ToString() ?? "?";
                SidebarCoreText.Text = storageError is null ? $"core {version}" : $"core {version} · 存储异常";
                HeaderCoreText.Text = storageError is null ? $"NativeCore {version}" : "存储异常";
                CoreVersionText.Text = $"{version}（sciark_core）";
                ContractVersionText.Text = $"v{contract}";
                LibraryPathText.Text = status.LibraryPath ?? "由系统解析";
            }
            else
            {
                SidebarCoreText.Text = status.ShortLabel;
                HeaderCoreText.Text = status.ShortLabel;
                CoreVersionText.Text = "—";
                ContractVersionText.Text = "—";
                LibraryPathText.Text = status.LibraryPath ?? "未加载";
                CoreStatusNoteText.Text = $"NativeCore 当前不可用：{status.Message}";
                CoreStatusNoteText.Visibility = Visibility.Visible;
            }

            if (storageError is not null)
            {
                var info = storageError.StorageInfo;
                var fallbackTarget = DataDirectoryPreference.DescribeCurrentTarget();
                var dataDir = info?.DataDir ?? fallbackTarget.DataDir;
                _dataDir = dataDir;
                DataDirText.Text = string.IsNullOrWhiteSpace(dataDir) ? "—" : dataDir;
                SidebarDataDirText.Text = dataDir;
                CoreStatusNoteText.Text =
                    $"NativeCore 已加载，但本地数据库不可用：{storageError.Message}\n" +
                    "请返回启动页，在「课题数据库无法打开」面板中选择一个可写的数据目录后重试。";
                CoreStatusNoteText.Visibility = Visibility.Visible;
            }
            else if (bootstrap is not null)
            {
                var dataDir = bootstrap.DataDir;
                _dataDir = dataDir;
                DataDirText.Text = string.IsNullOrWhiteSpace(dataDir) ? "—" : dataDir;
                SidebarDataDirText.Text = dataDir;
            }
        }
        catch (Exception ex)
        {
            SidebarCoreText.Text = "core 异常";
            HeaderCoreText.Text = "NativeCore 异常";
            CoreStatusNoteText.Text = $"无法读取核心状态：{ex.Message}";
            CoreStatusNoteText.Visibility = Visibility.Visible;
        }

        if (ComputeJobsPanel.Visibility == Visibility.Visible)
        {
            await OpenComputePanelAsync();
        }

        if (LanPanel.Visibility == Visibility.Visible)
        {
            await OpenLanPanelAsync();
        }
    }

    // ---------------------------------------------------------------------------------------
    // AI settings (M4.1): non-secret shape via core (`settings.json`), key via DPAPI locally.
    // ---------------------------------------------------------------------------------------

    private async Task LoadAiSettingsAsync()
    {
        try
        {
            var settings = await App.Core.AiSettingsAsync();
            ApplyAiSettings(settings);
            ShowAiStatus(string.Empty, error: false);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ApplyAiSettings(AiSettings.CreateDefault());
            ShowAiStatus("当前内核较旧，未实现 ai.settings（需要 0.12.0+）；AI 面板只显示默认值。", error: true);
            AiSaveButton.IsEnabled = false;
            AiTestButton.IsEnabled = false;
        }
        catch (Exception ex)
        {
            ApplyAiSettings(AiSettings.CreateDefault());
            ShowAiStatus("无法读取 AI 设置：" + ex.Message, error: true);
            AiSaveButton.IsEnabled = false;
            AiTestButton.IsEnabled = false;
        }

        RefreshAiKeyState();
    }

    private void ApplyAiSettings(AiSettings settings)
    {
        var provider = (settings.Provider ?? AiSettings.DefaultProvider).Trim();
        ComboBoxItem? matched = null;
        foreach (var item in AiProviderBox.Items.OfType<ComboBoxItem>())
        {
            if (string.Equals(item.Tag as string, provider, StringComparison.OrdinalIgnoreCase))
            {
                matched = item;
                break;
            }
        }

        AiProviderBox.SelectedItem = matched ?? AiProviderBox.Items[0];
        AiBaseUrlBox.Text = TokenDanceOAuth.BaseUrl;
        AiConnectTokenDanceButton.Visibility = Visibility.Visible;
        AiModelBox.Text = settings.Model ?? string.Empty;
        AiTemperatureBox.Text = settings.Temperature.ToString("0.##", CultureInfo.InvariantCulture);
        AiMaxTokensBox.Text = settings.MaxTokens.ToString(CultureInfo.InvariantCulture);
        AiEnabledSwitch.IsOn = settings.Enabled;
        UpdateAiProviderUi();
        UpdateAiEndpointPreview();
    }

    private AiSettings? BuildSettingsFromUi()
    {
        var provider = (AiProviderBox.SelectedItem as ComboBoxItem)?.Tag as string;
        if (!string.Equals(provider, "tokendance", StringComparison.OrdinalIgnoreCase))
        {
            ShowAiStatus("当前仅支持 TokenDance。", error: true);
            return null;
        }

        AiBaseUrlBox.Text = TokenDanceOAuth.BaseUrl;
        if (!TryReadDouble(AiTemperatureBox.Text, AiSettings.DefaultTemperature, out var temperature))
        {
            ShowAiStatus("温度需要是 0–2 之间的数字。", error: true);
            return null;
        }

        if (!TryReadInt(AiMaxTokensBox.Text, AiSettings.DefaultMaxTokens, out var maxTokens))
        {
            ShowAiStatus("最大 tokens 需要是整数。", error: true);
            return null;
        }

        var settings = new AiSettings
        {
            Provider = provider!,
            BaseUrl = AiBaseUrlBox.Text,
            Model = AiModelBox.Text,
            Temperature = temperature,
            MaxTokens = maxTokens,
            Enabled = AiEnabledSwitch.IsOn,
        }.Normalize();

        if (!settings.TryValidateForRequest(out var error))
        {
            ShowAiStatus("设置不可用：" + error, error: true);
            return null;
        }

        return settings;
    }

    private static bool TryReadDouble(string text, double fallback, out double value)
    {
        var trimmed = (text ?? string.Empty).Trim();
        if (trimmed.Length == 0)
        {
            value = fallback;
            return true;
        }

        return double.TryParse(trimmed, NumberStyles.Float, CultureInfo.InvariantCulture, out value)
            || double.TryParse(trimmed, NumberStyles.Float, CultureInfo.CurrentCulture, out value);
    }

    private static bool TryReadInt(string text, int fallback, out int value)
    {
        var trimmed = (text ?? string.Empty).Trim();
        if (trimmed.Length == 0)
        {
            value = fallback;
            return true;
        }

        return int.TryParse(trimmed, NumberStyles.Integer, CultureInfo.InvariantCulture, out value)
            || int.TryParse(trimmed, NumberStyles.Integer, CultureInfo.CurrentCulture, out value);
    }

    private void UpdateAiEndpointPreview()
    {
        var baseUrl = (AiBaseUrlBox.Text ?? string.Empty).Trim();
        AiEndpointText.Text = baseUrl.Length == 0
            ? "POST —"
            : "POST " + AiClient.EndpointFor(new AiSettings { BaseUrl = baseUrl });
    }

    private void RefreshAiKeyState()
    {
        AiKeyStateText.Text = "旧版校园细化仅支持 TokenDance；日常 Copilot 可在研究工作台使用 TokenDance、BYOK 或本地 CLI。";
        AiKeyStateText.Foreground = ResourceBrush("MutedBrush");
    }

    private void ShowAiStatus(string message, bool error)
    {
        if (string.IsNullOrWhiteSpace(message))
        {
            AiStatusText.Text = string.Empty;
            AiStatusText.Visibility = Visibility.Collapsed;
            return;
        }

        AiStatusText.Text = message;
        AiStatusText.Foreground = ResourceBrush(error ? "RedBrush" : "PineBrush");
        AiStatusText.Visibility = Visibility.Visible;
    }

    private void OnAiBaseUrlChanged(object sender, TextChangedEventArgs e) => UpdateAiEndpointPreview();

    private void UpdateAiProviderUi()
    {
        AiBaseUrlBox.IsReadOnly = true;
        AiConnectTokenDanceButton.Visibility = Visibility.Visible;
    }

    private void OnAiProviderChanged(object sender, SelectionChangedEventArgs e)
    {
        var provider = (AiProviderBox.SelectedItem as ComboBoxItem)?.Tag as string;
        if (provider == "tokendance")
        {
            AiBaseUrlBox.Text = TokenDanceOAuth.BaseUrl;
            if (string.IsNullOrWhiteSpace(AiModelBox.Text)) AiModelBox.Text = TokenDanceOAuth.DefaultChatModel;
        }

        UpdateAiProviderUi();
        UpdateAiEndpointPreview();
    }

    private async void OnAiConnectTokenDanceClick(object sender, RoutedEventArgs e)
    {
        if (_aiBusy || BuildSettingsFromUi() is not { } settings) return;
        if (settings.Provider != "tokendance" ||
            !settings.BaseUrl.TrimEnd('/').Equals(TokenDanceOAuth.BaseUrl, StringComparison.OrdinalIgnoreCase))
        {
            ShowAiStatus("TokenDance OAuth 需要 TokenDance 网关地址。", error: true);
            return;
        }

        _aiBusy = true;
        AiSaveButton.IsEnabled = false;
        AiTestButton.IsEnabled = false;
        AiConnectTokenDanceButton.IsEnabled = false;
        try
        {
            var saved = await App.Core.AiSaveSettingsAsync(settings);
            ApplyAiSettings(saved);
            ShowAiStatus("请在系统浏览器中完成 TokenDance 授权…", error: false);
            var key = await TokenDanceOAuth.AuthorizeAsync();
            if (!AiKeyStore.TrySave(key, out var keyError))
            {
                ShowAiStatus("授权成功，但本机 DPAPI 密钥保存失败：" + keyError, error: true);
                return;
            }
            RefreshAiKeyState();
            ShowAiStatus("TokenDance 已连接，密钥已使用 Windows DPAPI 加密保存。", error: false);
        }
        catch (Exception ex)
        {
            ShowAiStatus("TokenDance 连接失败：" + ex.Message, error: true);
        }
        finally
        {
            _aiBusy = false;
            AiSaveButton.IsEnabled = true;
            AiTestButton.IsEnabled = true;
            AiConnectTokenDanceButton.IsEnabled = true;
        }
    }

    private async void OnAiSaveClick(object sender, RoutedEventArgs e)
    {
        if (_aiBusy || BuildSettingsFromUi() is not { } settings)
        {
            return;
        }

        _aiBusy = true;
        AiSaveButton.IsEnabled = false;
        AiTestButton.IsEnabled = false;
        try
        {
            var saved = await App.Core.AiSaveSettingsAsync(settings);
            ApplyAiSettings(saved);
            var status = "TokenDance 设置已保存到 settings.json（不含密钥）。";

            RefreshAiKeyState();
            ShowAiStatus(status, error: false);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowAiStatus("当前内核尚未实现 ai.saveSettings（需要 0.12.0+）。", error: true);
        }
        catch (Exception ex)
        {
            ShowAiStatus("保存失败：" + ex.Message, error: true);
        }
        finally
        {
            _aiBusy = false;
            AiSaveButton.IsEnabled = true;
            AiTestButton.IsEnabled = true;
        }
    }

    private void OnAiClearKeyClick(object sender, RoutedEventArgs e)
    {
        ShowAiStatus("TokenDance 密钥请在 TokenDance 账户页面管理；SciArk 不提供手动粘贴或导出。", error: false);
    }

    private async void OnAiTestClick(object sender, RoutedEventArgs e)
    {
        if (_aiBusy || BuildSettingsFromUi() is not { } settings)
        {
            return;
        }

        if (!AiKeyStore.TryLoad(out var apiKey, out var keyError))
        {
            ShowAiStatus("TokenDance 连接状态读取失败：" + keyError, error: true);
            return;
        }

        if (string.IsNullOrWhiteSpace(apiKey))
        {
            ShowAiStatus("请先连接 TokenDance 账户；连接测试不会发送请求。", error: true);
            return;
        }

        _aiBusy = true;
        AiSaveButton.IsEnabled = false;
        AiTestButton.IsEnabled = false;
        AiTestStateText.Text = $"正在请求 {AiClient.EndpointFor(settings)} …";
        AiTestStateText.Foreground = ResourceBrush("MutedBrush");
        AiTestStateText.Visibility = Visibility.Visible;

        try
        {
            using var client = new AiClient();
            var result = await client.TestAsync(settings, apiKey);
            if (result.Success)
            {
                var usage = result.Usage is { } used ? $" · tokens {used.TotalTokens}" : string.Empty;
                AiTestStateText.Text =
                    $"连接成功 · {result.ElapsedLabel} · 模型 {result.Model}{usage}\n回复：{ClipReply(result.Content, 120)}";
                AiTestStateText.Foreground = ResourceBrush("PineBrush");
            }
            else
            {
                AiTestStateText.Text = $"连接失败 · {result.ElapsedLabel}：{result.Error}";
                AiTestStateText.Foreground = ResourceBrush("RedBrush");
            }
        }
        catch (Exception ex)
        {
            AiTestStateText.Text = "连接测试异常：" + ex.Message;
            AiTestStateText.Foreground = ResourceBrush("RedBrush");
        }
        finally
        {
            _aiBusy = false;
            AiSaveButton.IsEnabled = true;
            AiTestButton.IsEnabled = true;
        }
    }

    private static string ClipReply(string text, int max)
    {
        var singleLine = (text ?? string.Empty).Trim().Replace('\r', ' ').Replace('\n', ' ');
        return singleLine.Length <= max ? singleLine : singleLine[..max] + "…";
    }

    // ---------------------------------------------------------------------------------------
    // Update check (M5.1): the core parses the release manifest and compares versions; the
    // panel only stores the URL and renders what the core reports. Nothing is downloaded.
    // ---------------------------------------------------------------------------------------

    private const string OlderCoreUpdateHint = "原生内核尚未包含更新检查（需要 0.15.0）。";

    private async Task LoadUpdateSettingsAsync()
    {
        try
        {
            var settings = await App.Core.GetUpdateSettingsAsync();
            UpdateManifestUrlBox.Text = settings.NormalizedManifestUrl;
            ShowUpdateStatus(string.Empty, error: false);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            UpdateManifestUrlBox.Text = string.Empty;
            ShowUpdateStatus(OlderCoreUpdateHint, error: true);
            UpdateSaveButton.IsEnabled = false;
            UpdateCheckButton.IsEnabled = false;
        }
        catch (Exception ex)
        {
            UpdateManifestUrlBox.Text = string.Empty;
            ShowUpdateStatus("无法读取更新源：" + ex.Message, error: true);
            UpdateSaveButton.IsEnabled = false;
            UpdateCheckButton.IsEnabled = false;
        }
    }

    private async void OnUpdateSaveClick(object sender, RoutedEventArgs e)
    {
        if (_updateBusy)
        {
            return;
        }

        _updateBusy = true;
        UpdateSaveButton.IsEnabled = false;
        UpdateCheckButton.IsEnabled = false;
        try
        {
            var saved = await App.Core.SaveUpdateSettingsAsync(UpdateManifestUrlBox.Text);
            UpdateManifestUrlBox.Text = saved.NormalizedManifestUrl;
            ShowUpdateStatus(
                saved.NormalizedManifestUrl.Length == 0
                    ? "已清除更新源；随后检查更新会提示先填写清单地址。"
                    : "更新源已保存。",
                error: false);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowUpdateStatus(OlderCoreUpdateHint, error: true);
        }
        catch (Exception ex)
        {
            ShowUpdateStatus("保存失败：" + ex.Message, error: true);
        }
        finally
        {
            _updateBusy = false;
            UpdateSaveButton.IsEnabled = true;
            UpdateCheckButton.IsEnabled = true;
        }
    }

    private async void OnUpdateCheckClick(object sender, RoutedEventArgs e)
    {
        if (_updateBusy)
        {
            return;
        }

        _updateBusy = true;
        UpdateSaveButton.IsEnabled = false;
        UpdateCheckButton.IsEnabled = false;
        UpdateResultPanel.Visibility = Visibility.Collapsed;
        ShowUpdateStatus("正在读取发布清单…", error: false);
        try
        {
            var result = await App.Core.CheckUpdateAsync(UpdateManifestUrlBox.Text, "windows");
            ShowUpdateResult(result);
            ShowUpdateStatus(string.Empty, error: false);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowUpdateStatus(OlderCoreUpdateHint, error: true);
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params"
                                                    && ex.Message.Contains("manifestUrl", StringComparison.Ordinal))
        {
            ShowUpdateStatus("清单地址为空：请先填写发布清单地址并保存。", error: true);
        }
        catch (Exception ex)
        {
            ShowUpdateStatus("检查失败：" + ex.Message, error: true);
        }
        finally
        {
            _updateBusy = false;
            UpdateSaveButton.IsEnabled = true;
            UpdateCheckButton.IsEnabled = true;
        }
    }

    private void ShowUpdateResult(UpdateCheckResult result)
    {
        UpdateVersionText.Text = result.VersionLine;
        UpdateVersionText.Foreground = ResourceBrush(result.Available ? "PineDeepBrush" : "InkBrush");

        var meta = new List<string>();
        if (!string.IsNullOrWhiteSpace(result.Channel))
        {
            meta.Add("通道 " + result.Channel.Trim());
        }

        if (!string.IsNullOrWhiteSpace(result.CheckedAt))
        {
            meta.Add("检查于 " + result.CheckedAt.Trim());
        }

        UpdateChannelText.Text = meta.Count == 0 ? "清单未提供通道与检查时间。" : string.Join(" · ", meta);

        var notes = (result.Notes ?? string.Empty).Trim();
        UpdateNotesText.Text = notes.Length == 0 ? "清单没有附加说明。" : notes;

        UpdateAssetText.Text = result.Asset is { } asset
            ? $"Windows 产物 {NullDash(asset.File)} · {asset.SizeLabel} · SHA-256 {NullDash(asset.Sha256)}"
            : "该清单没有提供 Windows 产物。";

        UpdateResultPanel.Visibility = Visibility.Visible;
    }

    private void ShowUpdateStatus(string message, bool error)
    {
        if (string.IsNullOrWhiteSpace(message))
        {
            UpdateStatusText.Text = string.Empty;
            UpdateStatusText.Visibility = Visibility.Collapsed;
            return;
        }

        UpdateStatusText.Text = message;
        UpdateStatusText.Foreground = ResourceBrush(error ? "RedBrush" : "MutedBrush");
        UpdateStatusText.Visibility = Visibility.Visible;
    }

    private static string NullDash(string? value) =>
        string.IsNullOrWhiteSpace(value) ? "—" : value.Trim();

    // ---------------------------------------------------------------------------------------
    // Literature radar (module 02)
    // ---------------------------------------------------------------------------------------

    private async Task EnsureLiteratureSourcesAsync()
    {
        if (_sourcesLoaded)
        {
            return;
        }

        _sourcesLoaded = true;
        try
        {
            var list = await Task.Run(() => App.Core.GetLiteratureSources());
            ApplyLiteratureSources(list);
        }
        catch (NativeCoreUnavailableException)
        {
            _sourcesLoaded = false;
            LiteratureSourcesNoteText.Text = "找不到原生核心 sciark_core.dll；检索暂不可用。";
        }
        catch (NativeCoreException ex)
        {
            _sourcesLoaded = false;
            LiteratureSourcesNoteText.Text = $"该核心未提供来源清单；检索时会按 Crossref / OpenAlex 尝试。（{ex.Code}）";
        }
        catch (Exception ex)
        {
            _sourcesLoaded = false;
            LiteratureSourcesNoteText.Text = $"无法读取来源清单：{ex.Message}";
        }
    }

    private async void OnCampusSourceOpenRequested(object? sender, CampusSourceOpenEventArgs e)
    {
        if (_args is null || string.IsNullOrWhiteSpace(e.Url))
        {
            return;
        }

        CampusBrowserOverlay.Visibility = Visibility.Visible;
        await CampusBrowserOverlay.OpenAsync(
            e.Label,
            e.Url,
            _args.Project.Id,
            e.SourceId,
            e.Allowlist,
            e.School);
    }

    private void OnCampusBrowserCloseRequested(object? sender, EventArgs e)
    {
        CampusBrowserOverlay.Visibility = Visibility.Collapsed;
        CampusSection.RefreshSession();
    }

    private void OnCampusSessionChanged(object? sender, EventArgs e) => CampusSection.RefreshSession();

    private async void OnCampusPapersImported(object? sender, CampusPapersImportedEventArgs e)
    {
        // The campus browser reports its own imported/duplicate counts; the page only refreshes
        // the stored library so the new rows appear without a manual refresh.
        await LoadStoredPapersAsync(force: true);
    }

    private void ApplyLiteratureSources(LiteratureSourceList list)
    {
        var byId = new Dictionary<string, LiteratureSourceInfo>(StringComparer.OrdinalIgnoreCase);
        foreach (var source in list.Sources)
        {
            byId[source.Id] = source;
        }

        var notes = new List<string>();
        var known = new List<string>();
        ApplySourceCheckBox(CrossrefCheckBox, "crossref", "Crossref", byId, notes, known);
        ApplySourceCheckBox(OpenAlexCheckBox, "openalex", "OpenAlex", byId, notes, known);

        var unavailable = list.Sources
            .Where(source => !source.Enabled && !known.Contains(source.Id))
            .Select(source => $"{UiText.LiteratureSourceLabel(source.Id)}：{source.Reason ?? "未启用"}")
            .ToList();
        if (unavailable.Count > 0)
        {
            notes.Add($"另有 {unavailable.Count} 个来源在原生 M2 暂不可用");
        }

        ToolTipService.SetToolTip(LiteratureSourcesNoteText, string.Join("\n", unavailable));
        LiteratureSourcesNoteText.Text = known.Count == 0
            ? "核心来源清单里没有 Crossref / OpenAlex；请检查核心版本。"
            : notes.Count > 0
                ? string.Join(" · ", notes)
                : "来源由核心提供；检索会在所选来源上执行，并逐来源报告状态。";
    }

    private static void ApplySourceCheckBox(
        CheckBox checkBox,
        string id,
        string name,
        IReadOnlyDictionary<string, LiteratureSourceInfo> byId,
        List<string> notes,
        List<string> known)
    {
        if (!byId.TryGetValue(id, out var info))
        {
            return;
        }

        known.Add(info.Id);
        checkBox.IsEnabled = info.Enabled;
        checkBox.IsChecked = info.Enabled;
        checkBox.Content = info.Enabled ? name : $"{name}（未启用）";
        ToolTipService.SetToolTip(checkBox, info.Reason ?? string.Empty);
        if (!info.Enabled)
        {
            notes.Add($"{name}：{info.Reason ?? "核心未启用该来源"}");
        }
    }

    private async void OnLiteratureSearchClick(object sender, RoutedEventArgs e)
    {
        await SearchLiteratureAsync();
    }

    private async void OnLiteratureQueryKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            e.Handled = true;
            await SearchLiteratureAsync();
        }
    }

    private async Task SearchLiteratureAsync()
    {
        if (_literatureBusy)
        {
            return;
        }

        var query = LiteratureQueryBox.Text.Trim();
        if (query.Length < 2)
        {
            ShowLiteratureError("请输入至少 2 个字符的检索词。");
            LiteratureQueryBox.Focus(FocusState.Programmatic);
            return;
        }

        var sources = SelectedSources();
        if (sources.Count == 0)
        {
            ShowLiteratureError("请至少选择一个来源（Crossref 或 OpenAlex）。");
            return;
        }

        var limit = SelectedLimit();

        HideLiteratureError();
        HideLiteratureImportNote();
        _literatureResults.Clear();
        LiteratureReportsPanel.Children.Clear();
        LiteratureStateBorder.Visibility = Visibility.Collapsed;
        LiteratureCountText.Text = string.Empty;
        UpdateImportState();
        SetLiteratureBusy(true);

        try
        {
            var result = await Task.Run(() => App.Core.SearchLiterature(query, sources, limit));
            RenderLiteratureReports(result.Reports);

            foreach (var record in result.Results)
            {
                _literatureResults.Add(new LiteratureItem(record));
            }

            var countText = result.Results.Count == 1 ? "1 条" : $"{result.Results.Count} 条";
            if (result.DuplicatesRemoved > 0)
            {
                countText += $" · 合并重复 {result.DuplicatesRemoved} 条";
            }

            LiteratureCountText.Text = countText;

            if (result.Results.Count == 0)
            {
                LiteratureStateTitleText.Text = "没有检索到文献";
                LiteratureStateText.Text = ExplainEmptyResult(result);
                LiteratureStateBorder.Visibility = Visibility.Visible;
            }

            UpdateImportState();
        }
        catch (NativeCoreUnavailableException)
        {
            ShowLiteratureError("找不到原生核心 sciark_core.dll，无法检索。请先按 README 部署核心。");
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params")
        {
            ShowLiteratureError($"检索参数无效：{ex.Message}");
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented")
        {
            ShowLiteratureError("该核心版本还没有 literature.search（核心 M2 未部署）。请更新 sciark_core.dll 后重试。");
        }
        catch (NativeCoreException ex)
        {
            ShowLiteratureError($"检索失败（{ex.Code}）：{ex.Message}");
        }
        catch (Exception ex)
        {
            var detail = string.IsNullOrWhiteSpace(ex.Message) ? ex.GetType().Name : ex.Message;
            ShowLiteratureError($"检索失败：{detail}");
        }
        finally
        {
            SetLiteratureBusy(false);
        }
    }

    private static string ExplainEmptyResult(LiteratureSearchResult result)
    {
        var failed = result.Reports
            .Where(report => string.Equals(report.Status, "error", StringComparison.OrdinalIgnoreCase))
            .ToList();
        if (result.Reports.Count > 0 && failed.Count == result.Reports.Count)
        {
            var details = string.Join(
                "；",
                failed.Select(report => $"{UiText.LiteratureSourceLabel(report.Source)} — {report.Message ?? "未知错误"}"));
            return $"所有来源都失败了：{details}。请检查网络连接或稍后重试。";
        }

        var empty = result.Reports
            .Where(report => string.Equals(report.Status, "empty", StringComparison.OrdinalIgnoreCase))
            .Select(report => UiText.LiteratureSourceLabel(report.Source))
            .ToList();
        if (empty.Count > 0)
        {
            return $"{string.Join(" 与 ", empty)} 都没有匹配结果。换一个更宽的关键词，或关闭某个来源再试。";
        }

        return "核心返回了空结果。换一个关键词，或在上方的来源报告里查看各来源状态。";
    }

    private void RenderLiteratureReports(IReadOnlyList<LiteratureSourceReport> reports)
    {
        LiteratureReportsPanel.Children.Clear();
        foreach (var report in reports)
        {
            var item = new LiteratureReportItem(report);
            var text = $"{item.SourceLabel} · {item.StatusLabel} · {item.CountLabel} · {item.MsLabel}";
            if (!string.IsNullOrWhiteSpace(item.Message))
            {
                text += $"\n{item.Message}";
            }

            var chip = new Border
            {
                Background = ResourceBrush(item.IsError ? "RedSoftBrush" : "PineSoftBrush"),
                BorderBrush = ResourceBrush(item.IsError ? "RedBrush" : "LineSoftBrush"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(5),
                Padding = new Thickness(10, 6, 10, 6),
                VerticalAlignment = VerticalAlignment.Top,
                Child = new TextBlock
                {
                    Text = text,
                    Style = (Style)Application.Current.Resources["CaptionTextStyle"],
                    TextWrapping = TextWrapping.Wrap,
                    MaxWidth = 330
                }
            };
            LiteratureReportsPanel.Children.Add(chip);
        }
    }

    private List<string> SelectedSources()
    {
        var sources = new List<string>();
        if (CrossrefCheckBox.IsChecked == true)
        {
            sources.Add("crossref");
        }

        if (OpenAlexCheckBox.IsChecked == true)
        {
            sources.Add("openalex");
        }

        return sources;
    }

    private int SelectedLimit()
    {
        return LiteratureLimitBox.SelectedItem is ComboBoxItem { Tag: string tag }
               && int.TryParse(tag, out var limit)
            ? Math.Clamp(limit, 1, 50)
            : 10;
    }

    private void OnPaperSelectionChanged(object sender, RoutedEventArgs e)
    {
        if (sender is CheckBox { DataContext: LiteratureItem item } checkBox)
        {
            item.IsSelected = checkBox.IsChecked == true;
        }

        UpdateImportState();
    }

    private void UpdateImportState()
    {
        var selected = _literatureResults.Count(item => item.IsSelected);
        ImportSelectedButton.Content = $"收入当前课题（{selected}）";
        ImportSelectedButton.IsEnabled = !_literatureBusy && selected > 0;
    }

    private async void OnImportSelectedClick(object sender, RoutedEventArgs e)
    {
        await ImportSelectedPapersAsync();
    }

    private async Task ImportSelectedPapersAsync()
    {
        if (_literatureBusy || _args is null)
        {
            return;
        }

        var selected = _literatureResults.Where(item => item.IsSelected).Select(item => item.Record).ToList();
        if (selected.Count == 0)
        {
            return;
        }

        HideLiteratureError();
        HideLiteratureImportNote();
        SetLiteratureBusy(true);

        try
        {
            var result = await Task.Run(() => App.Core.ImportPapers(_args.Project.Id, selected));
            _literatureImportedTotal += result.Imported;

            foreach (var item in _literatureResults)
            {
                item.IsSelected = false;
            }

            UpdateImportState();

            // Show the authoritative stored total and refresh the "已收入文献" list immediately.
            await LoadStoredPapersAsync(force: true);
            LiteratureImportText.Text = _storedPapersLoaded
                ? $"已收入 {result.Imported} 篇，重复 {result.Duplicates} 篇；当前课题库中共 {_storedPaperTotal} 篇，本次会话累计收入 {_literatureImportedTotal} 篇。"
                : $"已收入 {result.Imported} 篇，重复 {result.Duplicates} 篇；本次会话累计收入 {_literatureImportedTotal} 篇。";
            LiteratureImportBorder.Visibility = Visibility.Visible;
        }
        catch (NativeCoreUnavailableException)
        {
            ShowLiteratureError("找不到原生核心 sciark_core.dll，文献未收入。");
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowLiteratureError("课题数据库当前不可写，文献未收入。请返回启动页选择可写数据目录后重试。");
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            ShowLiteratureError("核心中找不到当前课题，无法收入文献。请返回启动页重新打开课题。");
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented")
        {
            ShowLiteratureError("该核心版本还没有 papers.import（核心 M2 未部署）。请更新 sciark_core.dll 后重试。");
        }
        catch (NativeCoreException ex)
        {
            ShowLiteratureError($"文献收入失败（{ex.Code}）：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowLiteratureError($"文献收入失败：{ex.Message}");
        }
        finally
        {
            SetLiteratureBusy(false);
        }
    }

    private void SetLiteratureBusy(bool busy)
    {
        _literatureBusy = busy;
        LiteratureBusyRing.IsActive = busy;
        LiteratureBusyRing.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
        LiteratureBusyText.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
        LiteratureSearchButton.IsEnabled = !busy;
        LiteratureSearchButton.Content = busy ? "检索中…" : "检索";
        LiteratureQueryBox.IsEnabled = !busy;
        LiteratureLimitBox.IsEnabled = !busy;
        UpdateImportState();
    }

    private void ShowLiteratureError(string message)
    {
        LiteratureErrorText.Text = message;
        LiteratureErrorBorder.Visibility = Visibility.Visible;
    }

    private void HideLiteratureError()
    {
        LiteratureErrorBorder.Visibility = Visibility.Collapsed;
    }

    private void HideLiteratureImportNote()
    {
        LiteratureImportBorder.Visibility = Visibility.Collapsed;
    }

    // ---------------------------------------------------------------------------------------
    // Stored library (papers.list, core 0.3.0)
    // ---------------------------------------------------------------------------------------

    private async void OnStoredPapersRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadStoredPapersAsync(force: true);
    }

    /// <summary>
    /// Reads the project's stored papers from the core. The count and the list come from
    /// <c>papers.list</c> only; when the core cannot answer, the card explains why and shows no data.
    /// </summary>
    private async Task LoadStoredPapersAsync(bool force = false)
    {
        if (_args is null || _storedPapersLoading || (_storedPapersLoaded && !force))
        {
            return;
        }

        _storedPapersLoading = true;
        StoredPapersRefreshButton.IsEnabled = false;
        UpdateLibraryActionButtons();
        StoredPapersCountText.Text = "读取中…";
        ShowStoredPapersState("正在读取当前课题的已收入文献…", error: false);

        try
        {
            var projectId = _args.Project.Id;
            var result = await Task.Run(() => App.Core.ListPapers(projectId, StoredPapersPageSize, 0));

            _storedPapers.Clear();
            foreach (var paper in result.Papers)
            {
                _storedPapers.Add(new StoredPaperItem(paper));
            }

            _storedPaperTotal = result.Total;
            _storedPapersLoaded = true;
            StoredPapersCountText.Text = DescribeStoredCount(result);

            if (result.Total == 0)
            {
                ShowStoredPapersState(
                    "还没有收入文献。检索后勾选结果并点击「收入当前课题」，或从校园数据库导出 .ris 后点「导入 RIS」，文献会保存在当前课题的库中。",
                    error: false);
            }
            else if (result.Papers.Count < result.Total)
            {
                ShowStoredPapersState(
                    $"当前课题库中共 {result.Total} 篇；这里按时间显示最近的 {result.Papers.Count} 篇。",
                    error: false);
            }
            else
            {
                StoredPapersStateText.Visibility = Visibility.Collapsed;
            }
        }
        catch (NativeCoreUnavailableException)
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState("找不到原生核心 sciark_core.dll，无法读取已收入文献。请先按 README 部署核心。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented")
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState(
                $"当前核心还没有 papers.list（{ex.Code}），需要 core 0.3.0 或更新；更新 sciark_core.dll 后点击「刷新」。",
                error: false);
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState("课题数据库当前不可用，无法读取已收入文献。请返回启动页选择可写数据目录后重试。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState("核心中找不到当前课题，无法读取已收入文献。请返回启动页重新打开课题。", error: true);
        }
        catch (NativeCoreException ex)
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState($"读取已收入文献失败（{ex.Code}）：{ex.Message}", error: true);
        }
        catch (Exception ex)
        {
            _storedPapersLoaded = false;
            _storedPapers.Clear();
            StoredPapersCountText.Text = "—";
            ShowStoredPapersState($"读取已收入文献失败：{ex.Message}", error: true);
        }
        finally
        {
            _storedPapersLoading = false;
            StoredPapersRefreshButton.IsEnabled = true;
            UpdateLibraryActionButtons();
        }
    }

    private static string DescribeStoredCount(PaperListResult result) =>
        result.Papers.Count < result.Total
            ? $"共 {result.Total} 篇 · 显示 {result.Papers.Count} 篇"
            : $"共 {result.Total} 篇";

    private void ShowStoredPapersState(string message, bool error)
    {
        StoredPapersStateText.Text = message;
        StoredPapersStateText.Foreground = ResourceBrush(error ? "RedBrush" : "MutedBrush");
        StoredPapersStateText.Visibility = Visibility.Visible;
    }

    // ---------------------------------------------------------------------------------------
    // RIS handoff (M2.3a: papers.importRis, core 0.7.0). The client only reads the chosen file as
    // text and hands it to the core, which owns RIS parsing, DOI/title dedupe and storage. The UI
    // reports exactly the counts the core returned and never fabricates a successful import.
    // ---------------------------------------------------------------------------------------

    private async void OnImportRisClick(object sender, RoutedEventArgs e)
    {
        await ImportRisAsync();
    }

    private async Task ImportRisAsync()
    {
        if (_args is null || _risImportBusy)
        {
            return;
        }

        if (App.MainWindow is null)
        {
            ShowRisImportNote("窗口尚未就绪，无法打开 RIS 文件选择器。", error: true);
            return;
        }

        string? path;
        try
        {
            var picker = new FileOpenPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            picker.FileTypeFilter.Add(".ris");
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

            var file = await picker.PickSingleFileAsync();
            if (file is null)
            {
                return;
            }

            if (!file.Name.EndsWith(".ris", StringComparison.OrdinalIgnoreCase))
            {
                ShowRisImportNote("只能导入 .ris 文件；本次选择没有传给核心。", error: true);
                return;
            }

            if (string.IsNullOrWhiteSpace(file.Path))
            {
                ShowRisImportNote("这个文件没有可读取的本地路径（可能来自虚拟盘或云占位），请先下载到本机再导入。", error: true);
                return;
            }

            var info = new FileInfo(file.Path);
            if (info.Length <= 0)
            {
                ShowRisImportNote("这个 RIS 文件是空的，没有任何可导入记录。", error: true);
                return;
            }

            if (info.Length > RisMaxBytes)
            {
                ShowRisImportNote(
                    $"这个 RIS 文件有 {FormatPdfSize(info.Length)}，超过核心 10 MB 上限；请拆分后再导入。",
                    error: true);
                return;
            }

            path = file.Path;
        }
        catch (Exception ex)
        {
            ShowRisImportNote("无法打开文件选择器：" + ex.Message, error: true);
            return;
        }

        _risImportBusy = true;
        UpdateLibraryActionButtons();
        ShowRisImportNote($"正在读取「{Path.GetFileName(path)}」并交给核心解析…", error: false, warning: true);

        try
        {
            string ris;
            try
            {
                // RIS exported by WOS/Scopus is usually UTF-8 (often with a BOM); ReadAllText honors
                // the BOM and otherwise falls back to UTF-8.
                ris = await File.ReadAllTextAsync(path);
            }
            catch (Exception ex)
            {
                ShowRisImportNote("无法读取 RIS 文件：" + ex.Message, error: true);
                return;
            }

            if (string.IsNullOrWhiteSpace(ris))
            {
                ShowRisImportNote("RIS 文件里没有文本内容；没有向核心写入任何记录。", error: true);
                return;
            }

            var projectId = _args.Project.Id;
            var result = await Task.Run(() => App.Core.ImportRis(projectId, ris, RisSource, RisTags));

            var imported = result.Imported;
            var duplicates = result.Duplicates;
            string message;
            var isError = false;
            var isWarning = false;
            if (imported == 0 && duplicates == 0)
            {
                message = "核心没有从这份 RIS 里解析出可导入记录（0 新增 / 0 重复）。请确认文件由 Web of Science、Scopus 或校园数据库导出，并包含 TY / ER 记录标记。";
                isError = true;
            }
            else if (imported == 0)
            {
                message = $"这份 RIS 里的 {duplicates} 条记录都已存在于当前课题（DOI 或标题重复），没有新增条目。";
                isWarning = true;
            }
            else if (duplicates > 0)
            {
                message = $"部分导入：新增 {imported} 篇，{duplicates} 篇因 DOI 或标题重复已跳过（来源 campus · 标签 Campus）。";
                isWarning = true;
            }
            else
            {
                message = $"已导入 {imported} 篇文献（来源 campus · 标签 Campus）。";
            }

            await LoadStoredPapersAsync(force: true);
            if (imported > 0)
            {
                message += _storedPapersLoaded
                    ? $"当前课题文献库共 {_storedPaperTotal} 篇。"
                    : "文献库刷新失败，请稍后点击「刷新」查看导入结果。";
            }

            ShowRisImportNote(message, isError, isWarning);
        }
        catch (NativeCoreUnavailableException)
        {
            ShowRisImportNote("找不到原生核心 sciark_core.dll，无法导入 RIS。请先按 README 部署核心。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            ShowRisImportNote(
                $"当前核心还没有 papers.importRis（{ex.Code}），需要 core 0.7.0；现有文献库不会被改动。更新 sciark_core.dll 后重试。",
                error: false,
                warning: true);
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowRisImportNote("课题数据库当前不可用，无法保存 RIS 记录。请返回启动页选择可写数据目录后重试。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            ShowRisImportNote("核心中找不到当前课题，无法导入 RIS。请返回启动页重新打开课题。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "invalid_ris" or "ris_too_large" or "too_many_records" or "file_too_large")
        {
            ShowRisImportNote($"核心拒绝了这份 RIS（{ex.Code}）：{ex.Message}", error: true);
        }
        catch (NativeCoreException ex)
        {
            ShowRisImportNote($"导入 RIS 失败（{ex.Code}）：{ex.Message}", error: true);
        }
        catch (Exception ex)
        {
            ShowRisImportNote("导入 RIS 失败：" + ex.Message, error: true);
        }
        finally
        {
            _risImportBusy = false;
            UpdateLibraryActionButtons();
        }
    }

    private void ShowRisImportNote(string message, bool error, bool warning = false)
    {
        RisImportNoteText.Text = message;
        var (background, border, foreground) = error
            ? ("RedSoftBrush", "RedBrush", "RedBrush")
            : warning
                ? ("GoldSoftBrush", "GoldBrush", "InkSoftBrush")
                : ("PineSoftBrush", "PineBrush", "PineDeepBrush");
        RisImportNoteBorder.Background = ResourceBrush(background);
        RisImportNoteBorder.BorderBrush = ResourceBrush(border);
        RisImportNoteText.Foreground = ResourceBrush(foreground);
        RisImportNoteBorder.Visibility = Visibility.Visible;
    }

    // ---------------------------------------------------------------------------------------
    // PDF import and viewer (M2.2: papers.importPdf / papers.pdf, core 0.6.0)
    // ---------------------------------------------------------------------------------------

    private async void OnImportPdfClick(object sender, RoutedEventArgs e)
    {
        await ImportPdfAsync();
    }

    private async Task ImportPdfAsync()
    {
        if (_args is null || _pdfImportBusy)
        {
            return;
        }

        if (App.MainWindow is null)
        {
            ShowStoredPdfNote("窗口尚未就绪，无法打开 PDF 文件选择器。", error: true);
            return;
        }

        string? path;
        try
        {
            var picker = new FileOpenPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            picker.FileTypeFilter.Add(".pdf");
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);

            var file = await picker.PickSingleFileAsync();
            if (file is null)
            {
                return;
            }

            if (!file.Name.EndsWith(".pdf", StringComparison.OrdinalIgnoreCase))
            {
                ShowStoredPdfNote("只能导入 .pdf 文件；本次选择没有传给核心。", error: true);
                return;
            }

            if (string.IsNullOrWhiteSpace(file.Path))
            {
                ShowStoredPdfNote("这个文件没有可读取的本地路径（可能来自虚拟盘或云占位），请先下载到本机再导入。", error: true);
                return;
            }

            path = file.Path;
        }
        catch (Exception ex)
        {
            ShowStoredPdfNote("无法打开文件选择器：" + ex.Message, error: true);
            return;
        }

        _pdfImportBusy = true;
        UpdateLibraryActionButtons();
        ShowStoredPdfNote($"正在导入「{Path.GetFileName(path)}」；核心会复制到课题附件目录并校验 PDF…", error: false, warning: true);

        try
        {
            var projectId = _args.Project.Id;
            var result = await Task.Run(() => App.Core.ImportPdf(projectId, path));

            var title = string.IsNullOrWhiteSpace(result.Title) ? Path.GetFileNameWithoutExtension(path) : result.Title.Trim();
            var size = FormatPdfSize(result.PdfSize > 0 ? result.PdfSize : new FileInfo(path).Length);
            if (!result.HasPdf || result.PdfSize <= 0)
            {
                ShowStoredPdfNote(
                    $"核心返回了「{title}」，但没有确认已保存 PDF；不会把它当成成功导入。请刷新后检查文献库。",
                    error: true);
            }
            else if (result.Duplicate)
            {
                ShowStoredPdfNote(
                    $"「{title}」已存在于当前课题，已把这份 PDF（{size}）挂到已有文献，没有重复建条目。",
                    error: false);
            }
            else
            {
                ShowStoredPdfNote($"已导入「{title}」（PDF {size}），文献库已刷新。", error: false);
            }

            await LoadStoredPapersAsync(force: true);
        }
        catch (NativeCoreUnavailableException)
        {
            ShowStoredPdfNote("找不到原生核心 sciark_core.dll，无法导入 PDF。请先按 README 部署核心。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            ShowStoredPdfNote(
                $"当前核心还没有 papers.importPdf（{ex.Code}），需要 core 0.6.0；现有文献库不会被改动。更新 sciark_core.dll 后重试。",
                error: false,
                warning: true);
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowStoredPdfNote("课题数据库当前不可用，无法保存 PDF。请返回启动页选择可写数据目录后重试。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            ShowStoredPdfNote("核心中找不到当前课题，无法导入 PDF。请返回启动页重新打开课题。", error: true);
        }
        catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "invalid_pdf" or "pdf_too_large" or "file_too_large")
        {
            ShowStoredPdfNote($"核心拒绝了这份 PDF（{ex.Code}）：{ex.Message}", error: true);
        }
        catch (NativeCoreException ex)
        {
            ShowStoredPdfNote($"导入 PDF 失败（{ex.Code}）：{ex.Message}", error: true);
        }
        catch (Exception ex)
        {
            ShowStoredPdfNote("导入 PDF 失败：" + ex.Message, error: true);
        }
        finally
        {
            _pdfImportBusy = false;
            UpdateLibraryActionButtons();
        }
    }

    private void UpdateLibraryActionButtons()
    {
        var enabled = !_storedPapersLoading && !_pdfImportBusy && !_risImportBusy;
        ImportPdfButton.IsEnabled = enabled;
        ImportRisButton.IsEnabled = enabled;
    }

    private void ShowStoredPdfNote(string message, bool error, bool warning = false)
    {
        StoredPdfNoteText.Text = message;
        var (background, border, foreground) = error
            ? ("RedSoftBrush", "RedBrush", "RedBrush")
            : warning
                ? ("GoldSoftBrush", "GoldBrush", "InkSoftBrush")
                : ("PineSoftBrush", "PineBrush", "PineDeepBrush");
        StoredPdfNoteBorder.Background = ResourceBrush(background);
        StoredPdfNoteBorder.BorderBrush = ResourceBrush(border);
        StoredPdfNoteText.Foreground = ResourceBrush(foreground);
        StoredPdfNoteBorder.Visibility = Visibility.Visible;
    }

    private async void OnOpenStoredPdfClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string paperId } || string.IsNullOrWhiteSpace(paperId) || _args is null)
        {
            return;
        }

        await OpenStoredPdfAsync(paperId);
    }

    private async Task OpenStoredPdfAsync(string paperId)
    {
        var item = _storedPapers.FirstOrDefault(paper => paper.Id == paperId);
        ShowPdfViewerLoading(item?.Title ?? "PDF 预览");

        try
        {
            var projectId = _args!.Project.Id;
            var pdf = await Task.Run(() => App.Core.GetPaperPdf(projectId, paperId));

            if (string.IsNullOrWhiteSpace(pdf.Path) || !File.Exists(pdf.Path))
            {
                ShowPdfViewerError("核心返回的 PDF 路径不存在或不可读：" + (string.IsNullOrWhiteSpace(pdf.Path) ? "（空路径）" : pdf.Path));
                return;
            }

            var size = pdf.Size > 0 ? pdf.Size : new FileInfo(pdf.Path).Length;
            var title = item?.Title ?? (string.IsNullOrWhiteSpace(pdf.FileName) ? "PDF 预览" : pdf.FileName);
            PdfViewerTitleText.Text = title;
            _pdfMetaBase = $"{pdf.FileName} · {FormatPdfSize(size)} · 本机附件副本";
            PdfViewerErrorBorder.Visibility = Visibility.Collapsed;
            _pdfReady = true;
            _pdfTabAnnotate = true;
            ApplyPdfTab();

            // WebView2's built-in PDF viewer needs a file URI; the core already copied the PDF into
            // its attachments directory, so the client never fabricates or rewrites the file.
            PdfViewerWebView.Source = new Uri(pdf.Path);

            // Normalized annotations need our own rasterized pages: WebView2 paints into its own
            // window, so a XAML canvas stacked above it cannot receive pointer input or page geometry.
            await PdfAnnotator.OpenAsync(projectId, paperId, title, pdf.Path);
            RefreshPdfMeta();
        }
        catch (NativeCoreUnavailableException)
        {
            ShowPdfViewerError("找不到原生核心 sciark_core.dll，无法读取 PDF 路径。");
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            ShowPdfViewerError($"当前核心还没有 papers.pdf（{ex.Code}），需要 core 0.6.0。");
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            ShowPdfViewerError("课题数据库当前不可用，无法读取 PDF。");
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            ShowPdfViewerError("核心中找不到这篇文献或它的 PDF 附件；它可能已被删除，或不属于当前课题。");
        }
        catch (NativeCoreException ex)
        {
            ShowPdfViewerError($"读取 PDF 失败（{ex.Code}）：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowPdfViewerError("打开 PDF 失败：" + ex.Message);
        }
    }

    private void ShowPdfViewerLoading(string title)
    {
        _pdfViewerVisible = true;
        _pdfReady = false;
        _pdfTabAnnotate = true;
        PdfViewerOverlay.Visibility = Visibility.Visible;
        PdfViewerTitleText.Text = title;
        PdfViewerMetaText.Text = "正在读取本机附件…";
        PdfViewerErrorBorder.Visibility = Visibility.Collapsed;
        PdfAnnotator.Visibility = Visibility.Collapsed;
        PdfViewerWebView.Visibility = Visibility.Collapsed;
        PdfViewerLoadingPanel.Visibility = Visibility.Visible;
        PdfAnnotateTabButton.Background = ResourceBrush("PineSoftBrush");
        PdfOriginalTabButton.Background = ResourceBrush("TransparentBrush");
        PdfViewerStateText.Text = "正在向 NativeCore 读取 PDF 路径…";
        PdfViewerCloseButton.Focus(FocusState.Programmatic);
    }

    private void ShowPdfViewerError(string message)
    {
        _pdfReady = false;
        PdfViewerLoadingPanel.Visibility = Visibility.Collapsed;
        PdfViewerWebView.Visibility = Visibility.Collapsed;
        PdfAnnotator.Visibility = Visibility.Collapsed;
        PdfViewerErrorText.Text = message;
        PdfViewerErrorBorder.Visibility = Visibility.Visible;
        PdfViewerMetaText.Text = "没有可显示的 PDF";
    }

    private void OnPdfViewerCloseClick(object sender, RoutedEventArgs e)
    {
        ClosePdfViewer();
    }

    private void ClosePdfViewer()
    {
        _pdfViewerVisible = false;
        _pdfReady = false;
        PdfViewerOverlay.Visibility = Visibility.Collapsed;
        PdfViewerWebView.Visibility = Visibility.Collapsed;
        PdfAnnotator.Unload();
        PdfAnnotator.Visibility = Visibility.Collapsed;
        PdfViewerErrorBorder.Visibility = Visibility.Collapsed;
        PdfViewerLoadingPanel.Visibility = Visibility.Visible;
        try
        {
            PdfViewerWebView.CoreWebView2?.Navigate("about:blank");
        }
        catch
        {
            // The runtime may already be torn down; hiding the viewer is still correct.
        }
    }

    private void OnPdfTabClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string tag })
        {
            return;
        }

        _pdfTabAnnotate = tag != "original";
        ApplyPdfTab();
    }

    private void ApplyPdfTab()
    {
        var annotate = _pdfTabAnnotate;
        PdfAnnotateTabButton.Background = ResourceBrush(annotate ? "PineSoftBrush" : "TransparentBrush");
        PdfOriginalTabButton.Background = ResourceBrush(annotate ? "TransparentBrush" : "PineSoftBrush");

        if (!_pdfReady)
        {
            PdfAnnotator.Visibility = Visibility.Collapsed;
            PdfViewerWebView.Visibility = Visibility.Collapsed;
            return;
        }

        PdfViewerErrorBorder.Visibility = Visibility.Collapsed;
        PdfViewerLoadingPanel.Visibility = Visibility.Collapsed;
        PdfAnnotator.Visibility = annotate ? Visibility.Visible : Visibility.Collapsed;
        PdfViewerWebView.Visibility = annotate ? Visibility.Collapsed : Visibility.Visible;
        DispatcherQueue.TryEnqueue(SizePdfSurface);
    }

    /// <summary>
    /// 覆盖层里两个宿主（WebView2 与标注阅读器）都按像素渲染，靠 Collapsed → Visible
    /// 的自动测量会沿用折叠时的期望尺寸，因此显式给它们覆盖层内的确定尺寸。
    /// </summary>
    private void SizePdfSurface()
    {
        if (!_pdfReady || PdfViewerOverlay.ActualWidth <= 0)
        {
            return;
        }

        var width = Math.Max(520, PdfViewerOverlay.ActualWidth - 84);
        var height = Math.Max(180, PdfViewerOverlay.ActualHeight - 132);
        PdfAnnotator.Width = width;
        PdfAnnotator.Height = height;
        PdfViewerWebView.Width = width;
        PdfViewerWebView.Height = height;
    }

    private void RefreshPdfMeta()
    {
        if (!_pdfReady)
        {
            return;
        }

        PdfViewerMetaText.Text = $"{_pdfMetaBase} · {PdfAnnotator.AnnotationCount} 条标注";
    }

    private static string FormatPdfSize(long bytes) => bytes switch
    {
        >= 1024 * 1024 => $"{bytes / 1024d / 1024d:0.0} MB",
        >= 1024 => $"{bytes / 1024d:0.0} KB",
        _ => $"{bytes} B"
    };

    // ---------------------------------------------------------------------------------------
    // Helpers
    // ---------------------------------------------------------------------------------------

    private void OnBackClick(object sender, RoutedEventArgs e)
    {
        if (Frame.CanGoBack)
        {
            Frame.GoBack();
        }
        else
        {
            Frame.Navigate(typeof(LaunchPage));
        }
    }

    private static string DescribeUpdated(string updatedAt)
    {
        if (!DateTimeOffset.TryParse(updatedAt, out var parsed))
        {
            return string.IsNullOrWhiteSpace(updatedAt) ? "—" : updatedAt;
        }

        return $"{UiText.UpdatedLabel(updatedAt)} · {parsed.ToLocalTime():yyyy-MM-dd HH:mm}";
    }

    private static Brush ResourceBrush(string key) => (Brush)Application.Current.Resources[key];

    private sealed record NavEntry(
        WorkspaceModule Module,
        Button Button,
        TextBlock NameText,
        TextBlock NumberText);
}
