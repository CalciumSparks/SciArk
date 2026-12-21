using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// Raised by <c>CampusView</c> when the user opens a campus source. The page hosts the in-app
/// WebView2 browser, so the view only describes the target instead of opening the system browser.
/// </summary>
public sealed class CampusSourceOpenEventArgs : EventArgs
{
    public CampusSourceOpenEventArgs(
        string sourceId,
        string label,
        string url,
        CampusOriginAllowlist? allowlist = null,
        string? school = null)
    {
        SourceId = sourceId;
        Label = label;
        Url = url;
        Allowlist = allowlist ?? CampusOriginAllowlist.Empty;
        School = school;
    }

    public string SourceId { get; }

    public string Label { get; }

    public string Url { get; }

    /// <summary>M2.3.0 origin allowlist derived before the window opens.</summary>
    public CampusOriginAllowlist Allowlist { get; }

    /// <summary>Selected school name, if the entry was derived from a school.</summary>
    public string? School { get; }
}

/// <summary>Outcome of one automated campus source search in the isolated browser session.</summary>
public sealed class CampusSourceSearchOutcome
{
    public string SourceId { get; set; } = string.Empty;

    public string Label { get; set; } = string.Empty;

    public string Url { get; set; } = string.Empty;

    /// <summary>ok | empty | action | error</summary>
    public string Status { get; set; } = "empty";

    public string Warning { get; set; } = string.Empty;

    /// <summary>True when the user must finish login/CAPTCHA in the visible campus window.</summary>
    public bool NeedsUserAction { get; set; }

    public List<PaperRecord> Records { get; set; } = [];
}

/// <summary>One row of the campus school picker (<c>campus.searchSchools</c>).</summary>
public sealed class CampusSchoolRow
{
    public CampusSchoolRow(CampusSchoolSummary school)
    {
        School = school;
        Name = school.Name;
        RootsLine = school.Roots is { Count: > 0 }
            ? string.Join(" · ", school.Roots)
            : "入口库未收录根域";
        VpnLine = string.IsNullOrWhiteSpace(school.VpnHost)
            ? "无 WebVPN 入口"
            : $"WebVPN · {school.VpnHost}";
        AccessLabel = CampusLabels.AccessLabel(school.Access);
        AccessBrush = CampusLabels.AccessBrush(school.Access);
        EntryLabel = $"{school.EntryCount} 个入口";
    }

    public CampusSchoolSummary School { get; }

    public string Name { get; }

    public string RootsLine { get; }

    public string VpnLine { get; }

    public string AccessLabel { get; }

    public Brush AccessBrush { get; }

    public string EntryLabel { get; }
}

/// <summary>
/// One campus source in the literature panel. Its URL is resolved against the selected school's
/// <c>templates</c> first (WebVPN), then the catalogue URL; when neither exists the row is disabled
/// with an honest Chinese hint, as the protocol requires.
/// </summary>
public sealed class CampusSourceRow
{
    public CampusSourceRow(CampusSourceInfo source, CampusSchoolSelection? school)
    {
        Source = source;
        Id = source.Id;
        Label = source.Label;
        GroupLabel = CampusLabels.SourceGroupLabel(source.Group);
        var templateKey = CampusLabels.TemplateKey(source.Id);

        if (school is not null && school.Templates.TryGetValue(templateKey, out var template)
            && !string.IsNullOrWhiteSpace(template))
        {
            Url = CampusLabels.ToOpenableUrl(template);
            IsWebVpn = true;
            ActionLabel = "打开";
            Note = string.IsNullOrWhiteSpace(school.VpnHost)
                ? "校园入口"
                : $"WebVPN · {school.VpnHost}";
        }
        else if (CampusLabels.ToOpenableUrl(source.SearchUrl) is { } catalogueUrl)
        {
            Url = catalogueUrl;
            ActionLabel = "打开";
            Note = school is null ? "校方门户入口 · 未选择学校" : "未收录 WebVPN · 校方门户入口";
        }
        else
        {
            Url = null;
            ActionLabel = school is null ? "需先选择学校" : "暂无入口";
            Note = school is null
                ? "请先在上方选择学校，SciArk 才能为该校派生检索入口。"
                : "全国高校入口库与该校条目都没有此数据库的地址；可用浏览器搜索或改用 RIS 导入。";
        }
    }

    public CampusSourceInfo Source { get; }

    public string Id { get; }

    public string Label { get; }

    public string GroupLabel { get; }

    public string? Url { get; }

    public bool CanOpen => Url is not null;

    /// <summary>True when the URL came from the selected school's derived WebVPN templates.</summary>
    public bool IsWebVpn { get; }

    public string ActionLabel { get; }

    public string Note { get; }

    public Visibility NoteVisibility => string.IsNullOrWhiteSpace(Note) ? Visibility.Collapsed : Visibility.Visible;
}

/// <summary>One row of the saved page-schema list (<c>campus.pageSchemas</c>).</summary>
public sealed class CampusPageSchemaItem
{
    public CampusPageSchemaItem(CampusPageSchema schema)
    {
        Schema = schema;
        Id = schema.Id;
        Title = string.IsNullOrWhiteSpace(schema.Title)
            ? (string.IsNullOrWhiteSpace(schema.Url) ? "（未命名页面规则）" : schema.Url)
            : schema.Title.Trim();
        var school = string.IsNullOrWhiteSpace(schema.School) ? "未标注学校" : schema.School;
        var source = string.IsNullOrWhiteSpace(schema.Source) ? "未知来源" : schema.Source;
        MetaLine = $"{school} · {source} · {CampusLabels.GeneratedByLabel(schema.GeneratedBy)} · 置信度 {schema.Confidence:0.00}";
        var filled = CampusPageSchema.SelectorFieldNames.Count(field => !string.IsNullOrWhiteSpace(schema.GetSelector(field)));
        SelectorCountLabel = $"{filled}/10 个选择器";
    }

    public CampusPageSchema Schema { get; }

    public string Id { get; }

    public string Title { get; }

    public string MetaLine { get; }

    public string SelectorCountLabel { get; }
}

/// <summary>One line of the ten proposed selectors shown after 分析页面结构.</summary>
public sealed class CampusSelectorItem
{
    public CampusSelectorItem(string field, string label, string selector)
    {
        Field = field;
        Label = label;
        Selector = selector;
        HasValue = !string.IsNullOrWhiteSpace(selector);
        SelectorText = HasValue ? selector : "未识别到选择器";
    }

    public string Field { get; }

    public string Label { get; }

    public string Selector { get; }

    public string SelectorText { get; }

    public bool HasValue { get; }

    public Brush TextBrush => HasValue
        ? CampusLabels.ResolveBrush("InkBrush")
        : CampusLabels.ResolveBrush("MutedBrush");
}

/// <summary>Chinese labels and brushes shared by the campus views.</summary>
internal static class CampusLabels
{
    public static string AccessLabel(string access) => access switch
    {
        "webvpn" => "WebVPN",
        "carsi" => "CARSI",
        "portal" => "门户",
        _ => "无直连入口",
    };

    public static Brush AccessBrush(string access) => access switch
    {
        "webvpn" => ResolveBrush("PineBrush"),
        "carsi" => ResolveBrush("SkyBrush"),
        "portal" => ResolveBrush("GoldBrush"),
        _ => ResolveBrush("MutedBrush"),
    };

    public static string SourceGroupLabel(string group) => group switch
    {
        "channel" => "综合频道",
        "foreign" => "外文库",
        "chinese" => "中文库",
        "trial" => "试用库",
        _ => string.IsNullOrWhiteSpace(group) ? "校园" : group,
    };

    /// <summary>Maps a <c>literature.campusSources</c> id to its <c>campus.school.templates</c> key.</summary>
    public static string TemplateKey(string sourceId) => sourceId switch
    {
        "campus-cnki" => "cnki",
        "campus-wanfang" => "wanfang",
        "campus-scholar" => "scholar",
        _ => sourceId,
    };

    public static string GeneratedByLabel(string generatedBy) => generatedBy switch
    {
        "heuristic" => "启发式",
        "ai" => "AI",
        "user" => "手动",
        _ => string.IsNullOrWhiteSpace(generatedBy) ? "未知" : generatedBy,
    };

    /// <summary>
    /// Turns a campus URL template into something the address bar can open. The bridge and core
    /// leave the search placeholder in place; opening the entry page without a query is the honest
    /// starting point, because the user may then type the query in the site or the address bar.
    /// </summary>
    public static string? ToOpenableUrl(string? url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            return null;
        }

        var candidate = url.Trim().Replace("{q}", string.Empty, StringComparison.Ordinal);
        return Uri.TryCreate(candidate, UriKind.Absolute, out var uri)
               && (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp
                   || uri.Scheme == Uri.UriSchemeFile)
            ? candidate
            : null;
    }

    public static Brush ResolveBrush(string resourceKey)
    {
        try
        {
            if (Application.Current?.Resources is { } resources
                && resources.TryGetValue(resourceKey, out var value)
                && value is Brush brush)
            {
                return brush;
            }
        }
        catch (Exception)
        {
            // The resource dictionary is unavailable in a designer or test host; the fallback below
            // still renders readable text instead of throwing.
        }

        return new SolidColorBrush(Microsoft.UI.Colors.Gray);
    }
}
