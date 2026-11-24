using System.Collections.ObjectModel;
using System.Globalization;
using Microsoft.UI;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using Windows.UI;

namespace SciArk.WinUI.Models;

/// <summary>
/// One stored annotation shown in the reader's right-hand list. Wraps the core record and adds the
/// labels/brush the template binds to; nothing is invented — an annotation the core did not return
/// never appears here.
/// </summary>
public sealed class AnnotationListItem
{
    public AnnotationListItem(PaperAnnotation annotation)
    {
        Annotation = annotation;
        Id = annotation.Id;
        Page = annotation.Page;
        PageLabel = $"第 {annotation.Page} 页";
        KindLabel = KindText(annotation.Kind);
        ColorHex = string.IsNullOrWhiteSpace(annotation.Color) ? "#c8a24a" : annotation.Color.Trim();
        Swatch = new SolidColorBrush(ParseColor(ColorHex));
        Summary = BuildSummary(annotation);
        DetailLine = BuildDetail(annotation);
        TimeLabel = FormatTime(annotation.UpdatedAt, annotation.CreatedAt);
        DeleteTooltip = $"删除这条标注（{KindLabel}）";
    }

    public PaperAnnotation Annotation { get; }

    public string Id { get; }

    public int Page { get; }

    public string PageLabel { get; }

    public string KindLabel { get; }

    public string ColorHex { get; }

    public SolidColorBrush Swatch { get; }

    /// <summary>Quoted page text for a highlight, the note body, or a geometry summary.</summary>
    public string Summary { get; }

    /// <summary>Secondary line: page, size or stroke length plus the stored timestamp.</summary>
    public string DetailLine { get; }

    public string TimeLabel { get; }

    public string DeleteTooltip { get; }

    public static string KindText(string? kind) => kind?.Trim().ToLowerInvariant() switch
    {
        "highlight" => "荧光笔",
        "ink" => "墨迹",
        "note" => "备注",
        "rect" => "矩形框",
        null or "" => "标注",
        _ => kind.Trim()
    };

    /// <summary>Parses <c>#rrggbb</c> defensively; malformed values fall back to the gold accent.</summary>
    public static Color ParseColor(string? hex)
    {
        var text = hex?.Trim().TrimStart('#');
        if (text is { Length: 6 }
            && byte.TryParse(text.AsSpan(0, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var r)
            && byte.TryParse(text.AsSpan(2, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var g)
            && byte.TryParse(text.AsSpan(4, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var b))
        {
            return ColorHelper.FromArgb(255, r, g, b);
        }

        return ColorHelper.FromArgb(255, 0xC8, 0xA2, 0x4A);
    }

    private static string BuildSummary(PaperAnnotation annotation)
    {
        if (!string.IsNullOrWhiteSpace(annotation.Quote))
        {
            return Shorten(annotation.Quote.Trim(), 90);
        }

        if (!string.IsNullOrWhiteSpace(annotation.Note))
        {
            return Shorten(annotation.Note.Trim(), 90);
        }

        if (annotation.Points is { Count: > 0 })
        {
            return $"一笔 {annotation.Points.Count} 个点";
        }

        if (annotation.Rect is not null)
        {
            return $"{Percent(annotation.Rect.W)}×{Percent(annotation.Rect.H)} 的区域";
        }

        return "（没有摘要）";
    }

    private static string BuildDetail(PaperAnnotation annotation)
    {
        var geometry = annotation.Points is { Count: > 0 }
            ? $"{annotation.Points.Count} 点"
            : annotation.Rect is null
                ? "无几何"
                : $"{Percent(annotation.Rect.W)} × {Percent(annotation.Rect.H)}";
        var stroke = annotation.StrokeWidth > 0
            ? $" · 线宽 {annotation.StrokeWidth.ToString("0.####", CultureInfo.InvariantCulture)}"
            : string.Empty;
        return $"{geometry}{stroke}";
    }

    private static string Percent(double value) => $"{value * 100:0.#}%";

    private static string FormatTime(params string?[] candidates)
    {
        foreach (var candidate in candidates)
        {
            if (string.IsNullOrWhiteSpace(candidate))
            {
                continue;
            }

            if (DateTimeOffset.TryParse(candidate, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal, out var parsed))
            {
                return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
            }
        }

        return string.Empty;
    }

    internal static string Shorten(string text, int max)
    {
        var collapsed = text.ReplaceLineEndings(" ").Trim();
        return collapsed.Length <= max ? collapsed : collapsed[..max] + "…";
    }
}

/// <summary>One page's annotations in the grouped list; rebuilt wholesale on every refresh.</summary>
public sealed class AnnotationGroup
{
    public AnnotationGroup(int page, IEnumerable<AnnotationListItem> items)
    {
        Page = page;
        PageTag = page.ToString(CultureInfo.InvariantCulture);
        PageLabel = $"第 {page} 页";
        Items = new ObservableCollection<AnnotationListItem>(items);
        CountLabel = $"{Items.Count} 条";
    }

    public int Page { get; }

    /// <summary>Page number as text, so the XAML <c>Tag</c> binding needs no boxing conversion.</summary>
    public string PageTag { get; }

    public string PageLabel { get; }

    public string CountLabel { get; }

    public ObservableCollection<AnnotationListItem> Items { get; }

    public string JumpTooltip => $"跳到第 {Page} 页";

    public string ClearTooltip => $"清空第 {Page} 页的标注";
}

/// <summary>
/// One structured citation node (<c>drafts.citations</c>) shown under the writing cabin's citation
/// flyout. The inline marker stays in the prose; this row carries the paper, locator and wording.
/// </summary>
public sealed class CitationListItem
{
    public CitationListItem(CitationNode citation, string? paperTitle = null)
    {
        Citation = citation;
        Id = citation.Id;
        Marker = string.IsNullOrWhiteSpace(citation.Marker) ? "（无 marker）" : citation.Marker.Trim();
        MarkerLabel = Marker;
        PaperLabel = string.IsNullOrWhiteSpace(paperTitle)
            ? (string.IsNullOrWhiteSpace(citation.Key) ? $"paper {ShortId(citation.PaperId)}" : citation.Key.Trim())
            : paperTitle.Trim();
        LocatorLine = string.IsNullOrWhiteSpace(citation.Locator) ? "未指定定位" : $"定位：{citation.Locator.Trim()}";
        PrefixLine = string.IsNullOrWhiteSpace(citation.Prefix) ? string.Empty : $"前缀：{citation.Prefix.Trim()}";
        SuffixLine = string.IsNullOrWhiteSpace(citation.Suffix) ? string.Empty : $"后缀：{citation.Suffix.Trim()}";
        DetailLine = string.Join(
            " · ",
            new[] { LocatorLine, PrefixLine, SuffixLine }.Where(line => !string.IsNullOrEmpty(line)));
        CreatedLabel = FormatCreated(citation.CreatedAt);
        DeleteTooltip = $"删除引用节点 {Marker}";
    }

    public CitationNode Citation { get; }

    public string Id { get; }

    public string Marker { get; }

    /// <summary>Marker shown in the row; the template binds this so the node can be matched by eye.</summary>
    public string MarkerLabel { get; }

    public string PaperLabel { get; }

    public string LocatorLine { get; }

    public string PrefixLine { get; }

    public string SuffixLine { get; }

    /// <summary>One-line summary of locator, prefix and suffix for the citation row.</summary>
    public string DetailLine { get; }

    public string CreatedLabel { get; }

    public string DeleteTooltip { get; }

    private static string ShortId(string? id)
    {
        if (string.IsNullOrWhiteSpace(id))
        {
            return "未知文献";
        }

        var text = id.Trim();
        return text.Length <= 8 ? text : text[..8];
    }

    private static string FormatCreated(string? value)
    {
        if (string.IsNullOrWhiteSpace(value)
            || !DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal, out var parsed))
        {
            return string.Empty;
        }

        return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
    }
}