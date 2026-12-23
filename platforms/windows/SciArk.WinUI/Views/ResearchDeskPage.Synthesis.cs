using System.Globalization;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;

namespace SciArk.WinUI.Views;

/// <summary>ComboBox item for choosing a saved research-map snapshot.</summary>
public sealed class SynthesisMapChoiceItem
{
    public string Id { get; init; } = string.Empty;
    public string Label { get; init; } = string.Empty;
    public ResearchMapMeta Meta { get; init; } = new();
}

/// <summary>
/// Phase 3 (core 0.26.0) Synthesize workspace: evidence matrix &amp; claim graph, deterministic
/// recompute, and the research-map workbench with immutable snapshots and diffs. Every flow
/// degrades gracefully on older cores via <see cref="NativeCoreClient.IsOlderCore"/>.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private const string SynthesisOlderHint = "当前核心版本不支持综合工作台（需要 0.26.0）。";
    private const string RecomputeNeutralNote = "重算只对照段落文本与证据摘录给出线索；不一致不代表主观问题，无法核验时请人工核对。";

    private static readonly JsonSerializerOptions SynthesisExportJson = new()
    {
        WriteIndented = true,
        Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    };

    private SynthesisMatrixResult? _synthesisMatrix;
    private SynthesisGraphResult? _synthesisGraph;
    private SynthesisConflictsResult? _synthesisConflicts;
    private SynthesisRecomputeResult? _synthesisRecompute;
    private ResearchMap? _synthesisResearchMap;
    private List<ResearchMapMeta> _synthesisMaps = [];
    private ResearchMapDiffResult? _synthesisMapDiff;
    private bool _synthesisOlderCore;
    private bool _synthesisNoDraft;
    private bool _synthesisBusy;

    // -------------------------------------------------------------------------------------
    // Labels / formatting helpers
    // -------------------------------------------------------------------------------------

    private static string RelationLabel(string? relation) => relation switch
    {
        "support" => "支持",
        "contradict" => "矛盾",
        "mention" => "提及",
        _ => string.IsNullOrWhiteSpace(relation) ? "提及" : relation
    };

    private static string ClaimStatusLabel(string? status) => status switch
    {
        "accepted" => "已确认",
        "rejected" => "已拒绝",
        "stale" => "原文已改 · 过期",
        _ => "待确认"
    };

    private static string SourceStatusLabel(string? status) => status switch
    {
        "evidence_missing" => "证据缺失",
        "anchor_out_of_range" => "锚点超界",
        "claim_stale" => "连接过期",
        "ok" => "正常",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status
    };

    private static (string Background, string Foreground) SourceStatusChip(string? status) => status switch
    {
        "ok" => ("MossSoftBrush", "MossDeepBrush"),
        "evidence_missing" => ("GoldSoftBrush", "GoldDeepBrush"),
        "anchor_out_of_range" or "claim_stale" => ("EmberSoftBrush", "EmberDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush")
    };

    private static string VerdictLabel(string? verdict) => verdict switch
    {
        "match" => "吻合",
        "mismatch" => "不一致",
        "cannot_verify" => "无法核验",
        _ => string.IsNullOrWhiteSpace(verdict) ? "未知" : verdict
    };

    private static (string Background, string Foreground) VerdictChip(string? verdict) => verdict switch
    {
        "match" => ("MossSoftBrush", "MossDeepBrush"),
        "mismatch" => ("EmberSoftBrush", "EmberDeepBrush"),
        "cannot_verify" => ("GoldSoftBrush", "GoldDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush")
    };

    private static string RecomputeKindLabel(string? kind) => kind switch
    {
        "arithmetic" => "算式算术",
        "percentage" => "百分比",
        "sample_size" => "样本量",
        "number" => "数值",
        "citation_p" => "引用编号",
        "citation_key" => "引用键",
        _ => string.IsNullOrWhiteSpace(kind) ? "数值" : kind
    };

    private static string ResearchMapCountsLine(ResearchMapCounts? counts)
    {
        if (counts is null) return "统计：—";
        return $"文献 {counts.Papers}（已分析 {counts.Analyzed} / 未分析 {counts.MissingAnalysis}）· " +
               $"证据 {counts.Evidence}（有效 {counts.ActiveEvidence} / 待复核 {counts.StaleEvidence}）· " +
               $"断言 {counts.Claims}（已确认 {counts.AcceptedClaims} / 待确认 {counts.PendingClaims}）· " +
               $"材料 {counts.Materials} · 笔记 {counts.Notes} · 术语 {counts.GlossaryTerms}";
    }

    private static string JsonValueText(JsonElement? value)
    {
        if (value is null || value.Value.ValueKind is JsonValueKind.Null or JsonValueKind.Undefined) return "—";
        var element = value.Value;
        return element.ValueKind == JsonValueKind.String ? element.GetString() ?? "—" : element.GetRawText();
    }

    private static string DiffSummaryText(JsonElement summary)
    {
        if (summary.ValueKind == JsonValueKind.String) return summary.GetString() ?? string.Empty;
        if (summary.ValueKind is JsonValueKind.Null or JsonValueKind.Undefined) return string.Empty;
        if (summary.ValueKind == JsonValueKind.Object && summary.TryGetProperty("text", out var text) && text.ValueKind == JsonValueKind.String)
        {
            return text.GetString() ?? string.Empty;
        }
        return summary.GetRawText();
    }

    private void SetSynthesisError(string message)
    {
        if (SynthesisErrorText is null) return;
        SynthesisErrorText.Text = message;
        SynthesisErrorText.Visibility = Visibility.Visible;
    }

    private void ClearSynthesisError()
    {
        if (SynthesisErrorText is null) return;
        SynthesisErrorText.Text = string.Empty;
        SynthesisErrorText.Visibility = Visibility.Collapsed;
    }

    private void SetSynthesisStatus(string message)
    {
        if (SynthesisStatusText is null) return;
        SynthesisStatusText.Text = message;
        SynthesisStatusText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
    }

    private void SetSynthesisMapNotice(string message)
    {
        if (SynthesisMapNoticeText is null) return;
        SynthesisMapNoticeText.Text = message;
        SynthesisMapNoticeText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
    }

    // -------------------------------------------------------------------------------------
    // Load
    // -------------------------------------------------------------------------------------

    private async Task LoadSynthesisAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        if (_synthesisBusy) return;
        _synthesisBusy = true;
        ClearSynthesisError();
        SetSynthesisStatus("正在载入综合工作台…");
        var draftId = _doc?.Id;
        var errors = new List<string>();
        var anyOlder = false;
        var noDraft = false;

        try
        {
            try
            {
                var matrix = await CoreAsync(() => App.Core.GetSynthesisMatrix(_projectId, draftId));
                _synthesisMatrix = matrix;
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                anyOlder = true;
            }
            catch (NativeCoreException ex) when (ex.Code == "not_found")
            {
                noDraft = true;
            }
            catch (Exception ex)
            {
                errors.Add("证据矩阵：" + ErrorMessage(ex));
            }

            try
            {
                var graph = await CoreAsync(() => App.Core.GetSynthesisGraph(_projectId, draftId));
                _synthesisGraph = graph;
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                anyOlder = true;
            }
            catch (NativeCoreException ex) when (ex.Code == "not_found")
            {
                noDraft = true;
            }
            catch (Exception ex)
            {
                errors.Add("断言图：" + ErrorMessage(ex));
            }

            try
            {
                var conflicts = await CoreAsync(() => App.Core.GetSynthesisConflicts(_projectId, draftId));
                _synthesisConflicts = conflicts;
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                anyOlder = true;
            }
            catch (NativeCoreException ex) when (ex.Code == "not_found")
            {
                noDraft = true;
            }
            catch (Exception ex)
            {
                errors.Add("冲突列表：" + ErrorMessage(ex));
            }

            await LoadResearchMapsCoreAsync(errors, () => anyOlder = true);
            _synthesisOlderCore = anyOlder;
            _synthesisNoDraft = noDraft && !anyOlder;

            if (anyOlder)
            {
                SetSynthesisError(SynthesisOlderHint);
            }
            else if (errors.Count > 0)
            {
                SetSynthesisError(string.Join("；", errors));
            }

            SetSynthesisStatus(_synthesisOlderCore
                ? string.Empty
                : $"已更新 · {DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture)}" +
                  (string.IsNullOrWhiteSpace(_synthesisMatrix?.DraftTitle) ? string.Empty : $" · 文稿「{_synthesisMatrix!.DraftTitle}」修订 r{_synthesisMatrix.Revision}"));

            RenderSynthesisMatrixArea();
            RenderResearchMapList();
        }
        finally
        {
            _synthesisBusy = false;
        }
    }

    private async Task LoadResearchMapsCoreAsync(List<string> errors, Action markOlder)
    {
        try
        {
            _synthesisMaps = await CoreAsync(() => App.Core.ListResearchMaps(_projectId, 100));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisMaps = [];
            markOlder();
        }
        catch (Exception ex)
        {
            errors.Add("快照列表：" + ErrorMessage(ex));
        }
    }

    private async Task LoadResearchMapsAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var errors = new List<string>();
        var anyOlder = false;
        await LoadResearchMapsCoreAsync(errors, () => anyOlder = true);
        if (anyOlder)
        {
            _synthesisOlderCore = true;
            SetSynthesisError(SynthesisOlderHint);
        }
        else if (errors.Count > 0)
        {
            SetSynthesisError(string.Join("；", errors));
        }
        RenderResearchMapList();
    }

    // -------------------------------------------------------------------------------------
    // Matrix / graph / conflicts
    // -------------------------------------------------------------------------------------

    private async void OnSynthesisMatrixLoadClick(object sender, RoutedEventArgs e)
    {
        await LoadSynthesisAsync();
    }

    private async void OnSynthesisGraphLoadClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        ClearSynthesisError();
        SetSynthesisStatus("正在构建断言图摘要…");
        try
        {
            _synthesisGraph = await CoreAsync(() => App.Core.GetSynthesisGraph(_projectId, _doc?.Id));
            _synthesisOlderCore = false;
            _synthesisNoDraft = false;
            RenderSynthesisMatrixArea();
            SetSynthesisStatus($"断言图已更新 · 节点 {_synthesisGraph.Summary.Nodes} · 连接 {_synthesisGraph.Summary.Edges}");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisOlderCore = true;
            SetSynthesisError(SynthesisOlderHint);
            SetSynthesisStatus(string.Empty);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _synthesisNoDraft = true;
            RenderSynthesisGraph();
            SetSynthesisStatus("当前课题还没有结构化文稿，无法构建断言图。");
        }
        catch (Exception ex)
        {
            SetSynthesisError("构建断言图失败：" + ErrorMessage(ex));
            SetSynthesisStatus(string.Empty);
        }
    }

    private void RenderSynthesisMatrixArea()
    {
        RenderSynthesisSummary();
        RenderSynthesisGraph();
        RenderSynthesisConflicts();
        RenderSynthesisMatrixRows();
    }

    private void RenderSynthesisSummary()
    {
        if (SynthesisSummaryText is null) return;
        if (_synthesisOlderCore && _synthesisMatrix is null)
        {
            SynthesisSummaryText.Text = SynthesisOlderHint;
            return;
        }
        var matrix = _synthesisMatrix;
        if (matrix is null)
        {
            SynthesisSummaryText.Text = _synthesisNoDraft
                ? "当前课题还没有结构化文稿。先在「成稿」创建文稿并生成断言连接，再回来刷新矩阵。"
                : "还没有加载矩阵。点「刷新矩阵与冲突」读取当前文稿的断言、证据与冲突。";
            return;
        }
        var s = matrix.Summary;
        var parts = new List<string>
        {
            $"断言 {s.Claims}（已确认 {s.Accepted} · 待确认 {s.Proposed} · 已拒绝 {s.Rejected} · 过期 {s.Stale}）",
            $"证据 {s.EvidenceCards} 条（有效 {s.ActiveEvidence} · 待复核 {s.StaleEvidence}）",
            $"文献 {s.Papers} 篇",
            $"冲突 {s.Conflicts} 处",
        };
        if (_synthesisConflicts is not null && _synthesisConflicts.Summary.Conflicts != s.Conflicts)
        {
            parts.Add($"冲突列表 {_synthesisConflicts.Summary.Conflicts} 处");
        }
        SynthesisSummaryText.Text = string.Join(" · ", parts);
    }

    private void RenderSynthesisGraph()
    {
        if (SynthesisGraphPanel is null) return;
        SynthesisGraphPanel.Children.Clear();
        var graph = _synthesisGraph;
        if (graph is null)
        {
            return;
        }
        var body = new StackPanel { Spacing = 4 };
        body.Children.Add(Txt("断言图摘要", "FormLabelTextStyle"));
        body.Children.Add(Caption($"节点 {graph.Summary.Nodes} · 连接 {graph.Summary.Edges} · 断言 {graph.Summary.Claims} · 证据 {graph.Summary.Evidence} · 文献 {graph.Summary.Papers} · 冲突 {graph.Summary.Conflicts}"));
        if (graph.Nodes.Count > 0)
        {
            var byType = graph.Nodes
                .GroupBy(node => string.IsNullOrWhiteSpace(node.Type) ? "node" : node.Type)
                .OrderBy(group => group.Key, StringComparer.Ordinal)
                .Select(group => $"{group.Key} {group.Count()}");
            body.Children.Add(Caption("节点类型：" + string.Join(" · ", byType)));
        }
        if (graph.Edges.Count > 0)
        {
            var byKind = graph.Edges
                .GroupBy(edge => string.IsNullOrWhiteSpace(edge.Kind) ? "edge" : edge.Kind)
                .OrderBy(group => group.Key, StringComparer.Ordinal)
                .Select(group => $"{group.Key} {group.Count()}");
            body.Children.Add(Caption("连接类型：" + string.Join(" · ", byKind)));
        }
        SynthesisGraphPanel.Children.Add(Card(body));
    }

    private void RenderSynthesisConflicts()
    {
        if (SynthesisConflictPanel is null) return;
        SynthesisConflictPanel.Children.Clear();
        var conflicts = _synthesisConflicts?.Conflicts ?? _synthesisMatrix?.Conflicts ?? [];
        if (conflicts.Count == 0)
        {
            if (!_synthesisOlderCore)
            {
                SynthesisConflictPanel.Children.Add(Caption("没有检测到支持/矛盾冲突。冲突由已确认或待确认的断言连接汇总而来。"));
            }
            return;
        }
        foreach (var conflict in conflicts)
        {
            var copy = conflict;
            var body = new StackPanel { Spacing = 5 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            header.Children.Add(ChipView(string.IsNullOrWhiteSpace(copy.Kind) ? "冲突" : copy.Kind, "EmberSoftBrush", "EmberDeepBrush"));
            if (!string.IsNullOrWhiteSpace(copy.SectionKey))
            {
                header.Children.Add(Caption($"{copy.SectionKey}#{copy.BlockIndex}"));
            }
            body.Children.Add(header);
            if (!string.IsNullOrWhiteSpace(copy.ClaimText))
            {
                body.Children.Add(Txt($"“{Shorten(copy.ClaimText, 220)}”", "FormLabelTextStyle", selectable: true));
            }
            if (!string.IsNullOrWhiteSpace(copy.Summary)) body.Children.Add(Txt(copy.Summary, "BodyTextStyle", selectable: true));
            if (!string.IsNullOrWhiteSpace(copy.Alternative)) body.Children.Add(Caption("可能的合理解释：" + copy.Alternative));
            if (!string.IsNullOrWhiteSpace(copy.Question)) body.Children.Add(Caption("建议核查的问题：" + copy.Question));
            AppendConflictSources(body, "支持", copy.Supports, "MossSoftBrush", "MossDeepBrush");
            AppendConflictSources(body, "矛盾", copy.Contradicts, "EmberSoftBrush", "EmberDeepBrush");
            if (copy.NeedsMaterial.Count > 0)
            {
                body.Children.Add(Txt("需要补充的材料", "FormLabelTextStyle"));
                var bullets = new StackPanel { Spacing = 2 };
                foreach (var item in copy.NeedsMaterial)
                {
                    bullets.Children.Add(Caption("• " + item));
                }
                body.Children.Add(bullets);
            }
            SynthesisConflictPanel.Children.Add(Card(body));
        }
    }

    private void AppendConflictSources(StackPanel target, string title, List<SynthesisConflictSource> sources, string chipBg, string chipFg)
    {
        if (sources.Count == 0) return;
        target.Children.Add(Txt($"{title}来源（{sources.Count}）", "FormLabelTextStyle"));
        foreach (var source in sources)
        {
            var row = new StackPanel { Spacing = 2 };
            var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            head.Children.Add(ChipView(RelationLabel(source.Relation), chipBg, chipFg));
            var paper = string.IsNullOrWhiteSpace(source.PaperTitle) ? (string.IsNullOrWhiteSpace(source.PaperId) ? "未知文献" : PaperTitle(source.PaperId)) : source.PaperTitle;
            head.Children.Add(Txt(Shorten(paper, 60), "CaptionTextStyle", wrap: false, selectable: true));
            if (!string.IsNullOrWhiteSpace(source.Status)) head.Children.Add(Caption(ClaimStatusLabel(source.Status)));
            row.Children.Add(head);
            if (!string.IsNullOrWhiteSpace(source.Quote))
            {
                row.Children.Add(Caption("“" + Shorten(source.Quote, 180) + "”"));
            }
            target.Children.Add(row);
        }
    }

    private void RenderSynthesisMatrixRows()
    {
        if (SynthesisMatrixRowsPanel is null) return;
        SynthesisMatrixRowsPanel.Children.Clear();
        var rows = _synthesisMatrix?.Rows ?? [];
        if (rows.Count == 0)
        {
            if (!_synthesisOlderCore)
            {
                SynthesisMatrixRowsPanel.Children.Add(Caption(_synthesisNoDraft
                    ? "当前课题还没有结构化文稿；先在「成稿」创建文稿。"
                    : "矩阵里还没有断言行。请先在「成稿」用 Copilot 审阅段落生成断言连接，或确认已有连接。"));
            }
            return;
        }
        foreach (var row in rows)
        {
            var copy = row;
            var body = new StackPanel { Spacing = 5 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            header.Children.Add(ChipView(RelationLabel(copy.Relation), "SkySoftBrush", "SkyDeepBrush"));
            header.Children.Add(ChipView(ClaimStatusLabel(copy.Status),
                copy.Status == "accepted" ? "MossSoftBrush" : copy.Status == "rejected" ? "EmberSoftBrush" : "GoldSoftBrush",
                copy.Status == "accepted" ? "MossDeepBrush" : copy.Status == "rejected" ? "EmberDeepBrush" : "GoldDeepBrush"));
            if (!string.IsNullOrWhiteSpace(copy.SourceStatus))
            {
                var statusBrush = SourceStatusChip(copy.SourceStatus);
                header.Children.Add(ChipView(SourceStatusLabel(copy.SourceStatus), statusBrush.Background, statusBrush.Foreground));
            }
            body.Children.Add(header);
            body.Children.Add(Txt($"“{Shorten(copy.ClaimText, 260)}”", "FormLabelTextStyle", selectable: true));

            var title = copy.SectionTitle ?? _doc?.Sections.FirstOrDefault(section => section.Key == copy.SectionKey)?.Title;
            var location = string.IsNullOrWhiteSpace(copy.SectionKey) ? "（未定位章节）" : $"{copy.SectionKey}#{copy.BlockIndex}";
            if (!string.IsNullOrWhiteSpace(title)) location = $"{title} · {location}";
            if (!copy.AnchorInRange) location += " · 锚点已超出当前章节";
            body.Children.Add(Caption($"{location} · 置信度 {copy.Confidence.ToString("0.00", CultureInfo.InvariantCulture)}"));

            var evidence = copy.Evidence;
            if (evidence is not null)
            {
                var sourceParts = new List<string>();
                if (!string.IsNullOrWhiteSpace(evidence.PaperTitle)) sourceParts.Add(evidence.PaperTitle);
                else if (!string.IsNullOrWhiteSpace(evidence.PaperId)) sourceParts.Add(PaperTitle(evidence.PaperId));
                if (!string.IsNullOrWhiteSpace(evidence.CitationKey)) sourceParts.Add(evidence.CitationKey);
                if (evidence.Page is { } page) sourceParts.Add($"p.{page}");
                if (!string.IsNullOrWhiteSpace(evidence.EvidenceStatus)) sourceParts.Add(EvidenceStatusLabel(evidence.EvidenceStatus));
                if (sourceParts.Count > 0) body.Children.Add(Caption("来源：" + string.Join(" · ", sourceParts)));

                var quote = string.IsNullOrWhiteSpace(evidence.Quote) ? evidence.PassageText : evidence.Quote;
                if (!string.IsNullOrWhiteSpace(quote))
                {
                    body.Children.Add(Caption("摘录：“" + Shorten(quote, 200) + "”"));
                }

                var detail = new StackPanel { Spacing = 4, Visibility = Visibility.Collapsed };
                if (!string.IsNullOrWhiteSpace(evidence.PassageText))
                {
                    detail.Children.Add(Caption("来源段落全文："));
                    detail.Children.Add(Txt(Shorten(evidence.PassageText, 900), "QuoteTextStyle", selectable: true));
                }
                if (!string.IsNullOrWhiteSpace(evidence.Quote))
                {
                    detail.Children.Add(Caption("摘录：“" + Shorten(evidence.Quote, 500) + "”"));
                }
                if (evidence.PaperAuthors.Count > 0)
                {
                    detail.Children.Add(Caption("作者：" + string.Join(", ", evidence.PaperAuthors)));
                }
                if (!string.IsNullOrWhiteSpace(evidence.PassageId))
                {
                    detail.Children.Add(Caption($"段落 ID：{ShortHash(evidence.PassageId, 12)}" +
                        (string.IsNullOrWhiteSpace(evidence.PassageHash) ? string.Empty : $" · 段落哈希 {ShortHash(evidence.PassageHash, 12)}") +
                        (string.IsNullOrWhiteSpace(evidence.QuoteHash) ? string.Empty : $" · 摘录哈希 {ShortHash(evidence.QuoteHash, 12)}")));
                }
                if (evidence.LinkedNoteIds.Count > 0)
                {
                    var notes = evidence.LinkedNoteIds.Select(id =>
                        _readNotes.FirstOrDefault(note => note.Id == id) is { } note ? Shorten(note.Title, 24) : ShortHash(id, 8));
                    detail.Children.Add(Caption("关联笔记：" + string.Join(" / ", notes)));
                }
                if (evidence.Locator is { ValueKind: not JsonValueKind.Null and not JsonValueKind.Undefined } locator)
                {
                    detail.Children.Add(Caption("定位：" + Shorten(locator.GetRawText(), 120)));
                }

                Button? toggleButton = null;
                toggleButton = ActionButton("查看证据", "GhostButtonStyle", (_, _) =>
                {
                    var expanded = detail.Visibility == Visibility.Visible;
                    detail.Visibility = expanded ? Visibility.Collapsed : Visibility.Visible;
                    if (toggleButton is not null) toggleButton.Content = expanded ? "查看证据" : "收起证据";
                });
                body.Children.Add(toggleButton);
                body.Children.Add(detail);
            }
            else if (copy.SourceStatus == "evidence_missing" || string.IsNullOrWhiteSpace(copy.PassageId))
            {
                body.Children.Add(Caption("来源证据缺失：连接指向的证据卡或段落已不存在。", "EmberBrush"));
            }
            else
            {
                body.Children.Add(Caption($"来源段落 {ShortHash(copy.PassageId, 12)}（未返回证据详情）"));
            }

            SynthesisMatrixRowsPanel.Children.Add(Card(body));
        }
    }

    // -------------------------------------------------------------------------------------
    // Deterministic recompute
    // -------------------------------------------------------------------------------------

    private async void OnSynthesisRecomputeClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var sectionKey = SynthesisRecomputeSectionBox?.Text?.Trim();
        int? blockIndex = null;
        var blockText = SynthesisRecomputeBlockBox?.Text?.Trim();
        if (!string.IsNullOrWhiteSpace(blockText))
        {
            if (!int.TryParse(blockText, NumberStyles.Integer, CultureInfo.InvariantCulture, out var parsed) || parsed < 0)
            {
                SetSynthesisError("段落序号必须是从 0 开始的非负整数，或留空。");
                return;
            }
            blockIndex = parsed;
        }
        ClearSynthesisError();
        if (SynthesisRecomputeSummaryText is not null)
        {
            SynthesisRecomputeSummaryText.Text = "正在运行确定性重算…";
        }
        try
        {
            _synthesisRecompute = await CoreAsync(() => App.Core.RecomputeSynthesis(
                _projectId,
                _doc?.Id,
                string.IsNullOrWhiteSpace(sectionKey) ? null : sectionKey,
                blockIndex));
            if (SynthesisRecomputeSummaryText is not null)
                SynthesisRecomputeSummaryText.Text = $"{RecomputeNeutralNote}\n共 {_synthesisRecompute.Summary.Total} 项 · 吻合 {_synthesisRecompute.Summary.Match} · 不一致 {_synthesisRecompute.Summary.Mismatch} · 无法核验 {_synthesisRecompute.Summary.CannotVerify}";
            RenderSynthesisRecompute();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisRecompute = null;
            if (SynthesisRecomputeSummaryText is not null) SynthesisRecomputeSummaryText.Text = string.Empty;
            RenderSynthesisRecompute(olderCore: true);
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _synthesisRecompute = null;
            _synthesisNoDraft = true;
            if (SynthesisRecomputeSummaryText is not null)
                SynthesisRecomputeSummaryText.Text = RecomputeNeutralNote + "\n当前课题还没有结构化文稿；先在「成稿」创建文稿后再重算。";
            RenderSynthesisRecompute();
        }
        catch (Exception ex)
        {
            if (SynthesisRecomputeSummaryText is not null)
                SynthesisRecomputeSummaryText.Text = RecomputeNeutralNote + "\n重算失败：" + ErrorMessage(ex);
            RenderSynthesisRecompute();
        }
    }

    private void RenderSynthesisRecompute(bool olderCore = false)
    {
        if (SynthesisRecomputePanel is null) return;
        SynthesisRecomputePanel.Children.Clear();
        if (olderCore)
        {
            SynthesisRecomputePanel.Children.Add(Caption(SynthesisOlderHint));
            return;
        }
        var result = _synthesisRecompute;
        if (result is null) return;
        if (result.Items.Count == 0)
        {
            SynthesisRecomputePanel.Children.Add(Caption("当前范围内没有可重算的数字、百分比、样本量或引用编号。"));
            return;
        }

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        actions.Children.Add(ActionButton("复制重算报告", "SecondaryButtonStyle", (_, _) =>
        {
            CopyTextToClipboard(BuildRecomputeReportText(result));
            SetSynthesisStatus("已复制重算报告到剪贴板。");
        }));
        SynthesisRecomputePanel.Children.Add(actions);

        foreach (var item in result.Items)
        {
            var copy = item;
            var body = new StackPanel { Spacing = 4 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            var verdictBrush = VerdictChip(copy.Verdict);
            header.Children.Add(ChipView(VerdictLabel(copy.Verdict), verdictBrush.Background, verdictBrush.Foreground));
            header.Children.Add(ChipView(RecomputeKindLabel(copy.Kind), "SurfaceRaisedBrush", "InkSoftBrush"));
            body.Children.Add(header);
            body.Children.Add(Txt(copy.Claim, "MonoTextStyle", selectable: true));
            if (!string.IsNullOrWhiteSpace(copy.Detail)) body.Children.Add(Txt(copy.Detail, "BodyTextStyle", selectable: true));
            if (copy.Inputs.Count > 0)
            {
                body.Children.Add(Caption("核对依据：" + string.Join(" / ", copy.Inputs)));
            }
            var anchor = copy.Anchor;
            if (anchor is not null)
            {
                var section = string.IsNullOrWhiteSpace(anchor.SectionTitle) ? anchor.SectionKey : $"{anchor.SectionTitle}（{anchor.SectionKey}）";
                body.Children.Add(Caption($"位置：{section} · 第 {anchor.ParagraphIndex + 1} 段" +
                    (string.IsNullOrWhiteSpace(anchor.Snippet) ? string.Empty : $" · “{Shorten(anchor.Snippet, 160)}”")));
            }
            var sourceParts = new List<string>();
            if (!string.IsNullOrWhiteSpace(copy.Source.PaperTitle)) sourceParts.Add(copy.Source.PaperTitle);
            if (!string.IsNullOrWhiteSpace(copy.Source.PassageId)) sourceParts.Add("段落 " + ShortHash(copy.Source.PassageId, 12));
            if (!string.IsNullOrWhiteSpace(copy.Source.EvidenceCardId)) sourceParts.Add("证据卡 " + ShortHash(copy.Source.EvidenceCardId, 12));
            if (sourceParts.Count > 0) body.Children.Add(Caption("来源：" + string.Join(" · ", sourceParts)));
            SynthesisRecomputePanel.Children.Add(Card(body));
        }
    }

    private static string BuildRecomputeReportText(SynthesisRecomputeResult result)
    {
        var builder = new System.Text.StringBuilder();
        builder.AppendLine("确定性重算报告");
        builder.AppendLine($"共 {result.Summary.Total} 项 · 吻合 {result.Summary.Match} · 不一致 {result.Summary.Mismatch} · 无法核验 {result.Summary.CannotVerify}");
        if (!string.IsNullOrWhiteSpace(result.Filters.SectionKey))
        {
            builder.AppendLine($"范围：章节 {result.Filters.SectionKey}" + (result.Filters.BlockIndex is { } block ? $" · 段落 {block}" : string.Empty));
        }
        builder.AppendLine(RecomputeNeutralNote);
        builder.AppendLine();
        foreach (var item in result.Items)
        {
            builder.AppendLine($"[{VerdictLabel(item.Verdict)}] {RecomputeKindLabel(item.Kind)} · {item.Claim}");
            if (!string.IsNullOrWhiteSpace(item.Detail)) builder.AppendLine($"  说明：{item.Detail}");
            if (item.Inputs.Count > 0) builder.AppendLine($"  依据：{string.Join(" / ", item.Inputs)}");
            if (item.Anchor is not null)
            {
                builder.AppendLine($"  位置：{item.Anchor.SectionTitle}（{item.Anchor.SectionKey}）第 {item.Anchor.ParagraphIndex + 1} 段：{Shorten(item.Anchor.Snippet, 200)}");
            }
            var source = new List<string>();
            if (!string.IsNullOrWhiteSpace(item.Source.PaperTitle)) source.Add(item.Source.PaperTitle);
            if (!string.IsNullOrWhiteSpace(item.Source.PassageId)) source.Add("passage " + item.Source.PassageId);
            if (!string.IsNullOrWhiteSpace(item.Source.EvidenceCardId)) source.Add("card " + item.Source.EvidenceCardId);
            if (source.Count > 0) builder.AppendLine($"  来源：{string.Join(" · ", source)}");
        }
        return builder.ToString().TrimEnd();
    }

    // -------------------------------------------------------------------------------------
    // Research map: generate / export / save
    // -------------------------------------------------------------------------------------

    private async void OnSynthesisMapGenerateClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        ClearSynthesisError();
        SetSynthesisMapNotice(string.Empty);
        if (SynthesisMapPreviewText is not null) SynthesisMapPreviewText.Text = "正在生成研究地图…";
        try
        {
            _synthesisResearchMap = await CoreAsync(() => App.Core.GenerateResearchMap(
                _projectId,
                string.IsNullOrWhiteSpace(SynthesisMapLabelBox?.Text) ? null : SynthesisMapLabelBox!.Text.Trim(),
                _doc?.Id));
            _synthesisOlderCore = false;
            if (SynthesisMapExportButton is not null) SynthesisMapExportButton.IsEnabled = true;
            RenderResearchMapPreview();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisResearchMap = null;
            _synthesisOlderCore = true;
            if (SynthesisMapExportButton is not null) SynthesisMapExportButton.IsEnabled = false;
            RenderResearchMapPreview();
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (Exception ex)
        {
            if (SynthesisMapPreviewText is not null) SynthesisMapPreviewText.Text = string.Empty;
            SetSynthesisError("生成研究地图失败：" + ErrorMessage(ex));
        }
    }

    private void OnSynthesisMapExportClick(object sender, RoutedEventArgs e)
    {
        if (_synthesisResearchMap is null)
        {
            SetSynthesisError("还没有可导出的研究地图，请先生成。");
            return;
        }
        CopyTextToClipboard(JsonSerializer.Serialize(_synthesisResearchMap, SynthesisExportJson));
        SetSynthesisMapNotice("已复制研究地图 JSON 到剪贴板。");
    }

    private void RenderResearchMapPreview()
    {
        if (SynthesisMapPreviewText is null || SynthesisMapPanel is null) return;
        var map = _synthesisResearchMap;
        if (map is null)
        {
            SynthesisMapPreviewText.Text = _synthesisOlderCore ? SynthesisOlderHint : "尚未生成研究地图。点「生成研究地图」查看只读预览，或「保存快照」。";
            SynthesisMapPanel.Children.Clear();
            return;
        }
        var label = string.IsNullOrWhiteSpace(map.Label) ? "未命名地图" : map.Label;
        SynthesisMapPreviewText.Text = $"{label} · 生成于 {FormatLocalTime(map.GeneratedAt)} · 修订 r{map.Revision}\n{ResearchMapCountsLine(map.Counts)}";
        SynthesisMapPanel.Children.Clear();
        if (map.Topics.Count == 0)
        {
            SynthesisMapPanel.Children.Add(Caption("还没有可归纳的主题；先分析文献并摘录证据。"));
        }
        foreach (var topic in map.Topics)
        {
            var body = new StackPanel { Spacing = 3 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            header.Children.Add(Txt(topic.Topic, "FormLabelTextStyle", wrap: false, selectable: true));
            header.Children.Add(ChipView($"{topic.PaperCount} 篇", "SkySoftBrush", "SkyDeepBrush"));
            if (topic.MissingAnalysis > 0) header.Children.Add(ChipView($"{topic.MissingAnalysis} 篇未分析", "GoldSoftBrush", "GoldDeepBrush"));
            body.Children.Add(header);
            var stances = $"支持 {topic.Stances.Supports} · 混合 {topic.Stances.Mixed} · 反驳 {topic.Stances.Refutes} · 未明 {topic.Stances.Unclear}";
            body.Children.Add(Caption($"立场：{stances} · 证据 {topic.EvidenceCount}（有效 {topic.ActiveEvidence} · 冲突计数 {topic.ClaimCount}）"));
            if (topic.Methods.Count > 0) body.Children.Add(Caption("方法：" + string.Join(" / ", topic.Methods)));
            if (topic.Populations.Count > 0) body.Children.Add(Caption("人群：" + string.Join(" / ", topic.Populations)));
            if (topic.Designs.Count > 0) body.Children.Add(Caption("设计：" + string.Join(" / ", topic.Designs)));
            SynthesisMapPanel.Children.Add(Card(body));
        }
        AppendMapCounts(SynthesisMapPanel, "方法分布", map.Methods);
        AppendMapCounts(SynthesisMapPanel, "人群分布", map.Populations);
        if (map.Controversies.Count > 0)
        {
            var body = new StackPanel { Spacing = 4 };
            body.Children.Add(Txt($"争议（{map.Controversies.Count}）", "FormLabelTextStyle"));
            foreach (var conflict in map.Controversies.Take(6))
            {
                body.Children.Add(Caption($"• {Shorten(conflict.ClaimText, 120)}" +
                    (string.IsNullOrWhiteSpace(conflict.Summary) ? string.Empty : $" — {Shorten(conflict.Summary, 120)}")));
            }
            if (map.Controversies.Count > 6) body.Children.Add(Caption($"… 等 {map.Controversies.Count} 处"));
            SynthesisMapPanel.Children.Add(Card(body));
        }
        AppendMapGaps(SynthesisMapPanel, "主题缺口", map.Gaps);
        AppendMapGaps(SynthesisMapPanel, "证据缺口", map.EvidenceGaps);
    }

    private static void AppendMapCounts(StackPanel target, string title, List<ResearchMapCount> items)
    {
        if (items.Count == 0) return;
        var body = new StackPanel { Spacing = 3 };
        body.Children.Add(Txt(title, "FormLabelTextStyle"));
        foreach (var item in items)
        {
            body.Children.Add(Caption($"• {item.Name}（{item.Count} 篇）"));
        }
        target.Children.Add(Card(body));
    }

    private static void AppendMapGaps(StackPanel target, string title, List<ResearchMapGap> gaps)
    {
        if (gaps.Count == 0) return;
        var body = new StackPanel { Spacing = 3 };
        body.Children.Add(Txt($"{title}（{gaps.Count}）", "FormLabelTextStyle"));
        foreach (var gap in gaps)
        {
            var prefix = string.IsNullOrWhiteSpace(gap.Topic) ? gap.Kind : $"{gap.Topic} · {gap.Kind}";
            body.Children.Add(Caption($"• {prefix}：{Shorten(gap.Detail, 200)}"));
        }
        target.Children.Add(Card(body));
    }

    private async void OnSynthesisMapSaveClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        ClearSynthesisError();
        SetSynthesisMapNotice(string.Empty);
        var label = SynthesisMapLabelBox?.Text?.Trim();
        try
        {
            var snapshot = await CoreAsync(() => App.Core.SaveResearchMap(
                _projectId,
                string.IsNullOrWhiteSpace(label) ? null : label,
                _doc?.Id));
            _synthesisOlderCore = false;
            SetSynthesisMapNotice($"已保存快照 #{snapshot.Id}（修订 r{snapshot.Revision}，hash {ShortHash(snapshot.ContentHash, 12)}）。");
            await LoadResearchMapsAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisOlderCore = true;
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (Exception ex)
        {
            SetSynthesisError("保存研究地图快照失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // Research map snapshots list / view / delete
    // -------------------------------------------------------------------------------------

    private async void OnSynthesisMapsRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadResearchMapsAsync();
    }

    private void RenderResearchMapList()
    {
        if (SynthesisMapsListPanel is null) return;
        SynthesisMapsListPanel.Children.Clear();

        var fromKeep = (SynthesisMapFromBox?.SelectedItem as SynthesisMapChoiceItem)?.Id;
        var toKeep = (SynthesisMapToBox?.SelectedItem as SynthesisMapChoiceItem)?.Id;
        var choices = _synthesisMaps.Select(meta => new SynthesisMapChoiceItem
        {
            Id = meta.Id,
            Meta = meta,
            Label = $"{(string.IsNullOrWhiteSpace(meta.Label) ? "未命名快照" : meta.Label)} · {FormatLocalTime(meta.CreatedAt)} · r{meta.Revision} · {ShortHash(meta.ContentHash, 8)}",
        }).ToList();
        if (SynthesisMapFromBox is not null)
        {
            SynthesisMapFromBox.ItemsSource = choices;
            SynthesisMapFromBox.SelectedItem = choices.FirstOrDefault(item => item.Id == fromKeep) ?? (choices.Count >= 2 ? choices[1] : choices.FirstOrDefault());
        }
        if (SynthesisMapToBox is not null)
        {
            SynthesisMapToBox.ItemsSource = choices;
            SynthesisMapToBox.SelectedItem = choices.FirstOrDefault(item => item.Id == toKeep) ?? choices.FirstOrDefault();
        }

        if (_synthesisOlderCore && _synthesisMaps.Count == 0)
        {
            SynthesisMapsListPanel.Children.Add(Caption(SynthesisOlderHint));
            return;
        }
        if (_synthesisMaps.Count == 0)
        {
            SynthesisMapsListPanel.Children.Add(Caption("还没有保存过研究地图快照。点「保存快照」记录当前地图，之后可比较两次快照的差异。"));
            return;
        }
        foreach (var meta in _synthesisMaps)
        {
            var copy = meta;
            var body = new StackPanel { Spacing = 4 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            header.Children.Add(Txt(string.IsNullOrWhiteSpace(copy.Label) ? "未命名快照" : copy.Label, "FormLabelTextStyle", wrap: false, selectable: true));
            header.Children.Add(ChipView($"r{copy.Revision}", "SkySoftBrush", "SkyDeepBrush"));
            header.Children.Add(Caption($"#{copy.Id} · {FormatLocalTime(copy.CreatedAt)} · hash {ShortHash(copy.ContentHash, 12)}"));
            body.Children.Add(header);
            body.Children.Add(Caption(ResearchMapCountsLine(copy.Counts)));
            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("查看", "SecondaryButtonStyle", async (_, _) => await OpenResearchMapSnapshotAsync(copy)));
            actions.Children.Add(ActionButton("复制 JSON", "GhostButtonStyle", async (_, _) =>
            {
                try
                {
                    var full = await CoreAsync(() => App.Core.GetResearchMap(_projectId, copy.Id));
                    CopyTextToClipboard(JsonSerializer.Serialize(full, SynthesisExportJson));
                    SetSynthesisMapNotice($"已复制快照 #{copy.Id} 的 JSON 到剪贴板。");
                }
                catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
                {
                    SetSynthesisError(SynthesisOlderHint);
                }
                catch (Exception ex)
                {
                    SetSynthesisError("读取快照失败：" + ErrorMessage(ex));
                }
            }));
            actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) => await DeleteResearchMapSnapshotAsync(copy)));
            body.Children.Add(actions);
            SynthesisMapsListPanel.Children.Add(Card(body));
        }
    }

    private async Task OpenResearchMapSnapshotAsync(ResearchMapMeta meta)
    {
        ClearSynthesisError();
        try
        {
            var snapshot = await CoreAsync(() => App.Core.GetResearchMap(_projectId, meta.Id));
            var payload = snapshot.Payload ?? new ResearchMap();
            var body = new StackPanel { Spacing = 6 };
            body.Children.Add(Txt(string.IsNullOrWhiteSpace(snapshot.Label) ? "未命名快照" : snapshot.Label, "FormLabelTextStyle", selectable: true));
            body.Children.Add(Caption($"#{snapshot.Id} · {FormatLocalTime(snapshot.CreatedAt)} · 修订 r{snapshot.Revision} · hash {snapshot.ContentHash}"));
            body.Children.Add(Caption(ResearchMapCountsLine(snapshot.Counts)));
            if (payload.Topics.Count > 0)
            {
                body.Children.Add(Txt("主题", "FormLabelTextStyle"));
                foreach (var topic in payload.Topics)
                {
                    body.Children.Add(Caption($"• {topic.Topic} · {topic.PaperCount} 篇 · 立场 支持 {topic.Stances.Supports}/混合 {topic.Stances.Mixed}/反驳 {topic.Stances.Refutes}/未明 {topic.Stances.Unclear} · 证据 {topic.EvidenceCount}"));
                }
            }
            if (payload.Gaps.Count > 0)
            {
                body.Children.Add(Txt("主题缺口", "FormLabelTextStyle"));
                foreach (var gap in payload.Gaps) body.Children.Add(Caption($"• {gap.Topic} · {gap.Kind}：{Shorten(gap.Detail, 180)}"));
            }
            if (payload.EvidenceGaps.Count > 0)
            {
                body.Children.Add(Txt("证据缺口", "FormLabelTextStyle"));
                foreach (var gap in payload.EvidenceGaps) body.Children.Add(Caption($"• {gap.Topic} · {gap.Kind}：{Shorten(gap.Detail, 180)}"));
            }
            if (payload.Controversies.Count > 0)
            {
                body.Children.Add(Txt("争议", "FormLabelTextStyle"));
                foreach (var conflict in payload.Controversies)
                {
                    body.Children.Add(Caption($"• {Shorten(conflict.ClaimText, 140)}" +
                        (string.IsNullOrWhiteSpace(conflict.Summary) ? string.Empty : $" — {Shorten(conflict.Summary, 140)}")));
                }
            }
            var json = JsonSerializer.Serialize(snapshot, SynthesisExportJson);
            body.Children.Add(Txt("快照 JSON", "FormLabelTextStyle"));
            body.Children.Add(new ScrollViewer
            {
                MaxHeight = 220,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = Txt(json, "MonoTextStyle", selectable: true)
            });

            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "研究地图快照",
                Content = new ScrollViewer
                {
                    MaxHeight = 540,
                    VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                    Content = body
                },
                PrimaryButtonText = "复制 JSON",
                CloseButtonText = "关闭",
                DefaultButton = ContentDialogButton.Close
            };
            if (await dialog.ShowAsync() == ContentDialogResult.Primary)
            {
                CopyTextToClipboard(json);
                SetSynthesisMapNotice($"已复制快照 #{snapshot.Id} 的 JSON 到剪贴板。");
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisOlderCore = true;
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (Exception ex)
        {
            SetSynthesisError("读取快照失败：" + ErrorMessage(ex));
        }
    }

    private async Task DeleteResearchMapSnapshotAsync(ResearchMapMeta meta)
    {
        var label = string.IsNullOrWhiteSpace(meta.Label) ? "未命名快照" : meta.Label;
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "删除快照？",
            Content = Txt($"将删除研究地图快照「{label}」（#{meta.Id}）；不影响文稿、证据与文献。此操作不可撤销。", "BodyTextStyle"),
            PrimaryButtonText = "删除",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteResearchMap(_projectId, meta.Id));
            SetSynthesisMapNotice($"已删除快照「{label}」。");
            _synthesisMapDiff = null;
            RenderResearchMapDiff();
            await LoadResearchMapsAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisOlderCore = true;
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (Exception ex)
        {
            SetSynthesisError("删除快照失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // Research map snapshot diff
    // -------------------------------------------------------------------------------------

    private async void OnSynthesisMapDiffClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var fromId = (SynthesisMapFromBox?.SelectedItem as SynthesisMapChoiceItem)?.Id;
        var toId = (SynthesisMapToBox?.SelectedItem as SynthesisMapChoiceItem)?.Id;
        if (string.IsNullOrWhiteSpace(fromId) || string.IsNullOrWhiteSpace(toId))
        {
            SetSynthesisError("请先选择起点与终点快照；需要至少保存两份快照。");
            return;
        }
        ClearSynthesisError();
        if (SynthesisMapDiffPanel is not null)
        {
            SynthesisMapDiffPanel.Children.Clear();
            SynthesisMapDiffPanel.Children.Add(Caption("正在比较快照…"));
        }
        try
        {
            _synthesisMapDiff = await CoreAsync(() => App.Core.DiffResearchMaps(_projectId, fromId, toId));
            _synthesisOlderCore = false;
            if (SynthesisMapDiffCopyButton is not null) SynthesisMapDiffCopyButton.IsEnabled = true;
            RenderResearchMapDiff();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _synthesisMapDiff = null;
            _synthesisOlderCore = true;
            if (SynthesisMapDiffCopyButton is not null) SynthesisMapDiffCopyButton.IsEnabled = false;
            RenderResearchMapDiff();
            SetSynthesisError(SynthesisOlderHint);
        }
        catch (Exception ex)
        {
            _synthesisMapDiff = null;
            if (SynthesisMapDiffPanel is not null)
            {
                SynthesisMapDiffPanel.Children.Clear();
                SynthesisMapDiffPanel.Children.Add(Caption("比较快照失败：" + ErrorMessage(ex), "EmberBrush"));
            }
        }
    }

    private void OnSynthesisMapDiffCopyClick(object sender, RoutedEventArgs e)
    {
        if (_synthesisMapDiff is null)
        {
            SetSynthesisError("还没有可复制的差异结果，请先比较两份快照。");
            return;
        }
        CopyTextToClipboard(BuildResearchMapDiffText(_synthesisMapDiff));
        SetSynthesisMapNotice("已复制差异摘要到剪贴板。");
    }

    private void RenderResearchMapDiff()
    {
        if (SynthesisMapDiffPanel is null) return;
        SynthesisMapDiffPanel.Children.Clear();
        var diff = _synthesisMapDiff;
        if (diff is null)
        {
            if (_synthesisOlderCore) SynthesisMapDiffPanel.Children.Add(Caption(SynthesisOlderHint));
            return;
        }
        var fromLabel = string.IsNullOrWhiteSpace(diff.From.Label) ? $"#{diff.From.Id}" : $"{diff.From.Label}（#{diff.From.Id}）";
        var toLabel = string.IsNullOrWhiteSpace(diff.To.Label) ? $"#{diff.To.Id}" : $"{diff.To.Label}（#{diff.To.Id}）";
        SynthesisMapDiffPanel.Children.Add(Caption($"比较：{fromLabel} r{diff.From.Revision} → {toLabel} r{diff.To.Revision}"));
        var summary = DiffSummaryText(diff.Summary);
        if (!string.IsNullOrWhiteSpace(summary))
        {
            SynthesisMapDiffPanel.Children.Add(Txt(summary, "BodyTextStyle", selectable: true));
        }
        if (diff.SameContent)
        {
            SynthesisMapDiffPanel.Children.Add(Caption("内容一致（没有变化）", "MossBrush"));
            return;
        }

        AppendStringDiff(SynthesisMapDiffPanel, "新增主题", diff.TopicsAdded, "MossBrush");
        AppendStringDiff(SynthesisMapDiffPanel, "移除主题", diff.TopicsRemoved, "EmberBrush");
        if (diff.TopicChanges.Count > 0)
        {
            SynthesisMapDiffPanel.Children.Add(Txt($"主题字段变化（{diff.TopicChanges.Count}）", "FormLabelTextStyle"));
            foreach (var change in diff.TopicChanges)
            {
                var body = new StackPanel { Spacing = 2 };
                body.Children.Add(Caption($"{change.Topic} · {change.Change}"));
                foreach (var field in change.Fields)
                {
                    body.Children.Add(Caption($"  {field.Name}：{JsonValueText(field.Before)} → {JsonValueText(field.After)}"));
                }
                SynthesisMapDiffPanel.Children.Add(Card(body));
            }
        }
        AppendStringDiff(SynthesisMapDiffPanel, "新增方法", diff.MethodsAdded, "MossBrush");
        AppendStringDiff(SynthesisMapDiffPanel, "移除方法", diff.MethodsRemoved, "EmberBrush");
        AppendGapDiff(SynthesisMapDiffPanel, "新增缺口", diff.GapsAdded, "MossBrush");
        AppendGapDiff(SynthesisMapDiffPanel, "移除缺口", diff.GapsRemoved, "EmberBrush");
        AppendConflictDiff(SynthesisMapDiffPanel, "新增争议", diff.ControversiesAdded, "MossBrush");
        AppendConflictDiff(SynthesisMapDiffPanel, "移除争议", diff.ControversiesRemoved, "EmberBrush");
        if (diff.Counts.Count > 0)
        {
            SynthesisMapDiffPanel.Children.Add(Txt("计数变化", "FormLabelTextStyle"));
            foreach (var count in diff.Counts)
            {
                SynthesisMapDiffPanel.Children.Add(Caption($"{count.Name}：{JsonValueText(count.Before)} → {JsonValueText(count.After)}"));
            }
        }
    }

    private static void AppendStringDiff(StackPanel target, string title, List<string> items, string brushKey)
    {
        if (items.Count == 0) return;
        target.Children.Add(Txt($"{title}（{items.Count}）", "FormLabelTextStyle"));
        foreach (var item in items)
        {
            target.Children.Add(Caption("• " + item, brushKey));
        }
    }

    private static void AppendGapDiff(StackPanel target, string title, List<ResearchMapGap> items, string brushKey)
    {
        if (items.Count == 0) return;
        target.Children.Add(Txt($"{title}（{items.Count}）", "FormLabelTextStyle"));
        foreach (var gap in items)
        {
            target.Children.Add(Caption($"• {gap.Topic} · {gap.Kind}：{Shorten(gap.Detail, 180)}", brushKey));
        }
    }

    private static void AppendConflictDiff(StackPanel target, string title, List<SynthesisConflict> items, string brushKey)
    {
        if (items.Count == 0) return;
        target.Children.Add(Txt($"{title}（{items.Count}）", "FormLabelTextStyle"));
        foreach (var conflict in items)
        {
            target.Children.Add(Caption($"• {Shorten(conflict.ClaimText, 140)}" +
                (string.IsNullOrWhiteSpace(conflict.Summary) ? string.Empty : $" — {Shorten(conflict.Summary, 140)}"), brushKey));
        }
    }

    private static string BuildResearchMapDiffText(ResearchMapDiffResult diff)
    {
        var builder = new System.Text.StringBuilder();
        builder.AppendLine("研究地图快照差异");
        builder.AppendLine($"起点：{(string.IsNullOrWhiteSpace(diff.From.Label) ? "未命名快照" : diff.From.Label)}（#{diff.From.Id} · r{diff.From.Revision} · {diff.From.CreatedAt}）");
        builder.AppendLine($"终点：{(string.IsNullOrWhiteSpace(diff.To.Label) ? "未命名快照" : diff.To.Label)}（#{diff.To.Id} · r{diff.To.Revision} · {diff.To.CreatedAt}）");
        builder.AppendLine($"内容一致：{(diff.SameContent ? "是（没有变化）" : "否")}");
        var summary = DiffSummaryText(diff.Summary);
        if (!string.IsNullOrWhiteSpace(summary)) builder.AppendLine($"摘要：{summary}");
        if (diff.SameContent) return builder.ToString().TrimEnd();

        void AppendList(string title, IEnumerable<string> items)
        {
            var list = items.ToList();
            if (list.Count == 0) return;
            builder.AppendLine($"--- {title}（{list.Count}） ---");
            foreach (var item in list) builder.AppendLine("• " + item);
        }
        AppendList("新增主题", diff.TopicsAdded);
        AppendList("移除主题", diff.TopicsRemoved);
        if (diff.TopicChanges.Count > 0)
        {
            builder.AppendLine($"--- 主题字段变化（{diff.TopicChanges.Count}） ---");
            foreach (var change in diff.TopicChanges)
            {
                builder.AppendLine($"{change.Topic} · {change.Change}");
                foreach (var field in change.Fields)
                {
                    builder.AppendLine($"  {field.Name}：{JsonValueText(field.Before)} → {JsonValueText(field.After)}");
                }
            }
        }
        AppendList("新增方法", diff.MethodsAdded);
        AppendList("移除方法", diff.MethodsRemoved);
        AppendList("新增缺口", diff.GapsAdded.Select(gap => $"{gap.Topic} · {gap.Kind}：{gap.Detail}"));
        AppendList("移除缺口", diff.GapsRemoved.Select(gap => $"{gap.Topic} · {gap.Kind}：{gap.Detail}"));
        AppendList("新增争议", diff.ControversiesAdded.Select(conflict => $"{conflict.ClaimText}" + (string.IsNullOrWhiteSpace(conflict.Summary) ? string.Empty : $" — {conflict.Summary}")));
        AppendList("移除争议", diff.ControversiesRemoved.Select(conflict => $"{conflict.ClaimText}" + (string.IsNullOrWhiteSpace(conflict.Summary) ? string.Empty : $" — {conflict.Summary}")));
        if (diff.Counts.Count > 0)
        {
            builder.AppendLine("--- 计数变化 ---");
            foreach (var count in diff.Counts)
            {
                builder.AppendLine($"{count.Name}：{JsonValueText(count.Before)} → {JsonValueText(count.After)}");
            }
        }
        return builder.ToString().TrimEnd();
    }
}
