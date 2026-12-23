using System.Globalization;
using System.Text;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Phase 4 (core 0.27.0) Writing workspace: diagnostics for the selected section, suggestion gap
/// diff preview / partial adoption / revert, long-form blueprint &amp; chapter audit, bilingual
/// paragraph pairs and the explicit external reference clue check. Every flow degrades
/// gracefully on older cores via <see cref="NativeCoreClient.IsOlderCore"/>.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private const string WritingOlderHint = "当前核心版本不支持该写作功能（需要 0.27.0）。";
    private const string WritingLongformOlderHint = "当前核心版本不支持长文蓝图审计（需要 0.27.0 的 longform.audit；0.21.0 核心仍支持蓝图与摘要）。";
    private const string WritingBilingualOlderHint = "当前核心版本不支持双语段落对照（需要 0.27.0）。";
    private const string WritingReferenceOlderHint = "当前核心版本不支持参考文献线索核查（需要 0.27.0）。";
    private const string WritingReferenceBoundaryFallback = "核查只返回公开题录线索，结果不代表文献不存在或不存在问题；不会自动写入参考文献。";

    private readonly Dictionary<string, string> _suggestionDiffSummaries = new(StringComparer.Ordinal);

    private DiagnosticsResult? _writeDiagnostics;
    private bool _writeDiagnosticsOlderCore;
    private bool _writeDiagnosticsBusy;

    private LongformBlueprint? _writeLongformBlueprint;
    private LongformProgress? _writeLongformProgress;
    private LongformAuditResult? _writeLongformAudit;
    private List<LongformDigest> _writeLongformDigests = [];
    private bool _writeLongformOlderCore;
    private string _writeLongformStatus = string.Empty;

    private BilingualCompareResult? _writeBilingualCompare;
    private bool _writeBilingualOlderCore;
    private string _writeBilingualStatus = string.Empty;

    private ReferenceCheckResult? _writeReferenceResult;
    private bool _writeReferenceBusy;
    private bool _writeReferenceOlderCore;

    // -------------------------------------------------------------------------------------
    // Labels / formatting helpers
    // -------------------------------------------------------------------------------------

    private static string WritingDiagnosticKindLabel(string? kind) => kind switch
    {
        "long_sentence" => "长句",
        "hedge_stack" => "限定词堆叠",
        "stock_phrase" => "套语",
        "list_of_three" => "三段式罗列",
        "template_tone" => "模板化表达",
        "repeated_sentence" => "重复句",
        "repeated_phrase" => "重复词组",
        "long_paragraph" => "段落过长",
        _ => string.IsNullOrWhiteSpace(kind) ? "诊断" : kind,
    };

    private static (string Background, string Foreground) WritingSeverityChip(string? severity) => severity switch
    {
        "warn" => ("GoldSoftBrush", "GoldDeepBrush"),
        "error" => ("EmberSoftBrush", "EmberDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private static string WritingSeverityLabel(string? severity) => severity switch
    {
        "warn" => "警告",
        "info" => "提示",
        "error" => "严重",
        _ => string.IsNullOrWhiteSpace(severity) ? "提示" : severity,
    };

    private static string WritingHunkKindLabel(string? kind) => kind switch
    {
        "equal" => "相同",
        "insert" => "新增",
        "delete" => "删除",
        _ => string.IsNullOrWhiteSpace(kind) ? "改动" : kind,
    };

    private static string BilingualIssueKindLabel(string? kind) => kind switch
    {
        "missing_translation" => "缺失译文",
        "source_changed" => "源段落已修改",
        "number" => "数字",
        "citation" => "引用",
        "url" => "链接",
        "term" => "术语",
        "negation" => "否定语气",
        "possibility" => "可能性语气",
        "reporting" => "据报道语气",
        "limitation" => "限定语气",
        "other" => "其他",
        _ => string.IsNullOrWhiteSpace(kind) ? "其他" : kind,
    };

    private static (string Background, string Foreground) BilingualStatusChip(string? status) => status switch
    {
        "aligned" => ("MossSoftBrush", "MossDeepBrush"),
        "needs_review" => ("GoldSoftBrush", "GoldDeepBrush"),
        "missing" => ("SurfaceRaisedBrush", "InkSoftBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private static string BilingualStatusLabel(string? status) => status switch
    {
        "aligned" => "一致",
        "needs_review" => "待复核",
        "missing" => "缺失译文",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status,
    };

    private static string ReferenceMatchLabel(string? match) => match switch
    {
        "doi_match" => "DOI 匹配",
        "title_match" => "标题匹配",
        "unconfirmed" => "未确认",
        _ => string.IsNullOrWhiteSpace(match) ? "未确认" : match,
    };

    private static (string Background, string Foreground) ReferenceMatchChip(string? match) => match switch
    {
        "doi_match" => ("MossSoftBrush", "MossDeepBrush"),
        "title_match" => ("GoldSoftBrush", "GoldDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private static string LongformAuditWarningLabel(string? kind) => kind switch
    {
        "budget_papers" => "文献预算不足",
        "budget_citations" => "引用预算不足",
        "budget_figures" => "图表预算不足",
        "below_target" => "字数未达目标",
        "missing_section" => "章节缺失",
        "not_done" => "章节未完成",
        _ => string.IsNullOrWhiteSpace(kind) ? "审计提示" : kind,
    };

    private static string LongformDigestTime(string? value) => LongformText.Time(value);

    private void SetWriteDiagnosticsSummary(string message)
    {
        if (WriteDiagnosticsSummaryText is not null) WriteDiagnosticsSummaryText.Text = message;
    }

    private void SetWriteLongformStatus(string message)
    {
        _writeLongformStatus = message;
        if (WriteLongformStatusText is not null) WriteLongformStatusText.Text = message;
    }

    private void SetWriteBilingualStatus(string message)
    {
        _writeBilingualStatus = message;
        if (WriteBilingualStatusText is not null) WriteBilingualStatusText.Text = message;
    }

    private void SetWriteReferenceStatus(string message)
    {
        if (WriteReferenceStatusText is not null) WriteReferenceStatusText.Text = message;
    }

    // -------------------------------------------------------------------------------------
    // Load extras on Write tab enter / document open
    // -------------------------------------------------------------------------------------

    private async Task LoadWritingExtrasAsync()
    {
        await LoadWriteDiagnosticsAsync();
        await LoadWriteLongformAsync();
        await LoadWriteBilingualAsync();
    }

    private async Task RefreshWritingExtrasIfLoadedAsync()
    {
        if (_writeDiagnostics is not null || _writeDiagnosticsOlderCore) await LoadWriteDiagnosticsAsync();
        if (_writeBilingualCompare is not null || _writeBilingualOlderCore) await LoadWriteBilingualAsync();
        if (_writeLongformProgress is not null || _writeLongformAudit is not null || _writeLongformBlueprint is not null) await LoadWriteLongformAsync();
    }

    private string? CurrentDraftId => _doc?.Id;

    private DeskSection? CurrentSection =>
        _doc is not null && _doc.Sections.Count > 0
            ? _doc.Sections[Math.Clamp(_selectedSection, 0, _doc.Sections.Count - 1)]
            : null;

    // -------------------------------------------------------------------------------------
    // Writing diagnostics
    // -------------------------------------------------------------------------------------

    private async void OnWriteDiagnosticsClick(object sender, RoutedEventArgs e)
    {
        await LoadWriteDiagnosticsAsync();
    }

    private async Task LoadWriteDiagnosticsAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        if (_writeDiagnosticsBusy) return;
        var doc = _doc;
        var section = CurrentSection;
        if (doc is null || section is null)
        {
            _writeDiagnostics = null;
            _writeDiagnosticsOlderCore = false;
            SetWriteDiagnosticsSummary("还没有结构化文稿；新建文稿后可以对当前章节运行写作诊断。");
            RenderWriteDiagnostics();
            return;
        }
        _writeDiagnosticsBusy = true;
        try
        {
            var sectionKey = section.Key;
            var result = await CoreAsync(() => App.Core.EditorDiagnostics(_projectId, doc.Id, sectionKey));
            _writeDiagnostics = result;
            _writeDiagnosticsOlderCore = false;
            var sectionTitle = section.Title;
            SetWriteDiagnosticsSummary(
                $"{sectionTitle} · 共 {result.ParagraphCount} 段，{result.FlaggedCount} 段触发规则。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeDiagnostics = null;
            _writeDiagnosticsOlderCore = true;
            SetWriteDiagnosticsSummary(WritingOlderHint);
        }
        catch (Exception ex)
        {
            _writeDiagnostics = null;
            _writeDiagnosticsOlderCore = false;
            SetWriteDiagnosticsSummary("写作诊断失败：" + ErrorMessage(ex));
        }
        finally
        {
            _writeDiagnosticsBusy = false;
            RenderWriteDiagnostics();
        }
    }

    private void RenderWriteDiagnostics()
    {
        if (WriteDiagnosticsPanel is null) return;
        WriteDiagnosticsPanel.Children.Clear();
        var result = _writeDiagnostics;
        if (result is null)
        {
            if (!_writeDiagnosticsOlderCore && (_doc is not null))
            {
                WriteDiagnosticsPanel.Children.Add(Caption("还没有诊断结果。点「运行写作诊断」检查当前章节。"));
            }
            return;
        }
        if (result.Paragraphs.Count == 0)
        {
            WriteDiagnosticsPanel.Children.Add(Caption("当前章节没有触发规则。规则只覆盖可机检的写法线索，仍建议人工通读。"));
            return;
        }
        foreach (var paragraph in result.Paragraphs)
        {
            var body = new StackPanel { Spacing = 5 };
            body.Children.Add(Txt($"第 {paragraph.BlockIndex + 1} 段 · {Shorten(paragraph.Excerpt, 160)}", "FormLabelTextStyle", selectable: true));
            body.Children.Add(Caption($"{paragraph.Chars} 字 · {paragraph.SentenceCount} 句"));
            foreach (var diagnostic in paragraph.Diagnostics)
            {
                var row = new StackPanel { Spacing = 3 };
                var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                head.Children.Add(ChipView(WritingDiagnosticKindLabel(diagnostic.Kind), "PrimarySoftBrush", "PrimaryDeepBrush"));
                var severity = WritingSeverityChip(diagnostic.Severity);
                head.Children.Add(ChipView(WritingSeverityLabel(diagnostic.Severity), severity.Background, severity.Foreground));
                row.Children.Add(head);
                if (!string.IsNullOrWhiteSpace(diagnostic.Message)) row.Children.Add(Txt(diagnostic.Message, "BodyTextStyle", selectable: true));
                if (!string.IsNullOrWhiteSpace(diagnostic.Hint)) row.Children.Add(Caption("建议：" + diagnostic.Hint));
                body.Children.Add(row);
            }
            WriteDiagnosticsPanel.Children.Add(Card(body));
        }
    }

    // -------------------------------------------------------------------------------------
    // Suggestion diff preview, partial adoption and revert
    // -------------------------------------------------------------------------------------

    private async Task LoadSuggestionDiffSummariesAsync(List<DeskEditorSuggestion> suggestions)
    {
        foreach (var suggestion in suggestions.Where(item => item.Status == "pending"))
        {
            try
            {
                var id = suggestion.Id;
                var preview = await CoreAsync(() => App.Core.PreviewEditorDiff(_projectId, id));
                var stats = preview.Stats;
                var guard = preview.Guard.Ok ? "保真通过" : "保真未通过";
                _suggestionDiffSummaries[id] = $"+新增 {stats.InsertedChars} · 删除 {stats.DeletedChars} · {guard}";
            }
            catch
            {
                // Best effort: summary lines are optional; the preview dialog reports failures.
            }
        }
    }

    private async Task PreviewSuggestionDiffAsync(DeskEditorSuggestion suggestion)
    {
        if (_doc is null) return;
        try
        {
            var preview = await CoreAsync(() => App.Core.PreviewEditorDiff(_projectId, suggestion.Id));
            var stats = preview.Stats;
            var body = new StackPanel { Spacing = 8 };
            body.Children.Add(Txt(
                $"原 {stats.OriginalChars} 字 → 新 {stats.ProposedChars} 字 · 相同 {stats.EqualChars} · 新增 {stats.InsertedChars} · 删除 {stats.DeletedChars}",
                "BodyTextStyle"));
            var guard = preview.Guard;
            if (guard.Ok)
            {
                body.Children.Add(ChipView("保真校验通过", "PineSoftBrush", "PineDeepBrush"));
            }
            else
            {
                var guardHead = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                guardHead.Children.Add(ChipView("保真校验未通过", "EmberSoftBrush", "EmberDeepBrush"));
                body.Children.Add(guardHead);
                if (!string.IsNullOrWhiteSpace(guard.Summary)) body.Children.Add(Caption(guard.Summary));
                foreach (var violation in guard.Violations)
                {
                    body.Children.Add(Caption($"• {violation.Code}：{violation.Detail}"));
                }
            }

            var checkboxes = new List<(int Index, CheckBox Box)>();
            var changedIndices = new List<int>();
            var hasChange = preview.Hunks.Any(hunk => hunk.Kind is not ("equal" or ""));
            foreach (var hunk in preview.Hunks)
            {
                var isEqual = hunk.Kind == "equal" || string.IsNullOrEmpty(hunk.Kind);
                var card = new StackPanel { Spacing = 4 };
                var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                var (bg, fg) = hunk.Kind switch
                {
                    "delete" => ("EmberSoftBrush", "EmberDeepBrush"),
                    "insert" => ("PineSoftBrush", "PineDeepBrush"),
                    _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
                };
                head.Children.Add(ChipView(WritingHunkKindLabel(hunk.Kind), bg, fg));
                head.Children.Add(Caption($"改动 #{hunk.Index}"));
                if (!isEqual)
                {
                    changedIndices.Add(hunk.Index);
                    var box = new CheckBox { Content = "采纳此改动", IsChecked = true, MinWidth = 0 };
                    box.Checked += (s, _) => UpdatePartialButton((ContentDialog)s);
                    box.Unchecked += (s, _) => UpdatePartialButton((ContentDialog)s);
                    head.Children.Add(box);
                    checkboxes.Add((hunk.Index, box));
                }
                card.Children.Add(head);
                if (isEqual)
                {
                    card.Children.Add(Caption("− " + Shorten(hunk.Original, 160)));
                }
                else if (hunk.Kind == "delete")
                {
                    var original = Txt("− " + hunk.Original, "BodyTextStyle", selectable: true);
                    original.Foreground = Br("EmberDeepBrush");
                    card.Children.Add(original);
                }
                else
                {
                    var proposed = Txt("+ " + hunk.Proposed, "BodyTextStyle", selectable: true);
                    proposed.Foreground = Br("PineDeepBrush");
                    card.Children.Add(proposed);
                }
                body.Children.Add(Card(card, sunk: true));
            }
            if (!hasChange)
            {
                body.Children.Add(Caption("原文与建议相同，没有可采纳的改动。"));
            }
            if (!guard.Ok)
            {
                body.Children.Add(Caption("保真校验未通过的建议不能部分采纳；请拒绝该建议或手工编辑。", "EmberDeepBrush"));
            }

            ContentDialog? dialog = null;
            dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "差异预览 · 部分采纳",
                Content = new ScrollViewer
                {
                    MaxHeight = 560,
                    VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                    Content = body
                },
                PrimaryButtonText = "部分采纳所选",
                SecondaryButtonText = guard.Ok ? "采纳全部" : string.Empty,
                CloseButtonText = "取消",
                DefaultButton = ContentDialogButton.Primary,
                IsPrimaryButtonEnabled = false,
            };
            void UpdatePartialButton(ContentDialog target)
            {
                target.IsPrimaryButtonEnabled = guard.Ok && checkboxes.Any(pair => pair.Box.IsChecked == true);
            }
            UpdatePartialButton(dialog);

            var result = await dialog.ShowAsync();
            if (result == ContentDialogResult.Secondary && guard.Ok)
            {
                await DecideSuggestionAsync(suggestion.Id, "accept");
                return;
            }
            if (result != ContentDialogResult.Primary) return;

            var selected = checkboxes.Where(pair => pair.Box.IsChecked == true).Select(pair => pair.Index).ToList();
            if (selected.Count == 0 || changedIndices.Count == 0) return;
            await ApplyPartialSuggestionAsync(suggestion, selected, changedIndices.Count);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            WriteStatusText.Text = WritingOlderHint;
            await ShowWriteNoticeAsync("无法预览差异", WritingOlderHint);
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "预览差异失败：" + ErrorMessage(ex);
            await ShowWriteNoticeAsync("预览差异失败", ErrorMessage(ex));
        }
    }

    private async Task ApplyPartialSuggestionAsync(DeskEditorSuggestion suggestion, List<int> selected, int changedCount)
    {
        if (_doc is null) return;
        try
        {
            if (_dirty) await FlushWriteAsync();
            if (_dirty)
            {
                WriteStatusText.Text = "请先保存或处理当前未保存修改，再部分采纳建议，避免覆盖你的文本。";
                return;
            }
            var draftId = suggestion.DraftId.Length > 0 ? suggestion.DraftId : _doc.Id;
            var result = await CoreAsync(() => App.Core.ApplyEditorPartial(
                _projectId,
                suggestion.Id,
                selected,
                draftId,
                "部分采纳建议"));
            if (result.Applied)
            {
                WriteStatusText.Text = $"已部分采纳：应用 {result.AppliedHunks.Count} 处改动（跳过 {result.SkippedHunks.Count} 处），修订已追加。";
                await ReloadDocumentAndExtrasAsync();
            }
            else if (result.Suggestion?.Status == "stale")
            {
                WriteStatusText.Text = "段落已变化，该建议已标记为 stale，未改动正文。";
                await ReloadSuggestionsOnlyAsync();
            }
            else
            {
                WriteStatusText.Text = "未应用任何改动，建议状态：" + (result.Suggestion?.Status ?? "未知");
                await ReloadSuggestionsOnlyAsync();
            }
        }
        catch (NativeCoreException ex) when (ex.Code == "conflict")
        {
            var revision = NativeCoreClient.TryGetConflictCurrentRevision(ex);
            WriteStatusText.Text = "部分采纳失败：文稿已被修改" + (revision is { } current ? $"（当前修订 {current}）" : string.Empty) + "，请重新载入后再试。";
            await ShowWriteNoticeAsync("部分采纳失败", ex.Message);
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "部分采纳失败：" + ErrorMessage(ex);
            await ShowWriteNoticeAsync("部分采纳失败", ErrorMessage(ex));
        }
    }

    private async Task ReloadSuggestionsOnlyAsync()
    {
        if (_doc is null) return;
        try
        {
            var result = await CoreAsync(() => App.Core.Invoke<DeskSuggestionList>("editor.listSuggestions", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = _doc.Id,
                ["limit"] = 50
            }));
            _suggestions = result.Suggestions;
            _suggestionDiffSummaries.Clear();
        }
        catch
        {
            // Keep the existing list when the reload fails; the status text already explains.
        }
        RenderSuggestions();
    }

    private async Task ReloadDocumentAndExtrasAsync()
    {
        if (_doc is null) return;
        try
        {
            var draftId = _doc.Id;
            var doc = await CoreAsync(() => App.Core.Invoke<DeskDocument>("document.get", new Dictionary<string, object?>
            {
                ["projectId"] = _projectId,
                ["draftId"] = draftId
            }));
            ApplyDocument(doc, preserveEditor: false);
            await LoadSuggestionsAsync();
            await LoadHistoryForCurrentDocumentAsync();
            await RefreshMetricsAndRevisionsAsync();
            RenderDesk();
            await LoadWritingExtrasAsync();
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "重新载入文稿失败：" + ErrorMessage(ex);
        }
    }

    private async Task ShowWriteNoticeAsync(string title, string message)
    {
        try
        {
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = title,
                Content = Txt(message, "BodyTextStyle", selectable: true),
                CloseButtonText = "知道了",
                DefaultButton = ContentDialogButton.Close,
            };
            await dialog.ShowAsync();
        }
        catch
        {
            // A notice dialog is best effort; the status line already carries the message.
        }
    }

    private async Task RevertSuggestionAsync(DeskEditorSuggestion suggestion)
    {
        if (_doc is null) return;
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "撤回已采纳建议？",
            Content = Txt("将把该段恢复为建议写入前的原文，并追加一条恢复修订。", "BodyTextStyle"),
            PrimaryButtonText = "撤回",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            if (_dirty) await FlushWriteAsync();
            if (_dirty)
            {
                WriteStatusText.Text = "请先保存或处理当前未保存修改，再撤回建议，避免覆盖你的文本。";
                return;
            }
            var draftId = suggestion.DraftId.Length > 0 ? suggestion.DraftId : _doc.Id;
            var result = await CoreAsync(() => App.Core.RevertEditorSuggestion(_projectId, suggestion.Id, draftId));
            if (result.Reverted)
            {
                WriteStatusText.Text = "已撤回已采纳建议，恢复原段落并追加恢复修订。";
                await ReloadDocumentAndExtrasAsync();
            }
            else
            {
                var reason = string.IsNullOrWhiteSpace(result.Reason) ? (result.Suggestion?.Status ?? "未知") : result.Reason;
                WriteStatusText.Text = "未能撤回：" + reason;
                await ReloadSuggestionsOnlyAsync();
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            WriteStatusText.Text = WritingOlderHint;
        }
        catch (NativeCoreException ex) when (ex.Code == "conflict")
        {
            var revision = NativeCoreClient.TryGetConflictCurrentRevision(ex);
            WriteStatusText.Text = revision is { } current
                ? $"无法撤回：段落在此之后已被修改（revision 当前版本 {current}），请手工核对或从修订历史恢复。"
                : "无法撤回：段落在此之后已被修改，请手工核对或从修订历史恢复。";
            await ReloadSuggestionsOnlyAsync();
        }
        catch (Exception ex)
        {
            WriteStatusText.Text = "撤回失败：" + ErrorMessage(ex);
        }
    }

    // -------------------------------------------------------------------------------------
    // Long-form blueprint & chapter audit
    // -------------------------------------------------------------------------------------

    private async void OnWriteLongformBuildClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        try
        {
            var draftId = CurrentDraftId;
            var built = await CoreAsync(() => App.Core.LongformBuild(_projectId, null, draftId));
            _writeLongformBlueprint = built.Blueprint;
            _writeLongformOlderCore = false;
            SetWriteLongformStatus(built.Blueprint is null
                ? "核心没有返回蓝图。"
                : $"已生成/重建蓝图 · {built.Blueprint.Chapters.Count} 章 · {built.Blueprint.UpdatedAt}");
            await LoadWriteLongformAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeLongformOlderCore = true;
            SetWriteLongformStatus(WritingLongformOlderHint);
            RenderWriteLongform();
        }
        catch (Exception ex)
        {
            SetWriteLongformStatus("生成长文蓝图失败：" + ErrorMessage(ex));
        }
    }

    private async void OnWriteLongformRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadWriteLongformAsync();
    }

    private async Task LoadWriteLongformAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var errors = new List<string>();
        var older = false;
        try
        {
            try
            {
                _writeLongformBlueprint = (await CoreAsync(() => App.Core.LongformGet(_projectId))).Blueprint;
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex)) { older = true; }

            try
            {
                _writeLongformProgress = await CoreAsync(() => App.Core.LongformProgress(_projectId));
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex)) { older = true; }

            try
            {
                _writeLongformDigests = (await CoreAsync(() => App.Core.LongformDigests(_projectId, null, 20))).Digests;
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex)) { older = true; }

            try
            {
                _writeLongformAudit = await CoreAsync(() => App.Core.AuditLongform(_projectId));
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                _writeLongformAudit = null;
            }
            catch (Exception ex)
            {
                errors.Add("章节审计：" + ErrorMessage(ex));
            }

            _writeLongformOlderCore = older && _writeLongformBlueprint is null && _writeLongformProgress is null;
            if (errors.Count > 0)
            {
                SetWriteLongformStatus(string.Join("；", errors));
            }
            else
            {
                SetWriteLongformStatus(_writeLongformOlderCore ? WritingLongformOlderHint : "已更新蓝图与审计 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture));
            }
        }
        finally
        {
            RenderWriteLongform();
        }
    }

    private void RenderWriteLongform()
    {
        if (WriteLongformPanel is null) return;
        WriteLongformPanel.Children.Clear();
        WriteLongformDigestPanel.Children.Clear();

        var progress = _writeLongformProgress;
        var audit = _writeLongformAudit;
        var blueprint = _writeLongformBlueprint;
        if (_writeLongformOlderCore && blueprint is null)
        {
            WriteLongformSummaryText.Text = WritingLongformOlderHint;
            WriteLongformWarningsText.Visibility = Visibility.Collapsed;
            WriteLongformCompleteNoteText.Visibility = Visibility.Collapsed;
            WriteLongformDigestTitleText.Visibility = Visibility.Collapsed;
            return;
        }

        if (progress is null || !progress.Built)
        {
            WriteLongformSummaryText.Text = "尚未生成蓝图（未生成蓝图不会显示为完成）";
        }
        else
        {
            WriteLongformSummaryText.Text =
                $"已规划 {progress.Chapters} 章 · 完成 {progress.Done} · 写作中 {progress.Drafting} · 计划 {progress.Planned} · " +
                $"字数 {LongformText.Number(progress.Words)}/{LongformText.Number(progress.TargetWords)}（{progress.Percent}%）" +
                (blueprint is null ? string.Empty : $" · 蓝图 rev={ShortHash(blueprint.UpdatedAt, 16)}");
        }

        var globalWarnings = new List<string>();
        if (audit is not null)
        {
            globalWarnings.AddRange(audit.Warnings.Where(item => !string.IsNullOrWhiteSpace(item)));
        }
        foreach (var chapter in audit?.Chapters ?? [])
        {
            foreach (var warning in chapter.Warnings)
            {
                var line = $"{chapter.Title}：{LongformAuditWarningLabel(warning.Kind)} — {warning.Message}";
                if (!globalWarnings.Contains(line)) globalWarnings.Add(line);
            }
        }
        if (globalWarnings.Count > 0)
        {
            WriteLongformWarningsText.Text = "预算不足提示 / 审计提示：" + string.Join("；", globalWarnings);
            WriteLongformWarningsText.Visibility = Visibility.Visible;
        }
        else
        {
            WriteLongformWarningsText.Text = string.Empty;
            WriteLongformWarningsText.Visibility = Visibility.Collapsed;
        }

        var blocked = audit?.CompleteBlocked == true || (progress is { Built: true } && progress.Done < progress.Chapters);
        if (blocked)
        {
            WriteLongformCompleteNoteText.Text = "尚有章节未完成：不可视为完稿。";
            WriteLongformCompleteNoteText.Visibility = Visibility.Visible;
        }
        else
        {
            WriteLongformCompleteNoteText.Text = string.Empty;
            WriteLongformCompleteNoteText.Visibility = Visibility.Collapsed;
        }

        var auditByChapter = (audit?.Chapters ?? []).ToDictionary(item => item.ChapterId, StringComparer.Ordinal);
        var auditBySection = (audit?.Chapters ?? []).Where(item => !string.IsNullOrWhiteSpace(item.SectionKey))
            .GroupBy(item => item.SectionKey, StringComparer.Ordinal)
            .ToDictionary(group => group.Key, group => group.First(), StringComparer.Ordinal);
        var chapterList = blueprint?.Chapters ?? [];
        if (chapterList.Count == 0)
        {
            WriteLongformPanel.Children.Add(Caption(progress is { Built: true }
                ? "蓝图没有章节。点「生成/重建蓝图」从当前文稿的章节派生。"
                : "点「生成/重建蓝图」把当前文稿的章节组织成长文计划。"));
        }
        foreach (var chapter in chapterList)
        {
            WriteLongformPanel.Children.Add(BuildWriteLongformChapterCard(chapter, auditByChapter, auditBySection));
        }

        if (_writeLongformDigests.Count > 0)
        {
            WriteLongformDigestTitleText.Visibility = Visibility.Visible;
            var titles = chapterList.ToDictionary(item => item.Id, item => LongformText.Title(item.Title, item.Order), StringComparer.Ordinal);
            foreach (var digest in _writeLongformDigests.OrderByDescending(item => item.CreatedAt, StringComparer.Ordinal))
            {
                var title = titles.TryGetValue(digest.ChapterId, out var known) ? known : "其他章节";
                var row = new StackPanel { Spacing = 2 };
                row.Children.Add(Txt($"{title} · {LongformDigestTime(digest.CreatedAt)} · {LongformText.Number(digest.Words)} 字 · {LongformText.Number(digest.Citations)} 引用", "FormLabelTextStyle"));
                row.Children.Add(Caption(Shorten(digest.Summary, 260)));
                WriteLongformDigestPanel.Children.Add(Card(row));
            }
        }
        else
        {
            WriteLongformDigestTitleText.Visibility = Visibility.Collapsed;
        }
    }

    private Border BuildWriteLongformChapterCard(
        LongformChapter chapter,
        Dictionary<string, LongformAuditChapter> auditByChapter,
        Dictionary<string, LongformAuditChapter> auditBySection)
    {
        var copy = chapter;
        auditByChapter.TryGetValue(copy.Id, out var auditChapter);
        if (auditChapter is null && !string.IsNullOrWhiteSpace(copy.SectionKey))
        {
            auditBySection.TryGetValue(copy.SectionKey, out auditChapter);
        }
        var body = new StackPanel { Spacing = 5 };
        var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        head.Children.Add(Caption($"第 {copy.Order} 章"));
        head.Children.Add(Txt(LongformText.Title(copy.Title, copy.Order), "FormLabelTextStyle", selectable: true));
        var status = auditChapter?.Status ?? copy.Status;
        var (bg, fg) = status switch
        {
            "done" => ("MossSoftBrush", "MossDeepBrush"),
            "drafting" => ("GoldSoftBrush", "GoldDeepBrush"),
            _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
        };
        head.Children.Add(ChipView(LongformText.StatusLabel(status), bg, fg));
        body.Children.Add(head);

        var words = auditChapter?.ActualWords ?? 0;
        var target = auditChapter?.TargetWords ?? copy.TargetWords;
        var percent = auditChapter?.Percent ?? (target > 0 ? Math.Clamp((int)Math.Round(words * 100.0 / target), 0, 100) : 0);
        body.Children.Add(Caption($"目标 {LongformText.Number(target)} 字 · 计划已记 {LongformText.Number(auditChapter?.Words ?? copy.Words)} 字 · 实际 {LongformText.Number(words)} 字 · {percent}%"));
        var bar = new ProgressBar { Minimum = 0, Maximum = 100, Value = Math.Clamp(percent, 0, 100), Height = 4 };
        body.Children.Add(bar);

        var contract = auditChapter?.Contract ?? copy.Contract;
        var actual = auditChapter?.Actual;
        if (actual is not null)
        {
            var budgetLine = $"预算 文献 {contract.Papers}/引用 {contract.Citations}/图表 {contract.Figures} · 实际 文献 {actual.Papers}/引用 {actual.Citations}/图表 {actual.Figures}";
            body.Children.Add(Caption(budgetLine, HasBudgetDeficit(contract, actual) ? "EmberDeepBrush" : null));
        }
        else
        {
            body.Children.Add(Caption($"预算 文献 {contract.Papers}/引用 {contract.Citations}/图表 {contract.Figures}（审计需 0.27.0 核心）"));
        }

        if (auditChapter is not null && auditChapter.Warnings.Count > 0)
        {
            foreach (var warning in auditChapter.Warnings)
            {
                body.Children.Add(Caption($"• {LongformAuditWarningLabel(warning.Kind)}：{warning.Message}", "GoldDeepBrush"));
            }
        }

        var statusRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        foreach (var (value, label) in new[] { ("planned", "计划中"), ("drafting", "写作中"), ("done", "已完成") })
        {
            var targetStatus = value;
            var button = ActionButton(label, status == value ? "SecondaryButtonStyle" : "GhostButtonStyle", async (_, _) => await SetChapterStatusAsync(copy.Id, targetStatus));
            statusRow.Children.Add(button);
        }
        statusRow.Children.Add(ActionButton("记录摘要检查点", "GhostButtonStyle", async (_, _) => await RecordDigestAsync(copy, words)));
        body.Children.Add(statusRow);
        return Card(body);
    }

    private static bool HasBudgetDeficit(LongformEvidenceBudget contract, LongformEvidenceBudget actual) =>
        actual.Papers > contract.Papers || actual.Citations > contract.Citations || actual.Figures > contract.Figures;

    private async Task SetChapterStatusAsync(string chapterId, string status)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        try
        {
            await CoreAsync(() => App.Core.LongformChapter(_projectId, chapterId, status));
            SetWriteLongformStatus($"章节状态已更新为「{LongformText.StatusLabel(status)}」 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture));
            await LoadWriteLongformAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetWriteLongformStatus(WritingLongformOlderHint);
        }
        catch (Exception ex)
        {
            SetWriteLongformStatus("更新章节状态失败：" + ErrorMessage(ex));
        }
    }

    private async Task RecordDigestAsync(LongformChapter chapter, int currentWords)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var summaryBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 100,
            MaxLength = 2000,
            PlaceholderText = "本章摘要检查点（最多 2000 字）"
        };
        var citationsBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            MaxLength = 9,
            PlaceholderText = "可选：引用数量（非负整数）"
        };
        var wordsBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            MaxLength = 9,
            Text = currentWords > 0 ? currentWords.ToString(CultureInfo.InvariantCulture) : string.Empty,
            PlaceholderText = "可选：字数（只增不减）"
        };
        var markDone = new CheckBox { Content = "标记章节完成", IsChecked = false };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "记录摘要检查点 · " + LongformText.Title(chapter.Title, chapter.Order),
            Content = new ScrollViewer
            {
                MaxHeight = 520,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        captionBlock("摘要（必填，≤2000 字）"),
                        summaryBox,
                        captionBlock("引用数量（可选）"),
                        citationsBox,
                        captionBlock("字数（可选）"),
                        wordsBox,
                        markDone,
                        Caption("检查点只记录计划进度，不改写正文；只有勾选「标记章节完成」才会把章节标为已完成。")
                    }
                }
            },
            PrimaryButtonText = "保存检查点",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        var summary = summaryBox.Text.Trim();
        if (summary.Length == 0)
        {
            SetWriteLongformStatus("请填写摘要后再保存检查点。");
            return;
        }
        if (!TryParseOptionalNonNegative(citationsBox.Text, out var citations))
        {
            SetWriteLongformStatus("引用数量必须是非负整数，或留空。");
            return;
        }
        if (!TryParseOptionalNonNegative(wordsBox.Text, out var words))
        {
            SetWriteLongformStatus("字数必须是非负整数，或留空。");
            return;
        }
        try
        {
            await CoreAsync(() => App.Core.LongformDigest(
                _projectId,
                chapter.Id,
                summary,
                citations,
                words,
                markDone.IsChecked == true));
            SetWriteLongformStatus("已记录摘要检查点 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture));
            await LoadWriteLongformAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetWriteLongformStatus(WritingLongformOlderHint);
        }
        catch (Exception ex)
        {
            SetWriteLongformStatus("记录检查点失败：" + ErrorMessage(ex));
        }
    }

    private static bool TryParseOptionalNonNegative(string? raw, out int value)
    {
        value = 0;
        if (string.IsNullOrWhiteSpace(raw)) return true;
        return int.TryParse(raw.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out value) && value >= 0 && value <= 2_000_000;
    }

    // -------------------------------------------------------------------------------------
    // Bilingual paragraph pairs
    // -------------------------------------------------------------------------------------

    private string? BilingualLang()
    {
        var lang = WriteBilingualLangBox?.Text?.Trim();
        return string.IsNullOrWhiteSpace(lang) ? null : lang;
    }

    private async void OnWriteBilingualRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadWriteBilingualAsync();
    }

    private async Task LoadWriteBilingualAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var draftId = CurrentDraftId;
        if (draftId is null)
        {
            _writeBilingualCompare = null;
            _writeBilingualOlderCore = false;
            SetWriteBilingualStatus("还没有结构化文稿；新建文稿后可以保存译文并对照段落。");
            RenderWriteBilingual();
            return;
        }
        try
        {
            var lang = BilingualLang();
            var result = await CoreAsync(() => App.Core.CompareBilingual(_projectId, draftId, lang));
            _writeBilingualCompare = result;
            _writeBilingualOlderCore = false;
            SetWriteBilingualStatus("已刷新对照 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture) + (lang is null ? string.Empty : $" · 语言 {lang}"));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeBilingualCompare = null;
            _writeBilingualOlderCore = true;
            SetWriteBilingualStatus(WritingBilingualOlderHint);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _writeBilingualCompare = null;
            _writeBilingualOlderCore = false;
            SetWriteBilingualStatus("当前课题还没有结构化文稿；新建文稿后可以保存译文并对照段落。");
        }
        catch (Exception ex)
        {
            _writeBilingualCompare = null;
            _writeBilingualOlderCore = false;
            SetWriteBilingualStatus("读取双语对照失败：" + ErrorMessage(ex));
        }
        RenderWriteBilingual();
    }

    private void RenderWriteBilingual()
    {
        if (WriteBilingualPanel is null) return;
        WriteBilingualPanel.Children.Clear();
        var result = _writeBilingualCompare;
        if (result is null)
        {
            WriteBilingualSummaryText.Text = string.Empty;
            if (!_writeBilingualOlderCore && CurrentDraftId is not null)
            {
                WriteBilingualPanel.Children.Add(Caption("还没有对照结果。点「刷新对照」查看段落译文状态与问题。"));
            }
            return;
        }
        var s = result.Summary;
        WriteBilingualSummaryText.Text =
            $"段落 {s.Paragraphs} · 已译 {s.Translated} · 缺失 {s.Missing} · 一致 {s.Aligned} · 待复核 {s.NeedsReview}";
        if (result.Pairs.Count == 0)
        {
            WriteBilingualPanel.Children.Add(Caption("当前文稿没有可对照的段落。"));
            return;
        }
        foreach (var pair in result.Pairs)
        {
            var copy = pair;
            var body = new StackPanel { Spacing = 5 };
            var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            var sectionTitle = string.IsNullOrWhiteSpace(copy.SectionTitle) ? copy.SectionKey : copy.SectionTitle;
            head.Children.Add(Txt($"{sectionTitle} · 第 {copy.BlockIndex + 1} 段", "FormLabelTextStyle"));
            var sourceLang = string.IsNullOrWhiteSpace(copy.SourceLang) ? "zh" : copy.SourceLang;
            head.Children.Add(ChipView($"{sourceLang}→{copy.Lang}", "PrimarySoftBrush", "PrimaryDeepBrush"));
            var chip = BilingualStatusChip(copy.Status);
            head.Children.Add(ChipView(BilingualStatusLabel(copy.Status), chip.Background, chip.Foreground));
            if (copy.SourceChanged)
            {
                head.Children.Add(ChipView("源段落已修改，译文需复核", "EmberSoftBrush", "EmberDeepBrush"));
            }
            body.Children.Add(head);

            body.Children.Add(Caption("原文：" + Shorten(copy.SourceText, 260)));
            if (string.IsNullOrWhiteSpace(copy.TranslatedText))
            {
                body.Children.Add(Caption("译文：尚未翻译"));
            }
            else
            {
                body.Children.Add(Txt("译文：" + Shorten(copy.TranslatedText, 320), "BodyTextStyle", selectable: true));
            }
            foreach (var issue in copy.Issues)
            {
                body.Children.Add(Caption($"• [{BilingualIssueKindLabel(issue.Kind)}] {issue.Detail}"));
            }

            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("填写/更新译文", "SecondaryButtonStyle", async (_, _) => await EditBilingualTranslationAsync(copy)));
            if (!string.IsNullOrWhiteSpace(copy.Id))
            {
                actions.Children.Add(ActionButton("删除译文", "GhostButtonStyle", async (_, _) => await DeleteBilingualTranslationAsync(copy)));
            }
            actions.Children.Add(ActionButton("回到原段", "GhostButtonStyle", (_, _) => JumpToParagraph(copy)));
            body.Children.Add(actions);
            WriteBilingualPanel.Children.Add(Card(body));
        }
    }

    private async void OnWriteBilingualSaveCurrentClick(object sender, RoutedEventArgs e)
    {
        await SaveCurrentSectionTranslationAsync();
    }

    private async Task SaveCurrentSectionTranslationAsync()
    {
        if (_doc is null || string.IsNullOrEmpty(_projectId)) return;
        var section = CurrentSection;
        if (section is null) return;
        var lang = BilingualLang();
        if (lang is null)
        {
            SetWriteBilingualStatus("请先填写语言代码，例如 en / zh / ja。");
            return;
        }
        var blocks = SplitBlocks(WriteEditorBox.Text);
        try
        {
            // Save each non-empty paragraph as its own translation when the editor holds multiple
            // paragraphs; a single paragraph saves directly against block 0.
            await FlushWriteAsyncSafelyAsync();
            if (blocks.Count <= 1)
            {
                var text = WriteEditorBox.Text.Trim();
                if (text.Length == 0)
                {
                    SetWriteBilingualStatus("当前段落为空，无法保存译文。");
                    return;
                }
                var saved = await CoreAsync(() => App.Core.SaveBilingualPair(_projectId, _doc.Id, section.Key, 0, lang, text));
                SetWriteBilingualStatus("已保存译文：" + BilingualPairStatus(saved.Pair));
                await LoadWriteBilingualAsync();
                return;
            }
            SetWriteBilingualStatus("当前章节有多个段落；请在下方卡片逐段点「填写/更新译文」保存各自译文。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeBilingualOlderCore = true;
            SetWriteBilingualStatus(WritingBilingualOlderHint);
            RenderWriteBilingual();
        }
        catch (Exception ex)
        {
            SetWriteBilingualStatus("保存当前段译文失败：" + ErrorMessage(ex));
        }
    }

    private static string BilingualPairStatus(BilingualPair pair) =>
        pair.SourceChanged ? "源段落已修改，需复核" : string.IsNullOrWhiteSpace(pair.Text) ? "缺失译文" : "已保存（无问题）";

    private async Task FlushWriteAsyncSafelyAsync()
    {
        if (_dirty) await FlushWriteAsync();
    }

    private async Task EditBilingualTranslationAsync(BilingualComparison comparison)
    {
        if (_doc is null || string.IsNullOrEmpty(_projectId)) return;
        var source = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 90,
            IsReadOnly = true,
            Text = comparison.SourceText
        };
        var targetBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 120,
            MaxLength = 20000,
            Text = comparison.TranslatedText ?? string.Empty,
            PlaceholderText = "输入译文…"
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = $"填写/更新译文 · {comparison.Lang}",
            Content = new ScrollViewer
            {
                MaxHeight = 560,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        captionBlock("原文（只读）"),
                        source,
                        captionBlock("译文（≤20000 字）"),
                        targetBox,
                        Caption("保存只更新译文段落，不改写原稿；对照会重新检查数字、引用、链接、术语与语气线索。")
                    }
                }
            },
            PrimaryButtonText = "保存译文",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        var text = targetBox.Text.Trim();
        if (text.Length == 0)
        {
            SetWriteBilingualStatus("译文不能为空；如需移除请用「删除译文」。");
            return;
        }
        try
        {
            var saved = await CoreAsync(() => App.Core.SaveBilingualPair(
                _projectId,
                comparison.DraftId.Length > 0 ? comparison.DraftId : _doc.Id,
                comparison.SectionKey,
                comparison.BlockIndex,
                comparison.Lang,
                text));
            await LoadWriteBilingualAsync();
            // Reload updates summary; report the saved pair's post-save status from compare if present.
            var after = _writeBilingualCompare?.Pairs.FirstOrDefault(item =>
                item.SectionKey == comparison.SectionKey && item.BlockIndex == comparison.BlockIndex && item.Lang == comparison.Lang);
            var status = after is null ? "已保存译文" : after.Status == "aligned" ? "已保存译文（无问题）" : "已保存译文（需复核）";
            SetWriteBilingualStatus(status + " · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture));
            if (after is null && saved.Pair.SourceChanged) SetWriteBilingualStatus("已保存译文（源段落已修改，需复核）");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeBilingualOlderCore = true;
            SetWriteBilingualStatus(WritingBilingualOlderHint);
            RenderWriteBilingual();
        }
        catch (Exception ex)
        {
            SetWriteBilingualStatus("保存译文失败：" + ErrorMessage(ex));
        }
    }

    private async Task DeleteBilingualTranslationAsync(BilingualComparison comparison)
    {
        if (string.IsNullOrEmpty(_projectId) || string.IsNullOrWhiteSpace(comparison.Id)) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteBilingualPair(_projectId, comparison.Id));
            SetWriteBilingualStatus("已删除译文。");
            await LoadWriteBilingualAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeBilingualOlderCore = true;
            SetWriteBilingualStatus(WritingBilingualOlderHint);
            RenderWriteBilingual();
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            SetWriteBilingualStatus("该译文已不存在，已刷新对照。");
            await LoadWriteBilingualAsync();
        }
        catch (Exception ex)
        {
            SetWriteBilingualStatus("删除译文失败：" + ErrorMessage(ex));
        }
    }

    private void JumpToParagraph(BilingualComparison comparison)
    {
        if (_doc is null) return;
        var index = _doc.Sections.FindIndex(section => string.Equals(section.Key, comparison.SectionKey, StringComparison.Ordinal));
        if (index < 0)
        {
            WriteStatusText.Text = $"找不到章节 {comparison.SectionKey}，无法定位到第 {comparison.BlockIndex + 1} 段。";
            return;
        }
        if (index != _selectedSection)
        {
            SelectSection(index, preserveUnsaved: true);
        }
        var sectionText = NormalizeLineFeed(WriteEditorBox.Text);
        var blocks = SplitBlocks(sectionText);
        if (comparison.BlockIndex >= 0 && comparison.BlockIndex < blocks.Count)
        {
            var needle = blocks[comparison.BlockIndex];
            var at = needle.Length > 0 ? sectionText.IndexOf(needle, StringComparison.Ordinal) : -1;
            if (at >= 0)
            {
                WriteEditorBox.SelectionStart = at;
                WriteEditorBox.SelectionLength = needle.Length;
            }
        }
        WriteStatusText.Text = $"已定位到第 {comparison.BlockIndex + 1} 段：{Shorten(comparison.SourceText, 60)}";
    }

    private void OnWriteBilingualCopyClick(object sender, RoutedEventArgs e)
    {
        var result = _writeBilingualCompare;
        if (result is null)
        {
            SetWriteBilingualStatus("还没有对照结果可复制；请先点「刷新对照」。");
            return;
        }
        var builder = new StringBuilder();
        var s = result.Summary;
        builder.AppendLine($"双语对照摘要 · 段落 {s.Paragraphs} · 已译 {s.Translated} · 缺失 {s.Missing} · 一致 {s.Aligned} · 待复核 {s.NeedsReview}");
        foreach (var pair in result.Pairs)
        {
            var sectionTitle = string.IsNullOrWhiteSpace(pair.SectionTitle) ? pair.SectionKey : pair.SectionTitle;
            builder.AppendLine($"[{sectionTitle} · 第 {pair.BlockIndex + 1} 段 · {pair.Lang}] {BilingualStatusLabel(pair.Status)}" +
                (pair.SourceChanged ? " · 源段落已修改" : string.Empty));
            builder.AppendLine("原文：" + pair.SourceText);
            builder.AppendLine("译文：" + (string.IsNullOrWhiteSpace(pair.TranslatedText) ? "（尚未翻译）" : pair.TranslatedText));
            foreach (var issue in pair.Issues)
            {
                builder.AppendLine($"  • [{BilingualIssueKindLabel(issue.Kind)}] {issue.Detail}");
            }
        }
        CopyTextToClipboard(builder.ToString().TrimEnd());
        SetWriteBilingualStatus("已复制对照摘要到剪贴板。");
    }

    // -------------------------------------------------------------------------------------
    // External reference clue check (network through core, explicit click only)
    // -------------------------------------------------------------------------------------

    private void OnWriteReferenceFromDraftClick(object sender, RoutedEventArgs e)
    {
        var section = CurrentSection;
        var text = section is null ? string.Empty : (WriteEditorBox.Text ?? string.Empty);
        var firstBlock = SplitBlocks(text).FirstOrDefault() ?? string.Empty;
        var seed = Shorten(firstBlock, 120);
        if (string.IsNullOrWhiteSpace(seed))
        {
            SetWriteReferenceStatus("当前段为空，无法提取检索词。");
            return;
        }
        if (WriteReferenceQueryBox is not null) WriteReferenceQueryBox.Text = seed;
        SetWriteReferenceStatus("已填入当前段开头作为检索词；点「核查线索（联网）」后确认才会联网查询。");
    }

    private async void OnWriteReferenceCheckClick(object sender, RoutedEventArgs e)
    {
        if (_writeReferenceBusy) return;
        var query = WriteReferenceQueryBox?.Text?.Trim() ?? string.Empty;
        if (query.Length < 2)
        {
            SetWriteReferenceStatus("检索词、DOI 或标题至少需要 2 个字符。");
            return;
        }
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "核查参考文献线索（联网）",
            Content = Txt("将把该检索词/DOI/标题发送到 Crossref 与 arXiv 公开接口查询题录线索；不会上传正文或密钥。是否继续？", "BodyTextStyle"),
            PrimaryButtonText = "继续核查",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;

        _writeReferenceBusy = true;
        if (WriteReferenceCheckButton is not null) WriteReferenceCheckButton.IsEnabled = false;
        SetWriteReferenceStatus("正在通过核心查询 Crossref 与 arXiv 公开接口…");
        try
        {
            var projectId = string.IsNullOrWhiteSpace(_projectId) ? null : _projectId;
            var result = await CoreAsync(() => App.Core.CheckReference(projectId, query: query));
            _writeReferenceResult = result;
            _writeReferenceOlderCore = false;
            SetWriteReferenceStatus($"核查完成 · 候选 {result.Candidates.Count} 条 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _writeReferenceResult = null;
            _writeReferenceOlderCore = true;
            SetWriteReferenceStatus(WritingReferenceOlderHint);
        }
        catch (Exception ex)
        {
            _writeReferenceResult = null;
            _writeReferenceOlderCore = false;
            SetWriteReferenceStatus("核查失败：" + ErrorMessage(ex) + "（没有结果不代表文献不存在）");
        }
        finally
        {
            _writeReferenceBusy = false;
            if (WriteReferenceCheckButton is not null) WriteReferenceCheckButton.IsEnabled = true;
            RenderWriteReference();
        }
    }

    private void RenderWriteReference()
    {
        if (WriteReferencePanel is null) return;
        WriteReferencePanel.Children.Clear();
        var result = _writeReferenceResult;
        if (result is null)
        {
            if (_writeReferenceOlderCore) WriteReferencePanel.Children.Add(Caption(WritingReferenceOlderHint));
            return;
        }
        var boundary = string.IsNullOrWhiteSpace(result.Boundary) ? WritingReferenceBoundaryFallback : result.Boundary;
        WriteReferencePanel.Children.Add(Caption(boundary, "InkFaintBrush"));
        if (!string.IsNullOrWhiteSpace(result.SavedReportId))
        {
            WriteReferencePanel.Children.Add(Caption($"已保存核查报告 #{result.SavedReportId} 到本机发现报告"));
        }
        if (result.Reports.Count > 0)
        {
            var reports = string.Join(" · ", result.Reports.Select(report =>
                $"{report.Source}：{(report.Status == "ok" ? "正常" : report.Status == "empty" ? "无结果" : "失败")} {report.Count} 条" +
                (report.RateLimited ? "（已限流）" : string.Empty)));
            WriteReferencePanel.Children.Add(Caption("来源：" + reports));
        }
        if (result.Candidates.Count == 0)
        {
            WriteReferencePanel.Children.Add(Txt("本次查询没有返回候选题录线索。没有结果不代表文献不存在；请更换 DOI/标题或到检索页进一步确认。", "BodyTextStyle"));
            return;
        }
        foreach (var candidate in result.Candidates)
        {
            var copy = candidate;
            var body = new StackPanel { Spacing = 4 };
            var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            var chip = ReferenceMatchChip(copy.Match);
            head.Children.Add(ChipView(ReferenceMatchLabel(copy.Match), chip.Background, chip.Foreground));
            head.Children.Add(Caption(string.IsNullOrWhiteSpace(copy.Source) ? "题录" : copy.Source));
            body.Children.Add(head);
            body.Children.Add(Txt(string.IsNullOrWhiteSpace(copy.Title) ? "（无标题）" : copy.Title, "FormLabelTextStyle", selectable: true));
            var meta = new List<string>();
            if (copy.Authors.Count > 0) meta.Add(string.Join(", ", copy.Authors.Take(5)) + (copy.Authors.Count > 5 ? " 等" : string.Empty));
            if (copy.Year is { } year) meta.Add(year.ToString(CultureInfo.InvariantCulture));
            if (!string.IsNullOrWhiteSpace(copy.Venue)) meta.Add(copy.Venue);
            if (meta.Count > 0) body.Children.Add(Caption(string.Join(" · ", meta)));
            if (!string.IsNullOrWhiteSpace(copy.Doi)) body.Children.Add(Caption("DOI：" + copy.Doi));
            var links = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            if (!string.IsNullOrWhiteSpace(copy.Doi))
            {
                var doi = copy.Doi.Trim();
                links.Children.Add(ActionButton("打开 DOI", "GhostButtonStyle", async (_, _) => await OpenExternalUriAsync("https://doi.org/" + Uri.EscapeDataString(doi))));
            }
            if (!string.IsNullOrWhiteSpace(copy.Url))
            {
                var url = copy.Url.Trim();
                links.Children.Add(ActionButton("打开链接", "GhostButtonStyle", async (_, _) => await OpenExternalUriAsync(url)));
            }
            if (links.Children.Count > 0) body.Children.Add(links);
            WriteReferencePanel.Children.Add(Card(body));
        }
    }

    private async Task OpenExternalUriAsync(string uriText)
    {
        if (!Uri.TryCreate(uriText, UriKind.Absolute, out var uri) || (uri.Scheme != "http" && uri.Scheme != "https"))
        {
            SetWriteReferenceStatus("链接无效，已忽略。");
            return;
        }
        try
        {
            await Windows.System.Launcher.LaunchUriAsync(uri);
        }
        catch (Exception ex)
        {
            SetWriteReferenceStatus("无法打开链接：" + ex.Message);
        }
    }
}
