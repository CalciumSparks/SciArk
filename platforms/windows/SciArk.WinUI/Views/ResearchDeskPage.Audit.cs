using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Phase 5 (core 0.28.0) review &amp; publishing prep: saved review reports (JSON / HTML /
/// Markdown), deterministic local statcheck, the integrity report, figure color contrast and
/// provenance records, and PDF preflight. Every block degrades gracefully on older cores via
/// <see cref="NativeCoreClient.IsOlderCore"/>; all flows are local-only (no network).
/// </summary>
public sealed partial class ResearchDeskPage
{
    private const string ReviewReportOlderHint = "当前核心版本不支持复核报告导出（需要 0.28.0）。";
    private const string ReviewStatcheckOlderHint = "当前核心版本不支持统计一致性重算（需要 0.28.0）。";
    private const string ReviewIntegrityOlderHint = "当前核心版本不支持完整性报告（需要 0.28.0）。";
    private const string ReviewColorOlderHint = "当前核心版本不支持配色对比度检查（需要 0.28.0）。";
    private const string ReviewFiguresOlderHint = "当前核心版本不支持图表溯源记录（需要 0.28.0）。";
    private const string ReviewPreflightOlderHint = "当前核心版本不支持 PDF 预检（需要 0.28.0）。";
    private const string ReviewIntegrityBoundaryFallback = "完整性报告是本机规则汇总，不替代同行评审或出版方检查。";
    private const string ReviewStatcheckBoundary = "结果只分「相容 / 不相容 / 无法核验」，仅是线索不替代统计复核。";
    private const int ReviewReportDialogDisplayLimit = 40000;

    private List<ReviewReportMeta> _reviewReports = [];
    private bool _reviewReportsOlderCore;
    private string? _reviewReportNotice;
    private string? _reviewReportError;
    private bool _reviewReportExportBusy;
    private bool _reviewReportRefreshBusy;

    private StatCheckRunResult? _reviewStatcheck;
    private bool _reviewStatcheckOlderCore;
    private bool _reviewStatcheckBusy;

    private IntegrityReportResult? _reviewIntegrity;
    private bool _reviewIntegrityOlderCore;
    private bool _reviewIntegrityBusy;

    private ColorCheckResult? _reviewColorResult;
    private string _reviewColorStatus = "尚未检查配色。";

    private List<FigureRecord> _reviewFigures = [];
    private bool _reviewFiguresOlderCore;
    private bool _reviewFiguresBusy;

    private PdfPreflightResult? _reviewPreflight;
    private string _reviewPreflightStatus = string.Empty;
    private bool _reviewPreflightBusy;

    private sealed class ReviewPreflightPaperItem
    {
        public string Id { get; init; } = string.Empty;
        public string Label { get; init; } = string.Empty;
    }

    // -------------------------------------------------------------------------------------
    // Supplement loading (called from LoadReviewAsync)
    // -------------------------------------------------------------------------------------

    private async Task LoadReviewSupplementAsync(bool refreshStatcheck)
    {
        await LoadReviewReportsAsync();
        if (refreshStatcheck || _reviewStatcheck is null)
        {
            await LoadReviewStatcheckAsync();
        }
        await LoadReviewIntegrityAsync();
        await LoadReviewFiguresAsync();
        PopulatePreflightPapers();
    }

    // -------------------------------------------------------------------------------------
    // Saved review reports
    // -------------------------------------------------------------------------------------

    private void SetReviewReportNotice(string message)
    {
        _reviewReportNotice = message;
        _reviewReportError = null;
        RenderReviewReportNotices();
    }

    private void SetReviewReportError(string message)
    {
        _reviewReportError = message;
        _reviewReportNotice = null;
        RenderReviewReportNotices();
    }

    private void RenderReviewReportNotices()
    {
        if (ReviewReportNoticeText is not null)
        {
            ReviewReportNoticeText.Text = _reviewReportNotice ?? string.Empty;
            ReviewReportNoticeText.Visibility = string.IsNullOrWhiteSpace(_reviewReportNotice)
                ? Visibility.Collapsed
                : Visibility.Visible;
        }
        if (ReviewReportErrorText is not null)
        {
            ReviewReportErrorText.Text = _reviewReportError ?? string.Empty;
            ReviewReportErrorText.Visibility = string.IsNullOrWhiteSpace(_reviewReportError)
                ? Visibility.Collapsed
                : Visibility.Visible;
        }
    }

    private async Task LoadReviewReportsAsync()
    {
        if (ReviewReportsPanel is null) return;
        _reviewReportRefreshBusy = true;
        try
        {
            var reports = await CoreAsync(() => App.Core.ListReviewReports(_projectId, 50));
            _reviewReports = reports;
            _reviewReportsOlderCore = false;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewReports = [];
            _reviewReportsOlderCore = true;
        }
        catch (Exception ex)
        {
            _reviewReports = [];
            _reviewReportsOlderCore = false;
            SetReviewReportError("读取历史复核报告失败：" + ErrorMessage(ex));
        }
        finally
        {
            _reviewReportRefreshBusy = false;
        }
        RenderReviewReports();
    }

    private void RenderReviewReports()
    {
        if (ReviewReportsPanel is null) return;
        ReviewReportsPanel.Children.Clear();
        if (_reviewReportsOlderCore)
        {
            ReviewReportsPanel.Children.Add(Caption(ReviewReportOlderHint, "InkFaintBrush"));
            return;
        }
        if (_reviewReports.Count == 0)
        {
            ReviewReportsPanel.Children.Add(Caption("还没有保存的复核报告。点击上方按钮导出即可在本机保存。"));
            return;
        }
        foreach (var report in _reviewReports)
        {
            ReviewReportsPanel.Children.Add(BuildReviewReportCard(report));
        }
    }

    private Border BuildReviewReportCard(ReviewReportMeta report)
    {
        var body = new StackPanel { Spacing = 6 };
        var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        header.Children.Add(ReviewPill(ReviewReportFormatLabel(report.Format), "PrimarySoftBrush", "PrimaryDeepBrush"));
        var label = string.IsNullOrWhiteSpace(report.Label) ? "未命名报告" : report.Label.Trim();
        var title = Txt(label, "SectionTitleTextStyle", selectable: true);
        title.VerticalAlignment = VerticalAlignment.Center;
        header.Children.Add(title);
        body.Children.Add(header);

        body.Children.Add(Caption(
            $"#{report.Id} · {FormatLocalTime(report.CreatedAt)} · 发现 {report.Findings} 条 · 已处置 {report.Reviewed} 条 · hash {ShortHash(report.ContentHash, 12)}"));
        var draftPart = string.IsNullOrWhiteSpace(report.DraftTitle) ? "（未命名文稿）" : Shorten(report.DraftTitle, 48);
        body.Children.Add(Caption(
            $"文稿：{draftPart}" +
            (string.IsNullOrWhiteSpace(report.RuleVersion) ? string.Empty : $" · 规则 {report.RuleVersion}") +
            (string.IsNullOrWhiteSpace(report.InputHash) ? string.Empty : $" · input {ShortHash(report.InputHash, 12)}")));

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var captured = report;
        actions.Children.Add(ActionButton("查看", "SecondaryButtonStyle", async (_, _) => await OpenReviewReportAsync(captured)));
        actions.Children.Add(ActionButton("复制 JSON", "GhostButtonStyle", async (_, _) => await CopySavedReviewReportJsonAsync(captured)));
        actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) => await DeleteReviewReportAsync(captured)));
        body.Children.Add(actions);
        return Card(body);
    }

    private static string ReviewReportFormatLabel(string? format) => format switch
    {
        "json" => "JSON",
        "html" => "HTML",
        "markdown" => "Markdown",
        _ => string.IsNullOrWhiteSpace(format) ? "报告" : format,
    };

    private async void OnReviewExportJsonClick(object sender, RoutedEventArgs e) =>
        await ExportReviewReportAsync("json", save: true);

    private async void OnReviewExportHtmlClick(object sender, RoutedEventArgs e) =>
        await ExportReviewReportAsync("html", save: true);

    private async void OnReviewExportMarkdownClick(object sender, RoutedEventArgs e) =>
        await ExportReviewReportAsync("markdown", save: true);

    private async void OnReviewReportRefreshClick(object sender, RoutedEventArgs e)
    {
        if (_reviewReportRefreshBusy) return;
        await LoadReviewReportsAsync();
    }

    private async Task ExportReviewReportAsync(string format, bool save)
    {
        if (_reviewReportExportBusy) return;
        _reviewReportExportBusy = true;
        _reviewReportError = null;
        RenderReviewReportNotices();
        try
        {
            var label = (ReviewReportLabelBox?.Text ?? string.Empty).Trim();
            var draftId = _doc?.Id;
            var result = await CoreAsync(() => App.Core.CreateReviewReport(
                _projectId,
                draftId,
                format,
                string.IsNullOrWhiteSpace(label) ? null : label,
                save));
            var report = result.Report;
            var content = result.Content ?? string.Empty;
            var formatLabel = ReviewReportFormatLabel(report.Format.Length > 0 ? report.Format : format);
            var hashPrefix = ShortHash(report.ContentHash, 12);
            var idText = string.IsNullOrWhiteSpace(report.Id) ? "未保存" : "#" + report.Id;

            if (format == "html")
            {
                string? savedPath = null;
                string? writeError = null;
                if (save && !string.IsNullOrWhiteSpace(report.Id))
                {
                    try
                    {
                        savedPath = WriteReviewHtmlExport(report.Id, content);
                    }
                    catch (Exception ex)
                    {
                        writeError = ex.Message;
                    }
                }
                CopyTextToClipboard(content);
                var notice = $"已保存复核报告 {idText}（{formatLabel}，hash {hashPrefix}）";
                if (savedPath is not null)
                {
                    notice += $"；HTML 已保存到 {savedPath}";
                }
                else if (writeError is not null)
                {
                    notice += $"；HTML 文件写入失败（{writeError}），已复制 HTML 到剪贴板";
                }
                else
                {
                    notice += "；已复制 HTML 到剪贴板";
                }
                SetReviewReportNotice(notice);
                await ShowReportDialogAsync("复核 HTML 审计报告", content, format, savedPath,
                    metaText: $"{idText} · {formatLabel} · hash {hashPrefix} · createdAt {FormatLocalTime(report.CreatedAt)}");
            }
            else
            {
                CopyTextToClipboard(content);
                var copied = format == "markdown" ? "已复制 Markdown 到剪贴板" : "已复制 JSON 到剪贴板";
                SetReviewReportNotice($"已保存复核报告 {idText}（{formatLabel}，hash {hashPrefix}）；{copied}。");
                await ShowReportDialogAsync(
                    format == "markdown" ? "复核 Markdown 报告" : "复核 JSON 报告",
                    content,
                    format,
                    savedPath: null,
                    metaText: $"{idText} · {formatLabel} · hash {hashPrefix} · createdAt {FormatLocalTime(report.CreatedAt)}");
            }

            if (save)
            {
                await LoadReviewReportsAsync();
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetReviewReportError(ReviewReportOlderHint);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            SetReviewReportError("当前课题还没有可导出的文稿或复核结果。请先到「成稿」写入章节并运行复核。");
        }
        catch (Exception ex)
        {
            SetReviewReportError("导出复核报告失败：" + ErrorMessage(ex));
        }
        finally
        {
            _reviewReportExportBusy = false;
        }
    }

    /// <summary>
    /// Writes the rendered HTML report under the project workspace's <c>exports</c> folder (or the
    /// core data dir when no custom workspace folder is recorded). Throws on IO failures so the
    /// caller can report them honestly while still keeping the clipboard copy.
    /// </summary>
    private string WriteReviewHtmlExport(string reportId, string html)
    {
        var baseDir = (_project.WorkspaceDir ?? string.Empty).Trim();
        if (baseDir.Length == 0) baseDir = (_dataDir ?? string.Empty).Trim();
        if (baseDir.Length == 0)
        {
            throw new InvalidOperationException("项目目录未知");
        }
        var exportsDir = Path.Combine(baseDir, "exports");
        Directory.CreateDirectory(exportsDir);
        var safeId = new string(reportId.Select(ch => char.IsLetterOrDigit(ch) || ch == '-' || ch == '_' ? ch : '_').ToArray());
        if (safeId.Length == 0) safeId = "report";
        var path = Path.Combine(exportsDir, $"review-{safeId}.html");
        File.WriteAllText(path, html, new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
        return path;
    }

    private async Task ShowReportDialogAsync(string title, string content, string format, string? savedPath, string? metaText = null)
    {
        if (XamlRoot is null) return;
        var body = new StackPanel { Spacing = 8 };
        if (!string.IsNullOrWhiteSpace(metaText))
        {
            body.Children.Add(Caption(metaText));
        }
        if (format == "html")
        {
            body.Children.Add(Caption(savedPath is null
                ? "HTML 未写入文件；可复制全文到剪贴板。"
                : $"HTML 已保存到：{savedPath}"));
        }
        var display = content.Length > ReviewReportDialogDisplayLimit ? content[..ReviewReportDialogDisplayLimit] : content;
        if (content.Length > ReviewReportDialogDisplayLimit)
        {
            body.Children.Add(Caption($"内容较长（{content.Length} 字符），仅显示前 {ReviewReportDialogDisplayLimit} 字符；「复制全文」会复制完整内容。"));
        }
        body.Children.Add(new ScrollViewer
        {
            MaxHeight = 420,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = Txt(display, "MonoTextStyle"),
        });

        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = title,
            Content = new ScrollViewer
            {
                MaxHeight = 520,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = body,
            },
            PrimaryButtonText = "复制全文",
            SecondaryButtonText = format == "html" && savedPath is not null ? "在浏览器打开" : string.Empty,
            CloseButtonText = "关闭",
            DefaultButton = ContentDialogButton.Close,
        };
        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            CopyTextToClipboard(content);
            SetReviewReportNotice($"已复制完整报告（{ReviewReportFormatLabel(format)}，{content.Length} 字符）到剪贴板。");
        }
        else if (result == ContentDialogResult.Secondary && savedPath is not null)
        {
            OpenReviewExportFile(savedPath);
        }
    }

    private void OpenReviewExportFile(string path)
    {
        try
        {
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            SetReviewReportError("无法在浏览器打开报告：" + ex.Message);
        }
    }

    private async Task OpenReviewReportAsync(ReviewReportMeta meta)
    {
        _reviewReportError = null;
        RenderReviewReportNotices();
        try
        {
            var snapshot = await CoreAsync(() => App.Core.GetReviewReport(_projectId, meta.Id));
            var payloadJson = snapshot.Payload.ValueKind is JsonValueKind.Undefined or JsonValueKind.Null
                ? "{}"
                : JsonSerializer.Serialize(snapshot.Payload, SynthesisExportJson);
            var label = string.IsNullOrWhiteSpace(snapshot.Label) ? "未命名报告" : snapshot.Label;
            var metaText = $"#{snapshot.Id} · {label} · {ReviewReportFormatLabel(snapshot.Format)} · {FormatLocalTime(snapshot.CreatedAt)} · " +
                           $"发现 {snapshot.Findings} 条 · 已处置 {snapshot.Reviewed} 条 · hash {ShortHash(snapshot.ContentHash, 12)}" +
                           (string.IsNullOrWhiteSpace(snapshot.RuleVersion) ? string.Empty : $" · 规则 {snapshot.RuleVersion}");
            await ShowSavedReviewReportDialogAsync(snapshot, payloadJson, metaText);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetReviewReportError(ReviewReportOlderHint);
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            SetReviewReportError("该复核报告已不存在，已刷新历史列表。");
            await LoadReviewReportsAsync();
        }
        catch (Exception ex)
        {
            SetReviewReportError("读取复核报告失败：" + ErrorMessage(ex));
        }
    }

    private async Task ShowSavedReviewReportDialogAsync(ReviewReportSnapshot snapshot, string payloadJson, string metaText)
    {
        if (XamlRoot is null) return;
        var body = new StackPanel { Spacing = 8 };
        body.Children.Add(Caption(metaText));
        if (snapshot.Format == "html")
        {
            body.Children.Add(Caption("已保存报告的规范载荷是 JSON 对象；HTML 版本可在「导出 HTML 审计报告」时重新生成。"));
        }
        body.Children.Add(Txt("报告 JSON 载荷", "FormLabelTextStyle"));
        var display = payloadJson.Length > ReviewReportDialogDisplayLimit ? payloadJson[..ReviewReportDialogDisplayLimit] : payloadJson;
        if (payloadJson.Length > ReviewReportDialogDisplayLimit)
        {
            body.Children.Add(Caption($"内容较长（{payloadJson.Length} 字符），仅显示前 {ReviewReportDialogDisplayLimit} 字符；「复制 JSON」会复制完整内容。"));
        }
        body.Children.Add(new ScrollViewer
        {
            MaxHeight = 380,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = Txt(display, "MonoTextStyle"),
        });

        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = $"已保存复核报告 #{snapshot.Id}",
            Content = new ScrollViewer
            {
                MaxHeight = 520,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = body,
            },
            PrimaryButtonText = "复制 JSON",
            CloseButtonText = "关闭",
            DefaultButton = ContentDialogButton.Close,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary)
        {
            CopyTextToClipboard(payloadJson);
            SetReviewReportNotice($"已复制报告 #{snapshot.Id} 的 JSON 载荷到剪贴板。");
        }
    }

    private async Task CopySavedReviewReportJsonAsync(ReviewReportMeta meta)
    {
        try
        {
            var snapshot = await CoreAsync(() => App.Core.GetReviewReport(_projectId, meta.Id));
            var payloadJson = snapshot.Payload.ValueKind is JsonValueKind.Undefined or JsonValueKind.Null
                ? "{}"
                : JsonSerializer.Serialize(snapshot.Payload, SynthesisExportJson);
            CopyTextToClipboard(payloadJson);
            SetReviewReportNotice($"已复制报告 #{snapshot.Id} 的 JSON 到剪贴板。");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetReviewReportError(ReviewReportOlderHint);
        }
        catch (Exception ex)
        {
            SetReviewReportError("复制复核报告失败：" + ErrorMessage(ex));
        }
    }

    private async Task DeleteReviewReportAsync(ReviewReportMeta meta)
    {
        if (XamlRoot is null) return;
        var label = string.IsNullOrWhiteSpace(meta.Label) ? "未命名报告" : meta.Label;
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "删除复核报告？",
            Content = Txt($"将删除保存的复核报告「{label}」（#{meta.Id}，{ReviewReportFormatLabel(meta.Format)}）。此操作不可撤销，不影响文稿与复核发现。", "BodyTextStyle"),
            PrimaryButtonText = "删除",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteReviewReport(_projectId, meta.Id));
            SetReviewReportNotice($"已删除复核报告「{label}」（#{meta.Id}）。");
            await LoadReviewReportsAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetReviewReportError(ReviewReportOlderHint);
        }
        catch (Exception ex)
        {
            SetReviewReportError("删除复核报告失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // Deterministic statcheck
    // -------------------------------------------------------------------------------------

    private static string StatcheckStatusLabel(string? status) => status switch
    {
        "compatible" => "相容",
        "incompatible" => "不相容",
        "cannot_verify" => "无法核验",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status,
    };

    private static (string Background, string Foreground) StatcheckStatusChip(string? status) => status switch
    {
        "compatible" => ("MossSoftBrush", "MossDeepBrush"),
        "incompatible" => ("EmberSoftBrush", "EmberDeepBrush"),
        "cannot_verify" => ("GoldSoftBrush", "GoldDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private static string StatcheckKindLabel(string? kind) => kind switch
    {
        "grim" => "GRIM 百分比-样本量",
        "grimmer" => "GRIMMER 均值-标准差",
        "p_value" => "p 值边界",
        "arithmetic" => "算式",
        "percentage" => "百分比",
        "group_sum" => "分组样本量",
        "sample_size" => "样本量",
        _ => string.IsNullOrWhiteSpace(kind) ? "重算" : kind,
    };

    private static string StatcheckAnchorLabel(StatCheckAnchor? anchor)
    {
        if (anchor is null) return "全文";
        if (string.IsNullOrWhiteSpace(anchor.SectionTitle) && anchor.ParagraphIndex < 0) return "全文";
        var section = string.IsNullOrWhiteSpace(anchor.SectionTitle) ? "未命名章节" : anchor.SectionTitle;
        return anchor.ParagraphIndex >= 0 ? $"{section} · 第 {anchor.ParagraphIndex + 1} 段" : section;
    }

    private async Task LoadReviewStatcheckAsync()
    {
        if (ReviewStatcheckPanel is null) return;
        _reviewStatcheckBusy = true;
        ReviewStatcheckStatusText.Text = "正在本地重算统计线索…";
        try
        {
            var draftId = _doc?.Id;
            var result = await CoreAsync(() => App.Core.RunStatcheck(_projectId, draftId));
            _reviewStatcheck = result;
            _reviewStatcheckOlderCore = false;
            ReviewStatcheckStatusText.Text =
                $"重算完成 · 规则 {result.RuleVersion} · 生成于 {FormatLocalTime(result.GeneratedAt)}";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = true;
            ReviewStatcheckStatusText.Text = ReviewStatcheckOlderHint;
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = false;
            ReviewStatcheckStatusText.Text = "当前课题还没有可重算的文稿。请先到「成稿」新建文稿并写入章节。";
        }
        catch (Exception ex)
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = false;
            ReviewStatcheckStatusText.Text = "统计重算失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewStatcheckBusy = false;
        }
        RenderStatcheck();
    }

    private async void OnReviewStatcheckClick(object sender, RoutedEventArgs e)
    {
        if (_reviewStatcheckBusy) return;
        var sectionKey = (ReviewStatcheckSectionBox?.Text ?? string.Empty).Trim();
        var blockRaw = (ReviewStatcheckBlockBox?.Text ?? string.Empty).Trim();
        int? blockIndex = null;
        if (blockRaw.Length > 0)
        {
            if (!int.TryParse(blockRaw, NumberStyles.Integer, CultureInfo.InvariantCulture, out var parsed) || parsed < 0)
            {
                _reviewStatcheck = null;
                _reviewStatcheckOlderCore = false;
                ReviewStatcheckStatusText.Text = "段落序号需要是大于等于 0 的整数（从 0 开始，对应第 1 段）。";
                RenderStatcheck();
                return;
            }
            blockIndex = parsed;
        }
        _reviewStatcheckBusy = true;
        ReviewStatcheckStatusText.Text = "正在本地重算统计线索…";
        ReviewStatcheckPanel.Children.Clear();
        try
        {
            var draftId = _doc?.Id;
            var result = await CoreAsync(() => App.Core.RunStatcheck(
                _projectId,
                draftId,
                string.IsNullOrWhiteSpace(sectionKey) ? null : sectionKey,
                blockIndex));
            _reviewStatcheck = result;
            _reviewStatcheckOlderCore = false;
            var scope = string.IsNullOrWhiteSpace(sectionKey)
                ? (blockIndex is { } index ? $"第 {index + 1} 段" : "全部章节")
                : $"{sectionKey}{(blockIndex is { } b ? $" · 第 {b + 1} 段" : string.Empty)}";
            ReviewStatcheckStatusText.Text =
                $"重算完成（范围：{scope}）· 规则 {result.RuleVersion} · 生成于 {FormatLocalTime(result.GeneratedAt)}";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = true;
            ReviewStatcheckStatusText.Text = ReviewStatcheckOlderHint;
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = false;
            ReviewStatcheckStatusText.Text = "未找到对应文稿或章节/段落，请检查章节键与段落序号。";
        }
        catch (Exception ex)
        {
            _reviewStatcheck = null;
            _reviewStatcheckOlderCore = false;
            ReviewStatcheckStatusText.Text = "统计重算失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewStatcheckBusy = false;
        }
        RenderStatcheck();
    }

    private void RenderStatcheck()
    {
        if (ReviewStatcheckPanel is null) return;
        ReviewStatcheckPanel.Children.Clear();
        if (_reviewStatcheckOlderCore)
        {
            ReviewStatcheckSummaryText.Text = string.Empty;
            ReviewStatcheckPanel.Children.Add(Caption(ReviewStatcheckOlderHint, "InkFaintBrush"));
            return;
        }
        var run = _reviewStatcheck;
        if (run is null)
        {
            ReviewStatcheckSummaryText.Text = string.Empty;
            return;
        }
        var summary = run.Summary;
        ReviewStatcheckSummaryText.Text =
            $"共 {summary.Total} 条 · 相容 {summary.Compatible} · 不相容 {summary.Incompatible} · 无法核验 {summary.CannotVerify}";
        if (run.Items.Count == 0)
        {
            ReviewStatcheckPanel.Children.Add(Card(Txt(
                "当前范围没有发现可重算的统计线索（百分比、样本量、算式、GRIM/GRIMMER 或 p 值）。规则只覆盖可机检的写法，仍建议人工复核统计方法。",
                "BodyTextStyle"), sunk: true));
            return;
        }
        foreach (var item in run.Items)
        {
            ReviewStatcheckPanel.Children.Add(BuildStatcheckCard(item));
        }
    }

    private Border BuildStatcheckCard(StatCheckItem item)
    {
        var (statusBg, statusFg) = StatcheckStatusChip(item.Status);
        var body = new StackPanel { Spacing = 6 };
        var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        header.Children.Add(ReviewPill(StatcheckStatusLabel(item.Status), statusBg, statusFg));
        header.Children.Add(ReviewPill(StatcheckKindLabel(item.Kind), "PrimarySoftBrush", "PrimaryDeepBrush"));
        var idText = Caption($"{item.Id} · {StatcheckAnchorLabel(item.Anchor)}");
        idText.VerticalAlignment = VerticalAlignment.Center;
        idText.HorizontalAlignment = HorizontalAlignment.Right;
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(header);
        Grid.SetColumn(idText, 1);
        grid.Children.Add(idText);
        body.Children.Add(grid);

        if (!string.IsNullOrWhiteSpace(item.Anchor?.Snippet))
        {
            body.Children.Add(new Border
            {
                Style = St("QuoteChipBorderStyle"),
                Child = new TextBlock
                {
                    Text = item.Anchor.Snippet,
                    Style = St("QuoteTextStyle"),
                    FontSize = 13.5,
                    LineHeight = 22,
                },
            });
        }
        body.Children.Add(Txt(item.Claim, "MonoTextStyle", selectable: true));
        if (!string.IsNullOrWhiteSpace(item.Detail))
        {
            body.Children.Add(Txt(item.Detail, "BodyTextStyle"));
        }
        if (item.Inputs.Count > 0)
        {
            body.Children.Add(Caption("输入：" + string.Join(" · ", item.Inputs)));
        }
        return new Border { Style = St("FindingCardBorderStyle"), Child = body };
    }

    private void OnReviewStatcheckCopyClick(object sender, RoutedEventArgs e)
    {
        var run = _reviewStatcheck;
        if (run is null)
        {
            ReviewStatcheckStatusText.Text = _reviewStatcheckOlderCore
                ? ReviewStatcheckOlderHint
                : "还没有重算结果，先运行一次统计重算。";
            return;
        }
        CopyTextToClipboard(BuildStatcheckSummaryText(run));
        ReviewStatcheckStatusText.Text = $"已复制统计重算摘要（{run.Items.Count} 条）到剪贴板。{ReviewStatcheckBoundary}";
    }

    private static string BuildStatcheckSummaryText(StatCheckRunResult run)
    {
        var builder = new StringBuilder();
        builder.AppendLine("SciArk 统计一致性重算（本地规则）");
        builder.AppendLine($"规则版本：{run.RuleVersion} · 生成于：{run.GeneratedAt}");
        builder.AppendLine($"共 {run.Summary.Total} 条 · 相容 {run.Summary.Compatible} · 不相容 {run.Summary.Incompatible} · 无法核验 {run.Summary.CannotVerify}");
        builder.AppendLine(ReviewStatcheckBoundary);
        builder.AppendLine();
        foreach (var item in run.Items)
        {
            builder.AppendLine($"[{StatcheckStatusLabel(item.Status)}/{StatcheckKindLabel(item.Kind)}] {item.Id} {StatcheckAnchorLabel(item.Anchor)}");
            builder.AppendLine($"  原文：{item.Claim}");
            if (!string.IsNullOrWhiteSpace(item.Detail)) builder.AppendLine($"  说明：{item.Detail}");
            if (item.Inputs.Count > 0) builder.AppendLine($"  输入：{string.Join(" · ", item.Inputs)}");
            builder.AppendLine();
        }
        return builder.ToString();
    }

    // -------------------------------------------------------------------------------------
    // Integrity report
    // -------------------------------------------------------------------------------------

    private static string IntegrityAnchorLabel(AuditAnchor? anchor)
    {
        if (anchor is null) return "全文";
        if (string.IsNullOrWhiteSpace(anchor.SectionTitle) && anchor.ParagraphIndex < 0) return "全文";
        var section = string.IsNullOrWhiteSpace(anchor.SectionTitle) ? "未命名章节" : anchor.SectionTitle;
        return anchor.ParagraphIndex >= 0 ? $"{section} · 第 {anchor.ParagraphIndex + 1} 段" : section;
    }

    private static string IntegrityKindLabel(string? kind) => kind switch
    {
        null or "" => "条目",
        "finding" or "review_finding" or "pending_finding" => "复核发现",
        "claim" or "pending_claim" or "claim_pending" or "unaccepted_claim" => "断言",
        "evidence" or "stale_evidence" or "evidence_stale" or "missing_evidence" => "证据卡",
        "suggestion" or "pending_suggestion" or "suggestion_pending" => "写作建议",
        "paper" or "source" or "citation" or "missing_citation" or "bibliography" => "文献来源",
        "pdf" or "pdf_missing" or "pdf_attachment" or "pdf_stale" => "PDF",
        _ => kind,
    };

    private static (string Background, string Foreground) IntegrityLevelChip(string? level) => level switch
    {
        "verified_finding" => ("MossSoftBrush", "MossDeepBrush"),
        _ => ("GoldSoftBrush", "GoldDeepBrush"),
    };

    private static string IntegrityLevelLabel(string? level) => level switch
    {
        "verified_finding" => "已核验发现",
        "warning" => "警告",
        _ => string.IsNullOrWhiteSpace(level) ? "条目" : level,
    };

    private async Task LoadReviewIntegrityAsync()
    {
        if (ReviewIntegrityPanel is null) return;
        _reviewIntegrityBusy = true;
        try
        {
            var draftId = _doc?.Id;
            var result = await CoreAsync(() => App.Core.GetIntegrityReport(_projectId, draftId));
            _reviewIntegrity = result;
            _reviewIntegrityOlderCore = false;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewIntegrity = null;
            _reviewIntegrityOlderCore = true;
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _reviewIntegrity = null;
            _reviewIntegrityOlderCore = false;
            ReviewIntegrityStatusText.Text = "当前课题还没有可汇总的文稿。请先到「成稿」新建文稿。";
            ReviewIntegritySummaryText.Text = string.Empty;
        }
        catch (Exception ex)
        {
            _reviewIntegrity = null;
            _reviewIntegrityOlderCore = false;
            ReviewIntegrityStatusText.Text = "读取完整性报告失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewIntegrityBusy = false;
        }
        RenderReviewIntegrity();
    }

    private async void OnReviewIntegrityRefreshClick(object sender, RoutedEventArgs e)
    {
        if (_reviewIntegrityBusy) return;
        await LoadReviewIntegrityAsync();
    }

    private void RenderReviewIntegrity()
    {
        if (ReviewIntegrityPanel is null) return;
        ReviewIntegrityPanel.Children.Clear();
        if (ReviewIntegrityNoticeText is not null)
        {
            ReviewIntegrityNoticeText.Visibility = Visibility.Collapsed;
        }
        if (_reviewIntegrityOlderCore)
        {
            ReviewIntegritySummaryText.Text = string.Empty;
            ReviewIntegrityStatusText.Text = ReviewIntegrityOlderHint;
            ReviewIntegrityPanel.Children.Add(Caption(ReviewIntegrityOlderHint, "InkFaintBrush"));
            return;
        }
        var report = _reviewIntegrity;
        if (report is null)
        {
            if (string.IsNullOrWhiteSpace(ReviewIntegrityStatusText.Text))
            {
                ReviewIntegrityStatusText.Text = "尚未生成完整性报告。";
            }
            return;
        }
        var summary = report.Summary;
        ReviewIntegrityStatusText.Text = report.Status switch
        {
            "verified" => "已核验：没有待处理警告。",
            "warning" => $"有 {summary.Warnings} 项警告 · {summary.VerifiedFindings} 项确定性发现",
            _ => $"状态：{(string.IsNullOrWhiteSpace(report.Status) ? "未知" : report.Status)}",
        };
        ReviewIntegritySummaryText.Text =
            $"警告 {summary.Warnings} · 已核验发现 {summary.VerifiedFindings} · 高优先 {summary.High} · 待澄清 {summary.Clarify} · 提示 {summary.Note}" +
            (string.IsNullOrWhiteSpace(report.RuleVersion) ? string.Empty : $" · 规则 {report.RuleVersion}") +
            $" · 生成于 {FormatLocalTime(report.GeneratedAt)}";
        foreach (var section in report.Sections)
        {
            ReviewIntegrityPanel.Children.Add(BuildIntegritySectionCard(section));
        }
        if (report.Sections.Count == 0)
        {
            ReviewIntegrityPanel.Children.Add(Caption("本次完整性报告没有分节条目。"));
        }
        ReviewIntegrityPanel.Children.Add(Caption(ReviewIntegrityBoundaryFallback, "InkFaintBrush"));
    }

    private Border BuildIntegritySectionCard(IntegritySection section)
    {
        var body = new StackPanel { Spacing = 8 };
        var header = new Grid();
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var title = Txt(string.IsNullOrWhiteSpace(section.Title) ? section.Id : section.Title, "SectionTitleTextStyle");
        title.VerticalAlignment = VerticalAlignment.Center;
        header.Children.Add(title);
        var counts = Caption($"警告 {section.Counts.Warnings} · 已核验发现 {section.Counts.VerifiedFindings}");
        counts.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(counts, 1);
        header.Children.Add(counts);
        body.Children.Add(header);

        if (section.Items.Count == 0)
        {
            body.Children.Add(Caption("无"));
        }
        else
        {
            foreach (var item in section.Items)
            {
                body.Children.Add(BuildIntegrityItem(item));
            }
        }
        return Card(body);
    }

    private Border BuildIntegrityItem(IntegrityItem item)
    {
        var (levelBg, levelFg) = IntegrityLevelChip(item.Level);
        var body = new StackPanel { Spacing = 4 };
        var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        header.Children.Add(ReviewPill(IntegrityLevelLabel(item.Level), levelBg, levelFg));
        header.Children.Add(ReviewPill(IntegrityKindLabel(item.Kind), "PrimarySoftBrush", "PrimaryDeepBrush"));
        var extra = new List<string>();
        if (!string.IsNullOrWhiteSpace(item.ReferenceId)) extra.Add(EditorText.ShortId(item.ReferenceId, 10));
        if (item.Anchor is not null) extra.Add(IntegrityAnchorLabel(item.Anchor));
        if (extra.Count > 0)
        {
            var meta = Caption(string.Join(" · ", extra));
            meta.VerticalAlignment = VerticalAlignment.Center;
            header.Children.Add(meta);
        }
        body.Children.Add(header);
        body.Children.Add(Txt(string.IsNullOrWhiteSpace(item.Title) ? "（未命名条目）" : item.Title, "FormLabelTextStyle", selectable: true));
        if (!string.IsNullOrWhiteSpace(item.Detail))
        {
            body.Children.Add(Txt(item.Detail, "BodyTextStyle"));
        }
        return Card(body);
    }

    private void OnReviewIntegrityCopyClick(object sender, RoutedEventArgs e)
    {
        var report = _reviewIntegrity;
        if (report is null)
        {
            ReviewIntegrityStatusText.Text = _reviewIntegrityOlderCore
                ? ReviewIntegrityOlderHint
                : "还没有完整性报告，先刷新一次。";
            return;
        }
        CopyTextToClipboard(BuildIntegritySummaryText(report));
        if (ReviewIntegrityNoticeText is not null)
        {
            ReviewIntegrityNoticeText.Text = "已复制 Integrity 摘要到剪贴板。";
            ReviewIntegrityNoticeText.Visibility = Visibility.Visible;
        }
    }

    private static string BuildIntegritySummaryText(IntegrityReportResult report)
    {
        var builder = new StringBuilder();
        builder.AppendLine("SciArk 完整性报告 Integrity Report");
        builder.AppendLine($"状态：{report.Status} · 警告 {report.Summary.Warnings} · 已核验发现 {report.Summary.VerifiedFindings} · 高优先 {report.Summary.High} · 待澄清 {report.Summary.Clarify} · 提示 {report.Summary.Note}");
        builder.AppendLine($"规则版本：{report.RuleVersion} · 生成于：{report.GeneratedAt}");
        builder.AppendLine(ReviewIntegrityBoundaryFallback);
        builder.AppendLine();
        foreach (var section in report.Sections)
        {
            builder.AppendLine($"【{(string.IsNullOrWhiteSpace(section.Title) ? section.Id : section.Title)}】警告 {section.Counts.Warnings} · 已核验发现 {section.Counts.VerifiedFindings}");
            if (section.Items.Count == 0)
            {
                builder.AppendLine("  无");
            }
            foreach (var item in section.Items)
            {
                var meta = new List<string>();
                if (!string.IsNullOrWhiteSpace(item.ReferenceId)) meta.Add(EditorText.ShortId(item.ReferenceId, 10));
                if (item.Anchor is not null) meta.Add(IntegrityAnchorLabel(item.Anchor));
                builder.AppendLine($"  [{IntegrityLevelLabel(item.Level)}/{IntegrityKindLabel(item.Kind)}] {item.Title}" +
                                   (meta.Count > 0 ? $"（{string.Join(" · ", meta)}）" : string.Empty));
                if (!string.IsNullOrWhiteSpace(item.Detail)) builder.AppendLine($"    {item.Detail}");
            }
        }
        return builder.ToString();
    }

    // -------------------------------------------------------------------------------------
    // Figure color check
    // -------------------------------------------------------------------------------------

    private static List<string> ParseColorList(string? raw) =>
        (raw ?? string.Empty)
            .Split([',', '，', ';', '；', '\n', '\r', '\t', ' '], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();

    private static string ContrastRatioText(double ratio) =>
        ratio.ToString("0.00", CultureInfo.InvariantCulture) + ":1";

    private static string ContrastLevelLabel(string? level) => level switch
    {
        "AA" => "AA",
        "AA_large" => "AA 大字",
        "fail" => "未达标",
        _ => string.IsNullOrWhiteSpace(level) ? "未知" : level,
    };

    private static (string Background, string Foreground) ContrastLevelChip(string? level) => level switch
    {
        "AA" => ("MossSoftBrush", "MossDeepBrush"),
        "AA_large" => ("GoldSoftBrush", "GoldDeepBrush"),
        _ => ("EmberSoftBrush", "EmberDeepBrush"),
    };

    private static Border ColorSwatch(string? hex)
    {
        return new Border
        {
            Width = 34,
            Height = 22,
            CornerRadius = new CornerRadius(4),
            BorderBrush = Br("LineBrush"),
            BorderThickness = new Thickness(1),
            Background = new SolidColorBrush(AnnotationListItem.ParseColor(hex)),
            VerticalAlignment = VerticalAlignment.Center,
        };
    }

    private async void OnReviewColorCheckClick(object sender, RoutedEventArgs e)
    {
        var colors = ParseColorList(ReviewColorCheckBox?.Text);
        var background = (ReviewColorBackgroundBox?.Text ?? string.Empty).Trim();
        if (colors.Count == 0)
        {
            _reviewColorResult = null;
            _reviewColorStatus = "请输入至少一个十六进制颜色（如 #1f6f5c, #d97706）。";
            RenderReviewColorCheck();
            return;
        }
        _reviewColorStatus = "正在检查配色（近似提示）…";
        RenderReviewColorCheck();
        try
        {
            var result = await CoreAsync(() => App.Core.CheckFigureColors(
                colors,
                string.IsNullOrWhiteSpace(background) ? null : background));
            _reviewColorResult = result;
            _reviewColorStatus =
                $"检查完成（近似提示）· 背景 {result.Background} · 规则 {result.Schema}";
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewColorResult = null;
            _reviewColorStatus = ReviewColorOlderHint;
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params")
        {
            _reviewColorResult = null;
            _reviewColorStatus = "颜色格式无效：" + ex.Message;
        }
        catch (Exception ex)
        {
            _reviewColorResult = null;
            _reviewColorStatus = "配色检查失败：" + ErrorMessage(ex);
        }
        RenderReviewColorCheck();
    }

    private void RenderReviewColorCheck()
    {
        if (ReviewColorCheckPanel is null) return;
        ReviewColorCheckPanel.Children.Clear();
        if (ReviewColorCheckStatusText is not null) ReviewColorCheckStatusText.Text = _reviewColorStatus;
        var result = _reviewColorResult;
        if (result is null) return;

        var summary = result.Summary;
        var summaryText = $"共 {summary.Total} 色 · AA {summary.Aa} · AA 大字 {summary.AaLarge} · 未达标 {summary.Fail} · 相近色对 {summary.SimilarPairs} · 背景 {result.Background}";
        ReviewColorCheckPanel.Children.Add(Card(Txt(summaryText, "BodyTextStyle", selectable: false)));

        foreach (var entry in result.Colors)
        {
            var (bg, fg) = ContrastLevelChip(entry.Level);
            var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            row.Children.Add(ColorSwatch(entry.Color));
            var code = Txt(entry.Color, "MonoTextStyle", selectable: true);
            code.VerticalAlignment = VerticalAlignment.Center;
            code.MinWidth = 90;
            row.Children.Add(code);
            var ratio = Caption(ContrastRatioText(entry.Ratio));
            ratio.VerticalAlignment = VerticalAlignment.Center;
            row.Children.Add(ratio);
            row.Children.Add(ReviewPill(ContrastLevelLabel(entry.Level), bg, fg));
            ReviewColorCheckPanel.Children.Add(Card(row));
        }

        if (result.Pairwise.Count > 0)
        {
            ReviewColorCheckPanel.Children.Add(Txt("两两可区分性（近似，不等同色觉障碍模拟）", "FormLabelTextStyle"));
            foreach (var pair in result.Pairwise)
            {
                var row = new StackPanel { Spacing = 4 };
                var line = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                line.Children.Add(ColorSwatch(pair.First));
                line.Children.Add(ColorSwatch(pair.Second));
                var text = Caption($"{pair.First} ↔ {pair.Second} · {ContrastRatioText(pair.Ratio)} · {(pair.Distinguishable ? "可区分" : "相近")}");
                text.VerticalAlignment = VerticalAlignment.Center;
                line.Children.Add(text);
                line.Children.Add(ReviewPill(pair.Distinguishable ? "可区分" : "相近",
                    pair.Distinguishable ? "MossSoftBrush" : "GoldSoftBrush",
                    pair.Distinguishable ? "MossDeepBrush" : "GoldDeepBrush"));
                row.Children.Add(line);
                if (!string.IsNullOrWhiteSpace(pair.Note))
                {
                    row.Children.Add(Caption(pair.Note));
                }
                ReviewColorCheckPanel.Children.Add(Card(row));
            }
        }

        if (!string.IsNullOrWhiteSpace(result.CvdBoundary))
        {
            ReviewColorCheckPanel.Children.Add(Caption(result.CvdBoundary, "InkFaintBrush"));
        }
    }

    // -------------------------------------------------------------------------------------
    // Figure provenance
    // -------------------------------------------------------------------------------------

    private static string FigureKindLabel(string? kind) => kind switch
    {
        "figure" => "图",
        "table" => "表",
        "chart" => "图表",
        _ => string.IsNullOrWhiteSpace(kind) ? "图表" : kind,
    };

    private async Task LoadReviewFiguresAsync()
    {
        if (ReviewFiguresPanel is null) return;
        _reviewFiguresBusy = true;
        try
        {
            var draftId = _doc?.Id;
            var result = await CoreAsync(() => App.Core.ListFigures(_projectId, draftId));
            _reviewFigures = result.Figures;
            _reviewFiguresOlderCore = false;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewFigures = [];
            _reviewFiguresOlderCore = true;
        }
        catch (Exception ex)
        {
            _reviewFigures = [];
            _reviewFiguresOlderCore = false;
            ReviewFigureStatusText.Text = "读取图表溯源失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewFiguresBusy = false;
        }
        RenderReviewFigures();
    }

    private void RenderReviewFigures()
    {
        if (ReviewFiguresPanel is null) return;
        ReviewFiguresPanel.Children.Clear();
        if (_reviewFiguresOlderCore)
        {
            ReviewFiguresPanel.Children.Add(Caption(ReviewFiguresOlderHint, "InkFaintBrush"));
            return;
        }
        if (_reviewFigures.Count == 0)
        {
            ReviewFiguresPanel.Children.Add(Caption("还没有图表溯源记录。填写图表键并保存即可记录来源与配色。"));
            return;
        }
        foreach (var figure in _reviewFigures)
        {
            ReviewFiguresPanel.Children.Add(BuildFigureCard(figure));
        }
    }

    private Border BuildFigureCard(FigureRecord figure)
    {
        var body = new StackPanel { Spacing = 6 };
        var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        header.Children.Add(ReviewPill(FigureKindLabel(figure.Kind), "PrimarySoftBrush", "PrimaryDeepBrush"));
        var keyText = Txt(figure.FigureKey, "FormLabelTextStyle", wrap: false, selectable: true);
        keyText.VerticalAlignment = VerticalAlignment.Center;
        header.Children.Add(keyText);
        if (!string.IsNullOrWhiteSpace(figure.Title))
        {
            var title = Txt(figure.Title, "SectionTitleTextStyle", selectable: true);
            title.VerticalAlignment = VerticalAlignment.Center;
            header.Children.Add(title);
        }
        body.Children.Add(header);

        var meta = new List<string>();
        if (!string.IsNullOrWhiteSpace(figure.UpdatedAt)) meta.Add($"更新 {FormatLocalTime(figure.UpdatedAt)}");
        if (!string.IsNullOrWhiteSpace(figure.CreatedAt)) meta.Add($"创建 {FormatLocalTime(figure.CreatedAt)}");
        if (meta.Count > 0) body.Children.Add(Caption(string.Join(" · ", meta)));

        if (!string.IsNullOrWhiteSpace(figure.SourceData))
        {
            body.Children.Add(Caption("来源：" + figure.SourceData));
        }
        if (figure.EvidenceCardIds.Count > 0)
        {
            body.Children.Add(Caption("证据卡：" + string.Join(" · ", figure.EvidenceCardIds.Select(id => EditorText.ShortId(id, 12)))));
        }
        if (!string.IsNullOrWhiteSpace(figure.MaterialId))
        {
            body.Children.Add(Caption("材料：" + EditorText.ShortId(figure.MaterialId, 12)));
        }
        if (!string.IsNullOrWhiteSpace(figure.Notes))
        {
            body.Children.Add(Caption("备注：" + figure.Notes));
        }

        if (figure.Colors.Count > 0)
        {
            var colorRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            foreach (var color in figure.Colors)
            {
                var chip = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
                chip.Children.Add(ColorSwatch(color));
                var code = Txt(color, "MonoTextStyle", selectable: true);
                code.VerticalAlignment = VerticalAlignment.Center;
                chip.Children.Add(code);
                colorRow.Children.Add(chip);
            }
            body.Children.Add(colorRow);
        }

        var contrast = figure.Contrast;
        var contrastLine = contrast.Colors.Count > 0 || contrast.Summary.Total > 0
            ? $"对比度：背景 {contrast.Background} · AA {contrast.Summary.Aa} · AA 大字 {contrast.Summary.AaLarge} · 未达标 {contrast.Summary.Fail} · 相近色对 {contrast.Summary.SimilarPairs}"
            : "对比度：未记录配色";
        body.Children.Add(Caption(contrastLine));

        var parametersJson = figure.Parameters.ValueKind is JsonValueKind.Object or JsonValueKind.Array
            ? JsonSerializer.Serialize(figure.Parameters, SynthesisExportJson)
            : string.Empty;
        if (parametersJson.Length > 0)
        {
            body.Children.Add(Caption("参数：" + Shorten(parametersJson, 240)));
        }

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var captured = figure;
        actions.Children.Add(ActionButton("复制 JSON", "GhostButtonStyle", (_, _) =>
        {
            CopyTextToClipboard(JsonSerializer.Serialize(captured, SynthesisExportJson));
            ReviewFigureStatusText.Text = $"已复制图表溯源「{captured.FigureKey}」的 JSON 到剪贴板。";
        }));
        actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) => await DeleteFigureAsync(captured)));
        body.Children.Add(actions);
        return Card(body);
    }

    private async void OnReviewFigureSaveClick(object sender, RoutedEventArgs e)
    {
        if (_reviewFiguresBusy) return;
        var figureKey = (ReviewFigureKeyBox?.Text ?? string.Empty).Trim();
        if (figureKey.Length == 0)
        {
            ReviewFigureStatusText.Text = "请填写图表键（必填，如 fig1）。";
            return;
        }
        var kind = (ReviewFigureKindBox?.SelectedItem as ComboBoxItem)?.Tag as string ?? "figure";
        var title = (ReviewFigureTitleBox?.Text ?? string.Empty).Trim();
        var sourceData = (ReviewFigureSourceBox?.Text ?? string.Empty).Trim();
        var materialId = (ReviewFigureMaterialBox?.Text ?? string.Empty).Trim();
        var notes = (ReviewFigureNotesBox?.Text ?? string.Empty).Trim();
        var evidenceIds = ParseTags(ReviewFigureEvidenceBox?.Text);
        var colors = ParseColorList(ReviewFigureColorsBox?.Text);

        var request = new FigureSaveRequest
        {
            ProjectId = _projectId,
            DraftId = _doc?.Id,
            FigureKey = figureKey,
            Kind = kind,
            Title = title.Length > 0 ? title : null,
            SourceData = sourceData.Length > 0 ? sourceData : null,
            EvidenceCardIds = evidenceIds.Count > 0 ? evidenceIds : null,
            MaterialId = materialId.Length > 0 ? materialId : null,
            Colors = colors.Count > 0 ? colors : null,
            Notes = notes.Length > 0 ? notes : null,
        };
        _reviewFiguresBusy = true;
        ReviewFigureStatusText.Text = "正在保存图表溯源…";
        try
        {
            var saved = await CoreAsync(() => App.Core.SaveFigure(request));
            _reviewFiguresOlderCore = false;
            var contrast = saved.Contrast.Summary;
            var contrastPart = saved.Colors.Count > 0
                ? $" · 对比：AA {contrast.Aa} / AA 大字 {contrast.AaLarge} / 未达标 {contrast.Fail}"
                : string.Empty;
            ReviewFigureStatusText.Text = $"已保存图表溯源「{saved.FigureKey}」{(string.IsNullOrWhiteSpace(saved.Title) ? string.Empty : $"（{saved.Title}）")}{contrastPart}。";
            await LoadReviewFiguresAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewFiguresOlderCore = true;
            ReviewFigureStatusText.Text = ReviewFiguresOlderHint;
            RenderReviewFigures();
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params")
        {
            ReviewFigureStatusText.Text = "保存图表溯源失败：" + ex.Message;
        }
        catch (Exception ex)
        {
            ReviewFigureStatusText.Text = "保存图表溯源失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewFiguresBusy = false;
        }
    }

    private async Task DeleteFigureAsync(FigureRecord figure)
    {
        if (XamlRoot is null) return;
        var label = string.IsNullOrWhiteSpace(figure.Title) ? figure.FigureKey : $"{figure.FigureKey}（{figure.Title}）";
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "删除图表溯源？",
            Content = Txt($"将删除图表溯源记录「{label}」。此操作不可撤销，不影响文稿内容。", "BodyTextStyle"),
            PrimaryButtonText = "删除",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteFigure(_projectId, figure.Id));
            ReviewFigureStatusText.Text = $"已删除图表溯源「{figure.FigureKey}」。";
            await LoadReviewFiguresAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ReviewFigureStatusText.Text = ReviewFiguresOlderHint;
        }
        catch (Exception ex)
        {
            ReviewFigureStatusText.Text = "删除图表溯源失败：" + ErrorMessage(ex);
        }
    }

    // -------------------------------------------------------------------------------------
    // PDF preflight
    // -------------------------------------------------------------------------------------

    private void PopulatePreflightPapers()
    {
        if (ReviewPreflightPaperBox is null) return;
        var previousId = (ReviewPreflightPaperBox.SelectedItem as ReviewPreflightPaperItem)?.Id;
        var items = _papers
            .Where(paper => paper.HasPdf && paper.PdfSize > 0)
            .Select(paper => new ReviewPreflightPaperItem
            {
                Id = paper.Id,
                Label = $"{Shorten(string.IsNullOrWhiteSpace(paper.Title) ? "未命名文献" : paper.Title, 60)} · PDF {FormatBytes(paper.PdfSize)}",
            })
            .ToList();
        ReviewPreflightPaperBox.Items.Clear();
        foreach (var item in items)
        {
            ReviewPreflightPaperBox.Items.Add(item);
        }
        if (items.Count == 0)
        {
            ReviewPreflightPaperBox.SelectedIndex = -1;
            ReviewPreflightPaperBox.PlaceholderText = "当前课题没有带本地 PDF 副本的文献";
            if (ReviewPreflightButton is not null) ReviewPreflightButton.IsEnabled = false;
            if (_reviewPreflight is null)
            {
                ReviewPreflightStatusText.Text = "当前课题没有带本地 PDF 副本的文献。";
            }
        }
        else
        {
            if (ReviewPreflightButton is not null) ReviewPreflightButton.IsEnabled = true;
            ReviewPreflightPaperBox.PlaceholderText = "选择带本地 PDF 的文献";
            var restoreIndex = items.FindIndex(item => item.Id == previousId);
            ReviewPreflightPaperBox.SelectedIndex = restoreIndex >= 0 ? restoreIndex : 0;
            if (_reviewPreflight is null && ReviewPreflightStatusText.Text.StartsWith("当前课题没有带本地 PDF", StringComparison.Ordinal))
            {
                ReviewPreflightStatusText.Text = string.Empty;
            }
        }
    }

    private static string PreflightStatusLabel(string? status) => status switch
    {
        "ok" => "通过",
        "warning" => "需注意",
        "failed" => "失败",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status,
    };

    private static (string Background, string Foreground) PreflightStatusChip(string? status) => status switch
    {
        "ok" => ("MossSoftBrush", "MossDeepBrush"),
        "warning" => ("GoldSoftBrush", "GoldDeepBrush"),
        "failed" => ("EmberSoftBrush", "EmberDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private static string PreflightCheckStatusLabel(string? status) => status switch
    {
        "pass" => "通过",
        "warn" => "需注意",
        "fail" => "失败",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status,
    };

    private static (string Background, string Foreground) PreflightCheckChip(string? status) => status switch
    {
        "pass" => ("MossSoftBrush", "MossDeepBrush"),
        "warn" => ("GoldSoftBrush", "GoldDeepBrush"),
        "fail" => ("EmberSoftBrush", "EmberDeepBrush"),
        _ => ("SurfaceRaisedBrush", "InkSoftBrush"),
    };

    private async void OnReviewPreflightClick(object sender, RoutedEventArgs e)
    {
        if (_reviewPreflightBusy) return;
        var selected = ReviewPreflightPaperBox?.SelectedItem as ReviewPreflightPaperItem;
        if (selected is null || string.IsNullOrWhiteSpace(selected.Id))
        {
            ReviewPreflightStatusText.Text = "请先选择带本地 PDF 副本的文献。";
            return;
        }
        _reviewPreflightBusy = true;
        ReviewPreflightStatusText.Text = "正在运行本机 PDF 预检…";
        ReviewPreflightPanel.Children.Clear();
        try
        {
            var result = await CoreAsync(() => App.Core.PreflightPdf(_projectId, selected.Id));
            _reviewPreflight = result;
            ReviewPreflightStatusText.Text = $"预检完成 · {PreflightStatusLabel(result.Status)}";
            RenderPreflight();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _reviewPreflight = null;
            ReviewPreflightStatusText.Text = ReviewPreflightOlderHint;
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            _reviewPreflight = null;
            ReviewPreflightStatusText.Text = "未找到该文献或其本地 PDF 副本。请确认文献仍带有 PDF 附件。";
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params")
        {
            _reviewPreflight = null;
            ReviewPreflightStatusText.Text = "PDF 预检失败：" + ex.Message;
        }
        catch (Exception ex)
        {
            _reviewPreflight = null;
            ReviewPreflightStatusText.Text = "PDF 预检失败：" + ErrorMessage(ex);
        }
        finally
        {
            _reviewPreflightBusy = false;
        }
    }

    private void RenderPreflight()
    {
        if (ReviewPreflightPanel is null) return;
        ReviewPreflightPanel.Children.Clear();
        var result = _reviewPreflight;
        if (result is null) return;

        var (statusBg, statusFg) = PreflightStatusChip(result.Status);
        var body = new StackPanel { Spacing = 8 };
        var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        header.Children.Add(ReviewPill(PreflightStatusLabel(result.Status), statusBg, statusFg));
        if (!string.IsNullOrWhiteSpace(result.FileName))
        {
            var name = Txt(result.FileName, "FormLabelTextStyle", selectable: true);
            name.VerticalAlignment = VerticalAlignment.Center;
            header.Children.Add(name);
        }
        body.Children.Add(header);
        body.Children.Add(Caption(
            $"{FormatBytes(result.Bytes)} · {result.Pages} 页 · sha256 {ShortHash(result.Sha256, 12)}"));

        var metaParts = new List<string>();
        if (!string.IsNullOrWhiteSpace(result.Metadata.Title)) metaParts.Add("标题：" + Shorten(result.Metadata.Title, 120));
        if (!string.IsNullOrWhiteSpace(result.Metadata.Author)) metaParts.Add("作者：" + Shorten(result.Metadata.Author, 120));
        if (!string.IsNullOrWhiteSpace(result.Metadata.Subject)) metaParts.Add("主题：" + Shorten(result.Metadata.Subject, 120));
        if (!string.IsNullOrWhiteSpace(result.Metadata.Creator)) metaParts.Add("创建工具：" + Shorten(result.Metadata.Creator, 80));
        if (!string.IsNullOrWhiteSpace(result.Metadata.Producer)) metaParts.Add("生成器：" + Shorten(result.Metadata.Producer, 80));
        if (metaParts.Count > 0)
        {
            body.Children.Add(Caption(string.Join(" · ", metaParts)));
        }

        if (result.Checks.Count == 0)
        {
            body.Children.Add(Caption("没有返回检查项。"));
        }
        else
        {
            foreach (var check in result.Checks)
            {
                var (checkBg, checkFg) = PreflightCheckChip(check.Status);
                var row = new StackPanel { Spacing = 2 };
                var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                head.Children.Add(ReviewPill(PreflightCheckStatusLabel(check.Status), checkBg, checkFg));
                var label = Txt(string.IsNullOrWhiteSpace(check.Label) ? check.Id : check.Label, "FormLabelTextStyle", selectable: true);
                label.VerticalAlignment = VerticalAlignment.Center;
                head.Children.Add(label);
                if (!string.IsNullOrWhiteSpace(check.Id))
                {
                    var id = Caption(check.Id);
                    id.VerticalAlignment = VerticalAlignment.Center;
                    head.Children.Add(id);
                }
                row.Children.Add(head);
                if (!string.IsNullOrWhiteSpace(check.Detail))
                {
                    row.Children.Add(Caption(check.Detail));
                }
                body.Children.Add(Card(row));
            }
        }

        if (!string.IsNullOrWhiteSpace(result.Boundary))
        {
            body.Children.Add(Caption(result.Boundary, "InkFaintBrush"));
        }
        ReviewPreflightPanel.Children.Add(Card(body));
    }
}
