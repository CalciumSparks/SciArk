using System.ComponentModel;
using System.Globalization;
using System.Runtime.CompilerServices;
using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// One literature result shown on the radar page. Wraps the core's normalized record and adds the
/// selection state plus the labels the card template binds to; no data is invented here.
/// </summary>
public sealed class LiteratureItem : INotifyPropertyChanged
{
    private bool _isSelected;

    public LiteratureItem(PaperRecord record)
    {
        Record = record;
        Title = string.IsNullOrWhiteSpace(record.Title) ? "（没有标题）" : record.Title.Trim();
        AuthorsLine = record.Authors.Count == 0
            ? "作者未知"
            : string.Join("、", record.Authors.Where(name => !string.IsNullOrWhiteSpace(name)).Select(name => name.Trim()));
        YearLabel = record.Year?.ToString(CultureInfo.InvariantCulture) ?? "年份未知";
        VenueLabel = string.IsNullOrWhiteSpace(record.Venue) ? "来源未注明" : record.Venue.Trim();
        MetaLine = $"{YearLabel} · {VenueLabel}";
        SourceLabel = UiText.LiteratureSourceLabel(record.Source);
        AbstractText = string.IsNullOrWhiteSpace(record.Abstract)
            ? "没有摘要。"
            : record.Abstract.Trim();
        DoiText = string.IsNullOrWhiteSpace(record.Doi) ? string.Empty : $"DOI {record.Doi.Trim()}";
        DoiUri = TryUri(record.Doi is null ? null : $"https://doi.org/{record.Doi.Trim()}");
        UrlUri = TryUri(record.Url);
    }

    public PaperRecord Record { get; }

    public string Title { get; }

    public string AuthorsLine { get; }

    public string YearLabel { get; }

    public string VenueLabel { get; }

    public string MetaLine { get; }

    public string SourceLabel { get; }

    public string AbstractText { get; }

    public string DoiText { get; }

    public Uri? DoiUri { get; }

    public Uri? UrlUri { get; }

    public Visibility DoiVisibility => DoiUri is null ? Visibility.Collapsed : Visibility.Visible;

    public Visibility UrlVisibility => UrlUri is null ? Visibility.Collapsed : Visibility.Visible;

    public bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected == value)
            {
                return;
            }

            _isSelected = value;
            OnPropertyChanged();
        }
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    private void OnPropertyChanged([CallerMemberName] string? name = null)
        => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    private static Uri? TryUri(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return null;
        }

        return Uri.TryCreate(value.Trim(), UriKind.Absolute, out var uri)
               && (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp)
            ? uri
            : null;
    }
}

/// <summary>
/// Row model for one paper stored in the project library (<c>papers.list</c>). Only fields the
/// core returned are shown; missing values fall back to honest placeholders, never invented data.
/// </summary>
public sealed class StoredPaperItem
{
    public StoredPaperItem(PaperSummary paper)
    {
        Paper = paper;
        Id = paper.Id;
        Title = string.IsNullOrWhiteSpace(paper.Title) ? "（没有标题）" : paper.Title.Trim();
        YearLabel = paper.Year?.ToString(CultureInfo.InvariantCulture) ?? "年份未知";
        VenueLabel = string.IsNullOrWhiteSpace(paper.Venue) ? "来源未注明" : paper.Venue.Trim();
        TagLabel = paper.Tags is { Count: > 0 }
            ? string.Join(" / ", paper.Tags.Where(tag => !string.IsNullOrWhiteSpace(tag)).Take(3))
            : string.Empty;
        MetaLine = string.IsNullOrEmpty(TagLabel)
            ? $"{YearLabel} · {VenueLabel}"
            : $"{YearLabel} · {VenueLabel} · {TagLabel}";
        SourceLabel = UiText.LiteratureSourceLabel(paper.Source);
        HasPdf = paper.HasPdf && paper.PdfSize > 0;
        PdfSize = paper.PdfSize;
        PdfLabel = HasPdf ? $"PDF · {FormatPdfSize(paper.PdfSize)}" : string.Empty;
        PdfVisibility = HasPdf ? Visibility.Visible : Visibility.Collapsed;
    }

    public PaperSummary Paper { get; }

    public string Id { get; }

    public string Title { get; }

    public string YearLabel { get; }

    public string VenueLabel { get; }

    /// <summary>Up to three tags joined for the meta line; empty for rows stored before tags existed.</summary>
    public string TagLabel { get; }

    public string MetaLine { get; }

    public string SourceLabel { get; }

    public bool HasPdf { get; }

    public long PdfSize { get; }

    public string PdfLabel { get; }

    public Visibility PdfVisibility { get; }

    private static string FormatPdfSize(long bytes) => bytes switch
    {
        >= 1024 * 1024 => $"{bytes / 1024d / 1024d:0.0} MB",
        >= 1024 => $"{bytes / 1024d:0.0} KB",
        _ => $"{bytes} B"
    };
}

/// <summary>Row model for one per-source report chip above the results.</summary>
public sealed class LiteratureReportItem
{
    public LiteratureReportItem(LiteratureSourceReport report)
    {
        Report = report;
        SourceLabel = UiText.LiteratureSourceLabel(report.Source);
        StatusLabel = report.Status switch
        {
            "ok" => "正常",
            "empty" => "无结果",
            "error" => "失败",
            _ => report.Status
        };
        CountLabel = $"{report.Count} 条";
        MsLabel = $"{report.Ms} ms";
        Message = report.Message ?? string.Empty;
        IsError = string.Equals(report.Status, "error", StringComparison.OrdinalIgnoreCase);
    }

    public LiteratureSourceReport Report { get; }

    public string SourceLabel { get; }

    public string StatusLabel { get; }

    public string CountLabel { get; }

    public string MsLabel { get; }

    public string Message { get; }

    public bool IsError { get; }
}


/// <summary>One campus catalogue entry; <see cref="Url"/> is opened in the system browser.</summary>
public sealed class CampusSourceItem
{
    public CampusSourceItem(CampusSourceInfo source)
    {
        Id = source.Id;
        Label = source.Label;
        Group = string.IsNullOrWhiteSpace(source.Group) ? "校园" : source.Group;
        Url = string.IsNullOrWhiteSpace(source.SearchUrl) ? null : source.SearchUrl;
        IsManual = source.Manual || Url is null;
        ActionLabel = IsManual ? "需手动进入" : "打开";
    }

    public string Id { get; }
    public string Label { get; }
    public string Group { get; }
    public string? Url { get; }
    public bool IsManual { get; }
    public string ActionLabel { get; }
    public bool CanOpen => Url is not null;
}
