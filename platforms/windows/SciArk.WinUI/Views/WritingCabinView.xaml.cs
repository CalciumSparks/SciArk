using System.Collections.ObjectModel;
using System.Globalization;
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
/// This view intentionally does not compile LaTeX or render a PDF; the LaTeX source and the
/// structured sections are two stored representations, and the page says so in its header. When the
/// loaded core predates 0.4 the view shows an explicit "core not supported" notice and disables
/// saving instead of pretending an edit was persisted.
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
    private bool _latexTab = true;
    private NoticeCommand _noticeCommand = NoticeCommand.None;

    public WritingCabinView()
    {
        InitializeComponent();

        DraftList.ItemsSource = _drafts;
        SectionList.ItemsSource = _sections;
        ApplyTab(latex: true);
        ShowState(CabinState.Loading);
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
            _document = document;
            _draftId = document.Id;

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

    private void ApplyTab(bool latex)
    {
        _latexTab = latex;
        LatexEditorPanel.Visibility = latex ? Visibility.Visible : Visibility.Collapsed;
        SectionEditorPanel.Visibility = latex ? Visibility.Collapsed : Visibility.Visible;
        StyleTab(LatexTabButton, latex);
        StyleTab(SectionTabButton, !latex);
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

    private void OnLatexTabClick(object sender, RoutedEventArgs e) => ApplyTab(latex: true);

    private void OnSectionTabClick(object sender, RoutedEventArgs e) => ApplyTab(latex: false);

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
