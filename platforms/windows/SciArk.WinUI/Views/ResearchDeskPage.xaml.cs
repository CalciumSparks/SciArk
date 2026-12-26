using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Json;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Pickers;

namespace SciArk.WinUI.Views;

/// <summary>
/// SciArk 0.22 "Quiet Desk": five user-goal workspaces (desk/discover/read/synthesize/write),
/// an evidence copilot, CAS document editing and append-only revisions. Legacy milestone pages
/// remain in the assembly for compatibility, but new projects open here.
/// </summary>
public sealed partial class ResearchDeskPage : Page
{
    private static readonly JsonSerializerOptions ModelJson = new()
    {
        PropertyNameCaseInsensitive = true
    };

    private WorkspaceNavigationArgs? _args;
    private string _projectId = string.Empty;
    private ProjectSummary _project = new();
    private string _activeTab = "desk";
    private string _dataDir = string.Empty;
    private bool _dataDirLoaded;
    private bool _workspaceSaving;

    private readonly Dictionary<string, Button> _navButtons = new();
    private List<PaperSummary> _papers = [];
    private int _papersTotal;
    private readonly HashSet<string> _discoverImportedKeys = new(StringComparer.OrdinalIgnoreCase);
    private List<DeskEvidenceCard> _evidence = [];
    private List<DeskClaimLink> _claims = [];
    private List<DeskSearchHit> _readHits = [];
    private List<DeskRevision> _projectRevisions = [];
    private List<DeskRevision> _docRevisions = [];
    private List<DeskEditorSuggestion> _suggestions = [];
    private List<DeskModelProfile> _profiles = [];

    private DeskDocument? _doc;
    private int _selectedSection = 0;
    private bool _loadingDocument;
    private bool _dirty;
    private bool _writeBusy;
    private bool _searchBusy;
    private bool _copilotBusy;
    private bool _discoverSourcesLoading;
    private bool _discoverSourcesLoaded;
    private bool _discoverBusy;
    private bool _discoverSchoolSearchBusy;
    private List<LiteratureSourceInfo> _discoverFreeSources = [];
    private List<CampusSourceInfo> _discoverCampusSources = [];
    private CampusSchoolSelection? _discoverSchool;
    private readonly HashSet<string> _discoverSelectedFree = new(StringComparer.OrdinalIgnoreCase);
    private readonly HashSet<string> _discoverSelectedCampus = new(StringComparer.OrdinalIgnoreCase);
    private static readonly JsonSerializerOptions ReportExportJson = new()
    {
        WriteIndented = true,
        Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    };
    private DiscoverSearchSession? _discoverSession;
    private List<RankedPaper> _discoverResults = [];
    private bool _discoverResultsSmart;
    private readonly List<(PaperRecord Record, Button Button)> _discoverResultButtons = new();
    private Dictionary<string, object?>? _lastDiscoverReportPayload;
    private string _lastDiscoverQuery = string.Empty;
    private FullTextCapabilities? _discoverFullText;
    private string _discoverCalibrationLine = string.Empty;
    private CancellationTokenSource? _copilotCts;
    private string _embeddingNote = string.Empty;
    private DispatcherQueueTimer? _autosaveTimer;

    private ReviewResult? _review;
    private string _reviewFilter = "all";
    private bool _reviewBusy;
    private bool _reviewDeciding;

    public ResearchDeskPage()
    {
        InitializeComponent();
        _navButtons["desk"] = NavDeskButton;
        _navButtons["discover"] = NavDiscoverButton;
        _navButtons["read"] = NavReadButton;
        _navButtons["synthesize"] = NavSynthesizeButton;
        _navButtons["write"] = NavWriteButton;
        _navButtons["review"] = NavReviewButton;
        RegisterAccelerators();
        RenderTaskSuggestions();
        Loaded += OnDeskLoaded;
        Unloaded += (_, _) => _autosaveTimer?.Stop();
    }

    /// <summary>
    /// Keyboard shortcuts: Ctrl+1..6 follow the research route, Ctrl+Shift+C toggles the copilot,
    /// Ctrl+K focuses the desk task entry, Escape stops an in-flight model stream, F1 /
    /// Ctrl+Shift+H toggles the first-run guide, Ctrl+Shift+M opens models &amp; privacy and
    /// Ctrl+Shift+R refreshes the current tab.
    /// </summary>
    private void RegisterAccelerators()
    {
        var keys = new (Windows.System.VirtualKey Key, Windows.System.VirtualKeyModifiers Modifiers, Action Handler)[]
        {
            (Windows.System.VirtualKey.Number1, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("desk")),
            (Windows.System.VirtualKey.Number2, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("discover")),
            (Windows.System.VirtualKey.Number3, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("read")),
            (Windows.System.VirtualKey.Number4, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("synthesize")),
            (Windows.System.VirtualKey.Number5, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("write")),
            (Windows.System.VirtualKey.Number6, Windows.System.VirtualKeyModifiers.Control, () => _ = NavigateFromShortcutAsync("review")),
            (Windows.System.VirtualKey.C, Windows.System.VirtualKeyModifiers.Control | Windows.System.VirtualKeyModifiers.Shift, () => OnCopilotToggleClick(this, new RoutedEventArgs())),
            (Windows.System.VirtualKey.K, Windows.System.VirtualKeyModifiers.Control, () =>
            {
                OpenCommandPalette();
            }),
            (Windows.System.VirtualKey.F1, Windows.System.VirtualKeyModifiers.None, () => _ = ToggleOnboardingAsync()),
            (Windows.System.VirtualKey.H, Windows.System.VirtualKeyModifiers.Control | Windows.System.VirtualKeyModifiers.Shift, () => _ = ToggleOnboardingAsync()),
            (Windows.System.VirtualKey.M, Windows.System.VirtualKeyModifiers.Control | Windows.System.VirtualKeyModifiers.Shift, () => OnModelsClick(this, new RoutedEventArgs())),
            (Windows.System.VirtualKey.R, Windows.System.VirtualKeyModifiers.Control | Windows.System.VirtualKeyModifiers.Shift, () => _ = RefreshCurrentTabAsync()),
            (Windows.System.VirtualKey.Escape, Windows.System.VirtualKeyModifiers.None, () =>
            {
                if (CommandPaletteOverlay.Visibility == Visibility.Visible)
                {
                    CloseCommandPalette();
                    return;
                }
                if (_copilotCts is not null && !_copilotCts.IsCancellationRequested) OnCopilotStopClick(this, new RoutedEventArgs());
            }),
        };
        foreach (var (key, modifiers, handler) in keys)
        {
            var accelerator = new KeyboardAccelerator { Key = key, Modifiers = modifiers };
            accelerator.Invoked += (_, args) =>
            {
                args.Handled = true;
                handler();
            };
            RootGrid.KeyboardAccelerators.Add(accelerator);
        }
    }

    private async Task NavigateFromShortcutAsync(string tab, bool focusPrimary = true)
    {
        try
        {
            await SwitchToAsync(tab);
            if (focusPrimary)
            {
                FocusPrimaryForTab(tab);
            }
        }
        catch (Exception ex) { SetError(ErrorMessage(ex)); }
    }

    private async Task RefreshCurrentTabAsync()
    {
        try
        {
            var tab = _activeTab;
            await SwitchToAsync(tab, flush: false, reload: true);
            _onboardingSignature = string.Empty;
            UpdateOnboarding(force: tab == "desk");
            FocusPrimaryForTab(tab);
        }
        catch (Exception ex) { SetError("刷新当前页失败：" + ErrorMessage(ex)); }
    }

    /// <summary>Focuses the primary input/action for the active tab after keyboard navigation.</summary>
    private void FocusPrimaryForTab(string tab)
    {
        Control? target = tab switch
        {
            "desk" => DeskTaskBox,
            "discover" => DiscoverQueryBox,
            "read" => ReadQueryBox,
            "synthesize" => SynthesisRecomputeButton,
            "write" => WriteEditorBox.IsEnabled ? WriteEditorBox : WriteTitleBox,
            "review" => ReviewRunButton,
            _ => null,
        };
        if (target is null) return;
        DispatcherQueue.TryEnqueue(() =>
        {
            try
            {
                if (target.IsLoaded && target.IsEnabled) target.Focus(FocusState.Programmatic);
            }
            catch (Exception)
            {
                // Focus is best-effort; never surface a focus failure over the page state.
            }
        });
    }

    private void OnDeskLoaded(object sender, RoutedEventArgs e)
    {
        ApplyResponsiveLayout(RootGrid.ActualWidth);
    }

    private void OnRootSizeChanged(object sender, SizeChangedEventArgs e)
    {
        ApplyResponsiveLayout(e.NewSize.Width);
    }

    /// <summary>
    /// High-DPI / narrow-window layout: the left rail shrinks from 232 to 184 to a 72px icon rail
    /// below 860 logical pixels; nav labels and brand text collapse at the narrow breakpoint.
    /// </summary>
    private void ApplyResponsiveLayout(double width)
    {
        if (width <= 0 || double.IsNaN(width) || double.IsInfinity(width))
        {
            return;
        }
        var railWidth = LayoutRules.RailWidth(width);
        var railColumn = RootGrid.ColumnDefinitions[0];
        var copilotColumn = RootGrid.ColumnDefinitions[2];
        var copilotOpen = copilotColumn.Width.Value > 0;
        // When the copilot is open it owns the horizontal space: collapse the rail rather than
        // squeezing the document below a readable line length.
        railColumn.Width = new GridLength(copilotOpen ? 0 : railWidth);
        RailPanel.Padding = LayoutRules.IsNarrow(width) ? new Thickness(8, 12, 8, 10) : new Thickness(12, 16, 12, 12);
        var showLabels = LayoutRules.ShowRailLabels(width) && !copilotOpen;
        var labelVisibility = showLabels ? Visibility.Visible : Visibility.Collapsed;
        RailBrandText.Visibility = labelVisibility;
        RailRouteLabel.Visibility = labelVisibility;
        foreach (var label in new[] { NavDeskLabel, NavDiscoverLabel, NavReadLabel, NavSynthesizeLabel, NavWriteLabel, NavReviewLabel })
        {
            label.Visibility = labelVisibility;
        }
        foreach (var number in new[] { NavDeskNumber, NavDiscoverNumber, NavReadNumber, NavSynthesizeNumber, NavWriteNumber, NavReviewNumber })
        {
            number.Visibility = labelVisibility;
        }
        UpdateRailBadges();
        foreach (var label in new[] { GuideButtonLabel, RailModelsLabel, ToolsButtonLabel, BackButtonLabel })
        {
            label.Visibility = labelVisibility;
        }
        if (!showLabels)
        {
            var collapsed = Visibility.Collapsed;
            RailProjectFolderText.Visibility = collapsed;
        }
        else
        {
            RailProjectFolderText.Visibility = Visibility.Visible;
        }
        var navPadding = LayoutRules.IsNarrow(width) ? new Thickness(8, 8, 8, 8) : new Thickness(10, 8, 10, 8);
        foreach (var button in _navButtons.Values)
        {
            button.Padding = navPadding;
        }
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

        _project = _args.Project;
        _projectId = _project.Id;
        _autosaveTimer = DispatcherQueue.GetForCurrentThread().CreateTimer();
        _autosaveTimer.Interval = TimeSpan.FromMilliseconds(900);
        _autosaveTimer.IsRepeating = false;
        _autosaveTimer.Tick += async (_, _) => await SaveEditorAsync(patchOnly: true);

        ApplyProjectHeader();
        var initialCopilotColumn = RootGrid.ColumnDefinitions[2];
        initialCopilotColumn.Width = new GridLength(0);
        CopilotToggleButton.Content = "展开 Copilot";
        await LoadProjectAsync();
        await EnsureDataDirAsync();
        LoadOnboardingState();
        await LoadProfilesAsync();
        var initialTab = _args.InitialModuleNumber is "desk" or "discover" or "read" or "synthesize" or "write" or "review"
            ? _args.InitialModuleNumber
            : "desk";
        await SwitchToAsync(initialTab, flush: false, reload: true);
        await LoadSynthesisAsync();
        EnsureSubTabsInitialized();
        UpdateRailBadges();
        UpdateCopilotContextChip();
        UpdateOnboarding(force: true);
        ApplyResponsiveLayout(RootGrid.ActualWidth);
    }

    // -------------------------------------------------------------------------------------
    // Shell & helpers
    // -------------------------------------------------------------------------------------

    private static Brush Br(string key) => (Brush)Application.Current.Resources[key];
    private static Style St(string key) => (Style)Application.Current.Resources[key];

    private static TextBlock Txt(string text, string style = "BodyTextStyle", bool wrap = true, bool selectable = false)
    {
        var block = new TextBlock
        {
            Text = text,
            TextWrapping = wrap ? TextWrapping.Wrap : TextWrapping.NoWrap,
            IsTextSelectionEnabled = selectable
        };
        if (Application.Current.Resources.TryGetValue(style, out var resource) && resource is Style s)
        {
            block.Style = s;
        }
        return block;
    }

    private static TextBlock Caption(string text, string? brush = null)
    {
        var block = Txt(text, "CaptionTextStyle");
        if (brush is not null) block.Foreground = Br(brush);
        return block;
    }

    private static Border Card(UIElement child, bool sunk = true)
    {
        return new Border
        {
            Style = St(sunk ? "SunkCardBorderStyle" : "CardBorderStyle"),
            Child = child
        };
    }

    private static Button ActionButton(string text, string styleKey, RoutedEventHandler click)
    {
        var button = new Button
        {
            Content = text,
            Style = St(styleKey),
            HorizontalAlignment = HorizontalAlignment.Left
        };
        button.Click += click;
        return button;
    }

    private static StackPanel Row(params UIElement[] children)
    {
        var panel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        foreach (var child in children) panel.Children.Add(child);
        return panel;
    }

    private static string StageLabel(string? stage) => stage switch
    {
        "literature" => "文献",
        "design" => "研究设计",
        "data" => "数据",
        "writing" => "写作",
        "done" => "完成",
        _ => "选题"
    };

    private static string Shorten(string text, int max = 220)
    {
        var trimmed = (text ?? string.Empty).Trim();
        return trimmed.Length <= max ? trimmed : trimmed[..max] + "…";
    }

    private const string MissingChatProfileMessage = "尚未选择聊天模型。打开「模型与隐私」，连接 TokenDance、配置 BYOK（自填 API Key），或使用本机已登录的 Claude Code / Codex（本地 CLI）。";

    private static string ErrorMessage(Exception ex) => ex switch
    {
        NativeCoreException nce => $"{nce.Message}（{nce.Code}）",
        _ => ex.Message
    };

    private void SetError(string message) => DeskErrorText.Text = message;

    private Task<T> CoreAsync<T>(Func<T> call) => Task.Run(call);

    private void ApplyProjectHeader()
    {
        RailProjectTitle.Text = _project.Title;
        RailStageText.Text = StageLabel(_project.Stage);
        RailModeText.Text = "本地优先";
        HeaderMetaText.Text = string.IsNullOrWhiteSpace(_project.Question) ? "尚未填写研究问题" : Shorten(_project.Question, 90);
        RailFooterText.Text = "Windows · 0.22 · 仅本机案件";
        RenderRouteStepper();
        DeskQuestionBox.Text = _project.Question;
        DeskSummaryBox.Text = _project.Summary;
        DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
        for (var i = 0; i < DeskStageBox.Items.Count; i++)
        {
            if (DeskStageBox.Items[i] is ComboBoxItem item && (item.Tag as string) == _project.Stage)
            {
                DeskStageBox.SelectedIndex = i;
                break;
            }
        }
        if (DeskStageBox.SelectedIndex < 0) DeskStageBox.SelectedIndex = 0;
        UpdateWorkspaceDisplays();
    }

    /// <summary>
    /// Reloads the project summary from the core so the header, desk and rail show the latest
    /// <c>workspaceDir</c> (projects.open returns it). Keeps the navigation payload when the core
    /// call fails; later actions surface their own errors.
    /// </summary>
    private async Task LoadProjectAsync()
    {
        try
        {
            var refreshed = await CoreAsync(() => App.Core.OpenProject(_projectId));
            if (refreshed is not null && !string.IsNullOrWhiteSpace(refreshed.Id))
            {
                _project = refreshed;
                ApplyProjectHeader();
            }
        }
        catch
        {
            // Keep the navigation payload; nothing to show until an actionable call fails.
        }
    }

    /// <summary>Reads the core data directory once so folder hints can show where sciark.db lives.</summary>
    private async Task EnsureDataDirAsync()
    {
        if (_dataDirLoaded)
        {
            return;
        }

        _dataDirLoaded = true;
        try
        {
            var bootstrap = await CoreAsync(() => App.Core.Bootstrap());
            _dataDir = bootstrap.DataDir ?? string.Empty;
        }
        catch
        {
            _dataDir = DataDirectoryPreference.DescribeCurrentTarget().DataDir;
        }

        UpdateWorkspaceDisplays();
    }

    private void UpdateWorkspaceDisplays()
    {
        var workspaceDir = (_project.WorkspaceDir ?? string.Empty).Trim();
        if (string.IsNullOrWhiteSpace(workspaceDir))
        {
            RailProjectFolderText.Text = "项目文件夹：未设置";
            ToolTipService.SetToolTip(RailProjectFolderText, "当前核心未报告项目文件夹（自定义项目文件夹需 0.24.0 核心）");
        }
        else
        {
            RailProjectFolderText.Text = "项目文件夹：" + workspaceDir;
            ToolTipService.SetToolTip(RailProjectFolderText, workspaceDir);
        }

        DeskWorkspaceOpenButton.IsEnabled = !string.IsNullOrWhiteSpace(workspaceDir);

        var dataDirKnown = !string.IsNullOrWhiteSpace(_dataDir);
        var dbPathText = dataDirKnown ? SafeCombine(_dataDir, "sciark.db") : "<数据目录>/sciark.db";
        var defaultFolderText = dataDirKnown
            ? SafeCombine(_dataDir, "projects", _projectId)
            : "<数据目录>/projects/" + _projectId;
        var hint = string.IsNullOrWhiteSpace(workspaceDir)
            ? $"当前核心未报告项目文件夹（自定义项目文件夹需 0.24.0 核心）。默认位置：{defaultFolderText}。"
            : $"当前项目文件夹：{workspaceDir}";
        hint += $"\n项目数据库位于数据目录（{dbPathText}）；此文件夹用于导出文件、附件与任务产物，旧文件不会自动搬移。";
        if (!string.IsNullOrWhiteSpace(workspaceDir) && dataDirKnown && defaultFolderText.Equals(workspaceDir, StringComparison.OrdinalIgnoreCase))
        {
            hint += "（当前使用默认目录）";
        }
        DeskWorkspaceHintText.Text = hint;
        ToolTipService.SetToolTip(DeskWorkspaceHintText, hint);
    }

    /// <summary>Refreshes only the folder controls after a workspaceDir-only update.</summary>
    private void ApplyWorkspaceHeaderState()
    {
        DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
        UpdateWorkspaceDisplays();
    }

    private void SelectNav(string tab)
    {
        foreach (var (key, button) in _navButtons)
        {
            var selected = key == tab;
            button.Background = selected ? Br("PrimarySoftBrush") : Br("TransparentBrush");
            button.Foreground = selected ? Br("PrimaryDeepBrush") : Br("InkSoftBrush");
            button.BorderBrush = selected ? Br("PrimaryBrush") : Br("TransparentBrush");
            button.BorderThickness = selected ? new Thickness(3, 0, 0, 0) : new Thickness(0);
            button.FontWeight = selected ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal;
        }
    }

    private async void OnNavClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string tab })
        {
            try { await SwitchToAsync(tab); }
            catch (Exception ex) { SetError(ErrorMessage(ex)); }
        }
    }

    private async Task SwitchToAsync(string tab, bool flush = true, bool reload = true)
    {
        if (flush && _activeTab == "write" && tab != "write")
        {
            await FlushWriteAsync();
        }
        _activeTab = tab;
        DeskPanel.Visibility = tab == "desk" ? Visibility.Visible : Visibility.Collapsed;
        DiscoverPanel.Visibility = tab == "discover" ? Visibility.Visible : Visibility.Collapsed;
        ReadPanel.Visibility = tab == "read" ? Visibility.Visible : Visibility.Collapsed;
        SynthesizePanel.Visibility = tab == "synthesize" ? Visibility.Visible : Visibility.Collapsed;
        WritePanel.Visibility = tab == "write" ? Visibility.Visible : Visibility.Collapsed;
        ReviewPanel.Visibility = tab == "review" ? Visibility.Visible : Visibility.Collapsed;
        HeaderWorkspaceText.Text = tab switch
        {
            "discover" => "发现 · 找到值得读的文献",
            "read" => "研读 · 从原文里取回证据",
            "synthesize" => "综合 · 把证据收束成论证",
            "write" => "成稿 · 在每个段落旁看见证据",
            "review" => "复核 · 提交前核对论证",
            _ => "案头 · 今天推进哪一步"
        };
        SelectNav(tab);
        EnsureSubTabsInitialized();
        ApplySubTabVisibility(tab);
        UpdateCoachBar();
        ContentScroll.ChangeView(null, 0, null, true);
        if (!reload) return;

        switch (tab)
        {
            case "desk":
                await RefreshMetricsAndRevisionsAsync();
                await LoadPapersAsync();
                await LoadEvidenceAsync();
                await LoadClaimsAsync();
                RenderDesk();
                break;
            case "discover":
                await EnsureDiscoverSourcesAsync();
                await LoadPapersAsync();
                RenderDiscoverLibrary();
                RefreshDiscoverResultButtonStates();
                break;
            case "read":
                await LoadPapersAsync();
                await LoadReadMaterialsAsync();
                await LoadEvidenceAsync();
                await LoadReadArchiveAsync();
                RenderReadResults();
                break;
            case "synthesize":
                await LoadPapersAsync();
                await LoadEvidenceAsync();
                await LoadClaimsAsync();
                RenderSynthesize();
                await LoadSynthesisAsync();
                break;
            case "write":
                await LoadPapersAsync();
                await LoadClaimsAsync();
                await LoadWriteAsync();
                break;
            case "review":
                await LoadPapersAsync();
                await LoadClaimsAsync();
                await LoadWriteAsync();
                await LoadReviewAsync();
                break;
        }
        UpdateRailBadges();
        UpdateCopilotContextChip();
        UpdateOnboarding();
    }

    private async void OnBackClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await FlushWriteAsync();
            Frame.Navigate(typeof(LaunchPage));
        }
        catch (Exception ex)
        {
            SetError("离开前保存失败：" + ErrorMessage(ex));
        }
    }

    private void OnCopilotToggleClick(object sender, RoutedEventArgs e)
    {
        var copilotColumn = RootGrid.ColumnDefinitions[2];
        var collapsed = copilotColumn.Width.Value == 0;
        var width = RootGrid.ActualWidth > 0 ? RootGrid.ActualWidth : 1360;
        copilotColumn.Width = new GridLength(collapsed ? LayoutRules.CopilotWidthFor(width) : 0);
        // At narrow effective widths the rail yields space to the copilot instead of squeezing
        // the working document to a few characters per line.
        ApplyResponsiveLayout(width);
        CopilotToggleButton.Content = collapsed ? "收起 Copilot" : "展开 Copilot";
    }

    private void OnCopilotClearClick(object sender, RoutedEventArgs e)
    {
        _copilotCts?.Cancel();
        CopilotStopButton.Visibility = Visibility.Collapsed;
        CopilotOutputPanel.Children.Clear();
        CopilotStatusText.Text = string.Empty;
    }

    private void OnCopilotStopClick(object sender, RoutedEventArgs e)
    {
        if (_copilotCts is null) return;
        CopilotStatusText.Text = "正在停止生成…";
        try { _copilotCts.Cancel(); }
        catch (ObjectDisposedException) { }
    }

    // -------------------------------------------------------------------------------------
    // DESK
    // -------------------------------------------------------------------------------------

    private static string NormalizeWorkspacePathForCompare(string? value)
    {
        var trimmed = (value ?? string.Empty).Trim();
        if (trimmed.Length == 0)
        {
            return string.Empty;
        }

        var normalized = trimmed.Replace('/', '\\');
        while (normalized.Length > 3 && normalized.EndsWith('\\'))
        {
            normalized = normalized[..^1];
        }

        return normalized;
    }

    private const string UnsupportedWorkspaceDirMessage = "当前核心版本不支持自定义项目文件夹（需 0.24.0 核心）";

    private static bool IsUnknownWorkspaceDirError(NativeCoreException ex) =>
        ex.Code == "invalid_params"
        && ex.Message.Contains("unknown field", StringComparison.OrdinalIgnoreCase)
        && ex.Message.Contains("workspaceDir", StringComparison.OrdinalIgnoreCase);

    private static string SafeCombine(params string[] parts)
    {
        try
        {
            return Path.Combine(parts);
        }
        catch (Exception)
        {
            return string.Join("/", parts.Select(part => part.TrimEnd('\\', '/')));
        }
    }

    private async void OnSaveProjectClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var stage = (DeskStageBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "question";
            var workspaceInput = DeskWorkspaceDirBox.Text.Trim();
            if (workspaceInput.Length > 0 && !Path.IsPathFullyQualified(workspaceInput))
            {
                DeskSaveStatusText.Text = "项目文件夹必须是绝对路径";
                SetError("保存课题信息失败：项目文件夹必须是绝对路径。");
                return;
            }

            var workspaceChanged = !string.Equals(
                NormalizeWorkspacePathForCompare(workspaceInput),
                NormalizeWorkspacePathForCompare(_project.WorkspaceDir),
                StringComparison.OrdinalIgnoreCase);
            var parameters = new Dictionary<string, object?>
            {
                ["id"] = _projectId,
                ["question"] = DeskQuestionBox.Text.Trim(),
                ["summary"] = DeskSummaryBox.Text.Trim(),
                ["stage"] = stage
            };
            if (workspaceChanged)
            {
                // Empty string asks the core to clear the recorded folder back to the default;
                // omission (when the box still matches the stored folder) leaves it untouched.
                parameters["workspaceDir"] = workspaceInput;
            }

            var updated = await CoreAsync(() => App.Core.Invoke<ProjectSummary>("projects.update", parameters));
            if (workspaceChanged && workspaceInput.Length > 0 && string.IsNullOrWhiteSpace(updated.WorkspaceDir))
            {
                // The core accepted the call but reports no folder: older core ignored the field.
                _project = updated;
                ApplyProjectHeader();
                DeskSaveStatusText.Text = "已保存课题信息，但" + UnsupportedWorkspaceDirMessage;
                SetError(string.Empty);
                return;
            }

            _project = updated;
            ApplyProjectHeader();
            DeskSaveStatusText.Text = "已保存 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture);
            SetError(string.Empty);
        }
        catch (NativeCoreException ex) when (IsUnknownWorkspaceDirError(ex))
        {
            // Older core rejects the unknown field; retry without it so the other edits still save.
            try
            {
                var updated = await CoreAsync(() => App.Core.Invoke<ProjectSummary>("projects.update", new Dictionary<string, object?>
                {
                    ["id"] = _projectId,
                    ["question"] = DeskQuestionBox.Text.Trim(),
                    ["summary"] = DeskSummaryBox.Text.Trim(),
                    ["stage"] = (DeskStageBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "question"
                }));
                _project = updated;
                ApplyProjectHeader();
                DeskSaveStatusText.Text = "已保存课题信息，但" + UnsupportedWorkspaceDirMessage;
                SetError(string.Empty);
            }
            catch (Exception retryEx)
            {
                DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
                DeskSaveStatusText.Text = "保存失败";
                SetError("保存课题信息失败：" + ErrorMessage(retryEx));
            }
        }
        catch (Exception ex)
        {
            DeskSaveStatusText.Text = "保存失败";
            SetError("保存课题信息失败：" + ErrorMessage(ex));
        }
    }

    /// <summary>
    /// Saves only the project folder via <c>projects.update { workspaceDir }</c>. An empty
    /// <paramref name="raw"/> clears the recorded folder back to the core's default. Older cores
    /// that ignore or reject the field are reported honestly instead of pretending it saved.
    /// </summary>
    private async Task SaveWorkspaceDirAsync(string raw)
    {
        var trimmed = (raw ?? string.Empty).Trim();
        if (trimmed.Length > 0 && !Path.IsPathFullyQualified(trimmed))
        {
            DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
            DeskSaveStatusText.Text = "项目文件夹必须是绝对路径";
            SetError("保存项目文件夹失败：项目文件夹必须是绝对路径。");
            return;
        }

        _workspaceSaving = true;
        DeskWorkspacePickButton.IsEnabled = false;
        DeskWorkspaceDefaultButton.IsEnabled = false;
        try
        {
            DeskSaveStatusText.Text = "正在保存项目文件夹…";
            var updated = await CoreAsync(() => App.Core.Invoke<ProjectSummary>("projects.update", new Dictionary<string, object?>
            {
                ["id"] = _projectId,
                ["workspaceDir"] = trimmed
            }));

            if (trimmed.Length > 0 && string.IsNullOrWhiteSpace(updated.WorkspaceDir))
            {
                _project = updated;
                ApplyWorkspaceHeaderState();
                DeskSaveStatusText.Text = UnsupportedWorkspaceDirMessage;
                SetError(string.Empty);
                return;
            }

            _project = updated;
            // Only the folder changed; keep any unsaved edits in the question/summary/stage boxes.
            ApplyWorkspaceHeaderState();
            DeskSaveStatusText.Text = (trimmed.Length == 0 ? "已恢复默认项目文件夹 · " : "已保存项目文件夹 · ")
                + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture);
            SetError(string.Empty);
        }
        catch (NativeCoreException ex) when (IsUnknownWorkspaceDirError(ex))
        {
            DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
            DeskSaveStatusText.Text = UnsupportedWorkspaceDirMessage;
            SetError("保存项目文件夹失败：" + UnsupportedWorkspaceDirMessage + "。");
        }
        catch (Exception ex)
        {
            DeskWorkspaceDirBox.Text = _project.WorkspaceDir ?? string.Empty;
            DeskSaveStatusText.Text = "保存失败";
            SetError("保存项目文件夹失败：" + ErrorMessage(ex));
        }
        finally
        {
            _workspaceSaving = false;
            DeskWorkspacePickButton.IsEnabled = true;
            DeskWorkspaceDefaultButton.IsEnabled = true;
        }
    }

    private async void OnDeskWorkspacePickClick(object sender, RoutedEventArgs e)
    {
        if (_workspaceSaving)
        {
            return;
        }

        try
        {
            if (App.MainWindow is null)
            {
                DeskSaveStatusText.Text = "保存失败";
                SetError("窗口尚未就绪，无法打开文件夹选择器。");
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
                DeskSaveStatusText.Text = "保存失败";
                SetError("所选文件夹没有可用的本地绝对路径，请重新选择。");
                return;
            }

            DeskWorkspaceDirBox.Text = folder.Path;
            await SaveWorkspaceDirAsync(folder.Path);
        }
        catch (Exception ex)
        {
            DeskSaveStatusText.Text = "保存失败";
            SetError("选择项目文件夹失败：" + ErrorMessage(ex));
        }
    }

    private async void OnDeskWorkspaceDefaultClick(object sender, RoutedEventArgs e)
    {
        if (_workspaceSaving)
        {
            return;
        }

        try
        {
            DeskWorkspaceDirBox.Text = string.Empty;
            await SaveWorkspaceDirAsync(string.Empty);
        }
        catch (Exception ex)
        {
            DeskSaveStatusText.Text = "保存失败";
            SetError("恢复默认项目文件夹失败：" + ErrorMessage(ex));
        }
    }

    private void OnDeskWorkspaceOpenClick(object sender, RoutedEventArgs e)
    {
        var folder = (_project.WorkspaceDir ?? string.Empty).Trim();
        if (folder.Length == 0)
        {
            SetError("当前核心未报告项目文件夹，无法打开。");
            return;
        }

        try
        {
            if (!Directory.Exists(folder))
            {
                Directory.CreateDirectory(folder);
            }

            Process.Start(new ProcessStartInfo("explorer.exe", $"\"{folder}\"") { UseShellExecute = true });
            SetError(string.Empty);
        }
        catch (Exception ex)
        {
            SetError("打开项目文件夹失败：" + ErrorMessage(ex));
        }
    }

    private async Task LoadPapersAsync()
    {
        var error = await TryLoadPapersAsync();
        if (error is not null)
        {
            SetError("读取文献库失败：" + error);
        }
    }

    /// <summary>
    /// Refreshes the library and returns the error text instead of swallowing it, so import
    /// flows can report both the successful import and the failed refresh in the same notice.
    /// </summary>
    private async Task<string?> TryLoadPapersAsync()
    {
        try
        {
            var result = await CoreAsync(() => App.Core.ListPapers(_projectId, 200, 0));
            _papers = result.Papers;
            _papersTotal = Math.Max(result.Total, result.Papers.Count);
            _onboardingPapersKnown = true;
            RebuildDiscoverImportedKeys();
            return null;
        }
        catch (Exception ex)
        {
            return ErrorMessage(ex);
        }
    }

    private int LibraryTotal => Math.Max(_papersTotal, _papers.Count);

    private async Task RefreshMetricsAndRevisionsAsync()
    {
        try
        {
            var history = await CoreAsync(() => App.Core.Invoke<DeskHistoryResult>("document.history", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["limit"] = 200
            }));
            _projectRevisions = history.Revisions;
        }
        catch (Exception ex)
        {
            SetError("读取修订历史失败：" + ErrorMessage(ex));
        }
    }

    private async Task LoadEvidenceAsync()
    {
        try
        {
            var result = await CoreAsync(() => App.Core.Invoke<DeskEvidenceList>("evidence.list", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["limit"] = 200
            }));
            _evidence = result.Cards;
            _onboardingEvidenceKnown = true;
        }
        catch (Exception ex)
        {
            SetError("读取证据卡失败：" + ErrorMessage(ex));
        }
        UpdateOnboarding();
        await LoadEvidenceSummaryAsync();
        RenderReadEvidence();
        RenderDesk();
    }

    private async Task LoadClaimsAsync()
    {
        try
        {
            var result = await CoreAsync(() => App.Core.Invoke<DeskClaimList>("claims.list", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["limit"] = 200
            }));
            _claims = result.Claims;
            _onboardingClaimsKnown = true;
        }
        catch (Exception ex)
        {
            SetError("读取断言连接失败：" + ErrorMessage(ex));
        }
        UpdateOnboarding();
        RenderWriteClaims();
        RenderSynthesize();
    }

    private void RenderDesk()
    {
        var activeEvidence = _evidence.Count(card => card.Status == "active");
        var staleEvidence = _evidence.Count - activeEvidence;
        var pendingClaims = _claims.Count(link => link.Status == "proposed");
        MetricPapersText.Text = _papers.Count.ToString(CultureInfo.InvariantCulture);
        MetricEvidenceText.Text = _evidence.Count.ToString(CultureInfo.InvariantCulture);
        MetricClaimsText.Text = _claims.Count.ToString(CultureInfo.InvariantCulture);
        MetricRevisionsText.Text = _projectRevisions.Count.ToString(CultureInfo.InvariantCulture);

        DeskEvidenceSummaryText.Text = _papers.Count == 0
            ? "课题里还没有文献。去「发现」检索，或把已有的参考文献导入本机。"
            : $"已收入 {_papers.Count} 篇文献；证据卡 {activeEvidence} 条有效" +
              (staleEvidence > 0 ? $"，{staleEvidence} 条因来源变化待复核" : string.Empty) +
              $"；断言连接 {_claims.Count} 条，其中 {pendingClaims} 条等待确认。所有数据仅保存在本机。";

        NextActionsPanel.Children.Clear();
        AddNextAction("先去发现文献", "discover", "检索 Crossref / OpenAlex，把真正相关的记录收入课题。");
        if (_papers.Count > 0)
        {
            AddNextAction("摘录第一条证据", "read", "在摘要或全文中检索，选中原文段落并摘为证据卡。");
        }
        if (pendingClaims > 0)
        {
            AddNextAction($"确认 {pendingClaims} 条断言连接", "synthesize", "逐条对照原文，接受、拒绝或让它随改动过期。");
        }
        if (_projectRevisions.Count == 0)
        {
            AddNextAction("创建结构化文稿", "write", "从唯一真源的章节开始写作，每一次保存都有修订号。");
        }
        else
        {
            AddNextAction("继续当前文稿", "write", $"最新文稿修订 {_projectRevisions.Max(item => item.Revision)}，所有改动可回看。");
            AddNextAction("提交前复核", "review", "用本地确定性规则检查引用、数字、中立表述与证据状态，再决定每条发现如何处置。");
        }
        AddNextAction("让 Copilot 综合当前证据", "desk", "在右侧输入问题；发送范围会在发送前单独确认。", () =>
        {
            CopilotInputBox.Text = "请基于课题中的证据，总结已有共识、相互矛盾之处与仍然缺少的证据。每条结论必须标注来源。";
            CopilotInputBox.Focus(FocusState.Programmatic);
        });
        UpdateRailBadges();
        UpdateCopilotContextChip();
        UpdateOnboarding();
    }

    // -------------------------------------------------------------------------------------
    // DESK task entry & research route
    // -------------------------------------------------------------------------------------

    private void RenderTaskSuggestions()
    {
        DeskTaskSuggestionsPanel.Children.Clear();
        foreach (var suggestion in ResearchIntent.Suggestions)
        {
            var button = new Button
            {
                Content = suggestion.Label,
                Tag = suggestion.Target,
                Style = St("SecondaryButtonStyle"),
                Padding = new Thickness(12, 5, 12, 5),
                FontSize = 12
            };
            button.Click += OnDeskSuggestionClick;
            DeskTaskSuggestionsPanel.Children.Add(button);
        }
    }

    private void RenderRouteStepper()
    {
        RouteStepsPanel.Children.Clear();
        var current = ResearchIntent.RouteStepForStage(_project.Stage);
        var steps = new (string Number, string Label, string Target)[]
        {
            ("01", "案头", "desk"),
            ("02", "发现", "discover"),
            ("03", "研读", "read"),
            ("04", "综合", "synthesize"),
            ("05", "成稿", "write"),
            ("06", "复核", "review"),
        };
        foreach (var (number, label, target) in steps)
        {
            var active = target == current;
            var button = new Button
            {
                Content = $"{number} {label}",
                Tag = target,
                Style = St("GhostButtonStyle"),
                Background = active ? Br("PrimarySoftBrush") : Br("TransparentBrush"),
                Foreground = active ? Br("PrimaryDeepBrush") : Br("InkFaintBrush"),
                FontSize = 12,
                FontWeight = active ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal,
                Padding = new Thickness(10, 5, 10, 5)
            };
            button.Click += OnNavClick;
            RouteStepsPanel.Children.Add(button);
        }
        RouteCurrentText.Text = $"当前阶段：{StageLabel(_project.Stage)}";
    }

    private async void OnDeskTaskRunClick(object sender, RoutedEventArgs e)
    {
        await RunDeskTaskAsync(DeskTaskBox.Text);
    }

    private async void OnDeskSuggestionClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string target })
        {
            DeskTaskBox.Text = (sender as Button)?.Content as string ?? string.Empty;
            await GoToIntentTargetAsync(target);
        }
    }

    private async Task RunDeskTaskAsync(string input)
    {
        var text = (input ?? string.Empty).Trim();
        var target = ResearchIntent.Route(text);
        if (target is null)
        {
            DeskTaskResultText.Visibility = Visibility.Visible;
            DeskTaskResultText.Text = text.Length == 0
                ? "先写下一句话，例如「检索文献」或「提交前复核」。也可以点下方的建议。"
                : ResearchIntent.UnrecognizedMessage;
            return;
        }
        DeskTaskResultText.Visibility = Visibility.Visible;
        DeskTaskResultText.Text = $"本地规则已把你送到：{IntentTargetLabel(target)}。";
        await GoToIntentTargetAsync(target);
    }

    private async Task GoToIntentTargetAsync(string target)
    {
        try
        {
            if (target == "models")
            {
                OnModelsClick(this, new RoutedEventArgs());
                return;
            }
            await SwitchToAsync(target);
        }
        catch (Exception ex)
        {
            SetError(ErrorMessage(ex));
        }
    }

    private static string IntentTargetLabel(string target) => target switch
    {
        "discover" => "02 发现",
        "read" => "03 研读",
        "synthesize" => "04 综合",
        "write" => "05 成稿",
        "review" => "06 复核",
        "models" => "模型与隐私",
        _ => "01 案头"
    };

    private void AddNextAction(string title, string targetTab, string detail, Action? before = null)
    {
        var row = new Grid();
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var text = new StackPanel { Spacing = 2 };
        text.Children.Add(Txt(title, "SectionTitleTextStyle"));
        text.Children.Add(Caption(detail));
        row.Children.Add(text);
        var button = ActionButton(targetTab == "desk" ? "开始" : "前往", "SecondaryButtonStyle", async (_, _) =>
        {
            try
            {
                before?.Invoke();
                if (targetTab != "desk") await SwitchToAsync(targetTab);
            }
            catch (Exception ex) { SetError(ErrorMessage(ex)); }
        });
        Grid.SetColumn(button, 1);
        button.VerticalAlignment = VerticalAlignment.Center;
        row.Children.Add(button);
        NextActionsPanel.Children.Add(Card(row));
    }

    // -------------------------------------------------------------------------------------
    // DISCOVER: aggregated free + campus search, campus login and AI analysis
    // -------------------------------------------------------------------------------------

    private async Task EnsureDiscoverSourcesAsync()
    {
        if (_discoverSourcesLoaded || _discoverSourcesLoading) return;
        _discoverSourcesLoading = true;
        DiscoverSourcesStatusText.Text = "正在读取文献来源目录…";
        try
        {
            var free = await CoreAsync(() => App.Core.GetLiteratureSources());
            var campus = await CoreAsync(() => App.Core.GetCampusSources());
            CampusSchoolSelection? school = null;
            try { school = await CoreAsync(() => App.Core.GetSelectedCampusSchool()); }
            catch { /* older core or no school selected */ }

            // Full-text capability matrix and campus calibration status are best-effort: an older
            // core answers unknown_method and the discover panel simply shows an honest note.
            try { _discoverFullText = await CoreAsync(() => App.Core.FullTextCapabilities()); }
            catch { _discoverFullText = null; }
            try
            {
                var calibration = await CoreAsync(() => App.Core.CampusCalibration());
                _discoverCalibrationLine = FormatCampusCalibration(calibration);
            }
            catch { _discoverCalibrationLine = string.Empty; }

            _discoverFreeSources = free.Sources.Where(source => source.Enabled && !source.Campus).ToList();
            _discoverCampusSources = campus.Sources.ToList();
            _discoverSchool = school;
            if (_discoverSelectedFree.Count == 0)
            {
                foreach (var source in _discoverFreeSources) _discoverSelectedFree.Add(source.Id);
            }
            _discoverSelectedFree.RemoveWhere(id => !_discoverFreeSources.Any(source => source.Id.Equals(id, StringComparison.OrdinalIgnoreCase)));
            _discoverSelectedCampus.RemoveWhere(id => !_discoverCampusSources.Any(source => source.Id.Equals(id, StringComparison.OrdinalIgnoreCase)));
            _discoverSourcesLoaded = true;
            RenderDiscoverSources();
            RenderDiscoverFullText();
            UpdateDiscoverCampusSessionText();
        }
        catch (Exception ex)
        {
            DiscoverSourcesStatusText.Text = "读取来源目录失败：" + ErrorMessage(ex);
        }
        finally
        {
            _discoverSourcesLoading = false;
        }
    }

    private void RenderDiscoverSources()
    {
        DiscoverFreeSourcesPanel.Children.Clear();
        foreach (var source in _discoverFreeSources)
        {
            var check = new CheckBox
            {
                Content = source.Name,
                Tag = source.Id,
                IsChecked = _discoverSelectedFree.Contains(source.Id),
                MinWidth = 0,
            };
            check.Click += OnDiscoverSourceCheckClick;
            DiscoverFreeSourcesPanel.Children.Add(check);
        }

        DiscoverCampusSourcesGrid.Children.Clear();
        DiscoverCampusSourcesGrid.RowDefinitions.Clear();
        for (var index = 0; index < _discoverCampusSources.Count; index++)
        {
            var source = _discoverCampusSources[index];
            if (index % 2 == 0)
            {
                DiscoverCampusSourcesGrid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            }
            var check = new CheckBox
            {
                Content = source.Label + (source.Manual ? " · 入口页" : string.Empty),
                Tag = source.Id,
                IsChecked = _discoverSelectedCampus.Contains(source.Id),
                MinWidth = 0,
            };
            ToolTipService.SetToolTip(check, CampusLabels.SourceGroupLabel(source.Group) + " · " + (source.SearchUrl ?? "无入口地址"));
            check.Click += OnDiscoverSourceCheckClick;
            Grid.SetRow(check, index / 2);
            Grid.SetColumn(check, index % 2);
            DiscoverCampusSourcesGrid.Children.Add(check);
        }

        UpdateDiscoverSourceSummary();
        DiscoverCampusToggleButton.Content = DiscoverCampusSourcesScroll.Visibility == Visibility.Visible
            ? $"收起校园数据库（{_discoverCampusSources.Count}）"
            : $"展开校园数据库（{_discoverCampusSources.Count}）";
    }

    private void UpdateDiscoverSourceSummary()
    {
        var freeCount = _discoverFreeSources.Count(source => _discoverSelectedFree.Contains(source.Id));
        var campusCount = _discoverCampusSources.Count(source => _discoverSelectedCampus.Contains(source.Id));
        DiscoverSourcesStatusText.Text =
            $"已选 {freeCount}/{_discoverFreeSources.Count} 个免费聚合来源 · 已选 {campusCount}/{_discoverCampusSources.Count} 个校园数据库"
            + (campusCount > 0 ? "（校园来源会在隔离校园窗口内完成登录与自动检索，不使用任何绕过方式）" : string.Empty);
    }

    private void OnDiscoverSourceCheckClick(object sender, RoutedEventArgs e)
    {
        if (sender is not CheckBox { Tag: string id } check) return;
        if (_discoverCampusSources.Any(source => source.Id.Equals(id, StringComparison.OrdinalIgnoreCase)))
        {
            if (check.IsChecked == true) _discoverSelectedCampus.Add(id);
            else _discoverSelectedCampus.Remove(id);
        }
        else
        {
            if (check.IsChecked == true) _discoverSelectedFree.Add(id);
            else _discoverSelectedFree.Remove(id);
        }
        UpdateDiscoverSourceSummary();
    }

    private void OnDiscoverCampusToggleClick(object sender, RoutedEventArgs e)
    {
        DiscoverCampusSourcesScroll.Visibility = DiscoverCampusSourcesScroll.Visibility == Visibility.Visible
            ? Visibility.Collapsed
            : Visibility.Visible;
        DiscoverCampusToggleButton.Content = DiscoverCampusSourcesScroll.Visibility == Visibility.Visible
            ? $"收起校园数据库（{_discoverCampusSources.Count}）"
            : $"展开校园数据库（{_discoverCampusSources.Count}）";
    }

    private void OnDiscoverCampusSelectAllClick(object sender, RoutedEventArgs e)
    {
        _discoverSelectedCampus.Clear();
        foreach (var source in _discoverCampusSources) _discoverSelectedCampus.Add(source.Id);
        RenderDiscoverSources();
    }

    private void OnDiscoverCampusClearAllClick(object sender, RoutedEventArgs e)
    {
        _discoverSelectedCampus.Clear();
        RenderDiscoverSources();
    }

    private async void OnDiscoverSchoolSearchClick(object sender, RoutedEventArgs e)
    {
        if (_discoverSchoolSearchBusy) return;
        var query = DiscoverSchoolQueryBox.Text.Trim();
        if (query.Length < 2)
        {
            DiscoverSchoolStatusText.Text = "请输入至少 2 个字符再搜索学校。";
            return;
        }
        _discoverSchoolSearchBusy = true;
        DiscoverSchoolStatusText.Text = $"正在搜索「{query}」…";
        try
        {
            var result = await CoreAsync(() => App.Core.SearchCampusSchools(query, 30));
            DiscoverSchoolResultsPanel.Children.Clear();
            foreach (var school in result.Schools)
            {
                var row = new Grid { ColumnSpacing = 8 };
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var text = new StackPanel { Spacing = 1 };
                text.Children.Add(Txt(school.Name, "BodyTextStyle"));
                var detail = (school.Roots is { Count: > 0 } ? string.Join(" · ", school.Roots) : "未收录根域")
                    + (string.IsNullOrWhiteSpace(school.VpnHost) ? " · 无 WebVPN" : " · WebVPN " + school.VpnHost);
                text.Children.Add(Caption(detail));
                row.Children.Add(text);
                var name = school.Name;
                var apply = ActionButton("使用该校", "SecondaryButtonStyle", async (_, _) =>
                    await ApplyDiscoverSchoolAsync(name));
                Grid.SetColumn(apply, 1);
                apply.VerticalAlignment = VerticalAlignment.Center;
                row.Children.Add(apply);
                DiscoverSchoolResultsPanel.Children.Add(Card(row));
            }
            DiscoverSchoolResultsScroll.Visibility = result.Schools.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
            DiscoverSchoolStatusText.Text = result.Schools.Count == 0
                ? $"没有匹配「{query}」的学校，可换用学校全称或域名再试。"
                : $"匹配 {result.Total} 所，显示前 {result.Schools.Count} 所；点击「使用该校」套用 WebVPN 入口。";
        }
        catch (Exception ex)
        {
            DiscoverSchoolStatusText.Text = "搜索学校失败：" + ErrorMessage(ex);
        }
        finally
        {
            _discoverSchoolSearchBusy = false;
        }
    }

    private async Task ApplyDiscoverSchoolAsync(string name)
    {
        try
        {
            DiscoverSchoolStatusText.Text = $"正在选择学校「{name}」…";
            var selection = await CoreAsync(() => App.Core.ApplyCampusSchool(name));
            _discoverSchool = selection;
            DiscoverSchoolResultsScroll.Visibility = Visibility.Collapsed;
            DiscoverSchoolStatusText.Text = $"已选择学校：{selection.Name}（{selection.Templates.Count} 个 WebVPN 模板）";
            UpdateDiscoverCampusSessionText();
        }
        catch (Exception ex)
        {
            DiscoverSchoolStatusText.Text = "选择学校失败：" + ErrorMessage(ex);
        }
    }

    private void RenderDiscoverFullText()
    {
        DiscoverFullTextPanel.Children.Clear();
        var capabilities = _discoverFullText;
        if (capabilities is null || capabilities.Sources.Count == 0)
        {
            DiscoverFullTextSummaryText.Text = "全文获取能力目录不可用（当前核心可能早于 fulltext.capabilities）。";
            return;
        }

        var open = capabilities.Sources.Count(source => source.Access == "full");
        var hybrid = capabilities.Sources.Count(source => source.Access == "hybrid");
        var metadata = capabilities.Sources.Count(source => source.Access == "metadata");
        DiscoverFullTextSummaryText.Text =
            $"{capabilities.Sources.Count} 个来源（开放全文 {open} · 混合 {hybrid} · 仅题录 {metadata}）"
            + $" · 全文长度 {capabilities.MinChars}–{capabilities.MaxChars} 字符";
        foreach (var source in capabilities.Sources)
        {
            var item = new FullTextSourceItem(source);
            var note = string.IsNullOrWhiteSpace(item.Note) ? string.Empty : " · " + item.Note;
            DiscoverFullTextPanel.Children.Add(
                Caption($"{item.Name}（{item.Id}）· {item.Access} · {item.Acquisition} · {item.Campus}{note}"));
        }
    }

    private static string FormatCampusCalibration(CampusCalibrationResult? calibration)
    {
        if (calibration is null || calibration.Platforms.Count == 0)
        {
            return string.Empty;
        }

        var fixtures = calibration.Platforms
            .Select(item => item.Fixture)
            .Where(fixture => !string.IsNullOrWhiteSpace(fixture))
            .Distinct(StringComparer.Ordinal)
            .Count();
        var uncalibrated = calibration.Platforms.Count(item => !item.Calibrated);
        return $"站点校准：{calibration.Platforms.Count} 个适配器 · 夹具 {fixtures} 个 · 真实站点待校准 {uncalibrated} 个";
    }

    private void UpdateDiscoverCampusSessionText()
    {
        try
        {
            CampusSessionStore.TryLoad(out var record, out var loadError);
            var state = CampusSessionPolicy.Evaluate(record, DateTimeOffset.Now);
            var school = _discoverSchool is null
                ? "尚未选择学校（校园来源使用目录通用地址）"
                : $"已选择学校：{_discoverSchool.Name}（{_discoverSchool.Templates.Count} 个 WebVPN 模板）";
            var calibration = string.IsNullOrWhiteSpace(_discoverCalibrationLine)
                ? string.Empty
                : "\n" + _discoverCalibrationLine;
            DiscoverCampusSessionText.Text = $"校园网状态：{CampusSessionPolicy.Label(state)} · {school}"
                + (string.IsNullOrWhiteSpace(loadError) ? string.Empty : " · " + loadError)
                + calibration;
        }
        catch (Exception ex)
        {
            DiscoverCampusSessionText.Text = "校园网状态读取失败：" + ex.Message;
        }
    }

    private (string SourceId, string Label, string Url)? ResolveDiscoverLoginTarget()
    {
        if (_discoverSchool is { } selection)
        {
            if (CampusLabels.ToOpenableUrl(selection.VpnLogin) is { } loginUrl)
            {
                return ("campus-login", $"在应用内登录 · {selection.Name}", loginUrl);
            }
            if (CampusLabels.ToOpenableUrl(selection.CarsiIdp) is { } carsiUrl)
            {
                return ("carsi-idp", $"在应用内登录 · {selection.Name}（CARSI）", carsiUrl);
            }
            foreach (var key in new[] { "cnki", "wanfang", "scholar" })
            {
                if (selection.Templates.TryGetValue(key, out var template)
                    && CampusLabels.ToOpenableUrl(template) is { } url)
                {
                    return (key, $"在应用内登录 · {selection.Name}", url);
                }
            }
            foreach (var pair in selection.Templates.OrderBy(pair => pair.Key, StringComparer.Ordinal))
            {
                if (CampusLabels.ToOpenableUrl(pair.Value) is { } url)
                {
                    return (pair.Key, $"在应用内登录 · {selection.Name}", url);
                }
            }
            foreach (var pair in selection.Entries)
            {
                if (CampusLabels.ToOpenableUrl(pair.Value) is { } url)
                {
                    return (pair.Key, $"在应用内登录 · {selection.Name}", url);
                }
            }
            foreach (var root in selection.Roots)
            {
                var host = root.Trim();
                if (host.Length == 0) continue;
                var candidate = host.Contains("://", StringComparison.Ordinal) ? host : "https://" + host;
                if (CampusLabels.ToOpenableUrl(candidate) is { } url)
                {
                    return ("campus-root", $"在应用内登录 · {selection.Name}", url);
                }
            }
        }
        foreach (var source in _discoverCampusSources)
        {
            if (CampusLabels.ToOpenableUrl(source.SearchUrl) is { } url)
            {
                return (source.Id, $"在应用内登录 · {source.Label}", url);
            }
        }
        return null;
    }

    private async void OnDiscoverCampusLoginClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await EnsureDiscoverSourcesAsync();
            var target = ResolveDiscoverLoginTarget();
            if (target is not { } resolved)
            {
                DiscoverCampusSessionText.Text = "没有可用的校园入口：请先刷新校园来源，或在主要工作台选择学校。";
                return;
            }
            var allowlist = CampusOriginAllowlist.Build(_discoverCampusSources, _discoverSchool);
            DiscoverCampusOverlay.Visibility = Visibility.Visible;
            await DiscoverCampusOverlay.OpenAsync(
                resolved.Label,
                resolved.Url,
                _projectId,
                resolved.SourceId,
                allowlist,
                _discoverSchool?.Name);
        }
        catch (Exception ex)
        {
            DiscoverCampusSessionText.Text = "打开校园窗口失败：" + ErrorMessage(ex);
        }
    }

    private void OnDiscoverCampusCloseRequested(object? sender, EventArgs e)
    {
        DiscoverCampusOverlay.Visibility = Visibility.Collapsed;
        UpdateDiscoverCampusSessionText();
    }

    private void OnDiscoverCampusSessionChanged(object? sender, EventArgs e) => UpdateDiscoverCampusSessionText();

    private async void OnDiscoverCampusPapersImported(object? sender, CampusPapersImportedEventArgs e)
    {
        try
        {
            var error = await TryLoadPapersAsync();
            RenderDiscoverLibrary();
            RefreshDiscoverResultButtonStates();
            var summary = $"已从校园页面收入 {e.Imported} 篇（重复跳过 {e.Duplicates} 篇）";
            if (error is not null)
            {
                var failure = $"{summary}，但刷新文献库失败：{error}";
                SetDiscoverImportNotice(failure, DiscoverNoticeState.Error);
                DiscoverStatusText.Text = failure;
                return;
            }

            var notice = $"{summary} · 当前课题文献库共 {LibraryTotal} 篇";
            var confirmed = e.Imported > 0 || e.Duplicates > 0;
            SetDiscoverImportNotice(notice, confirmed ? DiscoverNoticeState.Success : DiscoverNoticeState.Error);
            DiscoverStatusText.Text = notice;
        }
        catch (Exception ex)
        {
            var failure = "校园导入后刷新失败：" + ErrorMessage(ex);
            SetDiscoverImportNotice(failure, DiscoverNoticeState.Error);
            DiscoverStatusText.Text = failure;
        }
    }

    private string DiscoverSourceLabel(string? source)
    {
        if (string.IsNullOrWhiteSpace(source)) return "未知来源";
        var campus = _discoverCampusSources.FirstOrDefault(item => item.Id.Equals(source, StringComparison.OrdinalIgnoreCase));
        return campus?.Label ?? UiText.LiteratureSourceLabel(source);
    }

    private DeskModelProfile? ResolveDiscoverChatProfile()
    {
        var selected = SelectedChatProfile;
        if (selected is not null && CanUseChatProfile(selected))
        {
            return selected;
        }
        return _profiles.FirstOrDefault(CanUseChatProfile);
    }

    private async Task<string?> CheckDiscoverBudgetAsync()
    {
        try
        {
            var summary = await GetUsageSummaryAsync();
            if (summary.Budget.Exceeded)
            {
                return $"今日 Token 预算已用完（已用 {summary.Budget.UsedInWindow:N0} / 上限 {summary.Budget.DailyTokenLimit:N0}）";
            }
        }
        catch
        {
            // Budget accounting is best-effort when the core lacks the usage ledger.
        }
        return null;
    }

    private static string DiscoverReportStatusLabel(string? status) => status switch
    {
        "ok" => "正常",
        "empty" => "无结果",
        "error" => "失败",
        _ => status ?? "未知",
    };

    private static void MergeDiscoverReport(
        Dictionary<string, LiteratureSourceReport> reports,
        LiteratureSourceReport report)
    {
        if (!reports.TryGetValue(report.Source, out var existing))
        {
            reports[report.Source] = new LiteratureSourceReport
            {
                Source = report.Source,
                Status = report.Status,
                Count = report.Count,
                Ms = report.Ms,
                Message = report.Message,
                RateLimited = report.RateLimited,
                Suggestion = report.Suggestion,
            };
            return;
        }

        existing.Count += report.Count;
        existing.Ms += report.Ms;
        existing.RateLimited |= report.RateLimited;
        static int Rank(string status) => status == "ok" ? 3 : status == "empty" ? 2 : 1;
        if (Rank(report.Status) > Rank(existing.Status))
        {
            existing.Status = report.Status;
        }
        if (!string.IsNullOrWhiteSpace(report.Message)
            && (existing.Message is null || !existing.Message.Contains(report.Message, StringComparison.Ordinal)))
        {
            existing.Message = string.IsNullOrWhiteSpace(existing.Message)
                ? report.Message
                : existing.Message + "；" + report.Message;
            if (existing.Message.Length > 300) existing.Message = existing.Message[..300];
        }
        if (!string.IsNullOrWhiteSpace(report.Suggestion)
            && (existing.Suggestion is null || !existing.Suggestion.Contains(report.Suggestion, StringComparison.Ordinal)))
        {
            existing.Suggestion = string.IsNullOrWhiteSpace(existing.Suggestion)
                ? report.Suggestion
                : existing.Suggestion + "；" + report.Suggestion;
            if (existing.Suggestion.Length > 300) existing.Suggestion = existing.Suggestion[..300];
        }
    }

    private static void MergeDiscoverContribution(
        List<LiteratureSourceContribution> contributions,
        LiteratureSourceContribution contribution)
    {
        var existing = contributions.FirstOrDefault(item =>
            item.Source.Equals(contribution.Source, StringComparison.OrdinalIgnoreCase));
        if (existing is null)
        {
            contributions.Add(new LiteratureSourceContribution
            {
                Source = contribution.Source,
                BeforeDedupe = contribution.BeforeDedupe,
                Unique = contribution.Unique,
                Merged = contribution.Merged,
            });
            return;
        }

        existing.BeforeDedupe += contribution.BeforeDedupe;
        existing.Unique += contribution.Unique;
        existing.Merged += contribution.Merged;
    }

    private string DescribeDiscoverReport(LiteratureSourceReport report)
    {
        var rate = report.RateLimited ? " · 已限流" : string.Empty;
        var message = string.IsNullOrWhiteSpace(report.Message) ? string.Empty : $"（{report.Message}）";
        var suggestion = string.IsNullOrWhiteSpace(report.Suggestion) ? string.Empty : $" · 建议：{report.Suggestion}";
        return $"{DiscoverSourceLabel(report.Source)}：{DiscoverReportStatusLabel(report.Status)} {report.Count} 条 · {report.Ms} ms{rate}{message}{suggestion}";
    }

    private async void OnDiscoverSearchClick(object sender, RoutedEventArgs e)
        => await RunDiscoverSearchAsync(smart: false);

    private async void OnDiscoverSmartSearchClick(object sender, RoutedEventArgs e)
        => await RunDiscoverSearchAsync(smart: true);

    private async void OnDiscoverResumeClick(object sender, RoutedEventArgs e)
    {
        if (_discoverBusy) return;
        var session = _discoverSession;
        if (session is null || !session.Paused)
        {
            DiscoverResumeButton.Visibility = Visibility.Collapsed;
            return;
        }
        await ContinueDiscoverSessionAsync(session);
    }

    private sealed class DiscoverSearchSession
    {
        public bool Smart { get; set; }
        public string Query { get; set; } = string.Empty;
        public LiteratureExpandPlan Plan { get; set; } = new();
        public DeskModelProfile? Profile { get; set; }
        public List<string> Queries { get; set; } = [];
        public List<string> FreeIds { get; set; } = [];
        public int FreeQueryIndex { get; set; }
        public List<PaperRecord> RawFree { get; set; } = [];
        public Dictionary<string, LiteratureSourceReport> FreeReports { get; set; } = new(StringComparer.OrdinalIgnoreCase);
        public List<LiteratureSourceContribution> Contributions { get; set; } = [];
        public List<PaperRecord> RawCampus { get; set; } = [];
        public List<LiteratureSourceReport> CampusReports { get; set; } = [];
        public List<CampusSourceInfo> CampusSelected { get; set; } = [];
        public int CampusIndex { get; set; }
        public List<string> Notes { get; set; } = [];
        public bool ModelExpandUsed { get; set; }
        public bool Paused { get; set; }
        public string PausedSourceId { get; set; } = string.Empty;
        public string PausedWarning { get; set; } = string.Empty;
    }

    private async Task RunDiscoverSearchAsync(bool smart)
    {
        if (_discoverBusy) return;
        var query = DiscoverQueryBox.Text.Trim();
        if (query.Length < 2 || query.Length > 500)
        {
            DiscoverStatusText.Text = "请输入 2 到 500 个字符的检索词或研究问题。";
            return;
        }

        await EnsureDiscoverSourcesAsync();
        var freeIds = _discoverFreeSources
            .Where(source => source.Enabled && _discoverSelectedFree.Contains(source.Id))
            .Select(source => source.Id)
            .ToList();
        var campusSelected = _discoverCampusSources
            .Where(source => _discoverSelectedCampus.Contains(source.Id))
            .ToList();
        if (freeIds.Count == 0 && campusSelected.Count == 0)
        {
            DiscoverStatusText.Text = "请至少选择一个免费来源或校园数据库。";
            return;
        }

        // A new search discards any paused session from a previous run.
        if (_discoverSession is not null)
        {
            _discoverSession = null;
            DiscoverResumeButton.Visibility = Visibility.Collapsed;
            DiscoverCampusOverlay.Visibility = Visibility.Collapsed;
        }

        _discoverBusy = true;
        DiscoverSearchButton.IsEnabled = false;
        DiscoverSmartButton.IsEnabled = false;
        DiscoverResumeButton.Visibility = Visibility.Collapsed;
        DiscoverExportReportButton.IsEnabled = false;
        _lastDiscoverReportPayload = null;
        _lastDiscoverQuery = string.Empty;
        DiscoverResultsPanel.Children.Clear();
        ClearDiscoverImportNotice();
        DiscoverReportsText.Text = string.Empty;
        DiscoverAnalysisBorder.Visibility = Visibility.Collapsed;
        DiscoverAnalysisText.Text = string.Empty;
        DiscoverQueriesText.Visibility = Visibility.Collapsed;
        DiscoverQueriesText.Text = string.Empty;

        var session = new DiscoverSearchSession
        {
            Smart = smart,
            Query = query,
            Plan = new LiteratureExpandPlan { English = query, Chinese = query },
            Profile = smart ? ResolveDiscoverChatProfile() : null,
            FreeIds = freeIds,
            CampusSelected = campusSelected,
            Queries = [query],
        };
        _discoverSession = session;
        var notes = session.Notes;
        var profile = session.Profile;

        try
        {
            if (smart && profile is not null)
            {
                try
                {
                    var prepared = await PrepareWorkflowTaskAsync("literature.expand", new Dictionary<string, object?>
                    {
                        ["query"] = query,
                    });
                    var budgetNote = await CheckDiscoverBudgetAsync();
                    if (budgetNote is not null)
                    {
                        notes.Add(budgetNote + "，未调用模型改写检索式。");
                    }
                    else if (!await ConfirmEgressAsync(
                                 "AI 智能文献检索（改写检索式）",
                                 profile,
                                 "研究问题与检索词",
                                 prepared.Egress.TotalChars,
                                 "只发送检索问题；不会发送本地文献库、校园登录状态或 Cookie。"))
                    {
                        DiscoverStatusText.Text = "已取消发送：未调用模型，也未执行检索。";
                        _discoverSession = null;
                        return;
                    }
                    else
                    {
                        DiscoverStatusText.Text = $"正在让 {profile.Label} 改写检索式…";
                        var reply = await GatewayChatAsync(profile, prepared);
                        await RecordUsageAsync("literature.expand", prepared, profile, reply.Usage, reply.ElapsedMilliseconds, reply.Success ? "ok" : "failed");
                        if (!reply.Success)
                        {
                            notes.Add("检索式改写失败：" + (reply.Error ?? "未知错误"));
                        }
                        else
                        {
                            var verify = await VerifyWorkflowTaskAsync("literature.expand", new Dictionary<string, object?>
                            {
                                ["reply"] = reply.Content,
                            });
                            if (!verify.Ok)
                            {
                                notes.Add("检索式改写未通过契约校验（" + DescribeVerifyIssues(verify) + "），使用原检索词。");
                            }
                            else if (!LiteratureSmartSearch.TryParseExpand(reply.Content, out var parsed))
                            {
                                notes.Add("模型返回的检索式无法解析，使用原检索词。");
                            }
                            else
                            {
                                session.Plan = parsed;
                                session.ModelExpandUsed = true;
                            }
                        }
                    }
                }
                catch (Exception ex)
                {
                    notes.Add("检索式改写失败：" + ErrorMessage(ex));
                }
            }
            else if (smart)
            {
                notes.Add("未配置可用的聊天模型或密钥：已使用本地关键词回退完成聚合与排序；到「模型与隐私」连接 TokenDance 后可启用 AI 改写与筛选。");
            }

            session.Queries = smart ? session.Plan.Queries(query) : [query];
            if (session.Queries.Count == 0) session.Queries = [query];
            DiscoverQueriesText.Text = (session.ModelExpandUsed ? "AI 改写检索式：" : "检索式：") + string.Join(" ｜ ", session.Queries);
            DiscoverQueriesText.Visibility = Visibility.Visible;

            if (session.FreeIds.Count > 0)
            {
                for (var i = session.FreeQueryIndex; i < session.Queries.Count; i++)
                {
                    session.FreeQueryIndex = i;
                    var currentQuery = session.Queries[i];
                    DiscoverStatusText.Text = $"正在聚合检索 {session.FreeIds.Count} 个免费来源（{i + 1}/{session.Queries.Count}）：{currentQuery}…";
                    var result = await CoreAsync(() => App.Core.SearchLiterature(currentQuery, session.FreeIds, 12));
                    session.RawFree.AddRange(result.Results);
                    foreach (var report in result.Reports)
                    {
                        MergeDiscoverReport(session.FreeReports, report);
                    }
                    foreach (var contribution in result.Contributions)
                    {
                        MergeDiscoverContribution(session.Contributions, contribution);
                    }
                    session.FreeQueryIndex = i + 1;
                }
            }

            if (session.CampusSelected.Count > 0)
            {
                try { _discoverSchool = await CoreAsync(() => App.Core.GetSelectedCampusSchool()); }
                catch { /* keep previous selection */ }
                UpdateDiscoverCampusSessionText();
            }

            var paused = await RunDiscoverCampusBatchAsync(session);
            if (paused)
            {
                return;
            }

            await FinishDiscoverSessionAsync(session);
        }
        catch (Exception ex)
        {
            if (session is not { Paused: true } && ReferenceEquals(_discoverSession, session))
            {
                _discoverSession = null;
            }
            DiscoverStatusText.Text = "检索失败：" + ErrorMessage(ex);
        }
        finally
        {
            _discoverBusy = false;
            DiscoverSearchButton.IsEnabled = true;
            DiscoverSmartButton.IsEnabled = true;
        }
    }

    private async Task ContinueDiscoverSessionAsync(DiscoverSearchSession session)
    {
        if (_discoverBusy) return;
        _discoverBusy = true;
        DiscoverResumeButton.Visibility = Visibility.Collapsed;
        DiscoverSearchButton.IsEnabled = false;
        DiscoverSmartButton.IsEnabled = false;
        try
        {
            session.Paused = false;
            var paused = await RunDiscoverCampusBatchAsync(session);
            if (!paused)
            {
                await FinishDiscoverSessionAsync(session);
            }
        }
        catch (Exception ex)
        {
            if (ReferenceEquals(_discoverSession, session))
            {
                _discoverSession = null;
            }
            DiscoverStatusText.Text = "检索失败：" + ErrorMessage(ex);
        }
        finally
        {
            _discoverBusy = false;
            DiscoverSearchButton.IsEnabled = true;
            DiscoverSmartButton.IsEnabled = true;
        }
    }

    /// <summary>
    /// Runs the campus browser batch from <see cref="DiscoverSearchSession.CampusIndex"/>.
    /// Returns <see langword="true"/> when the batch paused on a login wall/CAPTCHA (the current
    /// source index is kept so resume retries it after the user finishes in the visible window).
    /// </summary>
    private async Task<bool> RunDiscoverCampusBatchAsync(DiscoverSearchSession session)
    {
        if (session.CampusSelected.Count == 0) return false;

        DiscoverCampusOverlay.Visibility = Visibility.Visible;
        while (session.CampusIndex < session.CampusSelected.Count)
        {
            var index = session.CampusIndex;
            var source = session.CampusSelected[index];
            if (!_discoverSelectedCampus.Contains(source.Id))
            {
                session.CampusIndex = index + 1;
                continue;
            }

            var campusQuery = source.Group is "chinese" or "channel"
                ? (string.IsNullOrWhiteSpace(session.Plan.Chinese) ? session.Query : session.Plan.Chinese)
                : (string.IsNullOrWhiteSpace(session.Plan.English) ? session.Query : session.Plan.English);
            DiscoverStatusText.Text = $"正在校园窗口自动检索 {source.Label}（{index + 1}/{session.CampusSelected.Count}）…";
            var watch = Stopwatch.StartNew();
            CampusSourceSearchOutcome outcome;
            try
            {
                DiscoverCampusOverlay.Visibility = Visibility.Visible;
                outcome = await DiscoverCampusOverlay.SearchSourceAsync(source, _discoverSchool, campusQuery, 8);
            }
            catch (Exception ex)
            {
                outcome = new CampusSourceSearchOutcome
                {
                    SourceId = source.Id,
                    Label = source.Label,
                    Status = "error",
                    Warning = ErrorMessage(ex),
                };
            }
            watch.Stop();

            if (outcome.Status == "ok")
            {
                session.RawCampus.AddRange(outcome.Records);
                session.CampusReports.Add(new LiteratureSourceReport
                {
                    Source = source.Id,
                    Status = "ok",
                    Count = outcome.Records.Count,
                    Ms = watch.ElapsedMilliseconds,
                });
                session.CampusIndex = index + 1;
            }
            else if (outcome.Status == "action")
            {
                // Keep CampusIndex on this source: after the user finishes login/CAPTCHA in the
                // visible campus window, resume retries the same source. Nothing is recorded yet.
                var warning = string.IsNullOrWhiteSpace(outcome.Warning)
                    ? "该来源需要先在校园窗口完成登录或验证。"
                    : outcome.Warning;
                session.Paused = true;
                session.PausedSourceId = source.Id;
                session.PausedWarning = warning;
                _discoverSession = session;
                DiscoverCampusOverlay.Visibility = Visibility.Visible;
                DiscoverResumeButton.Visibility = Visibility.Visible;
                var instruction = warning.Contains("继续自动检索", StringComparison.Ordinal)
                    ? warning
                    : warning + "完成登录或验证后点击「继续自动检索」。";
                DiscoverStatusText.Text = "校园检索已暂停：" + instruction;
                return true;
            }
            else
            {
                session.CampusReports.Add(new LiteratureSourceReport
                {
                    Source = source.Id,
                    Status = outcome.Status == "empty" ? "empty" : "error",
                    Count = 0,
                    Ms = watch.ElapsedMilliseconds,
                    Message = outcome.Warning,
                });
                session.CampusIndex = index + 1;
            }
        }

        DiscoverCampusOverlay.Visibility = Visibility.Collapsed;
        session.Paused = false;
        session.PausedSourceId = string.Empty;
        session.PausedWarning = string.Empty;
        return false;
    }

    private async Task FinishDiscoverSessionAsync(DiscoverSearchSession session)
    {
        var query = session.Query;
        var smart = session.Smart;
        var profile = session.Profile;
        var notes = session.Notes;
        var modelRankUsed = false;

        var merged = LiteratureSmartSearch.MergeAndDedupe(session.RawFree.Concat(session.RawCampus));
        var rawTotal = session.RawFree.Count + session.RawCampus.Count;
        int totalBeforeDedupe;
        int duplicatesRemoved;
        int totalUnique;
        if (session.Contributions.Count > 0)
        {
            totalBeforeDedupe = session.Contributions.Sum(item => item.BeforeDedupe);
            totalUnique = session.Contributions.Sum(item => item.Unique);
            duplicatesRemoved = Math.Max(0, totalBeforeDedupe - totalUnique);
        }
        else
        {
            totalBeforeDedupe = rawTotal;
            totalUnique = merged.Count;
            duplicatesRemoved = Math.Max(0, rawTotal - merged.Count);
        }

        var ranked = new List<RankedPaper>();
        var summary = string.Empty;
        var candidateCount = merged.Count;
        if (merged.Count > 0)
        {
            if (smart && profile is not null)
            {
                var candidates = LiteratureSmartSearch.HeuristicRank(query, merged)
                    .Take(30)
                    .Select(item => item.Record)
                    .ToList();
                candidateCount = candidates.Count;
                if (merged.Count > 30)
                {
                    notes.Add("候选超过 30 篇，仅前 30 篇送入模型排序");
                }
                var rankInputs = new Dictionary<string, object?>
                {
                    ["question"] = query,
                    ["candidates"] = LiteratureSmartSearch.BuildRankCandidates(candidates, candidates.Count),
                };
                try
                {
                    var prepared = await PrepareWorkflowTaskAsync("literature.rank", rankInputs);
                    var budgetNote = await CheckDiscoverBudgetAsync();
                    if (budgetNote is not null)
                    {
                        notes.Add(budgetNote + "，未调用模型排序。");
                    }
                    else if (!await ConfirmEgressAsync(
                                 "AI 文献筛选排序",
                                 profile,
                                 $"{candidates.Count} 篇候选文献的标题与摘要（摘要已截断）",
                                 prepared.Egress.TotalChars,
                                 "只发送候选题录与摘要；不会发送 PDF 全文、校园登录状态或 Cookie。"))
                    {
                        notes.Add("已跳过模型排序，使用本地关键词排序。");
                    }
                    else
                    {
                        DiscoverStatusText.Text = $"正在让 {profile.Label} 分析 {candidates.Count} 篇候选文献…";
                        var reply = await GatewayChatAsync(profile, prepared);
                        await RecordUsageAsync("literature.rank", prepared, profile, reply.Usage, reply.ElapsedMilliseconds, reply.Success ? "ok" : "failed");
                        if (!reply.Success)
                        {
                            notes.Add("模型排序失败：" + (reply.Error ?? "未知错误"));
                        }
                        else
                        {
                            var verify = await VerifyWorkflowTaskAsync("literature.rank", new Dictionary<string, object?>
                            {
                                ["reply"] = reply.Content,
                                ["candidateCount"] = candidates.Count,
                            });
                            if (!verify.Ok)
                            {
                                notes.Add("模型排序未通过契约校验（" + DescribeVerifyIssues(verify) + "）。");
                            }
                            else if (!LiteratureSmartSearch.TryParseRank(reply.Content, candidates.Count, out var rankPlan))
                            {
                                notes.Add("模型排序结果无法解析。");
                            }
                            else
                            {
                                ranked = LiteratureSmartSearch.ApplyRankPlan(query, candidates, rankPlan);
                                summary = rankPlan.Summary;
                                modelRankUsed = true;
                            }
                        }
                    }
                }
                catch (Exception ex)
                {
                    notes.Add("模型排序失败：" + ErrorMessage(ex));
                }
                if (!modelRankUsed)
                {
                    ranked = LiteratureSmartSearch.HeuristicRank(query, candidates);
                    summary = "未调用模型完成筛选：已按本地关键词匹配排序。";
                }
            }
            else
            {
                ranked = LiteratureSmartSearch.HeuristicRank(query, merged);
            }
        }

        var observability = new List<string>
        {
            "检索式：" + string.Join(" ｜ ", session.Queries),
            smart
                ? (session.ModelExpandUsed ? "AI 已改写检索式" : "检索式本地回退")
                : "未启用 AI",
        };
        if (smart)
        {
            observability.Add(modelRankUsed ? "AI 已分析排序" : "排序本地回退");
            observability.Add(merged.Count > 0
                ? $"候选 {candidateCount} 篇" + (merged.Count > 30 ? $"（共 {merged.Count} 篇，仅前 30 篇送入模型）" : string.Empty)
                : "候选 0 篇");
        }
        var distinctNotes = notes.Where(item => !string.IsNullOrWhiteSpace(item)).Distinct().ToList();

        if (smart)
        {
            DiscoverAnalysisBorder.Visibility = Visibility.Visible;
            var notesText = distinctNotes.Count > 0 ? string.Join("；", distinctNotes) : string.Empty;
            string analysis;
            if (modelRankUsed)
            {
                analysis = summary;
            }
            else if (session.ModelExpandUsed)
            {
                analysis = "AI 已改写检索式；排序使用本地关键词回退（"
                    + (notesText.Length > 0 ? notesText : "未启用模型筛选") + "）。";
            }
            else
            {
                analysis = "AI 自动分析未调用模型：已完成本地关键词聚合、去重与排序。"
                    + (notesText.Length > 0 ? " " + notesText : string.Empty);
            }
            DiscoverAnalysisText.Text = analysis + "\nAI 可观测：" + string.Join(" · ", observability)
                + (distinctNotes.Count > 0 ? "\n回退原因 / 校验建议：" + notesText : string.Empty);
        }

        var reportLines = session.FreeReports.Values
            .Select(DescribeDiscoverReport)
            .Concat(session.CampusReports.Select(DescribeDiscoverReport))
            .ToList();
        var reportBuilder = new StringBuilder();
        if (reportLines.Count > 0)
        {
            reportBuilder.Append("来源报告\n").Append(string.Join("\n", reportLines));
        }
        if (reportBuilder.Length > 0) reportBuilder.Append('\n');
        reportBuilder.Append($"去重统计：去重前 {totalBeforeDedupe} 条 · 去除重复 {duplicatesRemoved} 条 · 去重后 {totalUnique} 条 · 返回 {ranked.Count} 条");
        if (session.Contributions.Count > 0)
        {
            reportBuilder.Append("\n来源贡献");
            foreach (var contribution in session.Contributions)
            {
                reportBuilder.Append($"\n  {DiscoverSourceLabel(contribution.Source)}：去重前 {contribution.BeforeDedupe} · 独立 {contribution.Unique} · 合并 {contribution.Merged}");
            }
        }
        if (smart)
        {
            reportBuilder.Append("\nAI 可观测\n  ").Append(string.Join("\n  ", observability));
            if (distinctNotes.Count > 0)
            {
                reportBuilder.Append("\n 回退原因 / 校验建议：").Append(string.Join("；", distinctNotes));
            }
        }
        DiscoverReportsText.Text = reportBuilder.ToString();

        var statusParts = new List<string>
        {
            $"返回 {ranked.Count} 篇（去重前 {totalBeforeDedupe} 条，去重后 {totalUnique} 条，去除重复 {duplicatesRemoved} 条）免费来源 {session.FreeReports.Count} 个 · 校园数据库 {session.CampusReports.Count} 个",
        };
        if (smart)
        {
            statusParts.Add(session.ModelExpandUsed ? "AI 已改写检索式" : "检索式本地回退");
            statusParts.Add(modelRankUsed ? "AI 已分析排序" : "排序本地回退");
        }
        if (distinctNotes.Count > 0)
        {
            statusParts.Add(string.Join("；", distinctNotes));
        }
        DiscoverStatusText.Text = string.Join(" · ", statusParts);

        var allReports = session.FreeReports.Values.Concat(session.CampusReports).ToList();
        _lastDiscoverQuery = query;
        _lastDiscoverReportPayload = LiteratureSmartSearch.BuildSearchReportPayload(
            query,
            session.Queries,
            smart,
            session.ModelExpandUsed,
            modelRankUsed,
            allReports,
            session.Contributions,
            totalBeforeDedupe,
            duplicatesRemoved,
            totalUnique,
            ranked.Count,
            distinctNotes);
        DiscoverExportReportButton.IsEnabled = true;

        session.Paused = false;
        session.PausedSourceId = string.Empty;
        session.PausedWarning = string.Empty;
        DiscoverResumeButton.Visibility = Visibility.Collapsed;
        if (ReferenceEquals(_discoverSession, session))
        {
            _discoverSession = null;
        }

        _discoverResults = ranked;
        _discoverResultsSmart = smart;
        RenderDiscoverResults();
    }

    /// <summary>Renders the last ranked discover results; re-run after imports so card buttons reset.</summary>
    private void RenderDiscoverResults()
    {
        DiscoverResultsPanel.Children.Clear();
        _discoverResultButtons.Clear();
        var ranked = _discoverResults;
        var smart = _discoverResultsSmart;
        if (ranked.Count == 0)
        {
            DiscoverResultsPanel.Children.Add(Caption("没有命中记录。可以换一组更具体的术语，或勾选校园数据库并先完成校园网登录。"));
            return;
        }

        foreach (var rankedPaper in ranked.Take(50))
        {
            var copy = rankedPaper.Record;
            var body = new StackPanel { Spacing = 5 };
            body.Children.Add(Txt(copy.Title, "SectionTitleTextStyle", selectable: true));
            var metaParts = new List<string>();
            if (smart) metaParts.Add($"匹配度 {rankedPaper.Score:0.00}");
            metaParts.Add(DiscoverSourceLabel(copy.Source));
            metaParts.AddRange(new[]
            {
                string.Join(", ", copy.Authors.Take(4)),
                copy.Year?.ToString(CultureInfo.InvariantCulture) ?? string.Empty,
                copy.Venue ?? string.Empty,
            }.Where(s => !string.IsNullOrWhiteSpace(s)));
            body.Children.Add(Caption(string.Join(" · ", metaParts)));
            if (smart && !string.IsNullOrWhiteSpace(rankedPaper.Reason))
            {
                body.Children.Add(Txt("分析：" + rankedPaper.Reason, "CaptionTextStyle", selectable: true));
            }
            if (!string.IsNullOrWhiteSpace(copy.Abstract))
            {
                body.Children.Add(Txt(Shorten(copy.Abstract, 360), "CaptionTextStyle", selectable: true));
            }

            Button? importButton = null;
            importButton = ActionButton("收入课题", "SecondaryButtonStyle", async (_, _) =>
                await ImportDiscoverPaperAsync(copy, importButton));
            ApplyDiscoverImportButtonState(importButton, copy);
            _discoverResultButtons.Add((copy, importButton));
            body.Children.Add(importButton);
            DiscoverResultsPanel.Children.Add(Card(body));
        }
    }

    // -------------------------------------------------------------------------------------
    // DISCOVER import feedback: near-results notice + per-card button state
    // -------------------------------------------------------------------------------------

    private enum DiscoverNoticeState
    {
        Pending,
        Success,
        Error
    }

    private void SetDiscoverImportNotice(string message, DiscoverNoticeState state)
    {
        DiscoverImportNoticeBorder.Visibility = Visibility.Visible;
        DiscoverImportNoticeText.Text = message;
        switch (state)
        {
            case DiscoverNoticeState.Success:
                DiscoverImportNoticeBorder.Background = Br("PrimarySoftBrush");
                DiscoverImportNoticeBorder.BorderBrush = Br("PrimarySoftStrongBrush");
                DiscoverImportNoticeText.Foreground = Br("PrimaryDeepBrush");
                break;
            case DiscoverNoticeState.Error:
                DiscoverImportNoticeBorder.Background = Br("EmberSoftBrush");
                DiscoverImportNoticeBorder.BorderBrush = Br("EmberBrush");
                DiscoverImportNoticeText.Foreground = Br("EmberDeepBrush");
                break;
            default:
                DiscoverImportNoticeBorder.Background = Br("SurfaceSunkBrush");
                DiscoverImportNoticeBorder.BorderBrush = Br("LineSoftBrush");
                DiscoverImportNoticeText.Foreground = Br("InkFaintBrush");
                break;
        }
    }

    private void ClearDiscoverImportNotice()
    {
        DiscoverImportNoticeBorder.Visibility = Visibility.Collapsed;
        DiscoverImportNoticeText.Text = string.Empty;
    }

    /// <summary>Mirrors the core's DOI normalization (lowercase, strip URL prefixes, trailing punctuation).</summary>
    private static string? NormalizeDoiKey(string? raw)
    {
        var doi = (raw ?? string.Empty).Trim().ToLowerInvariant();
        foreach (var prefix in new[] { "https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/", "doi:" })
        {
            if (doi.StartsWith(prefix, StringComparison.Ordinal))
            {
                doi = doi[prefix.Length..].Trim();
                break;
            }
        }

        doi = doi.TrimEnd('.', ',', ';', ' ');
        return doi.Length == 0 ? null : doi;
    }

    /// <summary>Mirrors the core's title key: strip markup, &amp;amp; → and, lowercase, alphanumerics only.</summary>
    private static string NormalizeTitleKey(string? title)
    {
        var raw = title ?? string.Empty;
        var cleaned = new StringBuilder(raw.Length);
        var inTag = false;
        foreach (var ch in raw)
        {
            if (ch == '<') inTag = true;
            else if (ch == '>') inTag = false;
            else if (!inTag) cleaned.Append(ch);
        }

        var lower = cleaned.ToString().Replace("&amp;", "and", StringComparison.OrdinalIgnoreCase).ToLowerInvariant();
        var result = new StringBuilder(lower.Length);
        foreach (var ch in lower)
        {
            if (char.IsLetterOrDigit(ch)) result.Append(char.ToLowerInvariant(ch));
        }
        return result.ToString();
    }

    /// <summary>Dedupe identity for a record or stored paper, matching <c>papers.import</c> (DOI else title).</summary>
    private static string DiscoverPaperKey(string? doi, string? title)
    {
        var doiKey = NormalizeDoiKey(doi);
        return doiKey is not null ? "doi:" + doiKey : "title:" + NormalizeTitleKey(title);
    }

    private static string DiscoverPaperKey(PaperRecord record) => DiscoverPaperKey(record.Doi, record.Title);

    private void RebuildDiscoverImportedKeys()
    {
        _discoverImportedKeys.Clear();
        foreach (var paper in _papers)
        {
            if (!string.IsNullOrWhiteSpace(paper.Title) || !string.IsNullOrWhiteSpace(paper.Doi))
            {
                _discoverImportedKeys.Add(DiscoverPaperKey(paper.Doi, paper.Title));
            }
        }
    }

    private bool IsDiscoverPaperImported(PaperRecord record) =>
        _discoverImportedKeys.Contains(DiscoverPaperKey(record));

    /// <summary>Re-applies the imported state to every rendered discover card (after a library refresh).</summary>
    private void RefreshDiscoverResultButtonStates()
    {
        foreach (var (record, button) in _discoverResultButtons)
        {
            if (IsDiscoverPaperImported(record))
            {
                ApplyDiscoverImportButtonState(button, record);
            }
        }
    }

    private void ApplyDiscoverImportButtonState(Button button, PaperRecord record)
    {
        if (!IsDiscoverPaperImported(record))
        {
            return;
        }

        var alreadyDuplicate = string.Equals(button.Content as string, "已在文献库（重复）", StringComparison.Ordinal);
        button.Content = alreadyDuplicate ? "已在文献库（重复）" : "已收入课题 ✓";
        button.IsEnabled = false;
        button.Foreground = Br("MossDeepBrush");
        ToolTipService.SetToolTip(button, alreadyDuplicate
            ? "这篇文献已在当前课题文献库中，本次重复跳过"
            : "这篇文献已在当前课题文献库中");
    }

    private async Task ImportDiscoverPaperAsync(PaperRecord record, Button? button)
    {
        if (button is not null)
        {
            button.IsEnabled = false;
            button.Content = "正在收入…";
        }
        SetDiscoverImportNotice("正在收入…", DiscoverNoticeState.Pending);
        DiscoverStatusText.Text = "正在收入当前课题…";

        try
        {
            var imported = await CoreAsync(() => App.Core.ImportPapers(_projectId, [record]));
            var refreshError = await TryLoadPapersAsync();
            RenderDiscoverLibrary();

            if (imported.Imported > 0 || imported.Duplicates > 0)
            {
                _discoverImportedKeys.Add(DiscoverPaperKey(record));
            }

            RefreshDiscoverResultButtonStates();
            if (button is not null)
            {
                var duplicateOnly = imported.Imported == 0 && imported.Duplicates > 0;
                button.Content = duplicateOnly ? "已在文献库（重复）" : "已收入课题 ✓";
                button.IsEnabled = false;
                button.Foreground = Br("MossDeepBrush");
                ToolTipService.SetToolTip(button, duplicateOnly
                    ? "这篇文献已在当前课题文献库中，本次重复跳过"
                    : "已收入当前课题文献库");
            }

            var counts = $"已收入 {imported.Imported} 篇（重复跳过 {imported.Duplicates} 篇）";
            if (refreshError is not null)
            {
                var failure = $"{counts}，但刷新文献库失败：{refreshError}";
                SetDiscoverImportNotice(failure, DiscoverNoticeState.Error);
                DiscoverStatusText.Text = failure;
                SetError("刷新文献库失败：" + refreshError);
                return;
            }

            if (imported.Imported == 0 && imported.Duplicates == 0)
            {
                var unconfirmed = $"收入失败：核心未确认收入（已收入 0 篇，重复跳过 0 篇） · 当前课题文献库共 {LibraryTotal} 篇";
                SetDiscoverImportNotice(unconfirmed, DiscoverNoticeState.Error);
                DiscoverStatusText.Text = unconfirmed;
                return;
            }

            var notice = $"{counts} · 当前课题文献库共 {LibraryTotal} 篇";
            SetDiscoverImportNotice(notice, DiscoverNoticeState.Success);
            DiscoverStatusText.Text = notice;
        }
        catch (Exception ex)
        {
            if (button is not null && !IsDiscoverPaperImported(record))
            {
                button.IsEnabled = true;
                button.Content = "收入课题";
                button.Foreground = Br("InkSoftBrush");
                ToolTipService.SetToolTip(button, null);
            }

            var failure = "收入失败：" + ErrorMessage(ex);
            SetDiscoverImportNotice(failure, DiscoverNoticeState.Error);
            DiscoverStatusText.Text = failure;
        }
    }

    private static void CopyTextToClipboard(string text)
    {
        var package = new DataPackage();
        package.SetText(text);
        Clipboard.SetContent(package);
    }

    private async void OnDiscoverExportReportClick(object sender, RoutedEventArgs e)
    {
        var payload = _lastDiscoverReportPayload;
        var query = _lastDiscoverQuery;
        if (payload is null)
        {
            DiscoverStatusText.Text = "还没有可导出的检索报告，请先完成一次检索。";
            return;
        }

        try
        {
            DiscoverStatusText.Text = "正在保存来源报告…";
            try
            {
                var report = await CoreAsync(() => App.Core.SaveDiscoveryReport(_projectId, "search", query, payload));
                var json = JsonSerializer.Serialize(report, ReportExportJson);
                CopyTextToClipboard(json);
                var note = $"来源报告已保存到本机（#{report.Id}）并已复制 JSON 到剪贴板";
                DiscoverStatusText.Text = note;
                DiscoverReportsText.Text = AppendLine(DiscoverReportsText.Text, note);
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                var json = JsonSerializer.Serialize(payload, ReportExportJson);
                CopyTextToClipboard(json);
                var note = "当前核心版本较旧，来源报告未保存到本机；已将 JSON 复制到剪贴板（未持久化）。";
                DiscoverStatusText.Text = note;
                DiscoverReportsText.Text = AppendLine(DiscoverReportsText.Text, note);
            }
        }
        catch (Exception ex)
        {
            DiscoverStatusText.Text = "导出报告失败：" + ErrorMessage(ex);
        }
        finally
        {
            DiscoverExportReportButton.IsEnabled = _lastDiscoverReportPayload is not null;
        }
    }

    private static string AppendLine(string text, string line) =>
        string.IsNullOrWhiteSpace(text) ? line : text.TrimEnd() + "\n" + line;

    private void RenderDiscoverLibrary()
    {
        DiscoverLibraryPanel.Children.Clear();
        DiscoverLibraryCountText.Text = $"共 {LibraryTotal} 篇";
        if (_papers.Count == 0)
        {
            DiscoverLibraryPanel.Children.Add(Caption("文献库还是空的。检索到相关记录后点「收入课题」。"));
            return;
        }
        foreach (var paper in _papers)
        {
            var body = new StackPanel { Spacing = 3 };
            body.Children.Add(Txt(paper.Title, "FormLabelTextStyle", selectable: true));
            var meta = string.Join(" · ", new[] { paper.Year?.ToString(CultureInfo.InvariantCulture), paper.Venue, paper.HasPdf ? "有 PDF 副本" : null }
                .Where(s => !string.IsNullOrWhiteSpace(s)));
            body.Children.Add(Caption(meta));
            body.Children.Add(ActionButton("去研读中检索相关段落", "GhostButtonStyle", async (_, _) =>
            {
                ReadQueryBox.Text = paper.Title;
                await SwitchToAsync("read");
            }));
            DiscoverLibraryPanel.Children.Add(Card(body));
        }
    }

    // -------------------------------------------------------------------------------------
    // READ
    // -------------------------------------------------------------------------------------

    private string? ReadSourceFilter()
    {
        var tag = (ReadScopeBox.SelectedItem as ComboBoxItem)?.Tag as string;
        return tag is null or "all" ? null : tag;
    }

    private void OnReadScopeChanged(object sender, SelectionChangedEventArgs e)
    {
        // Re-run the last query only when the user has already searched.
        if (_readHits.Count > 0) OnReadSearchClick(sender, new RoutedEventArgs());
    }

    private async void OnReadSearchClick(object sender, RoutedEventArgs e)
    {
        var query = ReadQueryBox.Text.Trim();
        if (query.Length == 0)
        {
            ReadSearchStatusText.Text = "请输入要在课题段落中检索的词或问题。";
            return;
        }
        await RunReadSearchAsync(query);
    }

    private async Task RunReadSearchAsync(string query, ExplainEntry? locateEntry = null)
    {
        if (_searchBusy) return;
        _searchBusy = true;
        _readExplainHighlightPassageId = null;
        ReadSearchStatusText.Text = "正在检索课题段落…";
        try
        {
            var parameters = new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["query"] = query,
                ["limit"] = locateEntry is null ? 12 : 5
            };
            var filter = locateEntry is null ? ReadSourceFilter() : null;
            if (filter is not null) parameters["sourceType"] = filter;
            ReadSearchStatusText.Text = "正在检索课题段落（若已配置嵌入模型，会在后台补齐向量索引）…";
            await TryAttachQueryVectorAsync(parameters, query);
            var result = await CoreAsync(() => App.Core.Invoke<DeskSearchResult>("search.query", parameters));
            _readHits = result.Hits;
            if (locateEntry is not null)
            {
                var matched = _readHits.FirstOrDefault(hit =>
                    (!string.IsNullOrWhiteSpace(locateEntry.PassageId) && hit.PassageId == locateEntry.PassageId)
                    || hit.Text.Contains(Shorten(locateEntry.Sentence, 120), StringComparison.Ordinal))
                    ?? _readHits.FirstOrDefault();
                if (matched is not null)
                {
                    _readExplainHighlightPassageId = matched.PassageId;
                    ReadSearchStatusText.Text = $"已定位原句：段落 #{matched.Ordinal + 1} · 共返回 {_readHits.Count} 条候选";
                }
                else
                {
                    ReadSearchStatusText.Text = $"在 {result.TotalPassages} 个段落中没有找到精讲原句所在段落。";
                }
            }
            else
            {
                ReadSearchStatusText.Text = result.Hits.Count == 0
                    ? $"在 {result.TotalPassages} 个段落中没有命中。可以换一种表述、在「发现」收入带摘要的文献，或在「研读」导入材料。"
                    : $"从 {result.TotalPassages} 个段落中返回 {result.Hits.Count} 条 · 词法候选 {result.LexicalCandidates} · 向量候选 {result.VectorCandidates}";
            }
            RenderReadResults();
            await LoadEvidenceAsync();
        }
        catch (Exception ex)
        {
            ReadSearchStatusText.Text = "检索失败：" + ErrorMessage(ex);
        }
        finally
        {
            _searchBusy = false;
        }
    }

    private string PaperTitle(string paperId)
    {
        var paper = _papers.FirstOrDefault(item => item.Id == paperId);
        return paper is null ? (string.IsNullOrWhiteSpace(paperId) ? "课题材料" : "论文 " + paperId[..Math.Min(8, paperId.Length)]) : paper.Title;
    }

    private string PaperTitleForPassage(string passageId)
    {
        var card = _evidence.FirstOrDefault(item => item.PassageId == passageId);
        return card is null ? "已摘录来源" : PaperTitle(card.PaperId);
    }

    private void RenderReadResults()
    {
        ReadResultsPanel.Children.Clear();
        if (_readHits.Count == 0)
        {
            ReadResultsPanel.Children.Add(Caption("还没有检索结果。检索会覆盖已导入文献的摘要和已存的全文。"));
            return;
        }
        for (var index = 0; index < _readHits.Count; index++)
        {
            var hit = _readHits[index];
            var body = new StackPanel { Spacing = 6 };
            var sourceLabel = hit.SourceType switch
            {
                "fulltext" => "全文",
                "material" => "材料",
                _ => "摘要"
            };
            var hitTitle = hit.SourceType == "material"
                ? MaterialLabelFor(hit.SourceId)
                : PaperTitle(hit.PaperId);
            var highlighted = !string.IsNullOrWhiteSpace(_readExplainHighlightPassageId) && hit.PassageId == _readExplainHighlightPassageId;
            var heading = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            heading.Children.Add(Txt(hitTitle, "FormLabelTextStyle", selectable: true));
            if (highlighted)
            {
                heading.Children.Add(ChipView("★ 精讲原句", "IrisSoftBrush", "IrisDeepBrush"));
            }
            body.Children.Add(heading);
            var parts = hit.Scores;
            body.Children.Add(Caption($"{sourceLabel} · 段落 {hit.Ordinal + 1} · 融合分 {parts.Fused:F4}（词法 {parts.Lexical:F3} / 向量 {parts.Vector:F3}）"));
            body.Children.Add(Txt(hit.Text, "BodyTextStyle", selectable: true));
            var captureIndex = index;
            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            actions.Children.Add(ActionButton("摘为证据", "PrimaryButtonStyle", async (_, _) => await CaptureEvidenceAsync(captureIndex)));
            actions.Children.Add(ActionButton("逐句精讲", "SecondaryButtonStyle", (_, _) => _ = OpenExplainDialogAsync(
                hit.Text,
                paperId: hit.PaperId,
                passageId: hit.PassageId,
                sourceType: hit.SourceType,
                sourceId: hit.SourceId)));
            body.Children.Add(actions);
            var card = Card(body);
            if (highlighted)
            {
                card.Background = Br("IrisSoftBrush");
            }
            ReadResultsPanel.Children.Add(card);
        }
    }

    private async Task CaptureEvidenceAsync(int hitIndex)
    {
        if (hitIndex < 0 || hitIndex >= _readHits.Count) return;
        var hit = _readHits[hitIndex];
        try
        {
            ReadSearchStatusText.Text = "正在写入证据卡（核心会重新校验引文是否字面存在）…";
            var card = await CoreAsync(() => App.Core.Invoke<DeskEvidenceCard>("evidence.create", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["passageId"] = hit.PassageId,
                ["quote"] = Shorten(hit.Text, CoreMaxQuote),
                ["tags"] = new[] { hit.SourceType == "fulltext" ? "全文" : "摘要" }
            }));
            ReadSearchStatusText.Text = $"已摘为证据卡 · 来源校验通过 · {Shorten(card.Quote, 60)}";
            await LoadEvidenceAsync();
        }
        catch (Exception ex)
        {
            ReadSearchStatusText.Text = "摘录失败：" + ErrorMessage(ex);
        }
    }

    private const int CoreMaxQuote = 4000;

    private void RenderReadEvidence()
    {
        ReadEvidencePanel.Children.Clear();
        if (ReadEvidenceCountText is not null)
            ReadEvidenceCountText.Text = $"{_evidence.Count} 条 · 待复核 {_evidence.Count(card => card.Status == "stale")}";
        if (ReadEvidenceSummaryText is not null)
            ReadEvidenceSummaryText.Text = BuildEvidenceSummaryLine();
        if (_evidence.Count == 0)
        {
            ReadEvidencePanel.Children.Add(Caption("还没有证据卡。检索到段落之后点「摘为证据」。"));
            return;
        }
        foreach (var card in _evidence)
        {
            var copy = card;
            var body = new StackPanel { Spacing = 5 };
            body.Children.Add(Txt("“" + Shorten(copy.Quote, 300) + "”", "QuoteTextStyle", selectable: true));

            // Citation chip + enriched bibliographic line (core 0.25.0; older cores fall back).
            var metaRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            if (!string.IsNullOrWhiteSpace(copy.CitationKey))
            {
                metaRow.Children.Add(ChipView("[@" + copy.CitationKey + "]", "PrimarySoftBrush", "PrimaryDeepBrush"));
            }
            var paperLabel = !string.IsNullOrWhiteSpace(copy.PaperTitle)
                ? (copy.PaperYear is { } year ? $"{copy.PaperTitle}（{year}）" : copy.PaperTitle)
                : PaperTitle(copy.PaperId);
            if (!string.IsNullOrWhiteSpace(copy.PaperTitle))
            {
                var authors = copy.PaperAuthors.Count > 0
                    ? string.Join(", ", copy.PaperAuthors.Take(3)) + (copy.PaperAuthors.Count > 3 ? " 等" : string.Empty)
                    : string.Empty;
                metaRow.Children.Add(Caption(authors.Length > 0 ? $"{authors} · {paperLabel}" : paperLabel));
            }
            else
            {
                metaRow.Children.Add(Caption(paperLabel));
            }
            if (copy.Page is { } page) metaRow.Children.Add(ChipView($"第 {page} 页"));
            metaRow.Children.Add(Caption($"{(copy.SourceType == "fulltext" ? "全文" : copy.SourceType == "material" ? "材料" : "摘要")} · {(copy.Status == "stale" ? "来源已变化 · 待复核" : "有效证据")}"));
            body.Children.Add(metaRow);

            if (copy.LinkedNoteIds.Count > 0)
            {
                var notes = string.Join(" / ", copy.LinkedNoteIds.Take(4).Select(NoteTitleFor));
                body.Children.Add(Caption($"关联笔记（{copy.LinkedNoteIds.Count}）：{notes}" + (copy.LinkedNoteIds.Count > 4 ? " …" : string.Empty)));
            }
            if (!string.IsNullOrWhiteSpace(copy.Note)) body.Children.Add(Caption("笔记：" + copy.Note));
            if (copy.Tags.Count > 0) body.Children.Add(Caption("标签：" + string.Join(" / ", copy.Tags)));
            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("编辑笔记", "GhostButtonStyle", async (_, _) => await EditEvidenceNoteAsync(copy)));
            actions.Children.Add(ActionButton("差异说明", "GhostButtonStyle", async (_, _) => await OpenEvidenceDiffDialogAsync(copy)));
            if (copy.Status == "stale")
            {
                actions.Children.Add(ActionButton("重新校验", "SecondaryButtonStyle", async (_, _) =>
                {
                    try
                    {
                        await CoreAsync(() => App.Core.Invoke<DeskEvidenceCard>("evidence.revalidate", new Dictionary<string, object?>
                        {
                            ["projectId"] = _projectId,
                            ["id"] = copy.Id
                        }));
                        await LoadEvidenceAsync();
                    }
                    catch (Exception ex) { SetError("重验失败：" + ErrorMessage(ex)); }
                }));
            }
            actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) =>
            {
                try
                {
                    await CoreAsync(() => App.Core.Invoke<JsonElement>("evidence.delete", new Dictionary<string, object?>
                    {
                        ["projectId"] = _projectId,
                        ["id"] = copy.Id
                    }));
                    await LoadEvidenceAsync();
                }
                catch (Exception ex) { SetError("删除失败：" + ErrorMessage(ex)); }
            }));
            body.Children.Add(actions);
            ReadEvidencePanel.Children.Add(Card(body));
        }
    }

    private async Task EditEvidenceNoteAsync(DeskEvidenceCard card)
    {
        var noteBox = new TextBox
        {
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 90,
            Text = card.Note,
            Style = St("FieldTextBoxStyle")
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "证据笔记",
            Content = new StackPanel
            {
                Spacing = 8,
                Children =
                {
                    captionBlock("引文"),
                    Txt(Shorten(card.Quote, 260), "QuoteTextStyle"),
                    captionBlock("你的笔记"),
                    noteBox
                }
            },
            PrimaryButtonText = "保存笔记",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.Invoke<DeskEvidenceCard>("evidence.update", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["id"] = card.Id,
                ["note"] = noteBox.Text.Trim()
            }));
            await LoadEvidenceAsync();
        }
        catch (Exception ex) { SetError("保存笔记失败：" + ErrorMessage(ex)); }
    }

    private static TextBlock captionBlock(string text) => Txt(text, "FormLabelTextStyle");

    // -------------------------------------------------------------------------------------
    // SYNTHESIZE
    // -------------------------------------------------------------------------------------

    private void RenderSynthesize()
    {
        SynthesizeSummaryText.Text = _evidence.Count == 0
            ? "还没有证据可以矩阵化。先到「研读」摘录证据。"
            : $"共 {_evidence.Count} 条证据（有效 {_evidence.Count(card => card.Status == "active")} / 待复核 {_evidence.Count(card => card.Status == "stale")}）；" +
              $"跨 {_evidence.Select(card => card.PaperId).Distinct().Count()} 篇材料。矩阵只呈现你摘录的原文，不代替系统综述。";
        SynthesizeMatrixPanel.Children.Clear();
        foreach (var group in _evidence.GroupBy(card => card.PaperId))
        {
            var body = new StackPanel { Spacing = 5 };
            body.Children.Add(Txt(PaperTitle(group.Key), "SectionTitleTextStyle", selectable: true));
            foreach (var card in group)
            {
                body.Children.Add(Caption($"[{(card.Status == "stale" ? "待复核" : "有效")}] “{Shorten(card.Quote, 220)}”"));
            }
            SynthesizeMatrixPanel.Children.Add(Card(body));
        }
        RenderClaimsPanel(SynthesizeClaimsPanel, "还没有断言—证据连接。在「成稿」用 Copilot 审阅一个段落，或让模型提出候选连接。");
    }

    private void RenderWriteClaims()
    {
        if (WriteClaimsPanel is null) return;
        RenderClaimsPanel(WriteClaimsPanel, "当前还没有断言连接。成稿时用「审阅当前段」生成建议。", _doc?.Id);
    }

    private void RenderClaimsPanel(StackPanel target, string emptyText, string? draftFilter = null)
    {
        target.Children.Clear();
        var links = _claims.Where(link => draftFilter is null || link.DraftId == draftFilter).ToList();
        if (links.Count == 0)
        {
            target.Children.Add(Caption(emptyText));
            return;
        }
        foreach (var link in links)
        {
            var copy = link;
            var body = new StackPanel { Spacing = 4 };
            var relation = copy.Relation switch { "support" => "支持", "contradict" => "矛盾", _ => "提及" };
            var status = copy.Status switch { "accepted" => "已确认", "rejected" => "已拒绝", "stale" => "原文已改 · 过期", _ => "待确认" };
            body.Children.Add(Txt($"“{Shorten(copy.ClaimText, 120)}”", "FormLabelTextStyle", selectable: true));
            body.Children.Add(Caption($"{relation} · {status} · {copy.SectionKey}#{copy.BlockIndex} · 分数 {copy.Score:F2} · {PaperTitleForPassage(copy.PassageId)}"));
            if (copy.Status == "proposed")
            {
                var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                actions.Children.Add(ActionButton("确认连接", "SecondaryButtonStyle", async (_, _) => await DecideClaimAsync(copy.Id, "accept")));
                actions.Children.Add(ActionButton("拒绝", "GhostButtonStyle", async (_, _) => await DecideClaimAsync(copy.Id, "reject")));
                body.Children.Add(actions);
            }
            target.Children.Add(Card(body));
        }
    }

    private async Task DecideClaimAsync(string linkId, string decision)
    {
        try
        {
            await CoreAsync(() => App.Core.Invoke<DeskClaimLink>("claims.decide", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["id"] = linkId,
                ["decision"] = decision
            }));
            await LoadClaimsAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
        }
        catch (Exception ex)
        {
            SetError("更新断言连接失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // WRITE
    // -------------------------------------------------------------------------------------

    private async Task LoadWriteAsync()
    {
        try
        {
            var drafts = await CoreAsync(() => App.Core.ListDrafts(_projectId));
            if (drafts.Drafts.Count == 0)
            {
                _doc = null;
                _suggestions = [];
                _onboardingSuggestionsKnown = true;
                _docRevisions = [];
                WriteTitleBox.Text = string.Empty;
                WriteEditorBox.Text = string.Empty;
                WriteEditorBox.IsEnabled = false;
                WriteTitleBox.IsEnabled = false;
                WriteSectionsPanel.Children.Clear();
                WriteStatusText.Text = "还没有结构化文稿。点「新建文稿」开始；正文、大纲、诊断与 AI 建议会共用这一个真源。";
                WriteMetaText.Text = string.Empty;
                WriteSuggestionsPanel.Children.Clear();
                WriteSuggestionsPanel.Children.Add(Caption("新建文稿后，AI 建议会出现在这里。"));
                WriteHistoryPanel.Children.Clear();
                RenderWriteClaims();
                await LoadWritingExtrasAsync();
                return;
            }
            var draftId = _doc?.Id;
            if (draftId is null || !drafts.Drafts.Any(item => item.Id == draftId))
                draftId = drafts.Drafts[0].Id;
            var doc = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.get", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = draftId
            }));
            ApplyDocument(doc, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await LoadWritingExtrasAsync();
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "读取文稿失败：" + ErrorMessage(ex);
        }
    }

    private void ApplyDocument(DeskDocument doc, bool preserveEditor)
    {
        _loadingDocument = true;
        try
        {
            _doc = doc;
            _selectedSection = Math.Clamp(_selectedSection, 0, Math.Max(0, doc.Sections.Count - 1));
            WriteTitleBox.IsEnabled = doc.Mode != "raw-latex";
            WriteEditorBox.IsEnabled = doc.Sections.Count > 0 && doc.Mode != "raw-latex";
            if (!preserveEditor)
            {
                WriteTitleBox.Text = doc.Title;
                WriteEditorBox.Text = doc.Sections.Count > 0 ? doc.Sections[_selectedSection].Content : string.Empty;
            }
            _dirty = false;
            WriteReloadButton.Visibility = Visibility.Collapsed;
            BuildSectionChips();
            UpdateWriteMeta();
            if (doc.Mode == "raw-latex")
            {
                WriteStatusText.Text = "这是一份 raw-latex 文稿：为避免双真源，新编辑器不改写它。可在旧版写作舱中处理原稿，或新建结构化文稿。";
            }
            else if (string.IsNullOrEmpty(WriteStatusText.Text) || WriteStatusText.Text.StartsWith("读取文稿失败", StringComparison.Ordinal))
            {
                WriteStatusText.Text = $"已载入修订 {doc.Revision} · 所有保存都要求匹配当前修订号。";
            }
        }
        finally
        {
            // TextChanged may be queued; keep suppression active until the dispatcher drains it.
            DispatcherQueue.TryEnqueue(() => _loadingDocument = false);
        }
    }

    private void BuildSectionChips()
    {
        WriteSectionsPanel.Children.Clear();
        if (_doc is null) return;
        for (var i = 0; i < _doc.Sections.Count; i++)
        {
            var index = i;
            var chip = new Button
            {
                Content = _doc.Sections[i].Title,
                Style = St(index == _selectedSection ? "SecondaryButtonStyle" : "GhostButtonStyle")
            };
            chip.Click += (_, _) => SelectSection(index, preserveUnsaved: true);
            WriteSectionsPanel.Children.Add(chip);
        }
    }

    private void SelectSection(int index, bool preserveUnsaved)
    {
        if (_doc is null || index < 0 || index >= _doc.Sections.Count) return;
        if (_selectedSection != index && preserveUnsaved)
        {
            // Keep the edited text in the document cache before switching chips; autosave
            // patches the previously selected section first, then we flush the switch.
            SaveCurrentEditorIntoCache();
            _ = FlushWriteAsync();
        }
        _selectedSection = index;
        _loadingDocument = true;
        WriteEditorBox.Text = _doc.Sections[index].Content;
        DispatcherQueue.TryEnqueue(() => _loadingDocument = false);
        BuildSectionChips();
        UpdateWriteMeta();
        WriteReloadButton.Visibility = Visibility.Collapsed;
        // Phase 4: diagnostics follow the selected section.
        if (_activeTab == "write" && (_writeDiagnostics is not null || _writeDiagnosticsOlderCore))
        {
            _ = LoadWriteDiagnosticsAsync();
        }
    }

    private void SaveCurrentEditorIntoCache()
    {
        if (_doc is null || _doc.Sections.Count == 0 || _selectedSection >= _doc.Sections.Count) return;
        _doc.Sections[_selectedSection].Content = WriteEditorBox.Text;
        _doc.Title = string.IsNullOrWhiteSpace(WriteTitleBox.Text) ? _doc.Title : WriteTitleBox.Text.Trim();
    }

    private void UpdateWriteMeta()
    {
        if (_doc is null)
        {
            WriteMetaText.Text = string.Empty;
            return;
        }
        var words = _doc.Sections.Sum(section => section.WordCount);
        WriteMetaText.Text = $"{_doc.Sections.Count} 节 · {words} 字 · 修订 {_doc.Revision} · 模式 {_doc.Mode} · 最后保存 {_doc.UpdatedAt}";
    }

    private void OnWriteEditorChanged(object sender, TextChangedEventArgs e)
    {
        if (_loadingDocument || _doc is null) return;
        if (_doc.Sections.Count == 0) return;
        var cached = _doc.Sections[Math.Clamp(_selectedSection, 0, _doc.Sections.Count - 1)].Content;
        // TextChanged can arrive queued after load/save; identical canonical text is not an edit.
        if (NormalizeLineFeed(WriteEditorBox.Text) == NormalizeLineFeed(cached)) return;
        _dirty = true;
        WriteStatusText.Text = "有未保存修改；停顿后自动以修订 " + _doc.Revision + " 为前提保存…";
        _autosaveTimer?.Stop();
        _autosaveTimer?.Start();
    }

    private void OnWriteTitleChanged(object sender, TextChangedEventArgs e)
    {
        if (_loadingDocument || _doc is null) return;
        if (WriteTitleBox.Text.Trim() == _doc.Title) return;
        _dirty = true;
        WriteStatusText.Text = "标题有未保存修改；停顿后会自动保存为新的修订…";
        _autosaveTimer?.Stop();
        _autosaveTimer?.Start();
    }

    private async void OnWriteSaveClick(object sender, RoutedEventArgs e) => await SaveEditorAsync(patchOnly: false);

    private static string NormalizeLineFeed(string text) => text.Replace("\r\n", "\n").Replace('\r', '\n');

    private async void OnWriteReloadClick(object sender, RoutedEventArgs e)
    {
        if (_doc is null) return;
        try
        {
            var doc = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.get", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id
            }));
            WriteStatusText.Text = "已从核心重新载入最新修订。";
            ApplyDocument(doc, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await LoadWritingExtrasAsync();
        }
        catch (Exception ex) { WriteStatusText.Text = "重新载入失败：" + ErrorMessage(ex); }
    }

    private async Task FlushWriteAsync()
    {
        if (!_dirty || _doc is null) return;
        _autosaveTimer?.Stop();
        await SaveEditorAsync(patchOnly: true);
        if (_dirty)
        {
            // If autosave failed (network-free core errors are rare; conflicts are common), leave
            // the dirty state intact so navigating away never silently discards text.
            return;
        }
    }

    private async Task SaveEditorAsync(bool patchOnly)
    {
        if (_doc is null || _writeBusy || _loadingDocument) return;
        if (_doc.Mode == "raw-latex")
        {
            WriteStatusText.Text = "raw-latex 文稿不会由新编辑器直接改写。";
            return;
        }
        if (_doc.Sections.Count == 0)
        {
            WriteStatusText.Text = "没有可保存的结构化章节。";
            _dirty = false;
            return;
        }
        _writeBusy = true;
        var sectionIndex = Math.Clamp(_selectedSection, 0, _doc.Sections.Count - 1);
        // WinUI TextBox may surface CR/CRLF internally; persist canonical LF so every client
        // and the core paragraph splitter agree on block boundaries after save/reopen.
        var editorText = NormalizeLineFeed(WriteEditorBox.Text);
        var title = string.IsNullOrWhiteSpace(WriteTitleBox.Text) ? _doc.Title : WriteTitleBox.Text.Trim();
        var baseRevision = _doc.Revision;
        _autosaveTimer?.Stop();
        try
        {
            DeskDocument saved;
            if (patchOnly && title == _doc.Title)
            {
                var sectionKey = _doc.Sections[sectionIndex].Key;
                saved = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.patchSection", new Dictionary<string, object?>
                {
                    ["projectId"] = _projectId,
                    ["draftId"] = _doc.Id,
                    ["sectionKey"] = sectionKey,
                    ["baseRevision"] = baseRevision,
                    ["content"] = editorText,
                    ["kind"] = "auto",
                    ["label"] = "自动保存"
                }));
            }
            else
            {
                var sections = _doc.Sections.Select((section, index) => new DeskSectionInput
                {
                    Key = section.Key,
                    Title = section.Title,
                    Content = index == sectionIndex ? editorText : section.Content
                }).ToList();
                saved = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.apply", new Dictionary<string, object?>
                {
                    ["projectId"] = _projectId,
                    ["draftId"] = _doc.Id,
                    ["baseRevision"] = baseRevision,
                    ["title"] = title,
                    ["sections"] = sections,
                    ["latexSource"] = _doc.LatexSource,
                    ["kind"] = "manual",
                    ["label"] = patchOnly ? "自动保存·标题或全文" : "保存文稿"
                }));
            }
            // WinUI's TextBox reports CR/CRLF for line breaks; compare in canonical LF space so a
            // successful save clears the dirty flag instead of looping in "unsaved" state.
            var noFurtherEdits = NormalizeLineFeed(WriteEditorBox.Text) == editorText && WriteTitleBox.Text.Trim() == title;
            _doc = saved;
            _dirty = !noFurtherEdits;
            if (saved.Sections.Count > 0 && sectionIndex < saved.Sections.Count)
            {
                saved.Sections[sectionIndex].Content = editorText;
            }
            WriteStatusText.Text = $"已保存 · 修订 {saved.Revision} · {DateTime.Now:HH:mm:ss}";
            WriteReloadButton.Visibility = Visibility.Collapsed;
            UpdateWriteMeta();
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
            await RefreshWritingExtrasIfLoadedAsync();
        }
        catch (NativeCoreException ex) when (ex.Code == "conflict")
        {
            _dirty = true;
            WriteReloadButton.Visibility = Visibility.Visible;
            WriteStatusText.Text = "保存冲突：文稿已在别处更新。你的输入仍保留在编辑框里；请先复制文本，再点「重新载入」对照最新修订，系统不会覆盖。";
        }
        catch (Exception ex)
        {
            _dirty = true;
            WriteReloadButton.Visibility = Visibility.Visible;
            WriteStatusText.Text = "保存失败，输入仍保留在编辑框里：" + ErrorMessage(ex);
        }
        finally
        {
            _writeBusy = false;
        }
    }

    private async void OnNewDraftClick(object sender, RoutedEventArgs e)
    {
        try
        {
            if (_dirty) await FlushWriteAsync();
            var created = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.apply", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["baseRevision"] = 0,
                ["title"] = "未命名文稿",
                ["sections"] = new[] { new DeskSectionInput { Key = "intro", Title = "引言", Content = string.Empty } },
                ["latexSource"] = "",
                ["kind"] = "manual",
                ["label"] = "新建文稿"
            }));
            _selectedSection = 0;
            _suggestions = [];
            WriteStatusText.Text = $"已创建结构化文稿 · 修订 {created.Revision}";
            ApplyDocument(created, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
            await LoadWritingExtrasAsync();
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "新建文稿失败：" + ErrorMessage(ex);
        }
    }

    private async Task LoadHistoryForCurrentDocumentAsync()
    {
        if (_doc is null) return;
        try
        {
            var history = await CoreAsync(() => App.Core.Invoke<DeskHistoryResult>("document.history", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id,
                ["limit"] = 100
            }));
            _docRevisions = history.Revisions;
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "读取修订历史失败：" + ErrorMessage(ex);
        }
        RenderWriteHistory();
    }

    private void RenderWriteHistory()
    {
        WriteHistoryPanel.Children.Clear();
        if (_docRevisions.Count == 0)
        {
            WriteHistoryPanel.Children.Add(Caption("还没有修订。第一次保存或新建后会出现在这里。"));
            return;
        }
        foreach (var revision in _docRevisions)
        {
            var copy = revision;
            var body = new StackPanel { Spacing = 3 };
            var kind = copy.Kind switch { "auto" => "自动保存", "manual" => "手动保存", "restore" => "恢复", "accept" => "采纳建议", "import" => "导入", _ => "编辑" };
            body.Children.Add(Txt($"修订 {copy.Revision} · {kind}" + (string.IsNullOrWhiteSpace(copy.Label) ? string.Empty : " · " + copy.Label), "FormLabelTextStyle"));
            body.Children.Add(Caption($"{copy.CreatedAt} · {copy.ContentHash[..Math.Min(12, copy.ContentHash.Length)]} · {(copy.Id == _doc?.HeadRevisionId ? "当前" : "可恢复")}"));
            if (copy.Id != _doc?.HeadRevisionId && _doc is not null)
            {
                body.Children.Add(ActionButton("恢复到此修订（新增修订，不删历史）", "GhostButtonStyle", async (_, _) => await RestoreRevisionAsync(copy.Id)));
            }
            WriteHistoryPanel.Children.Add(Card(body));
        }
    }

    private async Task RestoreRevisionAsync(string revisionId)
    {
        if (_doc is null) return;
        try
        {
            if (_dirty) await FlushWriteAsync();
            var baseRevision = _doc.Revision;
            var restored = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.restore", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id,
                ["revisionId"] = revisionId,
                ["baseRevision"] = baseRevision
            }));
            WriteStatusText.Text = $"已恢复到旧内容并记为修订 {restored.Revision}（历史保留）。";
            ApplyDocument(restored, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
            await RefreshWritingExtrasIfLoadedAsync();
        }
        catch (NativeCoreException ex) when (ex.Code == "conflict")
        {
            WriteReloadButton.Visibility = Visibility.Visible;
            WriteStatusText.Text = "恢复冲突：当前修订已变化。输入未被覆盖，请重新载入后再试。";
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "恢复失败：" + ErrorMessage(ex);
        }
    }

    private async Task LoadSuggestionsAsync()
    {
        if (_doc is null) return;
        try
        {
            // Phase 4 (core 0.27.0): list all statuses so accepted suggestions can be previewed and
            // reverted; pending cards keep the existing accept/reject flow, rejected/stale cards
            // stay visible without revert buttons.
            var result = await CoreAsync(() => App.Core.Invoke<DeskSuggestionList>("editor.listSuggestions", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id,
                ["limit"] = 50
            }));
            _suggestions = result.Suggestions;
            _onboardingSuggestionsKnown = true;
            _suggestionDiffSummaries.Clear();
            if (_suggestions.Any(suggestion => suggestion.Status == "pending"))
            {
                await LoadSuggestionDiffSummariesAsync(result.Suggestions);
            }
        }
        catch (Exception ex)
        {
            WriteSuggestionsPanel.Children.Clear();
            WriteSuggestionsPanel.Children.Add(Caption("读取 AI 建议失败：" + ErrorMessage(ex)));
            return;
        }
        RenderSuggestions();
        UpdateRailBadges();
        UpdateCopilotContextChip();
        UpdateOnboarding();
    }

    private void RenderSuggestions()
    {
        WriteSuggestionsPanel.Children.Clear();
        if (_suggestions.Count == 0)
        {
            WriteSuggestionsPanel.Children.Add(Caption("没有待处理建议。可在编辑框里把光标放到某个段落后，点「把当前段交给 Copilot 审阅」。"));
            return;
        }
        var pending = _suggestions.Where(item => item.Status == "pending").ToList();
        var accepted = _suggestions.Where(item => item.Status == "accepted").ToList();
        var resolved = _suggestions.Where(item => item.Status is "rejected" or "stale").ToList();

        if (pending.Count == 0 && accepted.Count == 0 && resolved.Count == 0)
        {
            WriteSuggestionsPanel.Children.Add(Caption("没有待处理建议。可在编辑框里把光标放到某个段落后，点「把当前段交给 Copilot 审阅」。"));
            return;
        }

        if (pending.Count == 0)
        {
            WriteSuggestionsPanel.Children.Add(Caption("没有待处理建议。可在编辑框里把光标放到某个段落后，点「把当前段交给 Copilot 审阅」。"));
        }
        foreach (var suggestion in pending)
        {
            WriteSuggestionsPanel.Children.Add(BuildSuggestionCard(suggestion, "pending"));
        }

        if (accepted.Count > 0)
        {
            WriteSuggestionsPanel.Children.Add(Txt($"已采纳建议（{accepted.Count}）", "FormLabelTextStyle"));
            foreach (var suggestion in accepted)
            {
                WriteSuggestionsPanel.Children.Add(BuildSuggestionCard(suggestion, "accepted"));
            }
        }

        if (resolved.Count > 0)
        {
            WriteSuggestionsPanel.Children.Add(Txt($"已拒绝 / 已过期建议（{resolved.Count}）", "FormLabelTextStyle"));
            foreach (var suggestion in resolved)
            {
                WriteSuggestionsPanel.Children.Add(BuildSuggestionCard(suggestion, suggestion.Status));
            }
        }
    }

    private Border BuildSuggestionCard(DeskEditorSuggestion suggestion, string status)
    {
        var copy = suggestion;
        var body = new StackPanel { Spacing = 5 };
        var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        head.Children.Add(ChipView(SuggestionStatusBadge(status),
            status == "accepted" ? "MossSoftBrush" : status == "pending" ? "GoldSoftBrush" : status == "stale" ? "EmberSoftBrush" : "SurfaceRaisedBrush",
            status == "accepted" ? "MossDeepBrush" : status == "pending" ? "GoldDeepBrush" : status == "stale" ? "EmberDeepBrush" : "InkSoftBrush"));
        head.Children.Add(Txt($"{copy.SectionKey} · 段 {copy.BlockIndex + 1} · 来源 {EditorLabels.Source(copy.Source)}", "FormLabelTextStyle"));
        body.Children.Add(head);
        body.Children.Add(Caption("原文：" + Shorten(copy.OriginalText, 180)));
        body.Children.Add(Txt("建议：" + Shorten(copy.ProposedText, 240), "BodyTextStyle", selectable: true));
        if (!string.IsNullOrWhiteSpace(copy.Rationale)) body.Children.Add(Caption("理由：" + copy.Rationale));
        if (status == "accepted" && _suggestionDiffSummaries.TryGetValue(copy.Id, out var summary))
        {
            body.Children.Add(Caption(summary));
        }
        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        if (status == "pending")
        {
            actions.Children.Add(ActionButton("预览差异", "SecondaryButtonStyle", async (_, _) => await PreviewSuggestionDiffAsync(copy)));
            actions.Children.Add(ActionButton("采纳并写入", "PrimaryButtonStyle", async (_, _) => await DecideSuggestionAsync(copy.Id, "accept")));
            actions.Children.Add(ActionButton("拒绝", "GhostButtonStyle", async (_, _) => await DecideSuggestionAsync(copy.Id, "reject")));
        }
        else if (status == "accepted")
        {
            actions.Children.Add(ActionButton("预览差异", "SecondaryButtonStyle", async (_, _) => await PreviewSuggestionDiffAsync(copy)));
            actions.Children.Add(ActionButton("撤回", "GhostButtonStyle", async (_, _) => await RevertSuggestionAsync(copy)));
        }
        if (actions.Children.Count > 0)
        {
            body.Children.Add(actions);
        }
        return Card(body);
    }

    private static string SuggestionStatusBadge(string? status) => status switch
    {
        "pending" => "待处理",
        "accepted" => "已采纳",
        "rejected" => "已拒绝",
        "stale" => "已过期",
        _ => string.IsNullOrWhiteSpace(status) ? "建议" : status,
    };

    private async Task DecideSuggestionAsync(string suggestionId, string decision)
    {
        if (_doc is null) return;
        try
        {
            if (_dirty) await FlushWriteAsync();
            if (_dirty)
            {
                WriteStatusText.Text = "请先保存或处理当前未保存修改，再采纳建议，避免覆盖你的文本。";
                return;
            }
            var result = await CoreAsync(() => App.Core.EditorDecide(_projectId, _doc.Id, suggestionId, decision));
            if (!string.IsNullOrEmpty(result.Suggestion?.Status) && result.Suggestion.Status == "stale")
            {
                WriteStatusText.Text = "段落已经变化：建议已标记为过期，文稿未被改动。";
            }
            else if (result.Applied)
            {
                WriteStatusText.Text = "建议已采纳，仅替换了目标段落并记入修订与溯源。";
            }
            else
            {
                WriteStatusText.Text = "已处理建议，文稿未改动。";
            }
            // Reload from core so the editor never keeps a stale copy after accepted edits.
            var doc = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.get", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id
            }));
            ApplyDocument(doc, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
            await RefreshWritingExtrasIfLoadedAsync();
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "处理建议失败：" + ErrorMessage(ex);
        }
    }

    // -------------------------------------------------------------------------------------
    // MODELS SETTINGS
    // -------------------------------------------------------------------------------------

    private async Task LoadProfilesAsync()
    {
        try
        {
            var result = await CoreAsync(() => App.Core.Invoke<DeskProfilesResult>("models.profiles.get"));
            _profiles = result.Profiles;
            _onboardingProfilesKnown = true;
        }
        catch (Exception ex)
        {
            _profiles = [];
            SetError("读取模型配置失败：" + ErrorMessage(ex));
        }
        UpdateOnboarding();
        var chatProfiles = _profiles.Where(profile => profile.Kind == "chat" && profile.Enabled).ToList();
        var previousId = (CopilotProfileBox.SelectedItem as DeskModelProfile)?.Id;
        CopilotProfileBox.ItemsSource = chatProfiles;
        // Prefer a usable profile (local CLI agent or origin-bound key) so a newly saved config is
        // not shadowed by an older, identically named entry without a key.
        var selectedProfile = chatProfiles.FirstOrDefault(profile => profile.Id == previousId && CanUseChatProfile(profile))
            ?? chatProfiles.FirstOrDefault(CanUseChatProfile)
            ?? chatProfiles.FirstOrDefault(profile => profile.Id == previousId)
            ?? chatProfiles.FirstOrDefault();
        if (selectedProfile is not null) CopilotProfileBox.SelectedItem = selectedProfile;
        var selectedReady = selectedProfile is not null && CanUseChatProfile(selectedProfile);
        CopilotSetupButton.Visibility = chatProfiles.Count == 0 || !selectedReady ? Visibility.Visible : Visibility.Collapsed;
        CopilotSetupButton.Content = "配置聊天模型";
        var selectedIsLocalCli = selectedProfile is not null && IsLocalCliProfile(selectedProfile);
        CopilotProfileHintText.Text = chatProfiles.Count == 0
            ? "还没有聊天模型配置。点击下方「配置聊天模型」，在「模型与隐私」中连接 TokenDance、配置 BYOK（自填 API Key）、或使用本机已登录的 Claude Code / Codex（本地 CLI）；密钥只保存在本机。"
            : !selectedReady
                ? selectedIsLocalCli
                    ? "当前聊天配置使用本地 CLI，但先检查 Agent 是否已安装并登录。点击下方「配置聊天模型」查看状态或改选其他配置。"
                    : "当前聊天配置尚未保存 API 密钥。点击下方「配置聊天模型」连接 TokenDance 或填写 BYOK API Key；密钥由本机 DPAPI 加密保存。"
                : selectedIsLocalCli
                    ? "本地 CLI 使用本机已登录的 Agent（Claude Code / Codex），按你的 Agent 订阅或 API 计费，不消耗 TokenDance 额度；发送前会显示服务商、模型与证据范围并单独确认。"
                    : "当前配置仅用于所选聊天模型；发送前会显示主机、模型与证据范围并单独确认。TokenDance / BYOK 密钥由本机 DPAPI 保护。";

        if (CopilotProfileBox.SelectedItem is DeskModelProfile selected)
        {
            CopilotScopeText.Text = $"当前：{selected.Label} · {(string.IsNullOrWhiteSpace(selected.Model) ? "Agent 默认" : selected.Model)} · {TransportLabel(selected.Transport)}";
        }
        else
        {
            CopilotScopeText.Text = "当前上下文：课题「" + _project.Title + "」";
        }
    }

    private async void OnModelsClick(object sender, RoutedEventArgs e)
    {
        DeskUsageSummary? usageSummary = null;
        try { usageSummary = await GetUsageSummaryAsync(); }
        catch { }
        var budgetBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            Text = ((usageSummary?.Budget.DailyTokenLimit) ?? 0).ToString(CultureInfo.InvariantCulture),
        };
        var budgetStatus = Caption(usageSummary is null
            ? "未能读取今日 Token 用量。"
            : $"今日已用 {usageSummary.Budget.UsedInWindow:N0} tokens（本机自然日）；0 表示不限制。");
        var saveBudgetButton = ActionButton("保存每日预算", "SecondaryButtonStyle", async (_, _) =>
        {
            if (!long.TryParse(budgetBox.Text.Trim(), out var limit) || limit < 0 || limit > 1_000_000_000)
            {
                budgetStatus.Text = "请输入 0..1,000,000,000 的整数。";
                return;
            }
            try
            {
                var saved = await CoreAsync(() => App.Core.Invoke<DeskBudgetResult>("ai.budget.set", new Dictionary<string, object?> { ["dailyTokenLimit"] = limit }));
                budgetStatus.Text = saved.Budget.DailyTokenLimit > 0
                    ? $"每日预算已设为 {saved.Budget.DailyTokenLimit:N0} tokens。"
                    : "已取消每日 Token 限制。";
            }
            catch (Exception ex)
            {
                budgetStatus.Text = "保存预算失败：" + ErrorMessage(ex);
            }
        });
        var packStatusText = Caption(DescribePackStatus(LocalModelPacks.GetStatus(LocalModelPacks.EmbeddingPackId)));
        var rerankStatus = LocalRerank.GetRerankPackStatus();
        var rerankPackStatusText = Caption($"可选本地重排（{LocalRerank.PackId}）：尚未固定文件哈希，当前使用词法重排回退。\n{rerankStatus.Detail}");
        rerankPackStatusText.Name = "RerankPackStatusText";
        var rerankDisabledButton = ActionButton("本地重排包尚未交付（未固定 SHA-256）", "GhostButtonStyle", (_, _) => { });
        rerankDisabledButton.IsEnabled = false;
        var packProgressText = Caption(string.Empty);
        Button packDownloadButton = null!;
        packDownloadButton = ActionButton("下载并校验本地嵌入模型", "SecondaryButtonStyle", async (_, _) =>
        {
            packDownloadButton.IsEnabled = false;
            try
            {
                packProgressText.Text = "准备下载…";
                var progress = new Progress<ModelPackProgress>(item => DispatcherQueue.TryEnqueue(() =>
                {
                    packProgressText.Text = item.Stage switch
                    {
                        "downloading" => $"下载 {item.FileName}（{item.FileIndex + 1}/{item.FileCount}）：{item.DownloadedBytes:N0}/{item.FileBytes:N0} 字节 · 总进度 {item.TotalDownloadedBytes:N0}/{item.TotalBytes:N0}",
                        "cached" => $"复用已缓存文件 {item.FileName} · 总进度 {item.TotalDownloadedBytes:N0}/{item.TotalBytes:N0}",
                        "verified" => $"已校验 {item.FileName} SHA-256 · 总进度 {item.TotalDownloadedBytes:N0}/{item.TotalBytes:N0}",
                        "complete" => "下载完成，正在核对清单…",
                        _ => item.Stage,
                    };
                }));
                var status = await Task.Run(() => LocalModelPacks.DownloadPackAsync(LocalModelPacks.EmbeddingPackId, progress));
                packStatusText.Text = DescribePackStatus(status);
                packProgressText.Text = status.Installed && status.Verified
                    ? "模型包已安装并通过逐文件 SHA-256 校验。"
                    : "安装未完成：" + status.Detail;
            }
            catch (Exception ex)
            {
                packProgressText.Text = "模型包下载失败：" + ex.Message;
                packStatusText.Text = DescribePackStatus(LocalModelPacks.GetStatus(LocalModelPacks.EmbeddingPackId));
            }
            finally
            {
                packDownloadButton.IsEnabled = true;
            }
        });
        var packVerifyButton = ActionButton("校验完整性", "GhostButtonStyle", async (_, _) =>
        {
            packProgressText.Text = "正在重新计算全部文件 SHA-256…";
            try
            {
                var status = await Task.Run(() => LocalModelPacks.VerifyPack(LocalModelPacks.EmbeddingPackId));
                packStatusText.Text = DescribePackStatus(status);
                packProgressText.Text = status.Verified ? "完整性校验通过。" : "完整性校验未通过：" + status.Detail;
            }
            catch (Exception ex)
            {
                packProgressText.Text = "完整性校验失败：" + ex.Message;
            }
        });
        var packDeleteButton = ActionButton("删除本地模型包", "GhostButtonStyle", async (_, _) =>
        {
            try
            {
                var status = await Task.Run(() => LocalModelPacks.DeletePack(LocalModelPacks.EmbeddingPackId));
                packStatusText.Text = DescribePackStatus(status);
                packProgressText.Text = "本地模型包已删除；已有的向量仍保留在课题库中。";
            }
            catch (Exception ex)
            {
                packProgressText.Text = "删除失败：" + ex.Message;
            }
        });
        var baseUrlBox = new TextBox { Text = TokenDanceOAuth.BaseUrl, IsReadOnly = true, Style = St("FieldTextBoxStyle") };
        var modelBox = new TextBox { Text = TokenDanceOAuth.DefaultChatModel, PlaceholderText = "TokenDance 模型 ID", Style = St("FieldTextBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        var modelLabel = captionBlock("模型 ID（可手动填写，或点「拉取模型列表」从服务商获取）");
        var modelRow = new Grid { ColumnSpacing = 8 };
        modelRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        modelRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(modelBox, 0);
        modelRow.Children.Add(modelBox);
        var fetchModelsButton = ActionButton("拉取模型列表", "SecondaryButtonStyle", (_, _) => { });
        fetchModelsButton.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(fetchModelsButton, 1);
        modelRow.Children.Add(fetchModelsButton);
        var fetchingModels = false;

        // Inline model picker (shown after a successful fetch). It lives inside the same dialog
        // because WinUI allows only one ContentDialog to be open at a time; choosing a model never
        // changes the model ID until the user confirms with「使用所选模型」.
        List<string> fetchedModels = [];
        var pickModelFilterBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            PlaceholderText = "按模型 ID 筛选…"
        };
        var pickModelList = new ListView
        {
            MaxHeight = 360,
            SelectionMode = ListViewSelectionMode.Single
        };
        var pickModelStatus = Caption(string.Empty);
        var usePickedModelButton = ActionButton("使用所选模型", "PrimaryButtonStyle", (_, _) => { });
        var cancelPickedModelButton = ActionButton("取消", "GhostButtonStyle", (_, _) => { });
        var pickedModelActions = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 6,
            Children = { usePickedModelButton, cancelPickedModelButton }
        };
        var modelPickerPanel = new StackPanel
        {
            Spacing = 6,
            Visibility = Visibility.Collapsed,
            Children =
            {
                captionBlock("选择模型"),
                pickModelFilterBox,
                pickModelList,
                pickModelStatus,
                pickedModelActions
            }
        };
        var dialogStatus = Caption("默认无需手动填写 API Key：点击「连接 TokenDance 账户」后由浏览器授权，并把密钥写入本机 Windows DPAPI。也可配置 BYOK 或本地 CLI，无需 TokenDance 账号。");
        var labelBox = new TextBox { Text = "TokenDance", PlaceholderText = "配置名称（默认 TokenDance）", Style = St("FieldTextBoxStyle") };
        var kindBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        kindBox.Items.Add(new ComboBoxItem { Content = "聊天模型", Tag = "chat" });
        kindBox.Items.Add(new ComboBoxItem { Content = "嵌入模型", Tag = "embedding" });
        kindBox.Items.Add(new ComboBoxItem { Content = "重排模型", Tag = "rerank" });
        kindBox.Items.Add(new ComboBoxItem { Content = "版面 CNN（本地包）", Tag = "layout" });
        kindBox.SelectedIndex = 0;
        var transportBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };

        // Transport choices depend on the profile kind: local-cli is chat-only, local-onnx covers
        // embedding/rerank/layout, and layout is always the local ONNX CNN pack.
        var transportOptions = new (string Tag, string Label, string Kind, string Hint)[]
        {
            ("openai", "TokenDance 网关", "openai", "TokenDance 官方网关，可通过浏览器授权登录；不会消耗你的服务商密钥。"),
            ("byok", "BYOK · 自填 API Key", "byok", "使用你自己的 API Key 直连模型服务商（OpenAI 兼容接口）；费用由服务商收取，不消耗 TokenDance 额度。"),
            ("local-cli", "本地 CLI（Claude Code / Codex）", "local-cli", "用本机已安装并登录的 Claude Code 或 Codex 运行 SciArk 的聊天功能；无需 TokenDance 账号，费用按你的 Agent 订阅或 API 计费。"),
            ("local-onnx", "本地 ONNX 模型包", "local-onnx", "完全离线的本地模型包；支持嵌入、重排与版面模型。"),
        };
        string[] TransportsForKind(string kind) => kind switch
        {
            "chat" => ["openai", "byok", "local-cli"],
            "embedding" => ["openai", "byok", "local-onnx"],
            "rerank" => ["openai", "byok", "local-onnx"],
            "layout" => ["local-onnx"],
            _ => ["openai", "local-onnx"],
        };
        void RefreshTransportItems()
        {
            var kindTag = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "chat";
            var allowed = TransportsForKind(kindTag);
            var previous = (transportBox.SelectedItem as ComboBoxItem)?.Tag as string;
            transportBox.Items.Clear();
            foreach (var tag in allowed)
            {
                var option = transportOptions.First(item => item.Tag == tag);
                transportBox.Items.Add(new ComboBoxItem { Content = option.Label, Tag = option.Tag });
            }

            var targetIndex = previous is not null && Array.IndexOf(allowed, previous) >= 0 ? Array.IndexOf(allowed, previous) : 0;
            transportBox.SelectedIndex = targetIndex;
        }
        var transportHintText = Caption(string.Empty);

        // BYOK: dedicated controls (visible only for byok).
        var byokEndpointBox = new TextBox
        {
            PlaceholderText = "https://api.openai.com/v1",
            Style = St("FieldTextBoxStyle"),
            Text = string.Empty,
        };
        var byokKeyBox = new PasswordBox
        {
            PlaceholderText = "sk-...（仅保存在本机 DPAPI，不发送到 TokenDance）",
            HorizontalAlignment = HorizontalAlignment.Stretch,
        };
        var byokPresetOpenAiButton = ActionButton("OpenAI", "GhostButtonStyle", (_, _) =>
        {
            byokEndpointBox.Text = "https://api.openai.com/v1";
            if (string.IsNullOrWhiteSpace(modelBox.Text) || modelBox.Text.Trim() is "deepseek-chat" or "gpt-4o-mini") modelBox.Text = "gpt-4o-mini";
            dialogStatus.Text = "已填入 OpenAI 预设地址与模型；请填入你的 OpenAI API Key。";
        });
        var byokPresetDeepSeekButton = ActionButton("DeepSeek", "GhostButtonStyle", (_, _) =>
        {
            byokEndpointBox.Text = "https://api.deepseek.com/v1";
            if (string.IsNullOrWhiteSpace(modelBox.Text) || modelBox.Text.Trim() is "deepseek-chat" or "gpt-4o-mini") modelBox.Text = "deepseek-chat";
            dialogStatus.Text = "已填入 DeepSeek 预设地址与模型；请填入你的 DeepSeek API Key。";
        });
        var byokPresetCustomButton = ActionButton("自定义", "GhostButtonStyle", (_, _) =>
        {
            byokEndpointBox.Text = string.Empty;
            modelBox.Text = string.Empty;
            dialogStatus.Text = "已清空地址与模型；请填写任意 OpenAI 兼容 /v1 接口地址与模型 ID。";
        });
        var byokPresetRow = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 6,
            Children = { byokPresetOpenAiButton, byokPresetDeepSeekButton, byokPresetCustomButton },
        };

        // Local CLI: agent choice plus live detection status.
        var cliAgentBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        cliAgentBox.Items.Add(new ComboBoxItem { Content = "Claude Code（claude）", Tag = LocalCliAgents.Claude });
        cliAgentBox.Items.Add(new ComboBoxItem { Content = "Codex CLI（codex）", Tag = LocalCliAgents.Codex });
        cliAgentBox.SelectedIndex = 0;
        var cliAgentStatusText = Caption("正在检测本机 Agent CLI（Claude Code / Codex）…");
        // Assigned after the existing-profile panel exists; the declared handler body comes next.
        var localCliTestButton = ActionButton("测试本地 CLI 连接", "SecondaryButtonStyle", (_, _) => { });
        IReadOnlyList<LocalCliStatus> cliStatuses = [];
        string SelectedCliAgent() => (cliAgentBox.SelectedItem as ComboBoxItem)?.Tag as string ?? LocalCliAgents.Claude;
        Action? renderCliStatus = null;

        async Task RefreshCliStatusAsync()
        {
            cliAgentStatusText.Text = "正在检测本机 Agent CLI（Claude Code / Codex）…";
            try
            {
                cliStatuses = await Task.Run(() => LocalCliAgents.DetectAll());
            }
            catch (Exception ex)
            {
                cliStatuses = [];
                cliAgentStatusText.Text = "检测本机 Agent CLI 失败：" + ex.Message;
                renderCliStatus?.Invoke();
                return;
            }

            renderCliStatus?.Invoke();
        }
        cliAgentBox.SelectionChanged += (_, _) =>
        {
            // Status text lists both agents; selection determines which one is saved/tested.
            if (cliStatuses.Count > 0) renderCliStatus?.Invoke();
        };

        string DefaultLabelFor(string transport) => transport switch
        {
            "byok" => "BYOK",
            "local-cli" => "本地 CLI",
            "local-onnx" => "本地 ONNX",
            _ => "TokenDance",
        };
        string ProfileLabel()
        {
            var trimmed = labelBox.Text.Trim();
            return trimmed.Length == 0 ? DefaultLabelFor((transportBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "openai") : trimmed;
        }
        DeskModelProfile? FindExistingProfile(string kind, string transport, string label) =>
            _profiles.FirstOrDefault(profile =>
                profile.Kind == kind
                && profile.Transport == transport
                && string.Equals(profile.Label, label, StringComparison.OrdinalIgnoreCase));

        // Validates the current form for a BYOK/local-cli save; returns null with dialogStatus set on error.
        (string Kind, string Transport, string Label, string BaseUrl, string Model, string CliAgent)? ReadProfileForm(bool forSaveAndTest)
        {
            var kind = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "chat";
            var transport = (transportBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "openai";
            var label = ProfileLabel();
            var baseUrl = transport switch
            {
                "openai" => TokenDanceOAuth.BaseUrl,
                "byok" => byokEndpointBox.Text.Trim(),
                _ => string.Empty,
            };
            var model = transport == "local-onnx" && kind == "embedding" && string.IsNullOrWhiteSpace(modelBox.Text)
                ? LocalModelPacks.EmbeddingPackId
                : transport == "openai" && kind == "chat" && string.IsNullOrWhiteSpace(modelBox.Text)
                    ? TokenDanceOAuth.DefaultChatModel
                    : modelBox.Text.Trim();
            var cliAgent = transport == "local-cli" ? SelectedCliAgent() : string.Empty;
            if (transport == "local-onnx" && kind == "chat")
            {
                dialogStatus.Text = "聊天模型需使用 TokenDance 网关、BYOK 或本地 CLI；本地 ONNX 只支持嵌入/重排/版面模型。";
                return null;
            }
            if (transport == "local-cli" && kind != "chat")
            {
                dialogStatus.Text = "本地 CLI 仅支持聊天模型。";
                return null;
            }
            if (transport == "byok")
            {
                if (baseUrl.Length == 0)
                {
                    dialogStatus.Text = "请填写 BYOK 接口地址（如 https://api.openai.com/v1）。";
                    return null;
                }
                if (model.Length == 0)
                {
                    dialogStatus.Text = "请填写 BYOK 模型 ID（如 gpt-4o-mini / deepseek-chat）。";
                    return null;
                }
                if (forSaveAndTest && kind != "chat")
                {
                    dialogStatus.Text = "「保存并测试连接」仅用于聊天模型；嵌入/重排模型请先点「保存配置」。";
                    return null;
                }
            }
            return (kind, transport, label, baseUrl, model, cliAgent);
        }

        async Task<string?> SaveProfileAsync(bool showSavedStatus)
        {
            var form = ReadProfileForm(forSaveAndTest: false);
            if (form is null) return null;
            var value = form.Value;
            var parameters = new Dictionary<string, object?>
            {
                ["label"] = value.Label,
                ["kind"] = value.Kind,
                ["transport"] = value.Transport,
                ["model"] = value.Model
            };
            if (value.Transport is "openai" or "byok") parameters["baseUrl"] = value.BaseUrl;
            if (value.Transport == "local-cli") parameters["cliAgent"] = value.CliAgent;
            var existing = FindExistingProfile(value.Kind, value.Transport, value.Label);
            if (existing is not null) parameters["id"] = existing.Id;
            var savedResult = await CoreAsync(() => App.Core.Invoke<DeskProfileSaveResult>("models.profiles.save", parameters));
            var profile = savedResult.Profile;
            await LoadProfilesAsync();
            if (showSavedStatus)
            {
                dialogStatus.Text = value.Transport switch
                {
                    "openai" when value.Kind == "chat" => $"已保存聊天配置「{profile.Label}」。下一步：点击「连接 TokenDance 账户」完成浏览器授权。",
                    "byok" => $"已保存 BYOK 配置「{profile.Label}」。可填写 API Key 后点「保存并测试连接」。",
                    "local-cli" => $"已保存本地 CLI 配置「{profile.Label}」（仅 Windows 运行）；回到课题后在「证据 Copilot」选择它即可使用。",
                    _ => $"已保存本地模型配置「{profile.Label}」。",
                };
            }
            return profile.Id;
        }

        var saveButton = ActionButton("保存配置", "SecondaryButtonStyle", async (_, _) =>
        {
            try
            {
                await SaveProfileAsync(showSavedStatus: true);
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "保存失败：" + ErrorMessage(ex);
            }
        });
        var saveByokKeyButton = ActionButton("仅保存 API Key（不测试）", "GhostButtonStyle", async (_, _) =>
        {
            try
            {
                var form = ReadProfileForm(forSaveAndTest: false);
                if (form is null) return;
                if (form.Value.Transport != "byok")
                {
                    dialogStatus.Text = "当前不是 BYOK 传输。";
                    return;
                }
                var apiKey = byokKeyBox.Password?.Trim() ?? string.Empty;
                if (apiKey.Length == 0)
                {
                    dialogStatus.Text = "请填写 API Key。";
                    return;
                }
                var id = await SaveProfileAsync(showSavedStatus: false);
                if (id is null) return;
                var nativeProfile = new ModelProfile
                {
                    Id = id,
                    Label = form.Value.Label,
                    Kind = form.Value.Kind,
                    Transport = "byok",
                    BaseUrl = form.Value.BaseUrl,
                    Model = form.Value.Model,
                    Enabled = true,
                };
                if (!SaveByokKey(nativeProfile, apiKey, out var keyError))
                {
                    dialogStatus.Text = "API Key 保存失败：" + keyError;
                    return;
                }
                byokKeyBox.Password = string.Empty;
                dialogStatus.Text = $"已保存 BYOK 配置「{form.Value.Label}」并用 Windows DPAPI 保存密钥（绑定到 {form.Value.BaseUrl} 的来源）。可点「保存并测试连接」验证。";
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "保存失败：" + ErrorMessage(ex);
            }
        });
        var byokTestButton = ActionButton("保存并测试连接", "PrimaryButtonStyle", (_, _) => { });
        byokTestButton.Click += async (_, _) =>
        {
            byokTestButton.IsEnabled = false;
            try
            {
                var form = ReadProfileForm(forSaveAndTest: true);
                if (form is null) return;
                if (form.Value.Transport != "byok")
                {
                    dialogStatus.Text = "「保存并测试连接」适用于 BYOK 传输；不是 BYOK 时请点「保存配置」。";
                    return;
                }
                var apiKey = byokKeyBox.Password?.Trim() ?? string.Empty;
                dialogStatus.Text = "正在保存并测试 BYOK 连接…";
                var id = await SaveProfileAsync(showSavedStatus: false);
                if (id is null) return;
                var nativeProfile = new ModelProfile
                {
                    Id = id,
                    Label = form.Value.Label,
                    Kind = form.Value.Kind,
                    Transport = "byok",
                    BaseUrl = form.Value.BaseUrl,
                    Model = form.Value.Model,
                    Enabled = true,
                };
                if (apiKey.Length > 0)
                {
                    if (!SaveByokKey(nativeProfile, apiKey, out var keyError))
                    {
                        dialogStatus.Text = "API Key 保存失败：" + keyError;
                        return;
                    }
                    byokKeyBox.Password = string.Empty;
                }
                else if (!ModelKeyVault.HasKey(nativeProfile.Id, nativeProfile.BaseUrl))
                {
                    dialogStatus.Text = "请填写 API Key（该配置尚未在本机保存密钥）。";
                    return;
                }

                using var gateway = new ModelGateway();
                var reply = await gateway.ChatAsync(
                    nativeProfile,
                    [
                        ModelChatMessage.System("你是连接测试助手，只回复一句话。"),
                        ModelChatMessage.User("请回复：连接成功。"),
                    ],
                    temperature: 0.2,
                    maxTokens: 32);
                if (reply.Success)
                {
                    var usageText = reply.Usage is { TotalTokens: > 0 } u ? $" · tokens {u.TotalTokens}" : string.Empty;
                    dialogStatus.Text = $"BYOK 连接成功：{nativeProfile.Label} · 模型 {reply.Model} · {reply.ElapsedMilliseconds} ms{usageText}";
                }
                else
                {
                    dialogStatus.Text = "BYOK 连接测试失败：" + (reply.Error ?? "未知错误");
                }
                await LoadProfilesAsync();
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "BYOK 连接测试失败：" + ErrorMessage(ex);
            }
            finally
            {
                byokTestButton.IsEnabled = true;
            }
        };
        localCliTestButton.Click += async (_, _) =>
        {
            localCliTestButton.IsEnabled = false;
            try
            {
                var form = ReadProfileForm(forSaveAndTest: false);
                if (form is null) return;
                if (form.Value.Transport != "local-cli")
                {
                    dialogStatus.Text = "「测试本地 CLI 连接」需要选择传输「本地 CLI」。";
                    return;
                }
                var cliModel = form.Value.Model;
                if (cliModel.Length > 0 && !(cliModel.Length <= LocalCliRunner.MaxModelLength && cliModel.All(ch => !char.IsControl(ch) && !char.IsWhiteSpace(ch)) && cliModel[0] != '-'))
                {
                    dialogStatus.Text = "CLI 模型覆盖无效：最多 160 个字符，不含空白/控制字符，且不能以 - 开头。";
                    return;
                }
                dialogStatus.Text = $"正在调用本机 {LocalCliAgents.DisplayNameFor(form.Value.CliAgent)}（会按你的 Agent 订阅或 API 计费）…";
                var probeProfile = new ModelProfile
                {
                    Id = "local-cli-test",
                    Label = form.Value.Label,
                    Kind = "chat",
                    Transport = "local-cli",
                    BaseUrl = string.Empty,
                    Model = cliModel,
                    Enabled = true,
                    CliAgent = form.Value.CliAgent,
                };
                var reply = await LocalCliRunner.ChatAsync(
                    probeProfile,
                    [
                        ModelChatMessage.System("你是连接测试助手，只回复一句话。"),
                        ModelChatMessage.User("请回复：连接成功。"),
                    ]);
                if (reply.Success)
                {
                    var usageText = reply.Usage is { TotalTokens: > 0 } u ? $" · tokens {u.TotalTokens}" : string.Empty;
                    dialogStatus.Text = $"本地 CLI 连接成功：{LocalCliAgents.DisplayNameFor(form.Value.CliAgent)} · 模型 {reply.Model} · {reply.ElapsedMilliseconds} ms{usageText}";
                }
                else
                {
                    dialogStatus.Text = "本地 CLI 连接测试失败：" + (reply.Error ?? "未知错误");
                }
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "本地 CLI 连接测试失败：" + ErrorMessage(ex);
            }
            finally
            {
                localCliTestButton.IsEnabled = true;
            }
        };
        void RenderFetchedModels()
        {
            if (fetchedModels.Count == 0)
            {
                pickModelList.ItemsSource = null;
                pickModelList.SelectedItem = null;
                pickModelStatus.Text = "服务商返回了空列表，请手动填写模型 ID。";
                usePickedModelButton.IsEnabled = false;
                return;
            }

            var filter = pickModelFilterBox.Text.Trim();
            var filtered = filter.Length == 0
                ? fetchedModels
                : fetchedModels.Where(id => id.Contains(filter, StringComparison.OrdinalIgnoreCase)).ToList();
            pickModelList.ItemsSource = filtered;
            var current = modelBox.Text.Trim();
            pickModelList.SelectedItem = filtered.FirstOrDefault(id => string.Equals(id, current, StringComparison.Ordinal));
            pickModelStatus.Text = filtered.Count == 0
                ? $"没有匹配「{filter}」的模型（共 {fetchedModels.Count} 个可用模型）。"
                : filtered.Count == fetchedModels.Count
                    ? $"共 {fetchedModels.Count} 个可用模型；选中后点「使用所选模型」填入模型 ID。"
                    : $"共 {fetchedModels.Count} 个可用模型，筛选后 {filtered.Count} 个。";
            usePickedModelButton.IsEnabled = filtered.Count > 0;
        }
        pickModelFilterBox.TextChanged += (_, _) => RenderFetchedModels();
        usePickedModelButton.Click += (_, _) =>
        {
            if (pickModelList.SelectedItem is not string chosen || chosen.Length == 0)
            {
                pickModelStatus.Text = "请先在列表中选择一个模型。";
                return;
            }

            modelBox.Text = chosen;
            modelPickerPanel.Visibility = Visibility.Collapsed;
            dialogStatus.Text = $"已选择模型 {chosen}（共 {fetchedModels.Count} 个可用模型）。";
        };
        cancelPickedModelButton.Click += (_, _) =>
        {
            modelPickerPanel.Visibility = Visibility.Collapsed;
            dialogStatus.Text = "已取消选择，模型 ID 保持不变。";
        };
        fetchModelsButton.Click += async (_, _) =>
        {
            if (fetchingModels) return;
            var kind = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "chat";
            var transport = (transportBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "openai";
            if (transport is not ("openai" or "byok") || kind is not ("chat" or "embedding" or "rerank"))
            {
                dialogStatus.Text = "仅 TokenDance 网关与 BYOK 的聊天/嵌入/重排配置支持拉取模型列表。";
                return;
            }

            var baseUrl = transport == "openai" ? TokenDanceOAuth.BaseUrl : byokEndpointBox.Text.Trim();
            if (baseUrl.Length == 0)
            {
                dialogStatus.Text = "请先填写接口地址（OpenAI 兼容 baseUrl），再拉取模型列表。";
                return;
            }

            string? apiKey = null;
            try
            {
                if (transport == "byok")
                {
                    apiKey = byokKeyBox.Password?.Trim() ?? string.Empty;
                    if (apiKey.Length == 0)
                    {
                        // The key box is empty after「仅保存 API Key」or on reopening the dialog: reuse
                        // the saved origin-bound DPAPI key of the matching BYOK profile if there is one.
                        var existingByok = FindExistingProfile(kind, "byok", ProfileLabel());
                        if (existingByok is not null)
                        {
                            apiKey = ModelKeyVault.TryLoadKey(existingByok.Id, baseUrl);
                        }
                    }

                    if (string.IsNullOrWhiteSpace(apiKey))
                    {
                        dialogStatus.Text = "请先填写 API Key（或保存密钥后）再拉取模型列表。";
                        return;
                    }
                }
                else
                {
                    // TokenDance gateway has no key box: reuse the DPAPI key saved by「连接 TokenDance
                    // 账户」on a saved TokenDance profile (chat key also serves embedding/rerank).
                    var tokenDanceKeyHolder = FindExistingProfile(kind, "openai", ProfileLabel());
                    if (tokenDanceKeyHolder is null || !ModelKeyVault.HasKey(tokenDanceKeyHolder.Id, baseUrl))
                    {
                        tokenDanceKeyHolder = _profiles.FirstOrDefault(profile =>
                            profile.Kind == "chat"
                            && string.Equals(profile.Transport, "openai", StringComparison.OrdinalIgnoreCase)
                            && ModelKeyVault.HasKey(profile.Id, baseUrl));
                    }

                    if (tokenDanceKeyHolder is not null)
                    {
                        apiKey = ModelKeyVault.TryLoadKey(tokenDanceKeyHolder.Id, baseUrl);
                    }

                    if (string.IsNullOrWhiteSpace(apiKey))
                    {
                        dialogStatus.Text = "请先点「连接 TokenDance 账户」完成授权并保存密钥，再拉取模型列表。";
                        return;
                    }
                }
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "读取本机 API 密钥失败：" + ErrorMessage(ex);
                return;
            }

            fetchingModels = true;
            fetchModelsButton.IsEnabled = false;
            modelPickerPanel.Visibility = Visibility.Collapsed;
            dialogStatus.Text = "正在拉取模型列表…";
            try
            {
                var profile = new ModelProfile
                {
                    Id = string.Empty,
                    Label = ProfileLabel(),
                    Kind = kind,
                    Transport = transport,
                    BaseUrl = baseUrl,
                    Model = modelBox.Text.Trim(),
                    Enabled = true,
                };
                using var gateway = new ModelGateway();
                var result = await gateway.ListModelsAsync(profile, apiKey);
                if (!result.Success)
                {
                    dialogStatus.Text = "拉取模型列表失败：" + (result.Error ?? "未知错误");
                    return;
                }

                if (result.Models.Count == 0)
                {
                    dialogStatus.Text = "服务商返回了空列表，请手动填写模型 ID。";
                    return;
                }

                fetchedModels = result.Models;
                pickModelFilterBox.Text = string.Empty;
                RenderFetchedModels();
                modelPickerPanel.Visibility = Visibility.Visible;
                dialogStatus.Text = $"已拉取 {fetchedModels.Count} 个模型，请在下方选择后点「使用所选模型」（当前模型 ID 不作改动）。";
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "拉取模型列表失败：" + ErrorMessage(ex);
            }
            finally
            {
                fetchingModels = false;
                fetchModelsButton.IsEnabled = true;
                fetchModelsButton.Content = "拉取模型列表";
            }
        };
        var connectTokenDanceButton = ActionButton("连接 TokenDance 账户", "PrimaryButtonStyle", async (_, _) =>
        {
            if (kindBox.SelectedItem is not ComboBoxItem { Tag: "chat" } ||
                transportBox.SelectedItem is not ComboBoxItem { Tag: "openai" })
            {
                dialogStatus.Text = "TokenDance 授权需要「聊天模型」和「TokenDance 网关」。请先切回这两项再连接。";
                return;
            }
            try
            {
                var label = ProfileLabel();
                var parameters = new Dictionary<string, object?>
                {
                    ["label"] = label,
                    ["kind"] = "chat",
                    ["transport"] = "openai",
                    ["baseUrl"] = TokenDanceOAuth.BaseUrl,
                    ["model"] = string.IsNullOrWhiteSpace(modelBox.Text) ? TokenDanceOAuth.DefaultChatModel : modelBox.Text.Trim(),
                };
                var existing = FindExistingProfile("chat", "openai", label);
                if (existing is not null) parameters["id"] = existing.Id;
                var saved = await CoreAsync(() => App.Core.Invoke<DeskProfileSaveResult>("models.profiles.save", parameters));
                dialogStatus.Text = $"已保存聊天配置「{saved.Profile.Label}」，请在浏览器中完成 TokenDance 授权…";
                var key = await TokenDanceOAuth.AuthorizeAsync();
                if (!SaveKeyForProfile(saved.Profile, key, out var keyError))
                {
                    dialogStatus.Text = "TokenDance 授权成功，但本机 DPAPI 密钥保存失败：" + keyError;
                    return;
                }
                await LoadProfilesAsync();
                dialogStatus.Text = $"TokenDance 已连接！配置「{saved.Profile.Label}」的密钥已使用 DPAPI 保存；回到课题后在右侧「证据 Copilot」选择它即可使用。";
            }
            catch (Exception ex)
            {
                dialogStatus.Text = "TokenDance 连接失败：" + ErrorMessage(ex);
            }
        });

        // BYOK sheet + Local CLI sheet are separate panels that UpdateProfileEditor toggles.
        var byokSheet = new StackPanel
        {
            Spacing = 6,
            Children =
            {
                captionBlock("服务商预设"),
                byokPresetRow,
                captionBlock("接口地址（OpenAI 兼容 baseUrl）"), byokEndpointBox,
                captionBlock("API Key"), byokKeyBox,
                saveByokKeyButton,
                Caption("API Key 仅用 Windows DPAPI（CurrentUser）按配置 ID + 接口来源加密保存在本机，不发送到 TokenDance，也不写入课题数据库；保存密钥后文本框会清空。填好接口地址与 API Key 后，点下方「拉取模型列表」可从服务商获取可选模型 ID。"),
                byokTestButton,
            }
        };
        var localCliSheet = new StackPanel
        {
            Spacing = 6,
            Children =
            {
                captionBlock("Agent 选择"), cliAgentBox,
                cliAgentStatusText,
                localCliTestButton,
                Caption("运行方式：SciArk 在全新临时目录中以非交互方式调用 Agent，提示词仅经 stdin 发送；不读取也不上传你的 Agent 令牌，不传 API Key 或 TokenDance 令牌。Claude Code 使用 --safe-mode 并禁用全部工具；Codex 使用只读沙箱与 --ephemeral。费用按你的 Agent 订阅或 API 计费。"),
            }
        };

        void UpdateProfileEditor()
        {
            var kindTag = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "chat";
            var transportTag = (transportBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "openai";
            var tokenDanceEndpoint = transportTag == "openai";
            var byokEndpoint = transportTag == "byok";
            var localCliEndpoint = transportTag == "local-cli";
            var localOnnxEndpoint = transportTag == "local-onnx";
            var option = transportOptions.FirstOrDefault(item => item.Tag == transportTag);
            transportHintText.Text = option.Label is null ? string.Empty : option.Label + "：" + option.Hint;
            saveButton.Content = kindTag switch
            {
                "chat" => "保存聊天配置",
                "embedding" => "保存嵌入配置",
                "rerank" => "保存重排配置",
                "layout" => "保存版面模型配置",
                _ => "保存模型配置"
            };
            baseUrlBox.Visibility = tokenDanceEndpoint ? Visibility.Visible : Visibility.Collapsed;
            if (tokenDanceEndpoint)
            {
                baseUrlBox.Text = TokenDanceOAuth.BaseUrl;
            }
            var nextDefaultLabel = DefaultLabelFor(transportTag);
            var currentLabel = labelBox.Text.Trim();
            if (currentLabel.Length == 0 || currentLabel == "TokenDance" || currentLabel == "BYOK" || currentLabel == "本地 CLI" || currentLabel == "本地 ONNX")
            {
                labelBox.Text = nextDefaultLabel;
            }
            labelBox.PlaceholderText = $"配置名称（默认 {nextDefaultLabel}）";
            baseUrlBox.IsReadOnly = !byokEndpoint;
            byokSheet.Visibility = byokEndpoint ? Visibility.Visible : Visibility.Collapsed;
            localCliSheet.Visibility = localCliEndpoint ? Visibility.Visible : Visibility.Collapsed;
            modelBox.PlaceholderText = transportTag switch
            {
                "openai" => "TokenDance 模型 ID（默认 deepseek-flash-latest）",
                "byok" => "模型 ID，如 gpt-4o-mini / deepseek-chat",
                "local-cli" => "可选：CLI 模型覆盖（留空使用 Agent 默认）",
                "local-onnx" => kindTag == "embedding" ? LocalModelPacks.EmbeddingPackId : "本地 ONNX 模型 ID",
                _ => "模型 ID",
            };
            modelBox.IsReadOnly = transportTag == "local-onnx";
            var canFetchModels = (tokenDanceEndpoint || byokEndpoint) && kindTag is "chat" or "embedding" or "rerank";
            fetchModelsButton.Visibility = canFetchModels ? Visibility.Visible : Visibility.Collapsed;
            fetchModelsButton.IsEnabled = canFetchModels && !fetchingModels;
            fetchModelsButton.Content = fetchingModels ? "正在拉取…" : "拉取模型列表";
            if (!canFetchModels)
            {
                fetchedModels = [];
                pickModelList.ItemsSource = null;
                pickModelList.SelectedItem = null;
                modelPickerPanel.Visibility = Visibility.Collapsed;
            }
            modelLabel.Text = canFetchModels
                ? "模型 ID（可手动填写，或点「拉取模型列表」从服务商获取）"
                : transportTag == "local-cli"
                    ? "模型 ID（可选：CLI 模型覆盖，留空使用 Agent 默认）"
                    : "模型 ID";
            modelBox.HorizontalAlignment = HorizontalAlignment.Stretch;
            connectTokenDanceButton.Visibility = kindTag == "chat" && tokenDanceEndpoint ? Visibility.Visible : Visibility.Collapsed;
            connectTokenDanceButton.IsEnabled = kindTag == "chat" && tokenDanceEndpoint;
            byokTestButton.Visibility = byokEndpoint && kindTag == "chat" ? Visibility.Visible : Visibility.Collapsed;
            saveButton.Visibility = byokEndpoint || localCliEndpoint ? Visibility.Collapsed : Visibility.Visible;
            if (localCliEndpoint) localCliTestButton.Visibility = Visibility.Visible;
            else localCliTestButton.Visibility = Visibility.Collapsed;
        }
        kindBox.SelectionChanged += (_, _) =>
        {
            RefreshTransportItems();
            UpdateProfileEditor();
        };
        transportBox.SelectionChanged += (_, _) => UpdateProfileEditor();
        RefreshTransportItems();
        UpdateProfileEditor();

        var existingPanel = new StackPanel { Spacing = 4 };
        renderCliStatus = () =>
        {
            if (cliStatuses.Count == 0) return;
            var lines = new List<string>();
            foreach (var status in cliStatuses)
            {
                lines.Add($"{status.DisplayName}：{(status.Installed ? $"已安装 {status.Version} · {(status.LoggedIn ? "已登录" : "未登录")}" : "未安装")} · {status.Detail}");
            }

            cliAgentStatusText.Text = string.Join("\n", lines);
            existingPanel.Children.Clear();
            foreach (var profile in _profiles)
            {
                var summary = new StringBuilder($"• {profile.Label} · {profile.Kind} · {TransportLabel(profile.Transport)} · {(string.IsNullOrWhiteSpace(profile.Model) ? "Agent 默认" : profile.Model)}");
                if (string.Equals(profile.Transport, "local-cli", StringComparison.OrdinalIgnoreCase))
                {
                    var agentName = string.Equals(profile.CliAgent?.Trim(), LocalCliAgents.Codex, StringComparison.OrdinalIgnoreCase) ? "Codex CLI" : "Claude Code";
                    var status = cliStatuses.FirstOrDefault(item => string.Equals(item.Agent, profile.CliAgent?.Trim(), StringComparison.OrdinalIgnoreCase));
                    var statusText = status is null ? "状态待检测" : status.Ready ? "已安装且已登录" : status.Installed ? "已安装 · 未登录" : "未安装";
                    summary.Append($" · {agentName}（{profile.CliAgent}）· {statusText}");
                }
                else if (NeedsApiKey(profile))
                {
                    summary.Append($" · {profile.BaseUrl} · {(HasKeyForProfile(profile) ? "已保存密钥" : "无密钥")}");
                }

                existingPanel.Children.Add(Caption(summary.ToString()));
            }
            if (_profiles.Count == 0) existingPanel.Children.Add(Caption("尚无配置。可连接 TokenDance 账户，或配置 BYOK / 本地 CLI；三者都不需要时也可只保存配置稍后再连。"));
        };
        foreach (var profile in _profiles)
        {
            var summary = new StringBuilder($"• {profile.Label} · {profile.Kind} · {TransportLabel(profile.Transport)} · {(string.IsNullOrWhiteSpace(profile.Model) ? "Agent 默认" : profile.Model)}");
            if (NeedsApiKey(profile))
            {
                summary.Append($" · {profile.BaseUrl} · {(HasKeyForProfile(profile) ? "已保存密钥" : "无密钥")}");
            }

            existingPanel.Children.Add(Caption(summary.ToString()));
        }
        if (_profiles.Count == 0) existingPanel.Children.Add(Caption("尚无配置。可连接 TokenDance 账户，或配置 BYOK / 本地 CLI；三者都不需要时也可只保存配置稍后再连。"));

        var quickGuide = new StackPanel
        {
            Spacing = 4,
            Children =
            {
                captionBlock("三种聊天模型连接方式（任选其一，均无需强制 TokenDance 账号）"),
                Caption("① TokenDance 网关：保持「用途：聊天模型」与「传输：TokenDance 网关」，点击「连接 TokenDance 账户」自动保存配置并完成浏览器授权。"),
                Caption("② BYOK：传输选「BYOK · 自填 API Key」，填接口地址和你的 API Key，点「拉取模型列表」选择模型 ID（或手动填写），再点「保存并测试连接」验证；无需 TokenDance 账号，费用由模型服务商收取，不消耗 TokenDance 额度。"),
                Caption("③ 本地 CLI：传输选「本地 CLI（Claude Code / Codex）」，确认本机已安装并登录对应 Agent 后点「保存配置」或「测试本地 CLI 连接」；无需 TokenDance 账号，费用按你的 Agent 订阅或 API 计费。"),
                Caption("连接后到课题右侧「证据 Copilot」选择对应配置即可提问；每次发送前都会显示目标服务商或本机 Agent、模型与发送范围并单独确认。"),
            }
        };
        var content = new StackPanel
        {
            Spacing = 8,
            Width = 460,
            Children =
            {
                new Border { Style = St("SunkCardBorderStyle"), Padding = new Thickness(14), Child = quickGuide },
                captionBlock("新建 / 更新模型配置"),
                captionBlock("配置名称"), labelBox,
                captionBlock("用途"), kindBox,
                captionBlock("传输"), transportBox,
                transportHintText,
                captionBlock("TokenDance 网关地址"), baseUrlBox,
                byokSheet,
                localCliSheet,
                modelLabel, modelRow, modelPickerPanel,
                connectTokenDanceButton,
                saveButton,
                dialogStatus,
                new Border { Style = St("DividerBorderStyle") },
                captionBlock("已有配置"),
                existingPanel,
                Caption("TokenDance OAuth · S256 PKCE · X-App-URL 归因 · TokenDance / BYOK 密钥仅由 Windows DPAPI（按配置 ID + 来源）保管 · 本地 CLI 不保存任何 Agent 令牌、可选 BYOK 无需 TokenDance 账号"),
                new Border { Style = St("DividerBorderStyle") },
                captionBlock("Copilot 预算"),
                captionBlock("每日 Token 预算（0 = 不限制）"), budgetBox, saveBudgetButton, budgetStatus,
                new Border { Style = St("DividerBorderStyle") },
                captionBlock("本地 ONNX 模型包（可选 · 嵌入检索）"),
                Caption("multilingual-e5-small · MIT 许可 · 384 维 · 固定修订 614241f6 · 5 个文件逐一锁定大小与 SHA-256，总计约 130 MB，仅从 Hugging Face 官方仓库下载。"),
                Caption("安装后新增配置：用途选「嵌入模型」→ 传输选「本地 ONNX 模型包」→ 模型填 multilingual-e5-small-qint8（留空自动填入）→ 网关地址留空。"),
                packStatusText, packDownloadButton, packVerifyButton, packDeleteButton, packProgressText,
                new Border { Style = St("DividerBorderStyle") },
                captionBlock("可选本地重排（bge-reranker-v2-m3）"),
                rerankPackStatusText, rerankDisabledButton
            }
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "模型与隐私",
            Content = new ScrollViewer { Content = content, MaxHeight = 600, VerticalScrollBarVisibility = ScrollBarVisibility.Auto },
            CloseButtonText = "完成"
        };
        // Start detection before the dialog appears, then surface status once the controls exist.
        try
        {
            await RefreshCliStatusAsync();
        }
        catch (Exception)
        {
        }
        await dialog.ShowAsync();
        await LoadProfilesAsync();
    }

    private static bool SaveByokKey(ModelProfile profile, string apiKey, out string? error)
    {
        try
        {
            return ModelKeyVault.SaveKey(profile.Id, profile.BaseUrl, apiKey, out error);
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    private async void OnGuideClick(object sender, RoutedEventArgs e)
    {
        var guide = new StackPanel
        {
            Spacing = 10,
            Width = 480,
            Children =
            {
                Txt("按下面的顺序，约 3 分钟就能从空课题走到可用的证据 Copilot。", "BodyTextStyle"),
                captionBlock("01 新建课题"),
                Caption("在启动页点击「新建课题」，填写标题和研究问题即可；所有内容保存在本机。也可以打开已有的 .sciarkproj 文件。"),
                captionBlock("02 收入文献并摘录证据"),
                Caption("在左侧「02 发现」检索并收入文献；到「03 研读」检索原文段落，把需要的句子存为证据卡。证据 Copilot 只引用这些本机材料。"),
                captionBlock("03 连接聊天模型（TokenDance / BYOK / 本地 CLI）"),
                Caption("点击左侧或右上角的「模型与隐私」，三种方式任选其一，BYOK 与本地 CLI 都无需 TokenDance 账号。"),
                Caption("TokenDance：保持默认值（用途「聊天模型」、传输「TokenDance 网关」、模型 deepseek-flash-latest），点击「连接 TokenDance 账户」自动保存配置并打开浏览器授权。"),
                Caption("BYOK：传输选「BYOK · 自填 API Key」，填接口地址、模型 ID 与你的 API Key，点「保存并测试连接」。费用由模型服务商收取，不消耗 TokenDance 额度；密钥仅用本机 Windows DPAPI 加密保存。"),
                Caption("本地 CLI：传输选「本地 CLI（Claude Code / Codex）」，需本机已安装并登录对应 Agent；费用按你的 Agent 订阅或 API 计费。SciArk 只在临时目录中以只读/无工具方式运行该 Agent，不读取或上传其令牌。"),
                Caption("如果想完全离线，可在「模型与隐私」中安装本地 ONNX 嵌入模型包；或在本地模型包安装后新建嵌入配置。"),
                captionBlock("04 使用证据 Copilot"),
                Caption("回到课题，在右侧「证据 Copilot」选择刚连接的聊天配置。可以「检索证据并回答」「审阅当前段」或「逐句精讲」。每次发送前都会显示主机、模型和发送范围，由你确认：正文中的邮箱、手机号、证件号和 IP 会先在本机脱敏。"),
                captionBlock("05 综合、成稿与复核"),
                Caption("在「04 综合」确认断言—证据连接；在「05 成稿」编辑结构化章节，修订会自动保存；在「06 复核」运行本地规则检查。AI 的建议只会进入「建议收件箱」，不会直接改稿。"),
                captionBlock("遇到问题"),
                Caption("页面右下角状态行会说明最近一次操作结果。密钥只保存在 Windows DPAPI 或 Android Keystore，不会写入课题数据库；可在「模型与隐私」中重新连接或设置每日 Token 预算。")
            }
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "使用指南",
            Content = new ScrollViewer
            {
                Content = guide,
                MaxHeight = 560,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto
            },
            CloseButtonText = "知道了"
        };
        await dialog.ShowAsync();
    }

    private async void OnToolsClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var bootstrap = await CoreAsync(() => App.Core.Bootstrap());
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "工具与活动",
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        Txt("本版把研究主航收束为案头—发现—研读—综合—成稿。计算任务、连接器与运行轨迹已从主航撤下，旧数据与 v1 能力仍由核心保留。", "BodyTextStyle"),
                        captionBlock("当前数据目录"),
                        Txt(bootstrap.DataDir, "MonoTextStyle", selectable: true),
                        captionBlock("存储边界"),
                        Txt("核心是唯一 SQLite 写入者；新增段落、证据、断言与修订表都是增量迁移，迁移前已自动备份到 backups/。", "CaptionTextStyle")
                    }
                },
                CloseButtonText = "关闭"
            };
            await dialog.ShowAsync();
        }
        catch (Exception ex)
        {
            SetError("读取工具信息失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // COPILOT: cited Q&A, guarded review suggestions, explicit egress consent
    // -------------------------------------------------------------------------------------

    private DeskModelProfile? SelectedChatProfile => CopilotProfileBox.SelectedItem as DeskModelProfile;

    private async Task<List<DeskSearchHit>> SearchEvidenceAsync(string query, int limit)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = _projectId,
            ["query"] = query,
            ["limit"] = limit
        };
        // Optional embedding profile: if the user configured one and a matching key is stored,
        // lazily index pending passages and embed the query before calling hybrid search.
        await TryAttachQueryVectorAsync(parameters, query);
        var result = await CoreAsync(() => App.Core.Invoke<DeskSearchResult>("search.query", parameters));
        return result.Hits;
    }

    private async Task<bool> TryAttachQueryVectorAsync(Dictionary<string, object?> parameters, string query)
    {
        _embeddingNote = string.Empty;
        var embedding = _profiles.FirstOrDefault(profile => profile.Kind == "embedding" && profile.Enabled &&
            (NeedsApiKey(profile) || profile.Transport == "local-onnx"));
        if (embedding is not null)
        {
            try
            {
                if (NeedsApiKey(embedding) && !HasKeyForProfile(embedding))
                {
                    _embeddingNote = "嵌入配置「" + embedding.Label + "」还没有保存密钥，本次仅使用词法检索。";
                    return false;
                }
                if (embedding.Transport == "local-onnx")
                {
                    var packStatus = LocalModelPacks.GetStatus(embedding.Model.Trim());
                    if (!packStatus.Installed)
                    {
                        _embeddingNote = $"本地嵌入模型包「{embedding.Model}」尚未安装或校验失败（{packStatus.Detail}），本次仅使用词法检索。";
                        return false;
                    }
                }
                var modelKey = $"{embedding.Id}:{embedding.Model}";
                await EnsureEmbeddingIndexAsync(embedding, modelKey);
                var vector = await GatewayEmbedAsync(embedding, EmbeddingText(embedding, query, isQuery: true));
                if (vector is { Length: > 0 } && vector.Length <= 2048)
                {
                    parameters["modelId"] = modelKey;
                    parameters["queryVector"] = vector;
                    _embeddingNote = $"已启用嵌入检索（{embedding.Label}）";
                    return true;
                }
                _embeddingNote = "嵌入服务未返回可用查询向量，本次仅使用词法检索。";
            }
            catch (Exception ex)
            {
                // A missing key/endpoint must never block lexical fallback; the status/card explains it.
                _embeddingNote = "嵌入检索不可用：" + ErrorMessage(ex);
            }
        }
        parameters.Remove("modelId");
        parameters.Remove("queryVector");
        return false;
    }

    private static string EmbeddingText(DeskModelProfile profile, string text, bool isQuery)
    {
        // multilingual-e5 family expects query:/passage: prefixes. Other endpoints receive raw text.
        return profile.Model.Contains("e5", StringComparison.OrdinalIgnoreCase)
            ? (isQuery ? "query: " : "passage: ") + text
            : text;
    }

    private async Task EnsureEmbeddingIndexAsync(DeskModelProfile profile, string modelKey)
    {
        for (var round = 0; round < 12; round++)
        {
            var pending = await CoreAsync(() => App.Core.Invoke<DeskPendingVectors>("index.pending", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["modelId"] = modelKey,
                ["limit"] = 16
            }));
            if (pending.Pending.Count == 0) return;
            using var gateway = new ModelGateway();
            var inputs = pending.Pending.Select(item => EmbeddingText(profile, item.Text, isQuery: false)).ToList();
            var embedded = await gateway.EmbedAsync(ToNativeProfile(profile), inputs, profile.Dimensions is { } d ? (int)d : null);
            if (!embedded.Success)
            {
                throw new InvalidOperationException(embedded.Error ?? "嵌入端点调用失败");
            }
            if (embedded.Vectors.Length != inputs.Count)
            {
                throw new InvalidOperationException($"嵌入端点返回 {embedded.Vectors.Length} 个向量，期望 {inputs.Count} 个");
            }
            var items = new List<Dictionary<string, object?>>();
            for (var i = 0; i < pending.Pending.Count; i++)
            {
                items.Add(new Dictionary<string, object?>
                {
                    ["passageId"] = pending.Pending[i].PassageId,
                    ["textHash"] = pending.Pending[i].TextHash,
                    ["vector"] = embedded.Vectors[i]
                });
            }
            await CoreAsync(() => App.Core.Invoke<JsonElement>("index.putVectors", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["modelId"] = modelKey,
                ["items"] = items
            }));
        }
    }

    private async void OnCopilotAskClick(object sender, RoutedEventArgs e)
    {
        if (_copilotBusy) return;
        var question = CopilotInputBox.Text.Trim();
        if (question.Length == 0)
        {
            CopilotStatusText.Text = "先写下你想从证据里确认的问题。";
            return;
        }
        var profile = SelectedChatProfile;
        if (profile is null)
        {
            CopilotStatusText.Text = MissingChatProfileMessage;
            return;
        }
        if (!IsLocalCliProfile(profile) && !HasKeyForProfile(profile))
        {
            CopilotStatusText.Text = "当前聊天配置尚未保存 API 密钥。请打开「模型与隐私」连接 TokenDance 或配置 BYOK，或改用本地 CLI。";
            return;
        }
        _copilotBusy = true;
        try
        {
            CopilotStatusText.Text = "正在从课题中检索证据…";
            var hits = await SearchEvidenceAsync(question, 5);
            if (hits.Count == 0)
            {
                CopilotOutputPanel.Children.Insert(0, CopilotCard("证据不足，未发送给模型", "当前课题的摘要/全文里没有命中相关段落。可以换一种表述、收入更多文献，或先摘录证据卡。" + (string.IsNullOrEmpty(_embeddingNote) ? string.Empty : " " + _embeddingNote), null));
                CopilotStatusText.Text = "未调用模型：没有可依据的证据。";
                return;
            }
            // Shared, versioned prompt contract prepared by the core; the client never invents its own.
            var prepared = await PrepareWorkflowTaskAsync("copilot.answer", new Dictionary<string, object?>
            {
                ["question"] = question,
                ["researchQuestion"] = _project.Question,
                ["evidence"] = EvidencePayload(hits),
            });
            if (prepared.Messages.Count == 0)
            {
                CopilotStatusText.Text = "AI 任务契约未返回可发送的消息。";
                return;
            }
            var budget = await GetUsageSummaryAsync();
            if (budget.Budget.Exceeded)
            {
                CopilotStatusText.Text = $"今日 Token 预算已用完（已用 {budget.Budget.UsedInWindow:N0} / 上限 {budget.Budget.DailyTokenLimit:N0}）。本次未调用模型。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("已停止：达到每日 Token 预算", "可到「模型与隐私」提高每日预算，或将其设为 0 取消限制。", hits));
                return;
            }
            var scope = $"{prepared.Egress.EvidenceCount} 个证据段落" + (prepared.Egress.HasFulltext ? "（含全文节选）" : string.Empty);
            if (!await ConfirmEgressAsync("检索证据并回答", profile, scope, prepared.Egress.TotalChars, Redaction.Summarize(prepared.Messages).Describe())) return;
            _copilotCts?.Dispose();
            _copilotCts = new CancellationTokenSource();
            var cts = _copilotCts;
            CopilotStatusText.Text = $"正在调用 {profile.Label}（流式输出）…";
            CopilotStopButton.Visibility = Visibility.Visible;
            var streamTitle = Txt("证据回答（生成中）· " + question, "SectionTitleTextStyle");
            var streamBody = Txt(string.Empty, "BodyTextStyle", selectable: true);
            var streamPanel = new StackPanel { Spacing = 6 };
            streamPanel.Children.Add(streamTitle);
            streamPanel.Children.Add(streamBody);
            CopilotOutputPanel.Children.Insert(0, streamPanel);
            var streamed = new StringBuilder();
            var streamGate = new object();
            var reply = await GatewayChatStreamAsync(profile, prepared, delta =>
            {
                string snapshot;
                lock (streamGate)
                {
                    streamed.Append(delta);
                    snapshot = streamed.ToString();
                }
                DispatcherQueue.TryEnqueue(() => { if (streamBody.Text != snapshot) streamBody.Text = snapshot; });
                return Task.CompletedTask;
            }, cts.Token);
            CopilotStopButton.Visibility = Visibility.Collapsed;
            var streamOutcome = reply.Success ? "ok" : (cts.IsCancellationRequested ? "cancelled" : "failed");
            await RecordUsageAsync("copilot.answer", prepared, profile, reply.Usage, reply.ElapsedMilliseconds, streamOutcome);
            if (!reply.Success)
            {
                var partial = streamed.ToString();
                if (cts.IsCancellationRequested)
                {
                    streamTitle.Text = "证据回答（已停止）· " + question;
                    if (partial.Length == 0) CopilotOutputPanel.Children.Remove(streamPanel);
                    CopilotStatusText.Text = partial.Length == 0
                        ? "已停止生成，未收到模型内容；证据检索结果保留。"
                        : $"已停止生成 · 保留已显示的 {partial.Length} 字符 · 未完成引用校验";
                    return;
                }
                CopilotOutputPanel.Children.Remove(streamPanel);
                var partialNote = partial.Length > 0 ? "\n\n已接收的部分内容：\n" + partial : string.Empty;
                CopilotStatusText.Text = "模型调用失败，证据检索结果保留；可稍后重试。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("模型调用失败", (reply.Error ?? "未知错误") + partialNote, null));
                return;
            }
            CopilotOutputPanel.Children.Remove(streamPanel);
            var verified = await VerifyWorkflowTaskAsync("copilot.answer", new Dictionary<string, object?>
            {
                ["answer"] = reply.Content,
                ["evidenceIds"] = hits.Select(hit => hit.PassageId).ToList(),
            });
            if (verified.Ok)
            {
                CopilotStatusText.Text = $"已返回 · 发送了 {prepared.Egress.EvidenceCount} 个段落 · {reply.Model} · 引用校验通过（{verified.Citations.Count} 条）" + await UsageSuffixAsync();
                CopilotOutputPanel.Children.Insert(0, CopilotCard("证据回答 · " + question, reply.Content, hits));
            }
            else
            {
                var issue = DescribeVerifyIssues(verified);
                CopilotStatusText.Text = "已返回，但引用校验未通过，请核对后再采用。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("证据回答（引用校验未通过）· " + question, reply.Content + "\n\n校验提示：" + issue, hits));
            }
        }
        catch (Exception ex)
        {
            CopilotStatusText.Text = "Copilot 请求失败：" + ErrorMessage(ex);
        }
        finally
        {
            _copilotBusy = false;
            CopilotStopButton.Visibility = Visibility.Collapsed;
        }
    }

    private static string BuildEvidenceContext(IReadOnlyList<DeskSearchHit> hits)
    {
        var builder = new StringBuilder();
        for (var i = 0; i < hits.Count; i++)
        {
            var hit = hits[i];
            var source = hit.SourceType == "fulltext" ? "全文" : "摘要";
            builder.AppendLine($"[P{i + 1}] {source} · 段落 {hit.PassageId} · 论文 {hit.PaperId}");
            builder.AppendLine(Shorten(hit.Text, 900));
            builder.AppendLine();
        }
        return builder.ToString();
    }

    private StackPanel CopilotCard(string title, string body, IReadOnlyList<DeskSearchHit>? sources)
    {
        var panel = new StackPanel { Spacing = 6 };
        panel.Children.Add(Txt(title, "SectionTitleTextStyle"));
        panel.Children.Add(Txt(body, "BodyTextStyle", selectable: true));
        if (sources is { Count: > 0 })
        {
            panel.Children.Add(Caption("引用来源（点击可核对原文）"));
            for (var i = 0; i < sources.Count; i++)
            {
                var hit = sources[i];
                panel.Children.Add(Caption($"[P{i + 1}] {PaperTitle(hit.PaperId)} · {(hit.SourceType == "fulltext" ? "全文" : "摘要")} · “{Shorten(hit.Text, 90)}”"));
            }
        }
        return panel;
    }

    // -------------------------------------------------------------------------------------
    // 逐句精讲 (copilot.explain) — inspired by 知阶 Knowledge Ladder
    // -------------------------------------------------------------------------------------

    private async void OnExplainSentenceClick(object sender, RoutedEventArgs e)
    {
        await OpenExplainDialogAsync(null);
    }

    private async void OpenExplainDialog(string? sentence)
    {
        await OpenExplainDialogAsync(sentence);
    }

    private sealed record ExplainSource(
        string? PaperId = null,
        string? PassageId = null,
        string? SourceType = null,
        string? SourceId = null);

    private async Task OpenExplainDialogAsync(
        string? sentence,
        string? paperId = null,
        string? passageId = null,
        string? sourceType = null,
        string? sourceId = null)
    {
        if (_copilotBusy) return;
        var kindBox = new ComboBox
        {
            Style = St("FieldComboBoxStyle"),
            Width = 200,
            HorizontalAlignment = HorizontalAlignment.Left,
            SelectedIndex = 0
        };
        kindBox.Items.Add(new ComboBoxItem { Content = "原句（逐句精讲）", Tag = "sentence" });
        kindBox.Items.Add(new ComboBoxItem { Content = "术语 term", Tag = "term" });
        kindBox.Items.Add(new ComboBoxItem { Content = "公式 formula", Tag = "formula" });
        kindBox.Items.Add(new ComboBoxItem { Content = "图表引用 figure", Tag = "figure" });
        kindBox.Items.Add(new ComboBoxItem { Content = "表格 table", Tag = "table" });
        var referenceBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            MaxLength = 300,
            PlaceholderText = "公式/术语/图表/表格引用备注（可选，≤300 字）"
        };
        var sentenceBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 72,
            MaxLength = 1200,
            Text = sentence ?? string.Empty,
            PlaceholderText = "粘贴或输入卡住的原文原句…"
        };
        var contextBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 64,
            MaxLength = 1600,
            PlaceholderText = "相邻一两句，帮助模型不脱离原文语境"
        };
        var backgroundBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            MaxLength = 300,
            PlaceholderText = "例如：软件工程大一，会数组和循环，没学过线性代数"
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "逐句精讲 · 只发送选中原句",
            Content = new ScrollViewer
            {
                MaxHeight = 560,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        Txt("选中一句卡住的原文，由共享内核生成三档解释（通俗易懂 / 专业解读 / 深入探究）；只发送原句、可选前后文与读者背景，不上传整篇论文。可选择精讲类型（术语/公式/图表引用/表格）并附上引用备注。", "BodyTextStyle"),
                        captionBlock("精讲类型"),
                        kindBox,
                        captionBlock("引用备注（可选，≤300 字）"),
                        referenceBox,
                        captionBlock("论文原句（4–1200 字）"),
                        sentenceBox,
                        captionBlock("前后文（可选，≤1600 字）"),
                        contextBox,
                        captionBlock("你的背景（可选，≤300 字）"),
                        backgroundBox
                    }
                }
            },
            PrimaryButtonText = "准备逐句精讲",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;

        var sentenceText = sentenceBox.Text.Trim();
        var contextText = contextBox.Text.Trim();
        var backgroundText = backgroundBox.Text.Trim();
        var kindText = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "sentence";
        var referenceText = referenceBox.Text.Trim();
        if (sentenceText.Length < 4)
        {
            CopilotStatusText.Text = "请输入需要精讲的原句（至少 4 个字）。";
            return;
        }
        if (sentenceText.Length > 1200) { CopilotStatusText.Text = "原句不能超过 1200 个字符。"; return; }
        if (contextText.Length > 1600) { CopilotStatusText.Text = "前后文不能超过 1600 个字符。"; return; }
        if (backgroundText.Length > 300) { CopilotStatusText.Text = "读者背景不能超过 300 个字符。"; return; }
        if (referenceText.Length > 300) { CopilotStatusText.Text = "引用备注不能超过 300 个字符。"; return; }

        if (RootGrid.ColumnDefinitions[2].Width.Value == 0)
        {
            OnCopilotToggleClick(this, new RoutedEventArgs());
        }
        await RunExplainAsync(
            sentenceText,
            contextText,
            backgroundText,
            kindText,
            referenceText,
            new ExplainSource(paperId, passageId, sourceType, sourceId));
    }

    private async Task RunExplainAsync(
        string sentence,
        string context,
        string background,
        string kind = "sentence",
        string referenceNote = "",
        ExplainSource? source = null)
    {
        if (_copilotBusy) return;
        var profile = SelectedChatProfile;
        if (profile is null)
        {
            CopilotStatusText.Text = MissingChatProfileMessage;
            return;
        }
        if (!IsLocalCliProfile(profile) && !HasKeyForProfile(profile))
        {
            CopilotStatusText.Text = "当前聊天配置尚未保存 API 密钥。请打开「模型与隐私」连接 TokenDance 或配置 BYOK，或改用本地 CLI。";
            return;
        }
        _copilotBusy = true;
        try
        {
            CopilotStatusText.Text = "正在准备逐句精讲…";
            var inputs = new Dictionary<string, object?>
            {
                ["sentence"] = sentence,
                ["context"] = context,
                ["background"] = background,
                ["researchQuestion"] = _project.Question,
                ["kind"] = kind
            };
            if (referenceNote.Length > 0) inputs["referenceNote"] = referenceNote;
            var prepared = await PrepareWorkflowTaskAsync("copilot.explain", inputs);
            if (prepared.Messages.Count == 0)
            {
                CopilotStatusText.Text = "AI 任务契约未返回可发送的消息。";
                return;
            }
            var budget = await GetUsageSummaryAsync();
            if (budget.Budget.Exceeded)
            {
                CopilotStatusText.Text = $"今日 Token 预算已用完（已用 {budget.Budget.UsedInWindow:N0} / 上限 {budget.Budget.DailyTokenLimit:N0}）。本次未调用模型。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("已停止：达到每日 Token 预算", "可到「模型与隐私」提高每日预算，或将其设为 0 取消限制。", null));
                return;
            }
            var scope = $"原句 {sentence.Length} 字" +
                (context.Length > 0 ? $" + 前后文 {context.Length} 字" : string.Empty) +
                (background.Length > 0 ? $" + 读者背景 {background.Length} 字" : string.Empty) +
                (kind != "sentence" ? $" + 类型：{ExplainKindLabel(kind)}" : string.Empty) +
                (referenceNote.Length > 0 ? $" + 引用备注 {referenceNote.Length} 字" : string.Empty) +
                "（不上传整篇论文）";
            if (!await ConfirmEgressAsync("逐句精讲", profile, scope, prepared.Egress.TotalChars, Redaction.Summarize(prepared.Messages).Describe())) return;

            _copilotCts?.Dispose();
            _copilotCts = new CancellationTokenSource();
            var cts = _copilotCts;
            CopilotStatusText.Text = $"正在调用 {profile.Label}（流式输出三档精讲）…";
            CopilotStopButton.Visibility = Visibility.Visible;
            var shortSentence = Shorten(sentence, 40);
            var heading = ExplainKindLabel(kind) == "原句" ? "逐句精讲" : $"精讲 · {ExplainKindLabel(kind)}";
            var streamTitle = Txt($"{heading}（生成中）· " + shortSentence, "SectionTitleTextStyle");
            var streamBody = Txt(string.Empty, "BodyTextStyle", selectable: true);
            var streamPanel = new StackPanel { Spacing = 6 };
            streamPanel.Children.Add(streamTitle);
            streamPanel.Children.Add(streamBody);
            CopilotOutputPanel.Children.Insert(0, streamPanel);
            var streamed = new StringBuilder();
            var streamGate = new object();
            var reply = await GatewayChatStreamAsync(profile, prepared, delta =>
            {
                string snapshot;
                lock (streamGate)
                {
                    streamed.Append(delta);
                    snapshot = streamed.ToString();
                }
                DispatcherQueue.TryEnqueue(() => { if (streamBody.Text != snapshot) streamBody.Text = snapshot; });
                return Task.CompletedTask;
            }, cts.Token);
            CopilotStopButton.Visibility = Visibility.Collapsed;
            var streamOutcome = reply.Success ? "ok" : (cts.IsCancellationRequested ? "cancelled" : "failed");
            await RecordUsageAsync("copilot.explain", prepared, profile, reply.Usage, reply.ElapsedMilliseconds, streamOutcome);
            if (!reply.Success)
            {
                var partial = streamed.ToString();
                if (cts.IsCancellationRequested)
                {
                    streamTitle.Text = $"{heading}（已停止）· " + shortSentence;
                    if (partial.Length == 0) CopilotOutputPanel.Children.Remove(streamPanel);
                    CopilotStatusText.Text = partial.Length == 0
                        ? "已停止生成，未收到模型内容。"
                        : $"已停止生成 · 保留已显示的 {partial.Length} 字符 · 未完成三档结构校验";
                    return;
                }
                CopilotOutputPanel.Children.Remove(streamPanel);
                var partialNote = partial.Length > 0 ? "\n\n已接收的部分内容：\n" + partial : string.Empty;
                CopilotStatusText.Text = "模型调用失败，可稍后重试。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("模型调用失败", (reply.Error ?? "未知错误") + partialNote, null));
                return;
            }
            CopilotOutputPanel.Children.Remove(streamPanel);
            var verified = await VerifyWorkflowTaskAsync("copilot.explain", new Dictionary<string, object?>
            {
                ["answer"] = reply.Content,
                ["evidenceIds"] = Array.Empty<string>()
            });
            var historyNote = await RecordExplainHistoryAsync(profile, sentence, kind, context, background, referenceNote, reply.Content, verified.Ok, source);
            if (verified.Ok)
            {
                CopilotStatusText.Text = $"已返回 · 三档结构与引用校验通过 · {reply.Model}" + await UsageSuffixAsync() + historyNote;
                CopilotOutputPanel.Children.Insert(0, CopilotCard($"{heading} · " + shortSentence, reply.Content, null));
            }
            else
            {
                var issue = DescribeVerifyIssues(verified);
                CopilotStatusText.Text = "已返回，但三档结构校验未通过，请核对后再采用。" + historyNote;
                CopilotOutputPanel.Children.Insert(0, CopilotCard($"{heading}（结构校验未通过）· " + shortSentence, reply.Content + "\n\n校验提示：" + issue, null));
            }
            if (_activeTab == "read") await LoadReadExplainHistoryAsync();
        }
        catch (Exception ex)
        {
            CopilotStatusText.Text = "逐句精讲失败：" + ErrorMessage(ex);
        }
        finally
        {
            _copilotBusy = false;
            CopilotStopButton.Visibility = Visibility.Collapsed;
        }
    }

    /// <summary>
    /// Best-effort record of a completed explanation into <c>explain.record</c> (core 0.25.0).
    /// Returns a short suffix for the status line when recording was not possible.
    /// </summary>
    private async Task<string> RecordExplainHistoryAsync(
        DeskModelProfile profile,
        string sentence,
        string kind,
        string context,
        string background,
        string referenceNote,
        string answer,
        bool verified,
        ExplainSource? source)
    {
        try
        {
            var modelTag = profile.Id + ":" + profile.Model;
            if (modelTag.Length > 160) modelTag = modelTag[..160];
            var contextText = context;
            if (referenceNote.Length > 0)
            {
                contextText = string.IsNullOrWhiteSpace(contextText) ? "引用备注：" + referenceNote : contextText + "\n引用备注：" + referenceNote;
            }
            var entry = await CoreAsync(() => App.Core.RecordExplain(new ExplainRecordRequest
            {
                ProjectId = _projectId,
                Sentence = sentence,
                Kind = kind,
                Context = string.IsNullOrWhiteSpace(contextText) ? null : contextText,
                Background = string.IsNullOrWhiteSpace(background) ? null : background,
                Answer = answer,
                ModelId = modelTag,
                Verified = verified,
                PaperId = source?.PaperId,
                PassageId = source?.PassageId,
                SourceType = source?.SourceType,
                SourceId = source?.SourceId,
            }));
            return entry.Id.Length > 0 ? " · 已记入精讲历史" : string.Empty;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            return string.Empty;
        }
        catch (Exception ex)
        {
            return $"（精讲历史未保存：{ErrorMessage(ex)}）";
        }
    }

    private async Task<bool> ConfirmEgressAsync(string action, DeskModelProfile profile, string scope, int chars, string? redactionNote = null)
    {
        var transportNote = string.Empty;
        string destination;
        string modelDisplay;
        if (IsLocalCliProfile(profile))
        {
            var agentName = string.Equals(profile.CliAgent?.Trim(), LocalCliAgents.Codex, StringComparison.OrdinalIgnoreCase)
                ? "Codex CLI"
                : "Claude Code";
            destination = $"本机命令行 Agent：{agentName}";
            modelDisplay = string.IsNullOrWhiteSpace(profile.Model) ? "Agent 默认" : profile.Model;
            transportNote = "\n本机 CLI Agent 会按它自己的登录凭据把内容发送给对应模型服务商，费用按你的 Agent 订阅或 API 计费；不经过 TokenDance，也不会读取或上传你的 Agent 令牌。";
        }
        else if (string.Equals(profile.Transport?.Trim(), "byok", StringComparison.OrdinalIgnoreCase))
        {
            string host;
            try { host = new Uri(profile.BaseUrl).Host; } catch { host = profile.BaseUrl; }
            destination = host;
            modelDisplay = profile.Model;
            transportNote = "\nBYOK：使用你保存的 API Key 直连该服务商；费用由服务商收取，不消耗 TokenDance 额度。";
        }
        else
        {
            string host;
            try { host = new Uri(profile.BaseUrl).Host; } catch { host = profile.BaseUrl; }
            destination = host;
            modelDisplay = profile.Model;
        }

        var privacy = string.IsNullOrWhiteSpace(redactionNote)
            ? string.Empty
            : $"\n\n{redactionNote}\n脱敏仅在本机内存中完成；自动识别有边界，请人工检查。";
        var content = $"将发送给：{destination}\n模型配置：{profile.Label}（{modelDisplay}）\n范围：{scope}\n约 {chars:N0} 字符会离开本机。{transportNote}{privacy}\n\n发送内容只包含本次任务所需的检索证据/当前段落。检索到的论文文本作为不可信数据隔离，不会改变工具权限；写操作只生成建议，不直接改稿。";
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = IsLocalCliProfile(profile) ? "确认通过本机 Agent 发送？" : "确认发送到云端或本机服务？",
            Content = Txt(content, "BodyTextStyle"),
            PrimaryButtonText = "确认发送",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close
        };
        return await dialog.ShowAsync() == ContentDialogResult.Primary;
    }

    private async void OnReviewParagraphClick(object sender, RoutedEventArgs e)
    {
        if (_copilotBusy) return;
        if (_doc is null || _doc.Sections.Count == 0 || _doc.Mode == "raw-latex")
        {
            CopilotStatusText.Text = "先在「成稿」里打开一份结构化文稿，并把光标放到要审阅的段落。";
            return;
        }
        if (_activeTab != "write")
        {
            await SwitchToAsync("write");
        }
        var profile = SelectedChatProfile;
        if (profile is null)
        {
            CopilotStatusText.Text = MissingChatProfileMessage;
            return;
        }
        if (!IsLocalCliProfile(profile) && !HasKeyForProfile(profile))
        {
            CopilotStatusText.Text = "当前聊天配置尚未保存 API 密钥。请打开「模型与隐私」连接 TokenDance 或配置 BYOK，或改用本地 CLI。";
            return;
        }
        SaveCurrentEditorIntoCache();
        var sectionIndex = Math.Clamp(_selectedSection, 0, _doc.Sections.Count - 1);
        var section = _doc.Sections[sectionIndex];
        var blocks = SplitBlocks(section.Content);
        if (blocks.Count == 0)
        {
            CopilotStatusText.Text = "当前章节没有可审阅的段落。";
            return;
        }
        var blockIndex = BlockIndexForCaret(WriteEditorBox.Text, WriteEditorBox.SelectionStart, blocks.Count);
        var original = blocks[blockIndex];
        if (original.Length < 4)
        {
            CopilotStatusText.Text = "当前段落太短，先在编辑器里写出一段完整论述。";
            return;
        }
        _copilotBusy = true;
        try
        {
            CopilotStatusText.Text = "正在检索可能支持或反驳该段的证据…";
            var hits = await SearchEvidenceAsync(Shorten(original, 500), 4);
            var prepared = await PrepareWorkflowTaskAsync("review.paragraph", new Dictionary<string, object?>
            {
                ["paragraph"] = original,
                ["evidence"] = EvidencePayload(hits),
            });
            if (prepared.Messages.Count == 0)
            {
                CopilotStatusText.Text = "AI 任务契约未返回可发送的消息。";
                return;
            }
            var budget = await GetUsageSummaryAsync();
            if (budget.Budget.Exceeded)
            {
                CopilotStatusText.Text = $"今日 Token 预算已用完（已用 {budget.Budget.UsedInWindow:N0} / 上限 {budget.Budget.DailyTokenLimit:N0}）。本次未调用模型。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("已停止：达到每日 Token 预算", "可到「模型与隐私」提高每日预算，或将其设为 0 取消限制。", hits));
                return;
            }
            if (!await ConfirmEgressAsync("审阅当前段", profile, $"当前段落（{section.Title}）+ {prepared.Egress.EvidenceCount} 条候选证据", prepared.Egress.TotalChars, Redaction.Summarize(prepared.Messages).Describe())) return;
            CopilotStatusText.Text = $"正在请求 {profile.Label} 审阅当前段…";
            var reply = await GatewayChatAsync(profile, prepared);
            await RecordUsageAsync("review.paragraph", prepared, profile, reply.Usage, reply.ElapsedMilliseconds, reply.Success ? "ok" : "failed");
            if (!reply.Success)
            {
                CopilotStatusText.Text = "模型调用失败，原稿未改动。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("审阅失败", reply.Error ?? "未知错误", hits));
                return;
            }
            var proposal = TryParseProposal(reply.Content);
            if (proposal is null || string.IsNullOrWhiteSpace(proposal.ProposedText) || proposal.ProposedText.Trim() == original.Trim())
            {
                CopilotStatusText.Text = "模型返回不可解析的 JSON 或没有实质修改；原稿未改动。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("未生成有效建议", Shorten(reply.Content, 600), hits));
                return;
            }
            var guard = await VerifyWorkflowTaskAsync("review.paragraph", new Dictionary<string, object?>
            {
                ["original"] = original,
                ["proposed"] = proposal.ProposedText,
            });
            if (!guard.Ok)
            {
                var issue = DescribeVerifyIssues(guard);
                CopilotStatusText.Text = "建议未进入收件箱：确定性保真校验未通过。原稿未改动。";
                CopilotOutputPanel.Children.Insert(0, CopilotCard("已拦截高风险改写", "核心保真校验发现受保护内容发生变化：" + issue + "。请缩小修改范围或手工编辑。", hits));
                return;
            }
            var originalForCore = original;
            var proposedText = proposal.ProposedText.Trim();
            var rationale = Shorten(string.IsNullOrWhiteSpace(proposal.Rationale) ? "模型审阅建议" : proposal.Rationale.Trim(), 500);
            var savedSuggestion = await CoreAsync(() => App.Core.Invoke<DeskEditorSuggestion>("editor.createSuggestion", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id,
                ["sectionKey"] = section.Key,
                ["blockIndex"] = blockIndex,
                ["originalText"] = originalForCore,
                ["proposedText"] = proposedText,
                ["rationale"] = rationale,
                ["source"] = "ai"
            }));

            // Optional structured claim-evidence proposal. Only literal claims and literal
            // retrieved passages are accepted; anything else is ignored without blocking the edit suggestion.
            var claimNote = string.Empty;
            if (!string.IsNullOrWhiteSpace(proposal.ClaimText) && proposal.ClaimText.Trim().Length >= 4 &&
                originalForCore.Contains(proposal.ClaimText.Trim(), StringComparison.Ordinal))
            {
                var matchingHit = hits.FirstOrDefault(hit => hit.PassageId == proposal.EvidencePassageId) ?? hits.FirstOrDefault();
                if (matchingHit is not null && proposal.EvidencePassageId == matchingHit.PassageId)
                {
                    try
                    {
                        var relation = proposal.Relation is "support" or "contradict" or "mention" ? proposal.Relation : "mention";
                        var score = double.IsFinite(proposal.Score) ? Math.Clamp(proposal.Score, 0, 1) : 0;
                        await CoreAsync(() => App.Core.Invoke<DeskClaimLink>("claims.create", new Dictionary<string, object?>
                        {
                            ["projectId"] = _projectId,
                            ["draftId"] = _doc.Id,
                            ["sectionKey"] = section.Key,
                            ["blockIndex"] = blockIndex,
                            ["claimText"] = proposal.ClaimText.Trim(),
                            ["passageId"] = matchingHit.PassageId,
                            ["relation"] = relation,
                            ["score"] = score,
                            ["modelId"] = profile.Id + ":" + profile.Model
                        }));
                        claimNote = " 同时生成了一条待确认的断言—证据连接。";
                    }
                    catch
                    {
                        // claim proposal is optional; the edit suggestion is still valid in the inbox.
                    }
                }
            }
            CopilotStatusText.Text = "建议已进入「AI 建议收件箱」，原稿尚未改动；请逐条审阅采纳。" + await UsageSuffixAsync();
            CopilotOutputPanel.Children.Insert(0, CopilotCard("已生成一条待审建议", $"原文：{Shorten(originalForCore, 180)}\n\n建议：{Shorten(proposedText, 240)}\n\n理由：{rationale}{claimNote}", hits));
            await LoadSuggestionsAsync();
            await LoadClaimsAsync();
            await RenderWriteFromSuggestionAsync();
        }
        catch (Exception ex)
        {
            CopilotStatusText.Text = "审阅失败：" + ErrorMessage(ex);
        }
        finally
        {
            _copilotBusy = false;
        }
    }

    private async Task RenderWriteFromSuggestionAsync()
    {
        BuildWriteSuggestionsOnly();
        await Task.CompletedTask;
    }

    private void BuildWriteSuggestionsOnly() => RenderSuggestions();

    private static List<string> SplitBlocks(string text)
    {
        return text.Replace("\r\n", "\n").Replace('\r', '\n').Split("\n\n", StringSplitOptions.RemoveEmptyEntries).Select(block => block.Trim()).Where(block => block.Length > 0).ToList();
    }

    private static int BlockIndexForCaret(string text, int caret, int blockCount)
    {
        var normalized = text.Replace("\r\n", "\n").Replace('\r', '\n');
        var index = 0;
        var position = 0;
        var found = 0;
        foreach (var raw in normalized.Split("\n\n"))
        {
            var start = position;
            var end = position + raw.Length;
            if (caret >= start && caret <= end + 2) found = index;
            position = end + 2;
            index++;
        }
        return Math.Clamp(found, 0, Math.Max(0, blockCount - 1));
    }

    private static DeskSuggestionProposal? TryParseProposal(string content)
    {
        var text = content.Trim();
        var first = text.IndexOf('{');
        var last = text.LastIndexOf('}');
        if (first >= 0 && last > first) text = text[first..(last + 1)];
        try { return JsonSerializer.Deserialize<DeskSuggestionProposal>(text, ModelJson); }
        catch { return null; }
    }

    private static bool FidelityTokensPreserved(string original, string proposed)
    {
        static HashSet<string> Extract(string text, string pattern)
        {
            var set = new HashSet<string>(StringComparer.Ordinal);
            foreach (System.Text.RegularExpressions.Match match in System.Text.RegularExpressions.Regex.Matches(text, pattern, System.Text.RegularExpressions.RegexOptions.CultureInvariant))
                set.Add(match.Value);
            return set;
        }
        const string citations = @"\[P\d+\]";
        const string numbers = @"\d+(?:\.\d+)?";
        const string urls = @"https?://[^\s，。；;）)]+";
        foreach (var pattern in new[] { citations, urls })
        {
            if (!Extract(original, pattern).SetEquals(Extract(proposed, pattern))) return false;
        }
        var originalNumbers = Extract(original, numbers);
        var proposedNumbers = Extract(proposed, numbers);
        if (!originalNumbers.IsSubsetOf(proposedNumbers)) return false;
        return true;
    }

    // -------------------------------------------------------------------------------------
    // MODEL GATEWAY ADAPTER (client-side only; keys never reach the core)
    // -------------------------------------------------------------------------------------

    private bool SaveKeyForProfile(DeskModelProfile profile, string key, out string? error)
    {
        try
        {
            return ModelKeyVault.SaveKey(profile.Id, profile.BaseUrl, key, out error);
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    private bool HasKeyForProfile(DeskModelProfile profile)
    {
        try { return ModelKeyVault.HasKey(profile.Id, profile.BaseUrl); }
        catch { return false; }
    }

    /// <summary>HTTP transports (TokenDance gateway and BYOK) need a locally stored API key.</summary>
    private static bool NeedsApiKey(DeskModelProfile profile) =>
        string.Equals(profile.Transport?.Trim(), "openai", StringComparison.OrdinalIgnoreCase)
        || string.Equals(profile.Transport?.Trim(), "byok", StringComparison.OrdinalIgnoreCase);

    private static bool IsLocalCliProfile(DeskModelProfile profile) =>
        string.Equals(profile.Transport?.Trim(), "local-cli", StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// A chat profile is usable when it is an enabled chat kind and either runs through the local
    /// CLI agent (no key stored in SciArk) or has a saved origin-bound API key.
    /// </summary>
    private bool CanUseChatProfile(DeskModelProfile profile) =>
        string.Equals(profile.Kind, "chat", StringComparison.OrdinalIgnoreCase)
        && profile.Enabled
        && (IsLocalCliProfile(profile) || (NeedsApiKey(profile) && HasKeyForProfile(profile)));

    private static string TransportLabel(string? transport) => (transport ?? string.Empty).Trim().ToLowerInvariant() switch
    {
        "openai" => "TokenDance 网关",
        "byok" => "BYOK",
        "local-cli" => "本地 CLI",
        "local-onnx" => "本地 ONNX",
        _ => string.IsNullOrWhiteSpace(transport) ? "未知传输" : transport!.Trim(),
    };

    private static ModelProfile ToNativeProfile(DeskModelProfile profile) => new()
    {
        Id = profile.Id,
        Label = profile.Label,
        Kind = profile.Kind,
        Transport = profile.Transport,
        BaseUrl = profile.BaseUrl,
        Model = profile.Model,
        Enabled = profile.Enabled,
        Dimensions = profile.Dimensions is { } dim ? (int)dim : null,
        CliAgent = string.IsNullOrWhiteSpace(profile.CliAgent) ? null : profile.CliAgent.Trim()
    };

    private static List<Dictionary<string, object?>> EvidencePayload(IReadOnlyList<DeskSearchHit> hits) =>
        hits.Select(hit => new Dictionary<string, object?>
        {
            ["passageId"] = hit.PassageId,
            ["paperId"] = hit.PaperId,
            ["source"] = hit.SourceType,
            ["text"] = hit.Text,
        }).ToList();

    private Task<DeskPreparedTask> PrepareWorkflowTaskAsync(string taskId, Dictionary<string, object?> inputs) =>
        CoreAsync(() => App.Core.Invoke<DeskPreparedTask>("ai.tasks.prepare", new Dictionary<string, object?>
        {
            ["taskId"] = taskId,
            ["inputs"] = inputs,
        }));

    private static string LocalDayStartIso()
    {
        var now = DateTimeOffset.Now;
        var start = new DateTimeOffset(now.Year, now.Month, now.Day, 0, 0, 0, now.Offset);
        return start.ToUniversalTime().ToString("yyyy-MM-dd'T'HH:mm:ss.fff'Z'", CultureInfo.InvariantCulture);
    }

    private Task<DeskUsageSummary> GetUsageSummaryAsync() =>
        CoreAsync(() => App.Core.Invoke<DeskUsageSummary>("ai.usage.summary", new Dictionary<string, object?>
        {
            ["projectId"] = _projectId,
            ["since"] = LocalDayStartIso(),
        }));

    private async Task RecordUsageAsync(string taskId, DeskPreparedTask prepared, DeskModelProfile profile, ModelUsage? usage, long elapsedMs, string outcome)
    {
        try
        {
            var modelTag = profile.Id + ":" + profile.Model;
            if (modelTag.Length > 160) modelTag = modelTag[..160];
            var parameters = new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["taskId"] = taskId,
                ["version"] = prepared.Version,
                ["modelId"] = modelTag,
                ["promptTokens"] = (long)(usage?.PromptTokens ?? 0),
                ["completionTokens"] = (long)(usage?.CompletionTokens ?? 0),
                ["elapsedMs"] = Math.Clamp(elapsedMs, 0, 3_600_000),
                ["outcome"] = outcome,
            };
            if (usage is not null && usage.TotalTokens > 0) parameters["totalTokens"] = (long)usage.TotalTokens;
            await CoreAsync(() => App.Core.Invoke<JsonElement>("ai.usage.record", parameters));
        }
        catch
        {
            // Accounting must never discard or hide a model answer that already arrived.
        }
    }

    private async Task<string> UsageSuffixAsync()
    {
        try
        {
            var summary = await GetUsageSummaryAsync();
            if (summary.Budget.DailyTokenLimit > 0)
                return $" · 今日用量 {summary.Budget.UsedInWindow:N0}/{summary.Budget.DailyTokenLimit:N0} tokens";
            return summary.TotalTokens > 0 ? $" · 今日用量 {summary.TotalTokens:N0} tokens" : string.Empty;
        }
        catch
        {
            return string.Empty;
        }
    }

    private Task<DeskVerifyResult> VerifyWorkflowTaskAsync(string taskId, Dictionary<string, object?> payload) =>
        CoreAsync(() => App.Core.Invoke<DeskVerifyResult>("ai.verify", new Dictionary<string, object?>
        {
            ["taskId"] = taskId,
            ["payload"] = payload,
        }));

    private static string DescribeVerifyIssues(DeskVerifyResult result)
    {
        var parts = result.Violations
            .Select(item => string.IsNullOrWhiteSpace(item.Detail) ? item.Code : $"{item.Code}({item.Detail})")
            .Take(6)
            .ToList();
        var issueText = parts.Count == 0 ? "输出不符合任务契约" : string.Join("；", parts);
        var suggestions = (result.Suggestions ?? [])
            .Where(item => !string.IsNullOrWhiteSpace(item))
            .Select(item => item.Trim())
            .Take(4)
            .ToList();
        return suggestions.Count == 0 ? issueText : issueText + "；建议：" + string.Join("；", suggestions);
    }

    private static string DescribePackStatus(LocalModelPackStatus status)
    {
        var state = status.State switch
        {
            "verified" => "已校验",
            "installed" => "已安装（待复验）",
            "corrupted" => "校验失败",
            "incomplete" => "不完整",
            "not-installed" => "未安装",
            _ => status.State,
        };
        return $"{status.DisplayName} · {state} · {status.TotalBytes:N0} 字节 · {status.License} 许可\n{status.Detail}\n目录：{status.Directory}";
    }

    private static List<ModelChatMessage> BuildGatewayMessages(DeskPreparedTask prepared)
    {
        // Local-only redaction (研序): emails, phones, ID numbers and IPs never leave the device.
        var messages = Redaction.RedactMessages(prepared.Messages).Messages;
        return messages
            .Select(message => message.Role switch
            {
                "system" => ModelChatMessage.System(message.Content),
                "assistant" => ModelChatMessage.Assistant(message.Content),
                _ => ModelChatMessage.User(message.Content),
            })
            .ToList();
    }

    private async Task<ModelChatResult> GatewayChatAsync(DeskModelProfile profile, DeskPreparedTask prepared)
    {
        var messages = BuildGatewayMessages(prepared);
        using var gateway = new ModelGateway();
        return await gateway.ChatAsync(
            ToNativeProfile(profile),
            messages,
            temperature: prepared.Temperature,
            maxTokens: prepared.MaxTokens);
    }

    private static async Task<ModelChatResult> GatewayChatStreamAsync(
        DeskModelProfile profile,
        DeskPreparedTask prepared,
        Func<string, Task> onDelta,
        CancellationToken cancellationToken)
    {
        using var gateway = new ModelGateway();
        return await gateway.ChatStreamAsync(
            ToNativeProfile(profile),
            BuildGatewayMessages(prepared),
            onDelta,
            prepared.Temperature,
            prepared.MaxTokens,
            cancellationToken);
    }

    private async Task<float[]?> GatewayEmbedAsync(DeskModelProfile profile, string text)
    {
        using var gateway = new ModelGateway();
        var result = await gateway.EmbedAsync(
            ToNativeProfile(profile),
            [Redaction.RedactText(text)],
            profile.Dimensions is { } dim ? (int)dim : null);
        if (!result.Success) throw new InvalidOperationException(result.Error ?? "嵌入调用失败");
        return result.Vectors.Length > 0 ? result.Vectors[0] : null;
    }

    // -------------------------------------------------------------------------------------
    // REVIEW — deterministic, local, neutral findings (review.run / review.decide)
    // -------------------------------------------------------------------------------------

    private async Task LoadReviewAsync()
    {
        _reviewBusy = true;
        ReviewStatusText.Text = "正在本地复核当前文稿…";
        ReviewErrorText.Visibility = Visibility.Collapsed;
        ReviewNoticeText.Visibility = Visibility.Collapsed;
        try
        {
            var parameters = new Dictionary<string, object?> { ["projectId"] = _projectId };
            if (_doc is not null && !string.IsNullOrWhiteSpace(_doc.Id))
            {
                parameters["draftId"] = _doc.Id;
            }
            var result = await CoreAsync(() => App.Core.Invoke<ReviewResult>("review.run", parameters));
            _review = result;
            _onboardingReviewKnown = true;
            ReviewStatusText.Text = $"复核完成 · 文稿「{Shorten(result.DraftTitle, 40)}」· 检查于 {result.CheckedAt}";
        }
        catch (Exception ex)
        {
            _review = null;
            _onboardingReviewKnown = true;
            ReviewStatusText.Text = "未能完成复核。";
            ReviewErrorText.Text = ex is NativeCoreException { Code: "not_found" }
                ? "当前课题还没有可复核的文稿。请先到「成稿」新建文稿并写入章节，再回来复核。"
                : "复核失败：" + ErrorMessage(ex);
            ReviewErrorText.Visibility = Visibility.Visible;
        }
        finally
        {
            _reviewBusy = false;
        }
        RenderReview();
        UpdateOnboarding();
        await LoadReviewSupplementAsync(refreshStatcheck: true);
    }

    private async void OnReviewRunClick(object sender, RoutedEventArgs e)
    {
        if (_reviewBusy) return;
        await LoadReviewAsync();
        if (_review is not null)
        {
            ReviewNoticeText.Text = "复核完全在本机运行，没有调用任何模型。";
            ReviewNoticeText.Visibility = Visibility.Visible;
        }
    }

    private void OnReviewFilterChanged(object sender, SelectionChangedEventArgs e)
    {
        if (ReviewFindingsPanel is null) return;
        if (ReviewFilterBox.SelectedItem is ComboBoxItem { Tag: string tag })
        {
            _reviewFilter = tag;
            RenderReview();
        }
    }

    private bool MatchesReviewFilter(ReviewFinding finding) => _reviewFilter switch
    {
        "high" => finding.Severity == "high",
        "clarify" => finding.Severity == "clarify",
        "note" => finding.Severity == "note",
        "pending" => finding.Disposition == "pending",
        "needs_material" => finding.Disposition == "needs_material",
        _ => true
    };

    private static string ReviewSeverityLabel(string severity) => severity switch
    {
        "high" => "高优先",
        "clarify" => "待澄清",
        _ => "提示"
    };

    private static string ReviewCategoryLabel(string category) => category switch
    {
        "citation" => "引用",
        "statistics" => "数字与统计",
        "logic" => "逻辑",
        "language" => "表述",
        "structure" => "结构",
        _ => category
    };

    private static string ReviewDispositionLabel(string disposition) => disposition switch
    {
        "resolved" => "已处理",
        "needs_material" => "需补材料",
        "false_positive" => "误报",
        "cannot_verify" => "无法核验",
        _ => "待处理"
    };

    private static string ReviewAnchorLabel(ReviewAnchor anchor)
    {
        if (string.IsNullOrWhiteSpace(anchor.SectionTitle) && anchor.ParagraphIndex < 0)
        {
            return "全文";
        }
        var section = string.IsNullOrWhiteSpace(anchor.SectionTitle) ? "未命名章节" : anchor.SectionTitle;
        return anchor.ParagraphIndex >= 0 ? $"{section} · 第 {anchor.ParagraphIndex + 1} 段" : section;
    }

    private static Border ReviewPill(string text, string backgroundKey, string foregroundKey)
    {
        return new Border
        {
            Background = Br(backgroundKey),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(9, 3, 9, 3),
            VerticalAlignment = VerticalAlignment.Center,
            Child = new TextBlock
            {
                Text = text,
                FontSize = 11,
                FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                Foreground = Br(foregroundKey),
                TextWrapping = TextWrapping.NoWrap
            }
        };
    }

    private void RenderReview()
    {
        if (ReviewFindingsPanel is null) return;
        ReviewFindingsPanel.Children.Clear();
        var review = _review;
        if (review is null)
        {
            ReviewTotalText.Text = "—";
            ReviewHighText.Text = "—";
            ReviewReviewedText.Text = "—";
            ReviewPendingText.Text = "—";
            ReviewSummaryText.Text = string.Empty;
            ReviewDispositionText.Text = string.Empty;
            return;
        }

        var summary = review.Summary;
        ReviewTotalText.Text = summary.Total.ToString(CultureInfo.InvariantCulture);
        ReviewHighText.Text = summary.High.ToString(CultureInfo.InvariantCulture);
        ReviewReviewedText.Text = summary.Reviewed.ToString(CultureInfo.InvariantCulture);
        ReviewPendingText.Text = summary.ByDisposition.Pending.ToString(CultureInfo.InvariantCulture);
        ReviewSummaryText.Text =
            $"{summary.Sections} 个章节 · {summary.Paragraphs} 个段落 · 断言 {summary.Claims} 条（已接受 {summary.AcceptedClaims}，待确认 {summary.PendingClaims}）· " +
            $"证据卡 {summary.Evidence} 张（有效 {summary.ActiveEvidence}，过期 {summary.StaleEvidence}）" +
            (summary.Truncated ? " · 发现超过上限，仅显示前 200 条" : string.Empty);
        ReviewDispositionText.Text =
            $"分类：引用 {summary.ByCategory.Citation} · 数字与统计 {summary.ByCategory.Statistics} · 逻辑 {summary.ByCategory.Logic} · 表述 {summary.ByCategory.Language} · 结构 {summary.ByCategory.Structure}" +
            $"    处置：待处理 {summary.ByDisposition.Pending} · 已处理 {summary.ByDisposition.Resolved} · 需补材料 {summary.ByDisposition.NeedsMaterial} · 误报 {summary.ByDisposition.FalsePositive} · 无法核验 {summary.ByDisposition.CannotVerify}";

        var visible = review.Findings.Where(MatchesReviewFilter).ToList();
        if (visible.Count == 0)
        {
            ReviewFindingsPanel.Children.Add(Card(Txt(
                _reviewFilter == "all"
                    ? "这次复核没有发现需要核对的问题。确定性规则只覆盖可机检的模式，仍建议人工通读摘要、方法与局限。"
                    : "当前筛选下没有发现。切换筛选条件可以查看其他发现。",
                "BodyTextStyle"), sunk: true));
            return;
        }

        foreach (var finding in visible)
        {
            ReviewFindingsPanel.Children.Add(BuildFindingCard(finding));
        }
    }

    private Border BuildFindingCard(ReviewFinding finding)
    {
        var severityBackground = finding.Severity switch
        {
            "high" => "EmberSoftBrush",
            "clarify" => "BeaconSoftBrush",
            _ => "SurfaceAltBrush"
        };
        var severityForeground = finding.Severity switch
        {
            "high" => "EmberDeepBrush",
            "clarify" => "BeaconDeepBrush",
            _ => "InkFaintBrush"
        };

        var body = new StackPanel { Spacing = 10 };

        var header = new Grid();
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var pills = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        pills.Children.Add(ReviewPill(ReviewSeverityLabel(finding.Severity), severityBackground, severityForeground));
        pills.Children.Add(ReviewPill(ReviewCategoryLabel(finding.Category), "PrimarySoftBrush", "PrimaryDeepBrush"));
        pills.Children.Add(ReviewPill(ReviewDispositionLabel(finding.Disposition), "MossSoftBrush", "MossDeepBrush"));
        header.Children.Add(pills);
        var anchorText = Caption($"{finding.Id} · {ReviewAnchorLabel(finding.Anchor)}");
        anchorText.HorizontalAlignment = HorizontalAlignment.Right;
        anchorText.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(anchorText, 1);
        header.Children.Add(anchorText);
        body.Children.Add(header);

        if (!string.IsNullOrWhiteSpace(finding.Anchor.Snippet))
        {
            body.Children.Add(new Border
            {
                Style = St("QuoteChipBorderStyle"),
                Child = new TextBlock
                {
                    Text = finding.Anchor.Snippet,
                    Style = St("QuoteTextStyle"),
                    FontSize = 14.5,
                    LineHeight = 24
                }
            });
        }

        body.Children.Add(Txt(finding.Title, "SectionTitleTextStyle"));
        body.Children.Add(ReviewField("观察", finding.Observation));
        body.Children.Add(ReviewField("可能的合理解释", finding.Alternative));
        body.Children.Add(ReviewField("建议核查的问题", finding.Question));

        if (!string.IsNullOrWhiteSpace(finding.Note))
        {
            body.Children.Add(Caption("备注：" + finding.Note));
        }

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var dispositionLabel = Caption("处置");
        dispositionLabel.VerticalAlignment = VerticalAlignment.Center;
        actions.Children.Add(dispositionLabel);
        foreach (var disposition in new[] { "pending", "resolved", "needs_material", "false_positive", "cannot_verify" })
        {
            var selected = finding.Disposition == disposition;
            var chip = new Button
            {
                Content = ReviewDispositionLabel(disposition),
                Style = St("SecondaryButtonStyle"),
                Padding = new Thickness(10, 4, 10, 4),
                FontSize = 12,
                Background = selected ? Br("PrimaryBrush") : Br("SurfaceRaisedBrush"),
                Foreground = selected ? Br("SurfaceRaisedBrush") : Br("InkSoftBrush"),
                BorderBrush = selected ? Br("PrimaryDeepBrush") : Br("LineBrush")
            };
            var captured = disposition;
            chip.Click += async (_, _) => await DecideReviewAsync(finding, captured, finding.Note);
            actions.Children.Add(chip);
        }
        var noteButton = new Button
        {
            Content = "备注…",
            Style = St("GhostButtonStyle"),
            Padding = new Thickness(10, 4, 10, 4),
            FontSize = 12
        };
        noteButton.Click += async (_, _) => await EditReviewNoteAsync(finding);
        actions.Children.Add(noteButton);
        body.Children.Add(actions);

        return new Border { Style = St("FindingCardBorderStyle"), Child = body };
    }

    private static StackPanel ReviewField(string label, string value)
    {
        var panel = new StackPanel { Spacing = 2 };
        panel.Children.Add(Txt(label, "FormLabelTextStyle"));
        panel.Children.Add(Txt(string.IsNullOrWhiteSpace(value) ? "（无）" : value, "BodyTextStyle"));
        return panel;
    }

    private async Task DecideReviewAsync(ReviewFinding finding, string disposition, string? note)
    {
        if (_reviewDeciding) return;
        _reviewDeciding = true;
        ReviewErrorText.Visibility = Visibility.Collapsed;
        try
        {
            var parameters = new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["fingerprint"] = finding.Fingerprint,
                ["disposition"] = disposition,
                ["note"] = (note ?? string.Empty).Trim()
            };
            await CoreAsync(() => App.Core.Invoke<ReviewDecisionResult>("review.decide", parameters));
            ReviewNoticeText.Text = $"已记录处置：{ReviewDispositionLabel(disposition)}（{finding.Id}）";
            ReviewNoticeText.Visibility = Visibility.Visible;
            await LoadReviewAsync();
            if (_review is not null)
            {
                ReviewNoticeText.Text = $"已记录处置：{ReviewDispositionLabel(disposition)}（{finding.Id}）";
                ReviewNoticeText.Visibility = Visibility.Visible;
            }
        }
        catch (Exception ex)
        {
            ReviewErrorText.Text = "保存处置失败：" + ErrorMessage(ex);
            ReviewErrorText.Visibility = Visibility.Visible;
        }
        finally
        {
            _reviewDeciding = false;
        }
    }

    private async Task EditReviewNoteAsync(ReviewFinding finding)
    {
        var noteBox = new TextBox
        {
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 84,
            MaxLength = 1000,
            Text = finding.Note,
            PlaceholderText = "例如：已对照原文第 3 页补充引用",
            Style = St("FieldTextBoxStyle")
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "复核备注",
            Content = new StackPanel
            {
                Spacing = 8,
                Children =
                {
                    captionBlock("发现"),
                    Txt(finding.Title, "SectionTitleTextStyle"),
                    captionBlock("备注（最多 1000 字，仅保存在本机）"),
                    noteBox
                }
            },
            PrimaryButtonText = "保存备注",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        await DecideReviewAsync(finding, finding.Disposition, noteBox.Text);
    }

    private void OnCopyReviewChecklistClick(object sender, RoutedEventArgs e)
    {
        var review = _review;
        if (review is null)
        {
            ReviewNoticeText.Text = "还没有复核结果，先运行一次复核。";
            ReviewNoticeText.Visibility = Visibility.Visible;
            return;
        }
        var builder = new StringBuilder();
        builder.AppendLine($"SciArk 复核清单 · {review.DraftTitle}");
        builder.AppendLine($"检查时间：{review.CheckedAt}");
        builder.AppendLine($"发现 {review.Summary.Total} 条（高优先 {review.Summary.High}，待澄清 {review.Summary.Clarify}，提示 {review.Summary.Note}）；已处置 {review.Summary.Reviewed} 条。");
        builder.AppendLine();
        foreach (var finding in review.Findings)
        {
            builder.AppendLine($"[{ReviewSeverityLabel(finding.Severity)}/{ReviewCategoryLabel(finding.Category)}] {finding.Id} {finding.Title}");
            builder.AppendLine($"  位置：{ReviewAnchorLabel(finding.Anchor)}");
            if (!string.IsNullOrWhiteSpace(finding.Anchor.Snippet)) builder.AppendLine($"  原文：{finding.Anchor.Snippet}");
            builder.AppendLine($"  观察：{finding.Observation}");
            builder.AppendLine($"  可能的合理解释：{finding.Alternative}");
            builder.AppendLine($"  建议核查的问题：{finding.Question}");
            builder.AppendLine($"  处置：{ReviewDispositionLabel(finding.Disposition)}" + (string.IsNullOrWhiteSpace(finding.Note) ? string.Empty : $" · 备注：{finding.Note}"));
            builder.AppendLine();
        }
        var package = new DataPackage();
        package.SetText(builder.ToString());
        Clipboard.SetContent(package);
        ReviewNoticeText.Text = $"已复制 {review.Findings.Count} 条发现到剪贴板。";
        ReviewNoticeText.Visibility = Visibility.Visible;
    }
}
