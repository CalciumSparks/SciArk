using System;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 14 / ED-1: paragraph diagnostics, rule suggestions, accept/reject and provenance for
/// one draft section. All rule work and the only text write live in the native core; this view
/// renders the before/after pair and re-reads draft, diagnostics and suggestions after a decision.
/// </summary>
public sealed partial class EditorView : UserControl
{
    private readonly ObservableCollection<DraftItem> _drafts = [];
    private readonly ObservableCollection<SectionItem> _sections = [];
    private readonly ObservableCollection<ParagraphDiagnosticItem> _paragraphs = [];
    private readonly ObservableCollection<SuggestionItem> _suggestions = [];
    private readonly ObservableCollection<ProvenanceMetricItem> _provenance = [];
    private readonly ObservableCollection<EventItem> _events = [];

    private ProjectSummary? _project;
    private DraftDocument? _draft;
    private string? _activeSectionKey;
    private bool _busy;
    private bool _fillingSelections;
    private int _loadToken;

    public EditorView()
    {
        InitializeComponent();
        DraftList.ItemsSource = _drafts;
        SectionList.ItemsSource = _sections;
        ParagraphList.ItemsSource = _paragraphs;
        SuggestionList.ItemsSource = _suggestions;
        ProvenanceList.ItemsSource = _provenance;
        EventList.ItemsSource = _events;
    }

    /// <summary>Entry point used by the workspace: load drafts for the selected project.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        _project = project;
        await RefreshAsync();
    }

    /// <summary>Single-line error shown in the panel when the workspace hands over a failure.</summary>
    public void ShowPanelError(string message)
    {
        PanelStatusText.Text = message;
        BodyGrid.Visibility = Visibility.Collapsed;
        BottomGrid.Visibility = Visibility.Collapsed;
    }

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
        var previousDraftId = _draft?.Id;
        SetBusy(true);
        PanelStatusText.Text = "正在读取草稿与写作诊断…";

        try
        {
            var drafts = await Task.Run(() => App.Core.ListDrafts(projectId));
            if (token != _loadToken)
            {
                return;
            }

            _fillingSelections = true;
            _drafts.Clear();
            foreach (var summary in drafts.Drafts)
            {
                _drafts.Add(new DraftItem(summary));
            }

            var keepIndex = previousDraftId is null
                ? -1
                : _drafts.ToList().FindIndex(item => string.Equals(item.Id, previousDraftId, StringComparison.Ordinal));
            DraftList.SelectedIndex = keepIndex >= 0 ? keepIndex : (_drafts.Count > 0 ? 0 : -1);
            _fillingSelections = false;

            ApplyDraftListState();

            if (_drafts.Count == 0)
            {
                _draft = null;
                ClearDraftContent();
                BodyGrid.Visibility = Visibility.Visible;
                BottomGrid.Visibility = Visibility.Collapsed;
                PanelStatusText.Text = "这个课题还没有草稿。先在「写作舱」保存一篇草稿，再回来做写作诊断。";
                return;
            }

            var selected = DraftList.SelectedItem as DraftItem;
            if (selected is null)
            {
                return;
            }

            await LoadDraftCoreAsync(selected.Id, token);
            if (token != _loadToken)
            {
                return;
            }

            BodyGrid.Visibility = Visibility.Visible;
            BottomGrid.Visibility = _draft is null ? Visibility.Collapsed : Visibility.Visible;
            if (_draft is null)
            {
                PanelStatusText.Text = $"草稿 {selected.ShortId} 未能读取，请稍后重试。";
            }
            else if (_sections.Count == 0)
            {
                PanelStatusText.Text = $"已读取草稿「{_draft.Title}」，但它还没有章节。";
            }
            else
            {
                PanelStatusText.Text = $"草稿「{_draft.Title}」：{_sections.Count} 个章节。规则诊断与建议在核心内生成，接受前不会改原文。";
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowPanelError("当前原生核心不支持写作诊断（需要 core 0.19.0）。请把 sciark_core.dll 更新到 0.19.0 后重试。");
        }
        catch (NativeCoreException ex)
        {
            ShowPanelError($"读取写作诊断失败：{ex.Message}");
        }
        catch (Exception ex)
        {
            ShowPanelError($"读取写作诊断失败：{ex.Message}");
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private async void OnDraftSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_fillingSelections)
        {
            return;
        }

        if (_busy)
        {
            RestoreDraftSelection();
            return;
        }

        if (_project is null || DraftList.SelectedItem is not DraftItem item)
        {
            return;
        }

        var token = ++_loadToken;
        SetBusy(true);
        PanelStatusText.Text = $"正在读取草稿「{item.Title}」…";

        try
        {
            await LoadDraftCoreAsync(item.Id, token);
            if (token != _loadToken)
            {
                return;
            }

            PanelStatusText.Text = _draft is null
                ? $"草稿 {item.ShortId} 未能读取，请稍后重试。"
                : _sections.Count == 0
                    ? $"草稿「{_draft.Title}」还没有章节。"
                    : $"草稿「{_draft.Title}」：{_sections.Count} 个章节。";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持写作诊断（需要 core 0.19.0）。";
        }
        catch (NativeCoreException ex)
        {
            PanelStatusText.Text = $"读取草稿失败：{ex.Message}";
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"读取草稿失败：{ex.Message}";
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private async void OnSectionSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_fillingSelections)
        {
            return;
        }

        if (_busy)
        {
            RestoreSectionSelection();
            return;
        }

        if (_project is null || _draft is null || SectionList.SelectedItem is not SectionItem section)
        {
            return;
        }

        var token = ++_loadToken;
        var draftId = _draft.Id;
        _activeSectionKey = section.Key;
        SetBusy(true);

        try
        {
            await LoadSectionCoreAsync(draftId, section.Key, token);
            if (token != _loadToken)
            {
                return;
            }

            PanelStatusText.Text = $"章节「{section.Title}」：{section.ParagraphCount} 段，{_paragraphs.Count} 段触发规则，{_suggestions.Count} 条建议。";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持写作诊断（需要 core 0.19.0）。";
        }
        catch (NativeCoreException ex)
        {
            PanelStatusText.Text = $"读取章节诊断失败：{ex.Message}";
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"读取章节诊断失败：{ex.Message}";
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private async void OnGenerateClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _project is null || _draft is null || SectionList.SelectedItem is not SectionItem section)
        {
            return;
        }

        var token = ++_loadToken;
        var projectId = _project.Id;
        var draftId = _draft.Id;
        SetBusy(true);
        PanelStatusText.Text = $"正在为「{section.Title}」生成规则建议…";

        try
        {
            var result = await Task.Run(() => App.Core.EditorSuggest(projectId, draftId, section.Key));
            if (token != _loadToken)
            {
                return;
            }

            await LoadSectionCoreAsync(draftId, section.Key, token);
            if (token != _loadToken)
            {
                return;
            }

            PanelStatusText.Text =
                $"规则建议（{result.Schema}）：新增 {result.Created} 条，复用 {result.Skipped} 条；当前 {_suggestions.Count} 条建议。接受前不覆盖原文。";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持写作诊断（需要 core 0.19.0）。";
        }
        catch (NativeCoreException ex)
        {
            PanelStatusText.Text = $"生成规则建议失败：{ex.Message}";
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"生成规则建议失败：{ex.Message}";
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private async void OnAcceptClick(object sender, RoutedEventArgs e)
    {
        await DecideAsync(sender, "accept");
    }

    private async void OnRejectClick(object sender, RoutedEventArgs e)
    {
        await DecideAsync(sender, "reject");
    }

    private async Task DecideAsync(object sender, string decision)
    {
        if (_busy || _project is null || _draft is null)
        {
            return;
        }

        if (sender is not FrameworkElement { DataContext: SuggestionItem item })
        {
            return;
        }

        var token = ++_loadToken;
        var projectId = _project.Id;
        var draftId = _draft.Id;
        var sectionKey = (SectionList.SelectedItem as SectionItem)?.Key ?? item.SectionKey;
        SetBusy(true);
        PanelStatusText.Text = decision == "accept"
            ? $"正在接受建议（第 {item.BlockIndex + 1} 段），然后重读草稿、诊断与建议…"
            : $"正在拒绝建议（第 {item.BlockIndex + 1} 段）…";

        try
        {
            var result = await Task.Run(() => App.Core.EditorDecide(projectId, draftId, item.Id, decision));
            if (token != _loadToken)
            {
                return;
            }

            await LoadDraftCoreAsync(draftId, token, sectionKey);
            if (token != _loadToken)
            {
                return;
            }

            if (decision == "reject")
            {
                PanelStatusText.Text = "已拒绝这条建议；原文未改动，建议状态已更新。";
            }
            else if (result.Applied)
            {
                PanelStatusText.Text = "已接受这条建议；只改动了这一段的原文，诊断与建议已重新读取。";
            }
            else
            {
                PanelStatusText.Text = "原文已改动，建议未应用；该建议已标记为过期（stale）。";
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            PanelStatusText.Text = "当前原生核心不支持写作诊断（需要 core 0.19.0）。";
        }
        catch (NativeCoreException ex)
        {
            PanelStatusText.Text = $"更新建议失败：{ex.Message}";
        }
        catch (Exception ex)
        {
            PanelStatusText.Text = $"更新建议失败：{ex.Message}";
        }
        finally
        {
            if (token == _loadToken)
            {
                SetBusy(false);
            }
        }
    }

    private async Task LoadDraftCoreAsync(string draftId, int token, string? preferredSectionKey = null)
    {
        var projectId = _project?.Id;
        if (projectId is null)
        {
            return;
        }

        var draft = await Task.Run(() => App.Core.GetDraft(projectId, draftId));
        if (token != _loadToken)
        {
            return;
        }

        _draft = draft;
        ApplyDraftSections(draft, preferredSectionKey);
        BodyGrid.Visibility = Visibility.Visible;
        BottomGrid.Visibility = draft is null ? Visibility.Collapsed : Visibility.Visible;

        if (draft is null)
        {
            ClearDraftContent();
            PanelStatusText.Text = "草稿未能读取，请刷新后重试。";
            return;
        }

        var draftItem = _drafts.FirstOrDefault(entry => string.Equals(entry.Id, draft.Id, StringComparison.Ordinal));
        draftItem?.SetParagraphCount(draft.Sections.Sum(section => EditorText.CountParagraphs(section.Content)));

        if (_sections.Count == 0)
        {
            ClearDraftContent();
            return;
        }

        var selected = SectionList.SelectedItem as SectionItem;
        if (selected is not null)
        {
            _activeSectionKey = selected.Key;
            await LoadSectionCoreAsync(draft.Id, selected.Key, token);
        }
    }

    private void ApplyDraftSections(DraftDocument? draft, string? preferredSectionKey)
    {
        _fillingSelections = true;
        _sections.Clear();
        if (draft is not null)
        {
            foreach (var section in draft.Sections)
            {
                _sections.Add(new SectionItem(section));
            }
        }

        var index = preferredSectionKey is null
            ? -1
            : _sections.ToList().FindIndex(item => string.Equals(item.Key, preferredSectionKey, StringComparison.Ordinal));
        if (index < 0)
        {
            index = _sections.Count > 0 ? 0 : -1;
        }

        SectionList.SelectedIndex = index;
        _activeSectionKey = index >= 0 ? _sections[index].Key : null;
        _fillingSelections = false;

        SectionEmptyText.Visibility = _sections.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        SectionMetaText.Text = draft is null
            ? "尚未读取草稿。"
            : _sections.Count == 0
                ? "这篇草稿还没有章节。"
                : $"{draft.Title} · {_sections.Count} 个章节";
    }

    private async Task LoadSectionCoreAsync(string draftId, string sectionKey, int token)
    {
        var projectId = _project?.Id;
        if (projectId is null)
        {
            return;
        }

        var sectionTitle = _sections.FirstOrDefault(section => string.Equals(section.Key, sectionKey, StringComparison.Ordinal))?.Title
            ?? sectionKey;

        var (diagnostics, suggestions, provenance, events) = await Task.Run(() =>
        {
            var diagnostics = App.Core.EditorDiagnostics(projectId, draftId, sectionKey);
            var suggestions = App.Core.EditorListSuggestions(projectId, draftId);
            var provenance = App.Core.EditorProvenance(projectId, draftId);
            var events = App.Core.EditorEvents(projectId, draftId);
            return (diagnostics, suggestions, provenance, events);
        });

        if (token != _loadToken)
        {
            return;
        }

        ApplyDiagnostics(diagnostics, sectionTitle);
        ApplySuggestions(suggestions);
        ApplyProvenance(provenance);
        ApplyEvents(events);
    }

    private void ApplyDiagnostics(DiagnosticsResult result, string sectionTitle)
    {
        _paragraphs.Clear();
        foreach (var paragraph in result.Paragraphs)
        {
            _paragraphs.Add(new ParagraphDiagnosticItem(paragraph, sectionTitle));
        }

        DiagnosticMetaText.Text =
            $"{result.Schema} · 共 {result.ParagraphCount} 段，{result.FlaggedCount} 段触发规则";
        ParagraphEmptyText.Visibility = _paragraphs.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ApplySuggestions(ListSuggestionsResult result)
    {
        _suggestions.Clear();
        var sectionTitles = _sections.ToDictionary(section => section.Key, section => section.Title, StringComparer.Ordinal);
        foreach (var suggestion in result.Suggestions)
        {
            sectionTitles.TryGetValue(suggestion.SectionKey, out var title);
            _suggestions.Add(new SuggestionItem(suggestion, title));
        }

        var pending = result.Suggestions.Count(suggestion => string.Equals(suggestion.Status, "pending", StringComparison.Ordinal));
        var total = result.Total ?? result.Suggestions.Count;
        SuggestionMetaText.Text = $"{result.Schema} · 共 {total} 条 · 待处理 {pending}";
        SuggestionEmptyText.Visibility = _suggestions.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ApplyProvenance(ProvenanceResult result)
    {
        var summary = result.Summary;
        var draftParagraphs = _draft?.Sections.Sum(section => EditorText.CountParagraphs(section.Content)) ?? 0;
        var total = summary.Paragraphs ?? draftParagraphs;
        var untracked = summary.Untracked ?? Math.Max(0, total - result.Paragraphs.Count);

        _provenance.Clear();
        _provenance.Add(new ProvenanceMetricItem("AI 草稿", summary.AiDraft, "核心写入的原始段落"));
        _provenance.Add(new ProvenanceMetricItem("人工修改", summary.HumanEdited, "被人工改写过的段落"));
        _provenance.Add(new ProvenanceMetricItem("混合", summary.Mixed, "人工与建议共同改写"));
        _provenance.Add(new ProvenanceMetricItem("接受建议", summary.AcceptedSuggestion, "由建议写入的段落"));
        _provenance.Add(new ProvenanceMetricItem("未记录", untracked, "尚无溯源账本的段落"));

        ProvenanceMetaText.Text = $"{result.Schema} · {result.Paragraphs.Count} 段有记录 / 共 {total} 段";
    }

    private void ApplyEvents(EventsResult result)
    {
        _events.Clear();
        foreach (var editorEvent in result.Events)
        {
            _events.Add(new EventItem(editorEvent));
        }

        EventMetaText.Text = $"{result.Schema} · {result.Events.Count} 条";
        EventEmptyText.Visibility = _events.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ApplyDraftListState()
    {
        DraftMetaText.Text = _drafts.Count == 0 ? "没有草稿。" : $"{_drafts.Count} 篇草稿";
        DraftEmptyText.Visibility = _drafts.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ClearDraftContent()
    {
        _fillingSelections = true;
        _sections.Clear();
        SectionList.SelectedIndex = -1;
        _fillingSelections = false;
        _paragraphs.Clear();
        _suggestions.Clear();
        _provenance.Clear();
        _events.Clear();

        SectionMetaText.Text = _draft is null ? "尚未读取草稿。" : "这篇草稿还没有章节。";
        SectionEmptyText.Visibility = Visibility.Visible;
        DiagnosticMetaText.Text = "选择一个章节查看诊断。";
        ParagraphEmptyText.Visibility = Visibility.Visible;
        SuggestionMetaText.Text = "还没有建议。";
        SuggestionEmptyText.Visibility = Visibility.Visible;
        ProvenanceMetaText.Text = "没有可用的溯源记录。";
        EventMetaText.Text = "还没有接受或拒绝记录。";
        EventEmptyText.Visibility = Visibility.Visible;
    }

    private void RestoreDraftSelection()
    {
        _fillingSelections = true;
        DraftList.SelectedItem = _drafts.FirstOrDefault(item => string.Equals(item.Id, _draft?.Id, StringComparison.Ordinal));
        _fillingSelections = false;
    }

    private void RestoreSectionSelection()
    {
        _fillingSelections = true;
        SectionList.SelectedItem = _activeSectionKey is null
            ? null
            : _sections.FirstOrDefault(item => string.Equals(item.Key, _activeSectionKey, StringComparison.Ordinal));
        _fillingSelections = false;
    }

    private void SetBusy(bool busy)
    {
        _busy = busy;
        RefreshButton.IsEnabled = !busy;
        GenerateButton.IsEnabled = !busy && _draft is not null && SectionList.SelectedItem is SectionItem;
    }
}
