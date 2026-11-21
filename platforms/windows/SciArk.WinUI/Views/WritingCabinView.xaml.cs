using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 06 写作舱. Reads and writes the current project's drafts through the native
/// <c>drafts.list</c> / <c>drafts.get</c> / <c>drafts.save</c> contract (core 0.4.0).
///
/// M3.1 adds a real compile preview: <c>latex.status</c> decides whether a local Tectonic binary is
/// available and <c>latex.compile</c> returns the PDF as base64. The view writes that PDF to a temp
/// file and lets WebView2's built-in viewer render it; it never uploads the source, never fakes a
/// PDF, and keeps the last successful preview when a later compile fails. When the loaded core
/// predates 0.4/0.4.1 the view shows an explicit "core not supported" notice and disables the
/// corresponding action instead of pretending an edit or a compile succeeded.
/// </summary>
public sealed partial class WritingCabinView : UserControl
{
    private enum CabinState
    {
        Loading,
        Empty,
        Editor,
        Notice
    }

    private enum CabinTab
    {
        Latex,
        Sections,
        Preview
    }

    private enum NoticeCommand
    {
        None,
        RetryProbe,
        Reload
    }

    private readonly ObservableCollection<DraftListItem> _drafts = new();
    private readonly ObservableCollection<DraftSectionItem> _sections = new();

    private string? _projectId;
    private string? _draftId;
    private DraftDocument? _document;
    private bool _loaded;
    private bool _busy;
    private bool _unsupported;
    private bool _dirty;

    // TextChanged fires for programmatic assignments too; this flag keeps those from marking the
    // draft dirty or clearing a freshly saved timestamp.
    private bool _suppressEditors;
    private bool _suppressDraftSelection;
    private bool _suppressSectionSelection;
    private CabinTab _tab = CabinTab.Latex;
    private NoticeCommand _noticeCommand = NoticeCommand.None;

    // M3.1 typesetting state. The preview is ephemeral: it lives in a temp file for this view only.
    private bool _latexStatusChecked;
    private bool _latexStatusChecking;
    private bool _latexAvailable;
    private bool _previewCompiling;
    private bool _hasGoodPreview;
    private string? _previewTempPath;
    private string? _lastGoodPreviewAt;
    private bool _logVisible;
    private readonly List<string> _previewTempFiles = new();

    public WritingCabinView()
    {
        InitializeComponent();

        DraftList.ItemsSource = _drafts;
        SectionList.ItemsSource = _sections;
        ApplyTab(CabinTab.Latex);
        ShowState(CabinState.Loading);

        // WebView2 initialization is asynchronous; a missing Evergreen runtime is reported here and
        // turns into an explicit inline message instead of a crash or a blank panel.
        PreviewWebView.CoreWebView2Initialized += (_, args) =>
        {
            if (args.Exception is not null)
            {
                _hasGoodPreview = false;
                PreviewWebView.Visibility = Visibility.Collapsed;
                PreviewEmptyPanel.Visibility = Visibility.Visible;
                PreviewDetailText.Text = "WebView2 运行时不可用：" + Shorten(args.Exception.Message, 200);
            }
        };

        Unloaded += OnWritingCabinUnloaded;
    }

    /// <summary>
    /// Loads the given project once per page instance (module 06 is re-opened through the workspace
    /// shell). A different project id always forces a reload so drafts can never leak between
    /// projects.
    /// </summary>
    public async Task OpenProjectAsync(string projectId)
    {
        if (string.IsNullOrWhiteSpace(projectId))
        {
            return;
        }

        if (_loaded && string.Equals(_projectId, projectId, StringComparison.Ordinal))
        {
            return;
        }

        _projectId = projectId;
        _loaded = false;
        _draftId = null;
        _document = null;
        _drafts.Clear();
        _sections.Clear();
        CleanupStalePreviewFiles();
        ResetPreview();
        _latexStatusChecked = false;
        _latexAvailable = false;
        PreviewStatusText.Text = "排版预览";
        PreviewDetailText.Text = "打开草稿后可以检测并调用本机 Tectonic。";
        PreviewSetupBorder.Visibility = Visibility.Collapsed;
        CompileButton.IsEnabled = false;

        await LoadDraftListAsync(preferredDraftId: null);
        _loaded = true;
    }

    // ---------------------------------------------------------------------------------------
    // Loading and state machine
    // ---------------------------------------------------------------------------------------

    private Task LoadDraftListAsync(string? preferredDraftId)
    {
        if (_projectId is null || _busy)
        {
            return Task.CompletedTask;
        }

        _busy = true;
        SetBusyUi();
        ClearNotice();
        DraftListStateText.Text = "正在读取草稿…";

        if (_document is null)
        {
            ShowState(CabinState.Loading);
        }

        try
        {
            var list = App.Core.ListDrafts(_projectId);
            _unsupported = false;

            _suppressDraftSelection = true;
            try
            {
                _drafts.Clear();
                foreach (var summary in list.Drafts)
                {
                    _drafts.Add(new DraftListItem(summary));
                }

                var preferred = preferredDraftId is null
                    ? null
                    : _drafts.FirstOrDefault(item => string.Equals(item.Id, preferredDraftId, StringComparison.Ordinal));
                DraftList.SelectedItem = preferred ?? _drafts.FirstOrDefault();
            }
            finally
            {
                _suppressDraftSelection = false;
            }

            if (_drafts.Count == 0)
            {
                ClearEditors();
                DraftListStateText.Text = "0 份草稿";
                SaveStatusText.Text = "这个课题还没有草稿；新建会直接写入原生存储。";
                ShowState(CabinState.Empty);
                return Task.CompletedTask;
            }

            DraftListStateText.Text = $"{_drafts.Count} 份草稿";

            var selected = DraftList.SelectedItem as DraftListItem ?? _drafts[0];
            var document = App.Core.GetDraft(_projectId, selected.Id);
            if (document is null)
            {
                ShowNotice(
                    background: "GoldSoftBrush",
                    border: "GoldBrush",
                    title: "草稿列表与核心不一致",
                    message: "列表里的这份草稿已无法读取。请重新加载；如果问题持续，说明存储被外部改动过。",
                    actionLabel: "重新加载",
                    command: NoticeCommand.Reload);
                ShowState(CabinState.Notice);
                return Task.CompletedTask;
            }

            ApplyDocument(document);
            ShowState(CabinState.Editor);
        }
        catch (Exception ex)
        {
            HandleError(ex, "读取草稿失败", keepEditor: false);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }

        return Task.CompletedTask;
    }

    private async Task LoadSelectedDraftAsync(string draftId)
    {
        if (_projectId is null || _busy)
        {
            return;
        }

        _busy = true;
        SetBusyUi();
        ClearNotice();
        SaveStatusText.Text = "正在读取草稿…";

        try
        {
            var document = App.Core.GetDraft(_projectId, draftId);
            if (document is null)
            {
                // The row disappeared between list and get; fall back to a fresh list.
                _busy = false;
                SetBusyUi();
                await LoadDraftListAsync(preferredDraftId: null);
                return;
            }

            ApplyDocument(document);
            ShowState(CabinState.Editor);
        }
        catch (Exception ex)
        {
            HandleError(ex, "读取草稿失败", keepEditor: false);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }
    }

    private void ApplyDocument(DraftDocument document)
    {
        _suppressEditors = true;
        try
        {
            var previousDraftId = _draftId;
            _document = document;
            _draftId = document.Id;

            if (!string.Equals(previousDraftId, document.Id, StringComparison.Ordinal))
            {
                // A preview belongs to one draft's source; never show it under another draft.
                ResetPreview();
            }

            DraftTitleBox.Text = document.Title;
            LatexSourceBox.Text = document.LatexSource;

            _sections.Clear();
            foreach (var section in document.Sections)
            {
                _sections.Add(new DraftSectionItem(section));
            }

            // A draft saved by another client can legitimately carry no sections. Give the editor
            // one empty, named section so the user can write instead of facing a dead panel; the
            // next save persists it like any other section.
            if (_sections.Count == 0)
            {
                _sections.Add(new DraftSectionItem(new DraftSection
                {
                    Key = "intro",
                    Title = "引言",
                    Content = string.Empty
                }));
            }

            _suppressSectionSelection = true;
            try
            {
                SectionList.SelectedIndex = 0;
            }
            finally
            {
                _suppressSectionSelection = false;
            }

            SectionHeadingText.Text = $"章节正文 · {_sections[0].Title}";
            SectionContentBox.Text = _sections[0].Content;

            _dirty = false;
            DirtyText.Text = string.Empty;
            DirtyText.Foreground = ResourceBrush("MutedBrush");
            DraftListStateText.Text = $"{_drafts.Count} 份草稿";
            SaveStatusText.Text = BuildSavedLine(document);
        }
        finally
        {
            _suppressEditors = false;
        }
    }

    private void ClearEditors()
    {
        _suppressEditors = true;
        try
        {
            _document = null;
            _draftId = null;
            DraftTitleBox.Text = string.Empty;
            LatexSourceBox.Text = string.Empty;
            SectionContentBox.Text = string.Empty;
            SectionHeadingText.Text = "章节正文";
            _sections.Clear();
        }
        finally
        {
            _suppressEditors = false;
        }
    }

    private void ShowState(CabinState state, bool keepNotice = false)
    {
        LoadingPanel.Visibility = state == CabinState.Loading ? Visibility.Visible : Visibility.Collapsed;
        EmptyPanel.Visibility = state == CabinState.Empty ? Visibility.Visible : Visibility.Collapsed;
        EditorPanel.Visibility = state == CabinState.Editor ? Visibility.Visible : Visibility.Collapsed;
        if (!keepNotice)
        {
            NoticeBorder.Visibility = state == CabinState.Notice ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    private void ShowNotice(
        string background,
        string border,
        string title,
        string message,
        string actionLabel,
        NoticeCommand command)
    {
        NoticeBorder.Background = ResourceBrush(background);
        NoticeBorder.BorderBrush = ResourceBrush(border);
        NoticeTitleText.Text = title;
        NoticeText.Text = message;
        NoticeActionButton.Content = actionLabel;
        NoticeActionButton.Visibility = command == NoticeCommand.None ? Visibility.Collapsed : Visibility.Visible;
        _noticeCommand = command;
        NoticeBorder.Visibility = Visibility.Visible;
    }

    private void ClearNotice()
    {
        NoticeBorder.Visibility = Visibility.Collapsed;
        _noticeCommand = NoticeCommand.None;
    }

    private void HandleError(Exception exception, string fallbackTitle, bool keepEditor)
    {
        if (exception is NativeCoreUnavailableException unavailable)
        {
            ShowNotice(
                background: "RedSoftBrush",
                border: "RedBrush",
                title: "NativeCore 未部署",
                message: Shorten(unavailable.Message, 420) +
                          " 请把 0.4 的 sciark_core.dll 放到应用目录或 platforms/shared/windows，然后重新检测核心。",
                actionLabel: "重新检测核心",
                command: NoticeCommand.RetryProbe);
            ShowState(CabinState.Notice);
            return;
        }

        if (exception is NativeCoreException core)
        {
            if (core.Code is "unknown_method" or "method_not_found" or "not_impl")
            {
                _unsupported = true;
                var version = NativeCoreClient.ReadNativeVersionString() ?? "未知版本";
                ShowNotice(
                    background: "GoldSoftBrush",
                    border: "GoldBrush",
                    title: "当前核心还不支持 drafts 契约",
                    message: $"本机 NativeCore（{version}）不认识 drafts.list / drafts.get / drafts.save。" +
                             "写作舱界面已经就绪，换成 M3 核心后即可读写草稿；这里不会伪造一次保存。",
                    actionLabel: "重新检测核心",
                    command: NoticeCommand.RetryProbe);
                ShowState(CabinState.Notice);
                return;
            }

            if (core.IsStorageError)
            {
                var info = core.StorageInfo;
                var target = info is null
                    ? string.Empty
                    : $" 数据目录：{info.DataDir}；数据库：{info.DbPath}。";
                ShowNotice(
                    background: "RedSoftBrush",
                    border: "RedBrush",
                    title: "草稿存储不可用",
                    message: Shorten(core.Message, 300) + target + " 修复存储后可以重试；本次不会写入任何模拟数据。",
                    actionLabel: "重试",
                    command: NoticeCommand.Reload);
                if (keepEditor && _document is not null)
                {
                    ShowState(CabinState.Editor, keepNotice: true);
                }
                else
                {
                    ShowState(CabinState.Notice);
                }

                return;
            }

            if (string.Equals(core.Code, "not_found", StringComparison.Ordinal))
            {
                ShowNotice(
                    background: "GoldSoftBrush",
                    border: "GoldBrush",
                    title: "草稿不存在",
                    message: "这份草稿可能已在别处被删除。重新读取会在列表与核心之间重新对齐。",
                    actionLabel: "重新加载",
                    command: NoticeCommand.Reload);
                ShowState(CabinState.Notice);
                return;
            }

            ShowNotice(
                background: "RedSoftBrush",
                border: "RedBrush",
                title: fallbackTitle,
                message: $"{core.Code}：{Shorten(core.Message, 360)}",
                actionLabel: "重试",
                command: NoticeCommand.Reload);
            if (keepEditor && _document is not null)
            {
                ShowState(CabinState.Editor, keepNotice: true);
            }
            else
            {
                ShowState(CabinState.Notice);
            }
            return;
        }

        ShowNotice(
            background: "RedSoftBrush",
            border: "RedBrush",
            title: fallbackTitle,
            message: Shorten(exception.Message, 420),
            actionLabel: "重试",
            command: NoticeCommand.Reload);
        ShowState(keepEditor && _document is not null ? CabinState.Editor : CabinState.Notice);
    }

    // ---------------------------------------------------------------------------------------
    // Saving
    // ---------------------------------------------------------------------------------------

    private Task SaveDraftAsync()
    {
        if (_projectId is null || _document is null || _busy || _unsupported)
        {
            return Task.CompletedTask;
        }

        _busy = true;
        SetBusyUi();
        ClearNotice();
        SaveStatusText.Text = "正在保存…";

        var title = string.IsNullOrWhiteSpace(DraftTitleBox.Text) ? "未命名文稿" : DraftTitleBox.Text.Trim();
        var request = new DraftSaveRequest
        {
            Id = _document.Id,
            Title = title,
            Sections = _sections.Select(section => section.ToSection()).ToList(),
            LatexSource = LatexSourceBox.Text ?? string.Empty,
            TemplateId = _document.TemplateId
        };

        try
        {
            var saved = App.Core.SaveDraft(_projectId, request);
            ApplyDocument(saved);
            RefreshDraftList(saved.Id);
            ShowState(CabinState.Editor);
            SaveStatusText.Text = BuildSavedLine(saved);
        }
        catch (Exception ex)
        {
            HandleError(ex, "保存草稿失败", keepEditor: true);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }

        return Task.CompletedTask;
    }

    private Task CreateBlankDraftAsync()
    {
        if (_projectId is null || _busy || _unsupported)
        {
            return Task.CompletedTask;
        }

        _busy = true;
        SetBusyUi();
        ClearNotice();
        SaveStatusText.Text = "正在创建空白草稿…";

        var request = new DraftSaveRequest
        {
            Title = "未命名文稿",
            Sections =
            [
                new DraftSection { Key = "intro", Title = "引言", Content = string.Empty }
            ],
            LatexSource = string.Empty
        };

        try
        {
            var created = App.Core.SaveDraft(_projectId, request);
            RefreshDraftList(created.Id);
            ApplyDocument(created);
            ShowState(CabinState.Editor);
            SaveStatusText.Text = BuildSavedLine(created);
            DraftTitleBox.Focus(FocusState.Programmatic);
            DraftTitleBox.SelectAll();
        }
        catch (Exception ex)
        {
            HandleError(ex, "新建草稿失败", keepEditor: false);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }

        return Task.CompletedTask;
    }

    /// <summary>
    /// Re-reads <c>drafts.list</c> so the sidebar shows the core's own counts and timestamps after a
    /// successful save. A failure here is reported inline only: the save itself already succeeded.
    /// </summary>
    private void RefreshDraftList(string? selectDraftId)
    {
        if (_projectId is null)
        {
            return;
        }

        try
        {
            var list = App.Core.ListDrafts(_projectId);
            _suppressDraftSelection = true;
            try
            {
                _drafts.Clear();
                foreach (var summary in list.Drafts)
                {
                    _drafts.Add(new DraftListItem(summary));
                }

                DraftList.SelectedItem = selectDraftId is null
                    ? null
                    : _drafts.FirstOrDefault(item => string.Equals(item.Id, selectDraftId, StringComparison.Ordinal));
            }
            finally
            {
                _suppressDraftSelection = false;
            }

            DraftListStateText.Text = $"{_drafts.Count} 份草稿";
            _unsupported = false;
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl")
        {
            DraftListStateText.Text = "草稿已保存；当前核心不提供 drafts.list。";
        }
        catch (Exception)
        {
            DraftListStateText.Text = "草稿已保存；列表刷新失败。";
        }
    }

    // ---------------------------------------------------------------------------------------
    // Editing state
    // ---------------------------------------------------------------------------------------

    private void MarkDirty()
    {
        if (_dirty)
        {
            return;
        }

        // WinUI sometimes raises TextChanged after the editor is re-shown, which would make a
        // freshly loaded draft look edited. Only claim "unsaved" when the editors really differ
        // from the document the core returned.
        if (!HasUnsavedChanges())
        {
            return;
        }

        _dirty = true;
        DirtyText.Text = "● 未保存";
        DirtyText.Foreground = ResourceBrush("RedBrush");
        SaveStatusText.Text = "有未保存修改；保存后由核心重新计算全稿字数。";
    }

    private bool HasUnsavedChanges()
    {
        if (_document is null)
        {
            return false;
        }

        if (!string.Equals(DraftTitleBox.Text ?? string.Empty, _document.Title ?? string.Empty, StringComparison.Ordinal))
        {
            return true;
        }

        if (!string.Equals(LatexSourceBox.Text ?? string.Empty, _document.LatexSource ?? string.Empty, StringComparison.Ordinal))
        {
            return true;
        }

        if (_sections.Count != _document.Sections.Count)
        {
            return true;
        }

        for (var i = 0; i < _sections.Count; i++)
        {
            var edited = _sections[i];
            var saved = _document.Sections[i];
            if (!string.Equals(edited.Key, saved.Key, StringComparison.Ordinal) ||
                !string.Equals(edited.Title, saved.Title, StringComparison.Ordinal) ||
                !string.Equals(edited.Content ?? string.Empty, saved.Content ?? string.Empty, StringComparison.Ordinal))
            {
                return true;
            }
        }

        return false;
    }

    private void ApplyTab(CabinTab tab)
    {
        _tab = tab;
        LatexEditorPanel.Visibility = tab == CabinTab.Latex ? Visibility.Visible : Visibility.Collapsed;
        SectionEditorPanel.Visibility = tab == CabinTab.Sections ? Visibility.Visible : Visibility.Collapsed;
        PreviewPanel.Visibility = tab == CabinTab.Preview ? Visibility.Visible : Visibility.Collapsed;
        StyleTab(LatexTabButton, tab == CabinTab.Latex);
        StyleTab(SectionTabButton, tab == CabinTab.Sections);
        StyleTab(PreviewTabButton, tab == CabinTab.Preview);
    }

    private static void StyleTab(Button button, bool active)
    {
        button.Background = ResourceBrush(active ? "PineSoftBrush" : "TransparentBrush");
        button.Foreground = ResourceBrush(active ? "PineDeepBrush" : "InkSoftBrush");
        button.BorderBrush = ResourceBrush(active ? "PineBrush" : "LineBrush");
        button.FontWeight = active ? FontWeights.SemiBold : FontWeights.Normal;
        button.Padding = new Thickness(12, 5, 12, 5);
        button.BorderThickness = new Thickness(1);
    }

    private void SetBusyUi()
    {
        var editable = !_busy && !_unsupported;
        SaveDraftButton.IsEnabled = editable && _document is not null;
        NewDraftButton.IsEnabled = editable;
        CreateDraftButton.IsEnabled = editable;
        ReloadButton.IsEnabled = !_busy;
        DraftTitleBox.IsReadOnly = _busy;
        LatexSourceBox.IsReadOnly = _busy;
        SectionContentBox.IsReadOnly = _busy;
        DraftList.IsEnabled = !_busy;
        SectionList.IsEnabled = !_busy;

        // Typesetting deliberately stays usable while the draft is being edited: the preview is a
        // snapshot of the source at compile time, not a live rendering of unsaved edits.
        CompileButton.IsEnabled = !_busy && !_previewCompiling && _document is not null && _latexAvailable;
        DetectEngineButton.IsEnabled = !_busy && !_previewCompiling;
        CompileProgress.IsActive = _previewCompiling;
        CompileProgress.Visibility = _previewCompiling ? Visibility.Visible : Visibility.Collapsed;
    }

    // ---------------------------------------------------------------------------------------
    // Event handlers
    // ---------------------------------------------------------------------------------------

    private async void OnDraftSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressDraftSelection || _busy)
        {
            return;
        }

        if (DraftList.SelectedItem is not DraftListItem item)
        {
            return;
        }

        if (string.Equals(item.Id, _draftId, StringComparison.Ordinal))
        {
            return;
        }

        if (_dirty)
        {
            // Switching would silently discard edits, so keep the current draft selected and say so.
            _suppressDraftSelection = true;
            try
            {
                DraftList.SelectedItem = _drafts.FirstOrDefault(draft =>
                    string.Equals(draft.Id, _draftId, StringComparison.Ordinal));
            }
            finally
            {
                _suppressDraftSelection = false;
            }

            SaveStatusText.Text = "这份草稿有未保存修改；请先保存或重新加载，再切换草稿。";
            return;
        }

        await LoadSelectedDraftAsync(item.Id);
    }

    private void OnSectionSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressSectionSelection || _suppressEditors)
        {
            return;
        }

        if (SectionList.SelectedItem is not DraftSectionItem item)
        {
            return;
        }

        _suppressEditors = true;
        try
        {
            SectionHeadingText.Text = $"章节正文 · {item.Title}";
            SectionContentBox.Text = item.Content;
        }
        finally
        {
            _suppressEditors = false;
        }
    }

    private void OnDraftTitleChanged(object sender, TextChangedEventArgs e)
    {
        if (_suppressEditors)
        {
            return;
        }

        MarkDirty();
    }

    private void OnLatexSourceChanged(object sender, TextChangedEventArgs e)
    {
        if (_suppressEditors)
        {
            return;
        }

        MarkDirty();
    }

    private void OnSectionContentChanged(object sender, TextChangedEventArgs e)
    {
        if (_suppressEditors)
        {
            return;
        }

        if (SectionList.SelectedItem is DraftSectionItem item)
        {
            item.SetContent(SectionContentBox.Text);
        }

        MarkDirty();
    }

    private void OnLatexTabClick(object sender, RoutedEventArgs e) => ApplyTab(CabinTab.Latex);

    private void OnSectionTabClick(object sender, RoutedEventArgs e) => ApplyTab(CabinTab.Sections);

    private async void OnPreviewTabClick(object sender, RoutedEventArgs e)
    {
        ApplyTab(CabinTab.Preview);
        if (!_latexStatusChecked && !_latexStatusChecking)
        {
            await RefreshLatexStatusAsync();
        }
    }

    private async void OnReloadClick(object sender, RoutedEventArgs e)
    {
        if (_busy)
        {
            return;
        }

        _dirty = false;
        await LoadDraftListAsync(_draftId);
    }

    private async void OnSaveDraftClick(object sender, RoutedEventArgs e) => await SaveDraftAsync();

    private async void OnCreateDraftClick(object sender, RoutedEventArgs e) => await CreateBlankDraftAsync();

    private async void OnNoticeActionClick(object sender, RoutedEventArgs e)
    {
        var command = _noticeCommand;
        _noticeCommand = NoticeCommand.None;
        ClearNotice();

        if (command == NoticeCommand.RetryProbe)
        {
            try
            {
                App.Core.Probe();
            }
            catch
            {
                // A failed probe just leaves the next drafts call to report the real reason.
            }

            _unsupported = false;
        }

        _dirty = false;
        await LoadDraftListAsync(_draftId);
    }

    // ---------------------------------------------------------------------------------------
    // Typesetting preview (M3.1: latex.status / latex.compile, local Tectonic)
    // ---------------------------------------------------------------------------------------

    private async Task RefreshLatexStatusAsync()
    {
        if (_latexStatusChecking)
        {
            return;
        }

        _latexStatusChecking = true;
        PreviewStatusText.Text = "正在检测排版引擎…";
        PreviewDetailText.Text = "查询 NativeCore 是否能在本机找到 Tectonic。";
        PreviewSetupBorder.Visibility = Visibility.Collapsed;
        CompileButton.IsEnabled = false;

        try
        {
            var status = await Task.Run(() => App.Core.GetLatexStatus());
            _latexStatusChecked = true;
            _latexAvailable = status.Available;

            if (status.Available)
            {
                PreviewStatusText.Text = "排版引擎可用";
                var parts = new List<string> { status.Engine ?? "tectonic" };
                if (!string.IsNullOrWhiteSpace(status.Binary))
                {
                    parts.Add(status.Binary);
                }

                if (!string.IsNullOrWhiteSpace(status.CacheDir))
                {
                    parts.Add("缓存 " + status.CacheDir);
                }

                PreviewDetailText.Text = string.Join(" · ", parts) +
                                         (_hasGoodPreview ? string.Empty : "。点击「编译预览」生成 PDF。");
            }
            else
            {
                PreviewStatusText.Text = "排版引擎不可用";
                PreviewDetailText.Text = "LaTeX 源码仍可编辑和保存；这里不会生成伪造的 PDF 预览。";
                var reason = string.IsNullOrWhiteSpace(status.Reason)
                    ? "核心没有找到可用的 Tectonic 二进制。"
                    : status.Reason;
                ShowEngineSetup(
                    "排版引擎不可用",
                    reason + " 开发环境可设置 SCIARK_TECTONIC（tectonic.exe 绝对路径）与 " +
                    "SCIARK_TECTONIC_CACHE（缓存目录），然后点「重新检测引擎」。核心按 " +
                    "SCIARK_TECTONIC → PATH 的顺序查找 tectonic。",
                    isError: false);
            }
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl")
        {
            _latexStatusChecked = true;
            _latexAvailable = false;
            var version = NativeCoreClient.ReadNativeVersionString() ?? "未知版本";
            PreviewStatusText.Text = "当前核心还不支持 latex.status";
            PreviewDetailText.Text = "源码仍可编辑和保存；需要包含 M3.1 排版接口的核心。";
            ShowEngineSetup(
                "当前核心还没有排版接口",
                $"本机 NativeCore（{version}）不认识 latex.status / latex.compile。换成 M3.1 核心后" +
                "即可使用真实编译预览；本页不会伪造 PDF。",
                isError: false);
        }
        catch (NativeCoreUnavailableException ex)
        {
            _latexStatusChecked = true;
            _latexAvailable = false;
            PreviewStatusText.Text = "NativeCore 未部署";
            PreviewDetailText.Text = "找不到原生核心，无法调用排版接口。";
            ShowEngineSetup("NativeCore 未部署", Shorten(ex.Message, 360), isError: true);
        }
        catch (Exception ex)
        {
            _latexStatusChecked = true;
            _latexAvailable = false;
            PreviewStatusText.Text = "无法检测排版引擎";
            PreviewDetailText.Text = "源码仍可编辑和保存；检测错误：" + Shorten(ex.Message, 240);
            ShowEngineSetup("无法检测排版引擎", Shorten(ex.Message, 420), isError: true);
        }
        finally
        {
            _latexStatusChecking = false;
            SetBusyUi();
        }
    }

    private async Task CompilePreviewAsync()
    {
        if (_busy || _previewCompiling || _projectId is null || _document is null)
        {
            return;
        }

        if (!_latexStatusChecked)
        {
            await RefreshLatexStatusAsync();
        }

        if (!_latexAvailable)
        {
            PreviewStatusText.Text = "排版引擎不可用";
            PreviewDetailText.Text = "先按上面的提示配置本机 Tectonic，再点「重新检测引擎」；草稿仍可正常保存。";
            return;
        }

        var source = LatexSourceBox.Text ?? string.Empty;
        if (string.IsNullOrWhiteSpace(source))
        {
            PreviewStatusText.Text = "无法编译";
            PreviewDetailText.Text = "LaTeX 源码为空。先写一些内容再编译；没有生成任何 PDF。";
            return;
        }

        _previewCompiling = true;
        SetBusyUi();
        PreviewErrorText.Text = string.Empty;
        PreviewStatusText.Text = "正在排版…";
        PreviewDetailText.Text = "本机 Tectonic 正在编译；源码不会离开这台机器。";

        try
        {
            var result = await Task.Run(() => CompileWithWritableTemp(source, _draftId));
            var duration = result.DurationMs is long ms ? $"{ms / 1000.0:0.0} 秒" : "未知耗时";

            if (result.Compiled && !string.IsNullOrWhiteSpace(result.PdfBase64))
            {
                byte[] pdf;
                try
                {
                    pdf = Convert.FromBase64String(result.PdfBase64);
                }
                catch (FormatException ex)
                {
                    throw new NativeCoreInvocationException(0, "核心返回的 PDF 不是有效的 base64。", string.Empty, ex);
                }

                var path = WritePreviewTempFile(pdf);
                _hasGoodPreview = true;
                _lastGoodPreviewAt = DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture);
                ShowPreviewFile(path, result.Engine);
                PreviewStatusText.Text = "排版成功";
                PreviewDetailText.Text = $"引擎 {result.Engine ?? "tectonic"} · {duration} · PDF " +
                                         $"{FormatBytes(pdf.Length)} · 编译于 {_lastGoodPreviewAt}";
                UpdateLog(result, autoOpen: false);
            }
            else
            {
                ShowCompileFailure(result, duration);
            }
        }
        catch (NativeCoreException ex) when (ex.Code == "engine_unavailable")
        {
            _latexAvailable = false;
            _latexStatusChecked = true;
            var reason = ex.ErrorData is { ValueKind: System.Text.Json.JsonValueKind.Object } data &&
                         data.TryGetProperty("reason", out var reasonElement) &&
                         reasonElement.ValueKind == System.Text.Json.JsonValueKind.String
                ? reasonElement.GetString()
                : null;
            PreviewStatusText.Text = "排版引擎不可用";
            PreviewDetailText.Text = _hasGoodPreview
                ? $"引擎问题导致本次没有生成 PDF；仍显示上次成功预览（{_lastGoodPreviewAt}）。"
                : "引擎问题导致本次没有生成 PDF；还没有可显示的预览。";
            ShowEngineSetup(
                "排版引擎不可用",
                (string.IsNullOrWhiteSpace(reason) ? ex.Message : reason) +
                " 源码仍可编辑和保存；配置 Tectonic 后点「重新检测引擎」。",
                isError: false);
        }
        catch (NativeCoreException ex) when (ex.Code == "compile_timeout")
        {
            PreviewStatusText.Text = "排版超时";
            PreviewDetailText.Text = _hasGoodPreview
                ? $"核心在 75 秒内没有完成编译；仍显示上次成功预览（{_lastGoodPreviewAt}）。"
                : "核心在 75 秒内没有完成编译；还没有可显示的预览。可以简化文档后重试。";
            PreviewErrorText.Text = Shorten(ex.Message, 240);
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl")
        {
            _latexAvailable = false;
            _latexStatusChecked = true;
            PreviewStatusText.Text = "当前核心还不支持 latex.compile";
            PreviewDetailText.Text = "源码仍可编辑和保存；需要包含 M3.1 排版接口的核心。";
            ShowEngineSetup(
                "当前核心还没有排版接口",
                "latex.compile 不在这个核心的方法表里；本页不会伪造 PDF。",
                isError: false);
        }
        catch (Exception ex)
        {
            PreviewStatusText.Text = "排版失败";
            PreviewDetailText.Text = _hasGoodPreview
                ? $"本次编译出错；仍显示上次成功预览（{_lastGoodPreviewAt}）。"
                : "本次编译出错；还没有可显示的预览。";
            PreviewErrorText.Text = Shorten(ex.Message, 360);
        }
        finally
        {
            _previewCompiling = false;
            SetBusyUi();
        }
    }

    // The shared core creates its Tectonic output directory below the process temp directory.
    // Some Windows security setups deny fresh directories outside the app's own data area to
    // desktop binaries, so the P/Invoke call is made with TMP/TEMP pointed at a writable
    // per-app scratch directory and restored immediately after. Candidates are tried from the
    // most data-local to the most general; the first writable one wins.
    private static string ResolveCompileTempRoot()
    {
        var candidates = new List<string>();
        var dataDir = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
        if (!string.IsNullOrWhiteSpace(dataDir))
        {
            candidates.Add(Path.Combine(dataDir, "native-temp"));
        }
        candidates.Add(Path.Combine(AppContext.BaseDirectory, "native-temp"));
        candidates.Add(Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "SciArk",
            "native-temp"));

        foreach (var candidate in candidates)
        {
            try
            {
                Directory.CreateDirectory(candidate);
                return candidate;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Try the next candidate; the final failure below carries the real hint.
            }
        }

        throw new IOException(
            "找不到可写的排版临时目录。请设置 SCIARK_DATA_DIR 指向可写目录后重试。");
    }

    private static LatexCompileResult CompileWithWritableTemp(string source, string? draftId)
    {
        string? previousTmp = null;
        string? previousTemp = null;
        try
        {
            var tempRoot = ResolveCompileTempRoot();
            previousTmp = Environment.GetEnvironmentVariable("TMP");
            previousTemp = Environment.GetEnvironmentVariable("TEMP");
            Environment.SetEnvironmentVariable("TMP", tempRoot);
            Environment.SetEnvironmentVariable("TEMP", tempRoot);
            return App.Core.CompileLatex(source, draftId);
        }
        finally
        {
            Environment.SetEnvironmentVariable("TMP", previousTmp);
            Environment.SetEnvironmentVariable("TEMP", previousTemp);
        }
    }

    private void ShowCompileFailure(LatexCompileResult result, string duration)
    {
        var errors = result.Errors ?? [];
        var errorText = errors.Count == 0
            ? "核心没有解析出带行号的错误；展开编译日志查看完整输出。"
            : string.Join(Environment.NewLine, errors.Take(8).Select(error => "• " + error.DisplayLine));
        if (errors.Count > 8)
        {
            errorText += Environment.NewLine + $"…另有 {errors.Count - 8} 个错误，见完整日志。";
        }

        PreviewStatusText.Text = "排版失败";
        PreviewDetailText.Text = _hasGoodPreview
            ? $"本次没有生成 PDF；仍显示上次成功预览（{_lastGoodPreviewAt}）。耗时 {duration}。"
            : $"本次没有生成 PDF；还没有可显示的预览。耗时 {duration}。";
        PreviewErrorText.Text = errorText;
        UpdateLog(result, autoOpen: true);
    }

    private void UpdateLog(LatexCompileResult result, bool autoOpen)
    {
        var log = result.Log ?? string.Empty;
        var hasLog = !string.IsNullOrWhiteSpace(log);
        ToggleLogButton.Visibility = hasLog ? Visibility.Visible : Visibility.Collapsed;
        CompileLogBox.Text = hasLog ? log : "（核心没有返回编译日志）";

        if (hasLog && autoOpen && !_logVisible)
        {
            SetLogVisibility(true);
        }
        else if (!hasLog)
        {
            SetLogVisibility(false);
        }
    }

    private void SetLogVisibility(bool visible)
    {
        _logVisible = visible;
        LogPanel.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        ToggleLogButton.Content = visible ? "收起编译日志" : "查看编译日志";
    }

    private void ShowEngineSetup(string title, string text, bool isError)
    {
        PreviewSetupBorder.Background = ResourceBrush(isError ? "RedSoftBrush" : "GoldSoftBrush");
        PreviewSetupBorder.BorderBrush = ResourceBrush(isError ? "RedBrush" : "GoldBrush");
        PreviewSetupTitle.Text = title;
        PreviewSetupText.Text = text;
        PreviewSetupBorder.Visibility = Visibility.Visible;
    }

    private string WritePreviewTempFile(byte[] bytes)
    {
        // %TEMP% is not always writable for desktop binaries on hardened Windows setups, so the
        // preview PDF lives next to the compilation scratch space and is still cleaned on unload.
        var directory = Path.Combine(ResolveCompileTempRoot(), "preview");
        Directory.CreateDirectory(directory);
        var path = Path.Combine(
            directory,
            $"sciark-preview-{DateTime.Now:yyyyMMdd-HHmmss}-{Guid.NewGuid():N}.pdf");
        File.WriteAllBytes(path, bytes);
        _previewTempFiles.Add(path);
        return path;
    }

    private void ShowPreviewFile(string path, string? engine)
    {
        var previous = _previewTempPath;
        _previewTempPath = path;
        PreviewEmptyPanel.Visibility = Visibility.Collapsed;
        PreviewWebView.Visibility = Visibility.Visible;

        try
        {
            // WebView2's built-in PDF viewer needs a file URI, not a data: URL; very large PDFs also
            // stay out of the UI state this way.
            PreviewWebView.Source = new Uri(path);
        }
        catch (Exception ex)
        {
            _hasGoodPreview = false;
            PreviewWebView.Visibility = Visibility.Collapsed;
            PreviewEmptyPanel.Visibility = Visibility.Visible;
            PreviewDetailText.Text = "无法把 PDF 交给 WebView2：" + Shorten(ex.Message, 180);
            PreviewErrorText.Text = engine is null ? string.Empty : $"引擎 {engine} 已生成 PDF，但预览控件不可用。";
        }

        if (previous is not null && !string.Equals(previous, path, StringComparison.OrdinalIgnoreCase))
        {
            // The WebView2 PDF viewer may still hold the previous file; a failed delete is retried
            // in OnWritingCabinUnloaded and never breaks the current preview.
            TryDeletePreviewFile(previous);
        }
    }

    private void ResetPreview()
    {
        TryDeletePreviewFile(_previewTempPath);
        _previewTempPath = null;
        _hasGoodPreview = false;
        _lastGoodPreviewAt = null;
        _previewTempFiles.RemoveAll(path => !File.Exists(path));

        PreviewWebView.Visibility = Visibility.Collapsed;
        try
        {
            PreviewWebView.CoreWebView2?.Navigate("about:blank");
        }
        catch
        {
            // A failing navigation while resetting is not worth surfacing.
        }

        PreviewEmptyPanel.Visibility = Visibility.Visible;
        PreviewStatusText.Text = "排版预览";
        PreviewDetailText.Text = _latexStatusChecked && _latexAvailable
            ? "尚未编译；点击「编译预览」生成 PDF。"
            : "尚未编译。";
        PreviewErrorText.Text = string.Empty;
        ToggleLogButton.Visibility = Visibility.Collapsed;
        CompileLogBox.Text = string.Empty;
        SetLogVisibility(false);
    }

    private static void TryDeletePreviewFile(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return;
        }

        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch
        {
            // Best effort: the PDF viewer may still have the file open.
        }
    }

    private void CleanupStalePreviewFiles()
    {
        try
        {
            var directory = Path.Combine(ResolveCompileTempRoot(), "preview");
            if (!Directory.Exists(directory))
            {
                return;
            }
            foreach (var file in Directory.EnumerateFiles(directory, "sciark-preview-*.pdf"))
            {
                if (!string.Equals(file, _previewTempPath, StringComparison.OrdinalIgnoreCase))
                {
                    TryDeletePreviewFile(file);
                }
            }
        }
        catch (Exception)
        {
            // A preview left behind by a killed session is harmless; never block the cabin.
        }
    }

    private void OnWritingCabinUnloaded(object sender, RoutedEventArgs e)
    {
        try
        {
            PreviewWebView.CoreWebView2?.Navigate("about:blank");
        }
        catch
        {
            // Ignore teardown races.
        }

        foreach (var path in _previewTempFiles)
        {
            TryDeletePreviewFile(path);
        }

        _previewTempFiles.Clear();
        _previewTempPath = null;
        _hasGoodPreview = false;
    }

    private static string FormatBytes(long bytes) =>
        bytes >= 1024 * 1024
            ? $"{bytes / 1024.0 / 1024.0:0.0} MB"
            : $"{bytes / 1024.0:0} KB";

    private async void OnCompileClick(object sender, RoutedEventArgs e) => await CompilePreviewAsync();

    private async void OnDetectEngineClick(object sender, RoutedEventArgs e)
    {
        _latexStatusChecked = false;
        _latexAvailable = false;
        await RefreshLatexStatusAsync();
    }

    private void OnToggleLogClick(object sender, RoutedEventArgs e) => SetLogVisibility(!_logVisible);

    // ---------------------------------------------------------------------------------------
    // Formatting helpers
    // ---------------------------------------------------------------------------------------

    private static string BuildSavedLine(DraftDocument document)
    {
        var sections = document.Sections.Count;
        // The 0.4 contract puts wordCount on each section and omits a document-level count;
        // prefer the core-recomputed sum, then an explicit count, then the local estimate.
        var sectionCounts = document.Sections.Select(section => section.WordCount).ToList();
        var coreWords = document.WordCount
            ?? (sectionCounts.Count > 0 && sectionCounts.All(count => count is not null)
                ? sectionCounts.Sum(count => count!.Value)
                : null);
        var words = coreWords is int count
            ? $"{count} 字（核心）"
            : $"约 {EstimateWordCount(document)} 字（本地估算）";
        var line = $"已保存 {FormatTimestamp(document.UpdatedAt)} · {words} · {sections} 章节";
        if (!string.IsNullOrWhiteSpace(document.TemplateId))
        {
            line += $" · 模板 {document.TemplateId}";
        }

        return line;
    }

    private static int EstimateWordCount(DraftDocument document) =>
        document.Sections.Sum(section => DraftWordCounter.Count(section.Content)) +
        DraftWordCounter.Count(document.LatexSource);

    private static string FormatTimestamp(string? timestamp)
    {
        if (string.IsNullOrWhiteSpace(timestamp))
        {
            return "未知时间";
        }

        return DateTimeOffset.TryParse(
            timestamp,
            CultureInfo.InvariantCulture,
            DateTimeStyles.AssumeUniversal,
            out var parsed)
            ? parsed.ToLocalTime().ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)
            : timestamp;
    }

    private static string Shorten(string? text, int maxLength)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return string.Empty;
        }

        return text.Length <= maxLength ? text : text[..maxLength] + "…";
    }

    private static Brush ResourceBrush(string key) => (Brush)Application.Current.Resources[key];
}
