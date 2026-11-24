using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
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

    // M3.2 drafting tools: templates, snapshots and citations. All three are loaded on demand and
    // every write still goes through the core — the view never keeps a shadow copy of history.
    private readonly ObservableCollection<DraftTemplateItem> _templates = new();
    private readonly ObservableCollection<DraftVersionItem> _versions = new();
    private readonly ObservableCollection<StoredPaperItem> _citationPapers = new();

    private string? _projectId;
    private string? _draftId;
    private DraftDocument? _document;
    private bool _loaded;
    private bool _busy;
    private bool _unsupported;
    private bool _dirty;

    // Autosave is a 1.5 s debounce; it never runs while a restore is in flight, while the page is
    // busy with another operation, or when the core does not understand drafts.save.
    private DispatcherQueueTimer? _autosaveTimer;
    private bool _autosaveRunning;
    private bool _restoring;
    private bool _templatesLoaded;
    private bool _templatesLoading;
    private bool _versionsLoading;
    private bool _citationLoading;

    // TextChanged fires for programmatic assignments too; this flag keeps those from marking the
    // draft dirty or clearing a freshly saved timestamp.
    private bool _suppressEditors;
    private bool _suppressDraftSelection;
    private bool _suppressSectionSelection;
    private bool _suppressVersionSelection;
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
    private readonly ObservableCollection<CitationListItem> _citationNodes = new();

    // M3.4 bibliography. The last core answer is kept only so "插入参考文献" inserts the exact block
    // the panel is showing; it is discarded on every draft switch and never written back implicitly.
    private readonly ObservableCollection<BibliographyEntryItem> _bibliography = new();
    private BibliographyResult? _bibliographyResult;
    private bool _bibliographyLoading;
    private bool _bibliographyUnavailable;

    public WritingCabinView()
    {
        InitializeComponent();

        DraftList.ItemsSource = _drafts;
        SectionList.ItemsSource = _sections;
        VersionList.ItemsSource = _versions;
        CitationPaperList.ItemsSource = _citationPapers;
        CitationNodeList.ItemsSource = _citationNodes;
        BibliographyList.ItemsSource = _bibliography;
        ApplyTab(CabinTab.Latex);
        ShowState(CabinState.Loading);
        UpdateBibliographyUi();

        _autosaveTimer = DispatcherQueue.CreateTimer();
        _autosaveTimer.Interval = TimeSpan.FromMilliseconds(1500);
        _autosaveTimer.IsRepeating = false;
        _autosaveTimer.Tick += OnAutosaveTick;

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
        StopAutosave();
        _restoring = false;
        _dirty = false;
        _versions.Clear();
        _citationPapers.Clear();
        _citationNodes.Clear();
        UpdateCitationNodeUi();
        _bibliography.Clear();
        _bibliographyResult = null;
        _bibliographyUnavailable = false;
        BibliographyStateText.Text = "drafts.bibliography 按 marker 首次出现的顺序列出文献，并生成可直接插入的 LaTeX 参考文献块。";
        UpdateBibliographyUi();
        CitationNodeStateText.Text = "插入的引用节点由 drafts.citations 保存；删除节点不会改动正文里的 marker。";
        StructuredCitationStateText.Text = "结构化引用写入 drafts.citations，并在光标处插入 [P#] marker。";
        VersionStateText.Text = "快照由当前草稿的标题、章节、LaTeX 源码和模板组成。";
        CitationStateText.Text = "从当前课题的文献库里选择文献，核心会生成 BibTeX 与参考文献块。";
        ToolStateText.Text = "停止输入 1.5 秒后自动保存；版本与参考文献都由 NativeCore 生成。";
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

            // Citation nodes are a separate read; the editor is already usable while they load.
            _ = LoadCitationsAsync(document.Id);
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
            await LoadCitationsAsync(document.Id);
            await LoadBibliographyAsync();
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

    /// <summary>
    /// Loads the M3.3 citation nodes of the open draft. The marker itself lives in the LaTeX source,
    /// so this list is the only place that can show which paper a [P#] points at.
    /// </summary>
    private async Task LoadCitationsAsync(string? draftId)
    {
        var projectId = _projectId;
        if (projectId is null || string.IsNullOrWhiteSpace(draftId))
        {
            _citationNodes.Clear();
            UpdateCitationNodeUi();
            return;
        }

        try
        {
            var result = await Task.Run(() => App.Core.GetCitations(projectId, draftId));
            if (_citationPapers.Count == 0 && !_citationLoading)
            {
                // Titles come from the paper library; without it the list can only show the paper id.
                await LoadCitationPapersAsync();
            }

            _citationNodes.Clear();
            foreach (var node in result.Citations)
            {
                _citationNodes.Add(new CitationListItem(node, TitleOfPaper(node.PaperId)));
            }

            UpdateCitationNodeUi();
        }
        catch (NativeCoreUnavailableException ex)
        {
            ClearCitationNodes("找不到 sciark_core.dll，无法读取结构化引用：" + Shorten(ex.Message, 160));
        }
        catch (NativeCoreException ex) when (IsUnavailableCode(ex.Code))
        {
            ClearCitationNodes($"当前核心还没有 M3.3 引用契约（{ex.Code}），需要 core 0.10.0；正文仍可正常编辑。");
        }
        catch (NativeCoreException ex)
        {
            ClearCitationNodes($"读取结构化引用失败（{ex.Code}）：{Shorten(ex.Message, 160)}");
        }
        catch (Exception ex)
        {
            ClearCitationNodes("读取结构化引用失败：" + Shorten(ex.Message, 160));
        }
    }

    private void ClearCitationNodes(string state)
    {
        _citationNodes.Clear();
        UpdateCitationNodeUi();
        CitationNodeStateText.Text = state;
    }

    private void UpdateCitationNodeUi()
    {
        CitationNodeCountText.Text = $"{_citationNodes.Count} 条";
        CitationNodeStateText.Text = _citationNodes.Count == 0
            ? "还没有结构化引用节点：在「插入引用」里选文献，再点「插入 [P#]」。"
            : "插入的 marker 与节点分开保存：改正文不会改节点，删节点也不会改正文。";
    }

    // ---------------------------------------------------------------------------------------
    // M3.4 bibliography (drafts.bibliography / drafts.renumberCitations)
    // ---------------------------------------------------------------------------------------

    /// <summary>
    /// Reads drafts.bibliography for the open draft. The core owns ordering (first marker
    /// appearance), author truncation, LaTeX escaping and the placeholder for missing titles; this
    /// view only renders the result and keeps it for the "insert" button.
    /// </summary>
    private async Task LoadBibliographyAsync()
    {
        var projectId = _projectId;
        var draftId = _document?.Id;

        _bibliography.Clear();
        _bibliographyResult = null;
        UpdateBibliographyUi();

        if (projectId is null || string.IsNullOrWhiteSpace(draftId) || _bibliographyLoading)
        {
            BibliographyStateText.Text = "先打开一个草稿，再读取参考文献。";
            return;
        }

        _bibliographyLoading = true;
        UpdateBibliographyUi();
        BibliographyStateText.Text = "正在调用 drafts.bibliography…";
        try
        {
            var result = await Task.Run(() => App.Core.GetBibliography(projectId, draftId));
            _bibliographyResult = result;
            _bibliographyUnavailable = false;
            foreach (var entry in result.Entries)
            {
                var missing = result.MissingPapers.Contains(entry.PaperId, StringComparer.Ordinal);
                _bibliography.Add(new BibliographyEntryItem(entry, missing));
            }

            BibliographyStateText.Text = result.Entries.Count == 0
                ? "这份草稿没有可列出的文献：先在「插入引用」里插入 [P#] marker，或添加结构化引用节点。"
                : $"已按 marker 首次出现排序；{result.Entries.Count} 条文献"
                  + (result.MissingPapers.Count == 0
                      ? "，元数据完整。"
                      : $"，其中 {result.MissingPapers.Count} 条缺少标题，插入时会用文献 id 占位。");
        }
        catch (NativeCoreUnavailableException)
        {
            _bibliographyUnavailable = true;
            BibliographyStateText.Text = "找不到 sciark_core.dll，无法生成参考文献；正文仍可正常编辑。";
        }
        catch (NativeCoreException ex) when (IsUnavailableCode(ex.Code))
        {
            _bibliographyUnavailable = true;
            BibliographyStateText.Text =
                $"内核版本较旧，需 0.11.0（{ex.Code}）：参考文献面板暂不可用，正文与引用编辑不受影响。";
        }
        catch (NativeCoreException ex)
        {
            _bibliographyUnavailable = true;
            BibliographyStateText.Text = $"读取参考文献失败（{ex.Code}）：{Shorten(ex.Message, 160)}";
        }
        catch (Exception ex)
        {
            _bibliographyUnavailable = true;
            BibliographyStateText.Text = "读取参考文献失败：" + Shorten(ex.Message, 160);
        }
        finally
        {
            _bibliographyLoading = false;
            UpdateBibliographyUi();
        }
    }

    private void UpdateBibliographyUi()
    {
        BibliographyCountText.Text = $"{_bibliography.Count} 条";
        var hasDraft = _document is not null;
        RefreshBibliographyButton.IsEnabled = !_busy && !_bibliographyLoading && hasDraft;
        InsertBibliographyButton.IsEnabled =
            !_busy && !_unsupported && hasDraft && !_bibliographyLoading && _bibliography.Count > 0;
        RenumberCitationsButton.IsEnabled = !_busy && !_unsupported && hasDraft && !_bibliographyLoading;
    }

    private async void OnRefreshBibliographyClick(object sender, RoutedEventArgs e) => await LoadBibliographyAsync();

    /// <summary>
    /// Appends the core-rendered bibliography to the LaTeX source. Existing \bibitem keys are never
    /// repeated: a source that already carries the block only receives the entries it is missing.
    /// </summary>
    private void OnInsertBibliographyClick(object sender, RoutedEventArgs e)
    {
        if (_projectId is null || _document is null || _busy)
        {
            return;
        }

        if (_bibliographyUnavailable || _bibliographyResult is null)
        {
            BibliographyStateText.Text = "参考文献还没有读取成功，先点「刷新参考文献」。";
            return;
        }

        var result = _bibliographyResult;
        var entries = result.Entries;
        if (entries.Count == 0)
        {
            BibliographyStateText.Text = "没有可插入的文献条目：这份草稿里还没有 [P#] marker 或引用节点。";
            return;
        }

        var source = LatexSourceBox.Text ?? string.Empty;
        var existingKeys = new HashSet<string>(
            BibitemPattern.Matches(source).Select(match => match.Groups[1].Value),
            StringComparer.Ordinal);
        var missing = entries.Where(entry => !existingKeys.Contains(KeyOfBibliographyEntry(entry))).ToList();
        if (missing.Count == 0)
        {
            BibliographyStateText.Text =
                $"参考文献块已经包含全部 {entries.Count} 条 \\bibitem，没有重复插入，源码未改动。";
            return;
        }

        var hasBlock = source.Contains("\\begin{thebibliography}", StringComparison.Ordinal);
        string updated;
        int caret;
        if (hasBlock)
        {
            var blocks = ParseBibitemBlocks(result.Latex);
            var additions = new List<string>();
            foreach (var entry in missing)
            {
                var key = KeyOfBibliographyEntry(entry);
                var existingBlock = blocks
                    .Where(block => string.Equals(block.Key, key, StringComparison.Ordinal))
                    .Select(block => block.Text)
                    .FirstOrDefault();
                additions.Add(string.IsNullOrWhiteSpace(existingBlock)
                    ? $"\\bibitem{{{key}}}\n{entry.Text}"
                    : existingBlock!);
            }

            var addition = string.Join("\n", additions);
            var end = source.LastIndexOf("\\end{thebibliography}", StringComparison.Ordinal);
            if (end < 0)
            {
                updated = source.TrimEnd() + "\n" + addition + "\n";
                caret = updated.Length;
            }
            else
            {
                updated = source.Insert(end, addition + "\n");
                caret = end + addition.Length + 1;
            }
        }
        else
        {
            var block = result.Latex?.Trim() ?? string.Empty;
            if (!block.Contains("\\begin{thebibliography}", StringComparison.Ordinal))
            {
                block = "\\begin{thebibliography}{99}\n"
                        + string.Join("\n", entries.Select(entry =>
                            $"\\bibitem{{{KeyOfBibliographyEntry(entry)}}}\n{entry.Text}"))
                        + "\n\\end{thebibliography}";
            }

            var addition = "\\section*{参考文献}\n" + block + "\n\n";
            var documentEnd = source.LastIndexOf("\\end{document}", StringComparison.Ordinal);
            if (documentEnd >= 0)
            {
                updated = source.Insert(documentEnd, addition);
                caret = documentEnd + addition.Length;
            }
            else
            {
                updated = source.TrimEnd() + "\n\n" + addition;
                caret = updated.Length;
            }
        }

        _suppressEditors = true;
        try
        {
            LatexSourceBox.Text = updated;
            LatexSourceBox.SelectionStart = Math.Clamp(caret, 0, updated.Length);
            LatexSourceBox.SelectionLength = 0;
        }
        finally
        {
            _suppressEditors = false;
        }

        ApplyTab(CabinTab.Latex);
        LatexSourceBox.Focus(FocusState.Programmatic);
        MarkDirty();

        var missingNote = result.MissingPapers.Count == 0
            ? string.Empty
            : $"其中 {result.MissingPapers.Count} 条缺少标题，已用文献 id 占位。";
        BibliographyStateText.Text = hasBlock
            ? $"已补充 {missing.Count} 条 \\bibitem（共 {entries.Count} 条），已有的条目没有重复插入。{missingNote}"
            : $"已插入参考文献块（{entries.Count} 条文献），并补上 \\section*{{参考文献}} 标题。{missingNote}";
        ToolStateText.Text = "参考文献已写入 LaTeX 源码；继续编辑 1.5 秒后自动保存，也可以立即保存。";
    }

    /// <summary>
    /// Rewrites the [P#] markers through drafts.renumberCitations and saves only after the user
    /// confirmed. Orphan markers are reported as a notice; no text is ever deleted for them.
    /// </summary>
    private async void OnRenumberCitationsClick(object sender, RoutedEventArgs e)
    {
        var projectId = _projectId;
        var document = _document;
        if (projectId is null || document is null || _busy)
        {
            return;
        }

        var confirm = new ContentDialog
        {
            Title = "重新编号引用",
            Content = new TextBlock
            {
                Text = "按 marker 在 LaTeX 源码里首次出现的顺序，把 [P#] 连续重编号（从 1 开始），再写回源码并保存草稿。\n\n"
                       + "\\cite、链接和代码块里的内容不会被改动；孤立的 marker 只提示，不删除任何文字。",
                TextWrapping = TextWrapping.Wrap
            },
            PrimaryButtonText = "重新编号",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary)
        {
            BibliographyStateText.Text = "已取消重新编号，源码没有改动。";
            return;
        }

        _busy = true;
        SetBusyUi();
        RenumberResult result;
        try
        {
            var source = LatexSourceBox.Text ?? string.Empty;
            result = await Task.Run(() => App.Core.RenumberCitations(projectId, document.Id, source));
        }
        catch (NativeCoreUnavailableException)
        {
            BibliographyStateText.Text = "找不到 sciark_core.dll，无法重新编号；源码没有改动。";
            return;
        }
        catch (NativeCoreException ex) when (IsUnavailableCode(ex.Code))
        {
            BibliographyStateText.Text =
                $"内核版本较旧，需 0.11.0（{ex.Code}）：引用重编号暂不可用，源码没有改动。";
            return;
        }
        catch (NativeCoreException ex)
        {
            BibliographyStateText.Text =
                $"重新编号失败（{ex.Code}）：{Shorten(ex.Message, 160)}；源码没有改动。";
            return;
        }
        catch (Exception ex)
        {
            BibliographyStateText.Text = "重新编号失败：" + Shorten(ex.Message, 160) + "；源码没有改动。";
            return;
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }

        if (result.Changed)
        {
            _suppressEditors = true;
            try
            {
                LatexSourceBox.Text = result.Text;
            }
            finally
            {
                _suppressEditors = false;
            }

            ApplyTab(CabinTab.Latex);
            MarkDirty();
            await SaveDraftAsync();

            var sample = string.Join("、", result.Mapping.Take(6).Select(map => $"P{map.From}→P{map.To}"));
            var more = result.Mapping.Count > 6 ? " 等" : string.Empty;
            BibliographyStateText.Text = result.Mapping.Count == 0
                ? "核心返回了改写后的文本（mapping 为空），源码已按返回结果更新并保存。"
                : $"已重编号 {result.Mapping.Count} 条引用（{sample}{more}），源码已写回并保存。";
            ToolStateText.Text = "重新编号只改 [P#] 的数字；\\cite、链接和代码块里的内容保持原样。";
        }
        else
        {
            BibliographyStateText.Text = "编号已经连续，核心没有返回需要改写的文本，源码未改动。";
        }

        if (result.Orphans.Count > 0)
        {
            var listed = string.Join("、", result.Orphans.Take(8));
            var tail = result.Orphans.Count > 8 ? $" 等 {result.Orphans.Count} 个" : string.Empty;
            ShowNotice(
                "GoldSoftBrush",
                "GoldBrush",
                "有孤立引用标记",
                $"{listed}{tail} 出现在正文里，但草稿的引用节点中没有对应文献。文字没有被删除，请手工确认后再保存。",
                "知道了",
                NoticeCommand.None);
            ToolStateText.Text = "孤立的 [P#] 只做提示，没有删除任何文字；请确认后再手工处理。";
        }
    }

    /// <summary>The \bibitem key the core would use: the node key, or p&lt;paperId&gt; as fallback.</summary>
    private static string KeyOfBibliographyEntry(BibliographyEntry entry) =>
        string.IsNullOrWhiteSpace(entry.Key) ? "p" + entry.PaperId : entry.Key!;

    private string? TitleOfPaper(string? paperId)
    {
        if (string.IsNullOrWhiteSpace(paperId))
        {
            return null;
        }

        return _citationPapers
            .FirstOrDefault(paper => string.Equals(paper.Id, paperId, StringComparison.Ordinal))
            ?.Title;
    }

    private static bool IsUnavailableCode(string? code) =>
        code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented";

    private async void OnInsertStructuredCitationClick(object sender, RoutedEventArgs e)
    {
        var selected = CitationPaperList.SelectedItems
            .OfType<StoredPaperItem>()
            .Select(paper => paper.Paper.Id)
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .Distinct(StringComparer.Ordinal)
            .ToList();
        if (selected.Count == 0)
        {
            StructuredCitationStateText.Text = "先在列表里选至少一篇文献（按住 Ctrl 或 Shift 多选）。";
            return;
        }

        var projectId = _projectId;
        var draftId = _document?.Id;
        if (projectId is null || string.IsNullOrWhiteSpace(draftId))
        {
            StructuredCitationStateText.Text = "先打开一个草稿，再插入结构化引用。";
            return;
        }

        var locator = (CitationLocatorBox.Text ?? string.Empty).Trim();
        var prefix = (CitationPrefixBox.Text ?? string.Empty).Trim();
        var suffix = (CitationSuffixBox.Text ?? string.Empty).Trim();
        if (locator.Length > 200 || prefix.Length > 200 || suffix.Length > 200)
        {
            StructuredCitationStateText.Text = "定位与前后缀各最多 200 个字符。";
            return;
        }

        StructuredCitationStateText.Text = "正在写入引用节点…";
        var markers = new List<string>();
        try
        {
            foreach (var paperId in selected)
            {
                var response = await Task.Run(() => App.Core.SaveCitation(
                    projectId,
                    draftId,
                    new CitationSaveRequest
                    {
                        PaperId = paperId,
                        Locator = locator,
                        Prefix = prefix,
                        Suffix = suffix
                    }));
                var marker = response.Citation?.Marker;
                if (!string.IsNullOrWhiteSpace(marker))
                {
                    markers.Add(marker.Trim());
                }
            }
        }
        catch (NativeCoreException ex) when (IsUnavailableCode(ex.Code))
        {
            StructuredCitationStateText.Text =
                $"当前核心还没有 drafts.saveCitation（{ex.Code}），需要 core 0.10.0；可以继续用 \\cite 引用。";
            return;
        }
        catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "not_found")
        {
            StructuredCitationStateText.Text = $"核心拒绝了这条引用节点（{ex.Code}）：{Shorten(ex.Message, 160)}";
            return;
        }
        catch (Exception ex)
        {
            StructuredCitationStateText.Text = "写入结构化引用失败：" + Shorten(ex.Message, 160);
            return;
        }

        if (markers.Count == 0)
        {
            StructuredCitationStateText.Text = "核心返回了引用节点但没有 marker；列表已刷新。";
            await LoadCitationsAsync(draftId);
            return;
        }

        InsertStructuredMarkers(markers);
        await LoadCitationsAsync(draftId);
        StructuredCitationStateText.Text = $"已写入 {markers.Count} 条节点：{string.Join(" ", markers)}";
        CitationFlyout.Hide();
    }

    /// <summary>
    /// Inserts the markers returned by the core at the caret. The core owns the [P#] numbering,
    /// so the client never invents a marker of its own.
    /// </summary>
    private void InsertStructuredMarkers(IReadOnlyList<string> markers)
    {
        var source = LatexSourceBox.Text ?? string.Empty;
        var caret = Math.Clamp(LatexSourceBox.SelectionStart, 0, source.Length);
        if (caret == 0 && LatexSourceBox.SelectionLength == 0 && source.Length > 0)
        {
            var bodyEnd = source.LastIndexOf("\\end{document}", StringComparison.Ordinal);
            caret = bodyEnd >= 0 ? bodyEnd : source.Length;
        }

        var needsLeadingSpace = caret > 0 && !char.IsWhiteSpace(source[caret - 1]);
        var inserted = (needsLeadingSpace ? " " : string.Empty) + string.Join(" ", markers) + " ";
        var updated = source.Insert(caret, inserted);

        _suppressEditors = true;
        try
        {
            LatexSourceBox.Text = updated;
            LatexSourceBox.SelectionStart = caret + inserted.Length;
            LatexSourceBox.SelectionLength = 0;
        }
        finally
        {
            _suppressEditors = false;
        }

        ApplyTab(CabinTab.Latex);
        LatexSourceBox.Focus(FocusState.Programmatic);
        MarkDirty();
    }

    private async void OnDeleteCitationClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string id }
            || string.IsNullOrWhiteSpace(id)
            || _projectId is null
            || _document?.Id is not { Length: > 0 } draftId)
        {
            return;
        }

        var projectId = _projectId;
        try
        {
            var result = await Task.Run(() => App.Core.DeleteCitation(projectId, draftId, id));
            _citationNodes.Clear();
            foreach (var node in result.Citations)
            {
                _citationNodes.Add(new CitationListItem(node, TitleOfPaper(node.PaperId)));
            }

            UpdateCitationNodeUi();
            CitationNodeStateText.Text = result.Deleted
                ? "已删除引用节点；正文里的 marker 需要自己删。"
                : "这条节点已经不存在，列表已刷新。";
        }
        catch (NativeCoreException ex) when (IsUnavailableCode(ex.Code))
        {
            CitationNodeStateText.Text = $"当前核心还没有 drafts.deleteCitation（{ex.Code}），需要 core 0.10.0。";
        }
        catch (NativeCoreException ex)
        {
            CitationNodeStateText.Text = $"删除引用节点失败（{ex.Code}）：{Shorten(ex.Message, 160)}";
        }
        catch (Exception ex)
        {
            CitationNodeStateText.Text = "删除引用节点失败：" + Shorten(ex.Message, 160);
        }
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

        StopAutosave();
        _busy = true;
        SetBusyUi();
        ClearNotice();
        SaveStatusText.Text = "正在保存…";

        var request = BuildSaveRequest();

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

    /// <summary>The live editor contents as a drafts.save payload; shared by manual and auto save.</summary>
    private DraftSaveRequest BuildSaveRequest()
    {
        var title = string.IsNullOrWhiteSpace(DraftTitleBox.Text) ? "未命名文稿" : DraftTitleBox.Text.Trim();
        return new DraftSaveRequest
        {
            Id = _document?.Id,
            Title = title,
            Sections = _sections.Select(section => section.ToSection()).ToList(),
            LatexSource = LatexSourceBox.Text ?? string.Empty,
            TemplateId = _document?.TemplateId
        };
    }

    private void ScheduleAutosave()
    {
        if (_autosaveTimer is null || _document is null || _unsupported || _restoring || _busy || _autosaveRunning)
        {
            return;
        }

        _autosaveTimer.Stop();
        _autosaveTimer.Start();
    }

    private void StopAutosave() => _autosaveTimer?.Stop();

    private async void OnAutosaveTick(DispatcherQueueTimer sender, object args)
    {
        await AutosaveAsync();
    }

    /// <summary>
    /// Debounced save. The editor stays interactive: if the user types while the call is in flight
    /// the returned draft is stored as the new base document without overwriting the newer text,
    /// and another debounce pass is scheduled.
    /// </summary>
    private async Task AutosaveAsync()
    {
        if (_projectId is null || _document is null || !_dirty || _busy || _restoring || _unsupported || _autosaveRunning)
        {
            return;
        }

        var request = BuildSaveRequest();
        _autosaveRunning = true;
        SetBusyUi();
        SaveStatusText.Text = "正在自动保存…";

        try
        {
            var saved = await Task.Run(() => App.Core.SaveDraft(_projectId, request));

            if (MatchesRequest(request))
            {
                ApplyDocument(saved);
                RefreshDraftList(saved.Id);
                ShowState(CabinState.Editor);
                SaveStatusText.Text = BuildSavedLine(saved) + " · 自动保存";
            }
            else
            {
                // The user kept typing while the core was saving; keep the newer editors and mark
                // the returned record as the new baseline so HasUnsavedChanges compares correctly.
                _document = saved;
                _draftId = saved.Id;
                RefreshDraftList(saved.Id);
                SaveStatusText.Text = "已自动保存较早的修改；之后的内容仍未保存，稍后会再保存。";
                ScheduleAutosave();
            }
        }
        catch (Exception ex)
        {
            SaveStatusText.Text = "自动保存失败：" + Shorten(ex.Message, 180) + "；可点击「保存草稿」重试。";
        }
        finally
        {
            _autosaveRunning = false;
            _busy = false;
            SetBusyUi();
        }
    }

    private bool MatchesRequest(DraftSaveRequest request)
    {
        if (!string.Equals((DraftTitleBox.Text ?? string.Empty).Trim(), request.Title, StringComparison.Ordinal) ||
            !string.Equals(LatexSourceBox.Text ?? string.Empty, request.LatexSource, StringComparison.Ordinal) ||
            _sections.Count != request.Sections.Count)
        {
            return false;
        }

        for (var i = 0; i < _sections.Count; i++)
        {
            var edited = _sections[i];
            var sent = request.Sections[i];
            if (!string.Equals(edited.Key, sent.Key, StringComparison.Ordinal) ||
                !string.Equals(edited.Title, sent.Title, StringComparison.Ordinal) ||
                !string.Equals(edited.Content ?? string.Empty, sent.Content ?? string.Empty, StringComparison.Ordinal))
            {
                return false;
            }
        }

        return true;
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
    /// Opens the template picker. Loading happens before the dialog so a core without
    /// <c>drafts.templates</c> gets an honest inline message instead of an empty picker.
    /// </summary>
    private async Task ShowTemplatePickerAsync()
    {
        if (_projectId is null || _busy || _unsupported)
        {
            return;
        }

        await EnsureTemplatesAsync();
        if (_templates.Count == 0)
        {
            return;
        }

        DraftTemplateItem? chosen = null;
        var panel = new StackPanel { Spacing = 8, Width = 480 };
        panel.Children.Add(new TextBlock
        {
            Text = "模板只提供初始 LaTeX 源码和章节结构；创建出的草稿随后可自由编辑。",
            Style = (Style)Application.Current.Resources["CaptionTextStyle"],
            TextWrapping = TextWrapping.Wrap
        });

        var dialog = new ContentDialog
        {
            Title = "从模板新建草稿",
            CloseButtonText = "取消",
            CloseButtonStyle = (Style)Application.Current.Resources["SecondaryButtonStyle"],
            DefaultButton = ContentDialogButton.Close,
            XamlRoot = XamlRoot
        };

        foreach (var template in _templates)
        {
            var info = new StackPanel { Spacing = 3 };
            info.Children.Add(new TextBlock
            {
                Text = template.Name,
                FontSize = 13.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ResourceBrush("InkBrush"),
                TextWrapping = TextWrapping.Wrap
            });
            info.Children.Add(new TextBlock
            {
                Text = template.Description + " · " + template.LanguageLabel,
                Style = (Style)Application.Current.Resources["CaptionTextStyle"],
                TextWrapping = TextWrapping.Wrap
            });
            info.Children.Add(new TextBlock
            {
                Text = template.SectionsLine,
                Style = (Style)Application.Current.Resources["CaptionTextStyle"],
                TextWrapping = TextWrapping.Wrap
            });

            var useButton = new Button
            {
                Content = "使用",
                Style = (Style)Application.Current.Resources["GhostButtonStyle"],
                VerticalAlignment = VerticalAlignment.Center,
                Padding = new Thickness(10, 5, 10, 5)
            };
            // The visible label is identical on every card; give assistive tech and UI automation
            // a unique name so choosing a specific template is possible.
            AutomationProperties.SetName(useButton, "使用模板 " + template.Name);
            useButton.Click += (_, _) =>
            {
                chosen = template;
                dialog.Hide();
            };

            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            Grid.SetColumn(info, 0);
            Grid.SetColumn(useButton, 1);
            row.Children.Add(info);
            row.Children.Add(useButton);

            panel.Children.Add(new Border
            {
                Background = ResourceBrush("PaperWhiteBrush"),
                BorderBrush = ResourceBrush("LineBrush"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(12, 10, 10, 10),
                Child = row
            });
        }

        dialog.Content = panel;
        await dialog.ShowAsync();

        if (chosen is not null)
        {
            await CreateFromTemplateAsync(chosen);
        }
    }

    private async Task EnsureTemplatesAsync()
    {
        if (_templatesLoaded || _templatesLoading)
        {
            return;
        }

        _templatesLoading = true;
        ToolStateText.Text = "正在读取草稿模板…";
        try
        {
            var list = await Task.Run(() => App.Core.ListDraftTemplates());
            _templates.Clear();
            foreach (var template in list.Templates)
            {
                _templates.Add(new DraftTemplateItem(template));
            }

            _templatesLoaded = true;
            ToolStateText.Text = _templates.Count == 0
                ? "核心没有返回任何模板。"
                : $"{_templates.Count} 个模板可用；新建时也可以选择空白草稿。";
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            ToolStateText.Text = "当前核心还不支持 drafts.templates（需要 core 0.5.0）；空白草稿仍可正常使用。";
        }
        catch (Exception ex)
        {
            ToolStateText.Text = "读取草稿模板失败：" + Shorten(ex.Message, 180);
        }
        finally
        {
            _templatesLoading = false;
        }
    }

    private async Task CreateFromTemplateAsync(DraftTemplateItem template)
    {
        if (_projectId is null || _busy || _unsupported)
        {
            return;
        }

        StopAutosave();
        _busy = true;
        SetBusyUi();
        ClearNotice();
        SaveStatusText.Text = $"正在按「{template.Name}」创建草稿…";

        var sections = new List<DraftSection>();
        var usedKeys = new HashSet<string>(StringComparer.Ordinal);
        for (var i = 0; i < template.Template.SectionTitles.Count; i++)
        {
            var title = template.Template.SectionTitles[i];
            var key = MakeSectionKey(title, i);
            var suffix = 2;
            var unique = key;
            while (!usedKeys.Add(unique))
            {
                unique = $"{key}-{suffix++}";
            }

            sections.Add(new DraftSection
            {
                Key = unique,
                Title = string.IsNullOrWhiteSpace(title) ? $"章节 {i + 1}" : title.Trim(),
                Content = string.Empty
            });
        }

        if (sections.Count == 0)
        {
            sections.Add(new DraftSection { Key = "intro", Title = "引言", Content = string.Empty });
        }

        var request = new DraftSaveRequest
        {
            Title = template.Name,
            Sections = sections,
            LatexSource = template.Template.LatexSource,
            TemplateId = template.Id
        };

        try
        {
            var created = await Task.Run(() => App.Core.SaveDraft(_projectId, request));
            RefreshDraftList(created.Id);
            ApplyDocument(created);
            ShowState(CabinState.Editor);
            SaveStatusText.Text = BuildSavedLine(created) + " · 模板创建";
            ToolStateText.Text = $"已用「{template.Name}」创建草稿；结构来自模板，内容为空。";
            DraftTitleBox.Focus(FocusState.Programmatic);
            DraftTitleBox.SelectAll();
        }
        catch (Exception ex)
        {
            HandleError(ex, "按模板新建草稿失败", keepEditor: false);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }
    }

    private static string MakeSectionKey(string? title, int index)
    {
        var slug = new string((title ?? string.Empty)
            .ToLowerInvariant()
            .Where(ch => (ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9'))
            .ToArray());

        return slug.Length == 0
            ? $"section-{index + 1}"
            : slug[..Math.Min(slug.Length, 40)];
    }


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
        // WinUI sometimes raises TextChanged after the editor is re-shown, which would make a
        // freshly loaded draft look edited. Only claim "unsaved" when the editors really differ
        // from the document the core returned.
        if (!_dirty && !HasUnsavedChanges())
        {
            return;
        }

        if (!_dirty)
        {
            _dirty = true;
            DirtyText.Text = "● 未保存";
            DirtyText.Foreground = ResourceBrush("RedBrush");
            SaveStatusText.Text = "有未保存修改；停止输入 1.5 秒后自动保存，也可立即保存。";
        }

        ScheduleAutosave();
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
        BlankDraftButton.IsEnabled = editable;
        CreateDraftButton.IsEnabled = editable;
        CreateFromTemplateButton.IsEnabled = editable;
        ReloadButton.IsEnabled = !_busy;
        DraftTitleBox.IsReadOnly = _busy;
        LatexSourceBox.IsReadOnly = _busy;
        SectionContentBox.IsReadOnly = _busy;
        DraftList.IsEnabled = !_busy;
        SectionList.IsEnabled = !_busy;

        // M3.2 authoring tools: a snapshot/restore must not race an autosave.
        SnapshotVersionButton.IsEnabled = editable && _document is not null;
        RestoreVersionButton.IsEnabled = editable && !_restoring && VersionList.SelectedItem is DraftVersionItem;
        InsertCitationButton.IsEnabled = editable && _document is not null && !_citationLoading;
        RefreshCitationButton.IsEnabled = !_busy && !_citationLoading;

        // Typesetting deliberately stays usable while the draft is being edited: the preview is a
        // snapshot of the source at compile time, not a live rendering of unsaved edits.
        CompileButton.IsEnabled = !_busy && !_previewCompiling && _document is not null && _latexAvailable;
        DetectEngineButton.IsEnabled = !_busy && !_previewCompiling;
        CompileProgress.IsActive = _previewCompiling;
        CompileProgress.Visibility = _previewCompiling ? Visibility.Visible : Visibility.Collapsed;
        UpdateBibliographyUi();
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
    // Templates, versions and citations (M3.2: drafts.templates/versions/snapshot/restore, papers.bibtex)
    // ---------------------------------------------------------------------------------------

    private async void OnTemplatePickerClick(object sender, RoutedEventArgs e) => await ShowTemplatePickerAsync();

    private async void OnVersionsFlyoutOpening(object sender, object e)
    {
        if (_projectId is null || _document is null)
        {
            VersionStateText.Text = "先打开一份草稿，再查看它的版本历史。";
            return;
        }

        await LoadVersionsAsync();
    }

    private async Task LoadVersionsAsync(string? selectVersionId = null)
    {
        if (_projectId is null || _document is null || _versionsLoading)
        {
            return;
        }

        _versionsLoading = true;
        VersionStateText.Text = "正在读取版本历史…";
        try
        {
            var draftId = _document.Id;
            var list = await Task.Run(() => App.Core.ListDraftVersions(_projectId, draftId));
            _versions.Clear();
            foreach (var version in list.Versions)
            {
                _versions.Add(new DraftVersionItem(version));
            }

            _suppressVersionSelection = true;
            try
            {
                var preferred = selectVersionId is null
                    ? null
                    : _versions.FirstOrDefault(version => string.Equals(version.Id, selectVersionId, StringComparison.Ordinal));
                VersionList.SelectedItem = preferred ?? _versions.FirstOrDefault();
            }
            finally
            {
                _suppressVersionSelection = false;
            }

            VersionStateText.Text = _versions.Count == 0
                ? "还没有快照。给当前文字起个说明，再点「为当前草稿创建快照」。"
                : $"{_versions.Count} 个快照（新的在前，最多保留 30 个）。快照不会自动创建，恢复前除外。";
            RestoreVersionButton.IsEnabled = VersionList.SelectedItem is DraftVersionItem;
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            VersionStateText.Text = "当前核心还不支持 drafts.versions（需要 core 0.5.0）。";
        }
        catch (Exception ex)
        {
            VersionStateText.Text = "读取版本历史失败：" + Shorten(ex.Message, 200);
        }
        finally
        {
            _versionsLoading = false;
        }
    }

    private void OnVersionSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressVersionSelection)
        {
            return;
        }

        RestoreVersionButton.IsEnabled = VersionList.SelectedItem is DraftVersionItem && !_busy && !_restoring;
    }

    private async void OnSnapshotVersionClick(object sender, RoutedEventArgs e)
    {
        if (_projectId is null || _document is null || _busy || _unsupported)
        {
            return;
        }

        var label = string.IsNullOrWhiteSpace(VersionLabelBox.Text) ? null : VersionLabelBox.Text.Trim();
        if (label is { Length: > 120 })
        {
            label = label[..120];
        }

        // A snapshot copies what the core has, not the unsaved editor text.
        if (_dirty)
        {
            await SaveDraftAsync();
            if (_dirty)
            {
                VersionStateText.Text = "当前修改还没有保存，快照未创建。";
                return;
            }
        }

        _busy = true;
        SetBusyUi();
        VersionStateText.Text = "正在创建快照…";
        try
        {
            var draftId = _document.Id;
            var version = await Task.Run(() => App.Core.SnapshotDraft(_projectId, draftId, label));
            VersionLabelBox.Text = string.Empty;
            await LoadVersionsAsync(version.Id);
            ToolStateText.Text = $"已创建快照「{new DraftVersionItem(version).LabelLine}」。";
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            VersionStateText.Text = "当前核心还不支持 drafts.snapshot（需要 core 0.5.0）。";
        }
        catch (Exception ex)
        {
            VersionStateText.Text = "创建快照失败：" + Shorten(ex.Message, 220);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }
    }

    private async void OnRestoreVersionClick(object sender, RoutedEventArgs e)
    {
        if (_projectId is null || _document is null || _busy || _restoring || _unsupported ||
            VersionList.SelectedItem is not DraftVersionItem item)
        {
            return;
        }

        // The stock ContentDialog primary button is an accent-colored button; the cabin uses its
        // own pine primary style, so the confirmation body carries the two themed buttons.
        var confirmed = false;
        var confirmButton = new Button
        {
            Content = "恢复",
            Style = (Style)Application.Current.Resources["PrimaryButtonStyle"],
            MinWidth = 120
        };
        var cancelButton = new Button
        {
            Content = "取消",
            Style = (Style)Application.Current.Resources["SecondaryButtonStyle"],
            MinWidth = 120
        };
        var buttonRow = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 10,
            HorizontalAlignment = HorizontalAlignment.Right
        };
        buttonRow.Children.Add(cancelButton);
        buttonRow.Children.Add(confirmButton);

        var confirmBody = new StackPanel { Spacing = 16 };
        confirmBody.Children.Add(new TextBlock
        {
            Text = $"将把当前草稿恢复为「{item.LabelLine}」。\n\n" +
                   "恢复前会先创建「恢复前自动快照」，所以当前文字不会丢失；恢复也会替换标题、章节、LaTeX 源码与模板。",
            TextWrapping = TextWrapping.Wrap
        });
        confirmBody.Children.Add(buttonRow);

        var confirm = new ContentDialog
        {
            Title = "恢复到这个快照？",
            Content = confirmBody,
            XamlRoot = XamlRoot
        };
        confirmButton.Click += (_, _) =>
        {
            confirmed = true;
            confirm.Hide();
        };
        cancelButton.Click += (_, _) => confirm.Hide();

        await confirm.ShowAsync();
        if (!confirmed)
        {
            return;
        }

        // Unsaved editor text is unrelated to the snapshot; flush it first so the automatic
        // pre-restore snapshot captures what the user is looking at.
        if (_dirty)
        {
            await SaveDraftAsync();
            if (_dirty)
            {
                VersionStateText.Text = "当前修改还没有保存，恢复已取消。";
                return;
            }
        }

        _restoring = true;
        StopAutosave();
        _busy = true;
        SetBusyUi();
        VersionStateText.Text = "正在创建恢复前快照并恢复…";
        try
        {
            var projectId = _projectId;
            var draftId = _document.Id;
            var backup = await Task.Run(() => App.Core.SnapshotDraft(projectId, draftId, "恢复前自动快照"));
            var restored = await Task.Run(() => App.Core.RestoreDraft(projectId, draftId, item.Id));

            ApplyDocument(restored);
            ResetPreview();
            ShowState(CabinState.Editor);
            await LoadVersionsAsync(item.Id);
            SaveStatusText.Text = BuildSavedLine(restored);
            ToolStateText.Text = $"已恢复到「{item.LabelLine}」；恢复前的文字保存在「{new DraftVersionItem(backup).LabelLine}」。";
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            VersionStateText.Text = "当前核心还不支持 drafts.restore（需要 core 0.5.0）。";
        }
        catch (Exception ex)
        {
            VersionStateText.Text = "恢复失败：" + Shorten(ex.Message, 240);
        }
        finally
        {
            _restoring = false;
            _busy = false;
            SetBusyUi();
        }
    }

    private async void OnCitationFlyoutOpening(object sender, object e)
    {
        if (_projectId is null)
        {
            CitationStateText.Text = "先打开一个课题，再插入文献引用。";
            return;
        }

        if (_citationPapers.Count == 0 && !_citationLoading)
        {
            await LoadCitationPapersAsync();
        }
    }

    private async void OnRefreshCitationClick(object sender, RoutedEventArgs e) => await LoadCitationPapersAsync();

    private async Task LoadCitationPapersAsync()
    {
        if (_projectId is null || _citationLoading)
        {
            return;
        }

        _citationLoading = true;
        CitationStateText.Text = "正在读取课题文献库…";
        try
        {
            var result = await Task.Run(() => App.Core.ListPapers(_projectId, 200, 0));
            _citationPapers.Clear();
            foreach (var paper in result.Papers)
            {
                _citationPapers.Add(new StoredPaperItem(paper));
            }

            CitationStateText.Text = _citationPapers.Count == 0
                ? "这个课题还没有收入文献。先在 02 文献雷达检索并收入论文，再回来插入引用。"
                : $"{_citationPapers.Count} 篇文献可选（最多读取 200 篇）。按住 Ctrl 或 Shift 多选。";
        }
        catch (NativeCoreException ex) when (ex.IsStorageError)
        {
            CitationStateText.Text = "读取文献库失败：本地存储错误。" + Shorten(ex.Message, 180);
        }
        catch (Exception ex)
        {
            CitationStateText.Text = "读取文献库失败：" + Shorten(ex.Message, 200);
        }
        finally
        {
            _citationLoading = false;
        }
    }

    private async void OnInsertCitationClick(object sender, RoutedEventArgs e)
    {
        if (_projectId is null || _document is null || _busy)
        {
            return;
        }

        var selected = CitationPaperList.SelectedItems
            .OfType<StoredPaperItem>()
            .Select(paper => paper.Paper.Id)
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .Distinct(StringComparer.Ordinal)
            .ToList();

        if (selected.Count == 0)
        {
            CitationStateText.Text = "先选择至少一篇文献。";
            return;
        }

        _busy = true;
        SetBusyUi();
        CitationStateText.Text = "正在让 NativeCore 生成 BibTeX…";
        try
        {
            var result = await Task.Run(() => App.Core.GetBibtex(_projectId, selected));
            if (result.Entries.Count == 0)
            {
                CitationStateText.Text = "核心没有为所选文献返回 BibTeX；可能文献已不在课题中。";
                return;
            }

            var keys = result.Entries.Select(entry => entry.Key).ToList();
            var citation = "\\cite{" + string.Join(",", keys) + "} ";
            var source = LatexSourceBox.Text ?? string.Empty;
            var caret = Math.Clamp(LatexSourceBox.SelectionStart, 0, source.Length);
            if (caret == 0 && LatexSourceBox.SelectionLength == 0 && source.Length > 0)
            {
                // The editor was not focused, so its caret is still at the start of the preamble.
                // Put the citation at the end of the document body instead of breaking \documentclass.
                var bodyEnd = source.LastIndexOf("\\end{document}", StringComparison.Ordinal);
                caret = bodyEnd >= 0 ? bodyEnd : source.Length;
            }

            var withCitation = source.Insert(caret, citation);
            var updated = EnsureBibliography(withCitation, result, out var insertedItems);

            _suppressEditors = true;
            try
            {
                LatexSourceBox.Text = updated;
                LatexSourceBox.SelectionStart = caret + citation.Length;
                LatexSourceBox.SelectionLength = 0;
            }
            finally
            {
                _suppressEditors = false;
            }

            ApplyTab(CabinTab.Latex);
            LatexSourceBox.Focus(FocusState.Programmatic);
            MarkDirty();
            CitationFlyout.Hide();
            ToolStateText.Text = insertedItems == 0
                ? $"已插入 \\cite{{{string.Join(",", keys)}}}；参考文献条目已存在，没有重复插入。"
                : $"已插入 \\cite{{{string.Join(",", keys)}}}，并补充 {insertedItems} 条参考文献条目。继续编辑后 1.5 秒自动保存。";
        }
        catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "not_found")
        {
            CitationStateText.Text = "核心拒绝了这次引用请求：" + Shorten(ex.Message, 200);
        }
        catch (Exception ex)
        {
            CitationStateText.Text = "生成引用失败：" + Shorten(ex.Message, 200);
        }
        finally
        {
            _busy = false;
            SetBusyUi();
        }
    }

    private static readonly Regex BibitemPattern = new(@"\\bibitem\{([^}]+)\}", RegexOptions.Compiled);

    /// <summary>
    /// Inserts only bibliography items the source does not already contain, so repeatedly citing
    /// papers never duplicates <c>\bibitem</c> entries. Existing blocks are appended in place.
    /// </summary>
    private static string EnsureBibliography(string source, BibtexResult result, out int insertedItems)
    {
        var existingKeys = new HashSet<string>(
            BibitemPattern.Matches(source).Select(match => match.Groups[1].Value),
            StringComparer.Ordinal);

        var missing = result.Entries
            .Where(entry => !existingKeys.Contains(entry.Key))
            .ToList();
        insertedItems = missing.Count;
        if (missing.Count == 0)
        {
            return source;
        }

        var blocks = ParseBibitemBlocks(result.Thebibliography);
        var missingBlocks = blocks
            .Where(block => missing.Any(entry => string.Equals(entry.Key, block.Key, StringComparison.Ordinal)))
            .ToList();

        var text = missingBlocks.Count > 0
            ? string.Join("\n", missingBlocks.Select(block => block.Text))
            : BuildBibitemFallback(missing);

        var end = source.LastIndexOf("\\end{thebibliography}", StringComparison.Ordinal);
        if (end >= 0)
        {
            return source.Insert(end, text + "\n");
        }

        var begin = result.Thebibliography.IndexOf("\\begin{thebibliography}", StringComparison.Ordinal);
        var block = begin >= 0
            ? result.Thebibliography[begin..].TrimEnd()
            : "\\begin{thebibliography}{99}\n" + text + "\n\\end{thebibliography}";

        var hasHeading = source.Contains("\\section*{References}", StringComparison.Ordinal) ||
                         source.Contains("\\section*{参考文献}", StringComparison.Ordinal);
        var addition = (hasHeading ? string.Empty : "\\section*{References}\n") + block + "\n\n";

        // Keep the bibliography inside the document body; appending after \end{document} would
        // produce a file LaTeX cannot compile.
        var documentEnd = source.LastIndexOf("\\end{document}", StringComparison.Ordinal);
        return documentEnd >= 0
            ? source.Insert(documentEnd, addition)
            : source.TrimEnd() + "\n\n" + addition;
    }

    private static List<(string Key, string Text)> ParseBibitemBlocks(string bibliography)
    {
        var matches = BibitemPattern.Matches(bibliography);
        var blocks = new List<(string Key, string Text)>();
        for (var i = 0; i < matches.Count; i++)
        {
            var start = matches[i].Index;
            var end = i + 1 < matches.Count
                ? matches[i + 1].Index
                : bibliography.IndexOf("\\end{thebibliography}", start, StringComparison.Ordinal);
            if (end < 0)
            {
                end = bibliography.Length;
            }

            blocks.Add((matches[i].Groups[1].Value, bibliography[start..end].TrimEnd()));
        }

        return blocks;
    }

    private static string BuildBibitemFallback(IEnumerable<BibtexEntry> entries) =>
        string.Join("\n", entries.Select(entry => $"\\bibitem{{{entry.Key}}}\n{entry.Bibtex}"));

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
        StopAutosave();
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
