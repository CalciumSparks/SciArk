using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// One row of the M3.4 bibliography panel. The core already ordered the entries (first marker
/// appearance), truncated long author lists and rendered the citation text, so this wrapper only
/// joins the pieces for display and flags entries the core reported as missing metadata.
/// </summary>
public sealed class BibliographyEntryItem
{
    private readonly BibliographyEntry _entry;

    public BibliographyEntryItem(BibliographyEntry entry, bool missing)
    {
        _entry = entry;
        IsMissing = missing;
    }

    public bool IsMissing { get; }

    public string MarkerLabel => string.IsNullOrWhiteSpace(_entry.Marker) ? "—" : _entry.Marker;

    /// <summary>Title, or a stable placeholder when the paper has no title in the library.</summary>
    public string TitleLine => string.IsNullOrWhiteSpace(_entry.Title)
        ? $"（缺少标题）{_entry.PaperId}"
        : _entry.Title!;

    /// <summary>Authors · venue · year, plus the alternate markers that collapse onto this entry.</summary>
    public string MetaLine
    {
        get
        {
            var parts = new List<string>();
            if (!string.IsNullOrWhiteSpace(_entry.Authors))
            {
                parts.Add(_entry.Authors!);
            }

            if (!string.IsNullOrWhiteSpace(_entry.Venue))
            {
                parts.Add(_entry.Venue!);
            }

            if (_entry.Year is > 0)
            {
                parts.Add(_entry.Year.Value.ToString(System.Globalization.CultureInfo.InvariantCulture));
            }

            if (parts.Count == 0)
            {
                parts.Add("缺少作者、期刊与年份");
            }

            var line = string.Join(" · ", parts);
            if (_entry.Aliases is { Count: > 0 })
            {
                line += $"；同一篇文献的别名 {string.Join("、", _entry.Aliases)}";
            }

            return line;
        }
    }

    /// <summary>Only shown for entries the core listed in missingPapers.</summary>
    public string NoticeLine => IsMissing
        ? "缺少标题：参考文献里会用文献 id 占位，建议先在文献库里补充标题。"
        : string.Empty;

    public Visibility NoticeVisibility => IsMissing ? Visibility.Visible : Visibility.Collapsed;

    public string Text => _entry.Text;
}
