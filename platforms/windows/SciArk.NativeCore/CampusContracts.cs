using System.Collections.Generic;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// M2.4 campus registry (contract version 1). Field names mirror protocol/native-core-v1.md.
// ---------------------------------------------------------------------------------------------

/// <summary>One row of <c>campus.searchSchools</c>.</summary>
public sealed class CampusSchoolSummary
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;

    [JsonPropertyName("roots")] public List<string> Roots { get; set; } = new();

    [JsonPropertyName("vpnHost")] public string VpnHost { get; set; } = string.Empty;

    [JsonPropertyName("vpnProduct")] public string VpnProduct { get; set; } = string.Empty;

    [JsonPropertyName("carsiIdp")] public string CarsiIdp { get; set; } = string.Empty;

    [JsonPropertyName("entryCount")] public int EntryCount { get; set; }

    /// <summary>One of <c>webvpn</c>, <c>carsi</c>, <c>portal</c>, <c>none</c>.</summary>
    [JsonPropertyName("access")] public string Access { get; set; } = "none";
}

/// <summary>Result of <c>campus.searchSchools</c>.</summary>
public sealed class CampusSchoolSearchResult
{
    [JsonPropertyName("query")] public string Query { get; set; } = string.Empty;

    [JsonPropertyName("total")] public int Total { get; set; }

    [JsonPropertyName("schools")] public List<CampusSchoolSummary> Schools { get; set; } = new();
}

/// <summary>CARSI federation block of <c>campus.school</c>.</summary>
public sealed class CampusCarsi
{
    [JsonPropertyName("idp")] public string Idp { get; set; } = string.Empty;

    [JsonPropertyName("onlineSince")] public string OnlineSince { get; set; } = string.Empty;
}

/// <summary>WebVPN gateway block of <c>campus.school</c>.</summary>
public sealed class CampusVpn
{
    [JsonPropertyName("host")] public string Host { get; set; } = string.Empty;

    [JsonPropertyName("type")] public string Type { get; set; } = string.Empty;

    [JsonPropertyName("product")] public string Product { get; set; } = string.Empty;

    [JsonPropertyName("login")] public string Login { get; set; } = string.Empty;

    [JsonPropertyName("key")] public string Key { get; set; } = string.Empty;

    [JsonPropertyName("customKey")] public bool CustomKey { get; set; }

    [JsonPropertyName("confidence")] public string Confidence { get; set; } = string.Empty;

    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;
}

/// <summary>Why a school has no direct entry, with the registry's workaround text.</summary>
public sealed class CampusUnsupported
{
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;

    [JsonPropertyName("workaround")] public string Workaround { get; set; } = string.Empty;
}

/// <summary>Result of <c>campus.school</c> (one bundled registry row, fully resolved).</summary>
public sealed class CampusSchoolDetail
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;

    [JsonPropertyName("roots")] public List<string> Roots { get; set; } = new();

    [JsonPropertyName("aliases")] public List<string> Aliases { get; set; } = new();

    [JsonPropertyName("jwc")] public string Jwc { get; set; } = string.Empty;

    [JsonPropertyName("carsi")] public CampusCarsi? Carsi { get; set; }

    [JsonPropertyName("vpn")] public CampusVpn? Vpn { get; set; }

    [JsonPropertyName("entries")] public Dictionary<string, string> Entries { get; set; } = new();

    /// <summary>
    /// Derived WebVPN templates keyed by <c>campus-db-N</c> / <c>cnki</c> / <c>wanfang</c> /
    /// <c>scholar</c>. Empty when the school has no WebVPN host.
    /// </summary>
    [JsonPropertyName("templates")] public Dictionary<string, string> Templates { get; set; } = new();

    [JsonPropertyName("access")] public string Access { get; set; } = "none";

    [JsonPropertyName("unsupported")] public CampusUnsupported? Unsupported { get; set; }

    [JsonPropertyName("entryCount")] public int EntryCount { get; set; }
}

/// <summary>The selection persisted by <c>campus.applySchool</c> / read by <c>campus.selectedSchool</c>.</summary>
public sealed class CampusSchoolSelection
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;

    [JsonPropertyName("roots")] public List<string> Roots { get; set; } = new();

    [JsonPropertyName("vpnHost")] public string VpnHost { get; set; } = string.Empty;

    [JsonPropertyName("vpnType")] public string VpnType { get; set; } = string.Empty;

    [JsonPropertyName("vpnLogin")] public string VpnLogin { get; set; } = string.Empty;

    [JsonPropertyName("carsiIdp")] public string CarsiIdp { get; set; } = string.Empty;

    [JsonPropertyName("templates")] public Dictionary<string, string> Templates { get; set; } = new();

    [JsonPropertyName("entries")] public Dictionary<string, string> Entries { get; set; } = new();

    [JsonPropertyName("derivedAt")] public string DerivedAt { get; set; } = string.Empty;
}

public sealed class CampusApplySchoolResult
{
    [JsonPropertyName("school")] public CampusSchoolSelection? School { get; set; }

    /// <summary>Core settings after the write; opaque to this client and only kept for completeness.</summary>
    [JsonPropertyName("settings")] public JsonElement? Settings { get; set; }
}

public sealed class CampusSelectedSchoolResult
{
    [JsonPropertyName("school")] public CampusSchoolSelection? School { get; set; }
}

// ---------------------------------------------------------------------------------------------
// M2.5 page bridge payloads (probe + extraction) and page schema persistence.
// ---------------------------------------------------------------------------------------------

/// <summary>One input of a probe form. Password inputs report their type only, never their value.</summary>
public sealed class CampusPageFormInput
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;

    [JsonPropertyName("type")] public string Type { get; set; } = string.Empty;

    [JsonPropertyName("placeholder")] public string Placeholder { get; set; } = string.Empty;

    [JsonPropertyName("selector")] public string Selector { get; set; } = string.Empty;
}

public sealed class CampusPageForm
{
    [JsonPropertyName("selector")] public string Selector { get; set; } = string.Empty;

    [JsonPropertyName("action")] public string Action { get; set; } = string.Empty;

    [JsonPropertyName("method")] public string Method { get; set; } = string.Empty;

    [JsonPropertyName("inputs")] public List<CampusPageFormInput> Inputs { get; set; } = new();
}

public sealed class CampusPageCandidate
{
    [JsonPropertyName("selector")] public string Selector { get; set; } = string.Empty;

    [JsonPropertyName("count")] public int Count { get; set; }

    [JsonPropertyName("sampleTitles")] public List<string> SampleTitles { get; set; } = new();
}

/// <summary>Payload produced by <c>window.sciarkCampus.probe()</c> and accepted by the core.</summary>
public sealed class CampusPageProbe
{
    [JsonPropertyName("url")] public string Url { get; set; } = string.Empty;

    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;

    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;

    [JsonPropertyName("platformId")] public string PlatformId { get; set; } = string.Empty;

    [JsonPropertyName("loginWall")] public bool LoginWall { get; set; }

    [JsonPropertyName("captcha")] public bool Captcha { get; set; }

    [JsonPropertyName("forms")] public List<CampusPageForm> Forms { get; set; } = new();

    [JsonPropertyName("candidates")] public List<CampusPageCandidate> Candidates { get; set; } = new();

    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;

    [JsonPropertyName("capturedAt")] public string CapturedAt { get; set; } = string.Empty;
}

/// <summary>One record returned by <c>window.sciarkCampus.extract()</c>; mirrors the paper import shape.</summary>
public sealed class CampusExtractedRecord
{
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;

    [JsonPropertyName("authors")] public List<string> Authors { get; set; } = new();

    [JsonPropertyName("year")] public int? Year { get; set; }

    [JsonPropertyName("venue")] public string Venue { get; set; } = string.Empty;

    [JsonPropertyName("doi")] public string Doi { get; set; } = string.Empty;

    [JsonPropertyName("abstract")] public string Abstract { get; set; } = string.Empty;

    [JsonPropertyName("url")] public string Url { get; set; } = string.Empty;
}

/// <summary>Outcome of <c>window.sciarkCampus.autoSearch(query)</c> in the campus browser.</summary>
public sealed class CampusAutoSearchResult
{
    [JsonPropertyName("submitted")] public bool Submitted { get; set; }

    /// <summary>clicked | form-submit | enter-key | login-wall | captcha | no-search-input | ...</summary>
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;

    [JsonPropertyName("selector")] public string? Selector { get; set; }
}

public sealed class CampusExtractResult
{
    [JsonPropertyName("url")] public string Url { get; set; } = string.Empty;

    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;

    [JsonPropertyName("extraction")] public string Extraction { get; set; } = string.Empty;

    [JsonPropertyName("records")] public List<CampusExtractedRecord> Records { get; set; } = new();

    [JsonPropertyName("warning")] public string? Warning { get; set; }
}

/// <summary>
/// A reusable extraction rule for one campus result page. This is the legacy desktop
/// <c>CampusPageSchema</c> shape, shared through core <c>settings.json</c>.
/// </summary>
public sealed class CampusPageSchema
{
    public static readonly string[] SelectorFieldNames =
    [
        "queryInputSelector", "submitSelector", "itemSelector", "titleSelector", "linkSelector",
        "authorsSelector", "yearSelector", "venueSelector", "abstractSelector", "nextPageSelector",
    ];

    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;

    [JsonPropertyName("school")] public string School { get; set; } = string.Empty;

    /// <summary><c>campus-db-N</c> or <c>cnki</c> / <c>wanfang</c> / <c>scholar</c>.</summary>
    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;

    [JsonPropertyName("platformId")] public string PlatformId { get; set; } = string.Empty;

    [JsonPropertyName("url")] public string Url { get; set; } = string.Empty;

    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;

    [JsonPropertyName("queryInputSelector")] public string QueryInputSelector { get; set; } = string.Empty;

    [JsonPropertyName("submitSelector")] public string SubmitSelector { get; set; } = string.Empty;

    [JsonPropertyName("itemSelector")] public string ItemSelector { get; set; } = string.Empty;

    [JsonPropertyName("titleSelector")] public string TitleSelector { get; set; } = string.Empty;

    [JsonPropertyName("linkSelector")] public string LinkSelector { get; set; } = string.Empty;

    [JsonPropertyName("authorsSelector")] public string AuthorsSelector { get; set; } = string.Empty;

    [JsonPropertyName("yearSelector")] public string YearSelector { get; set; } = string.Empty;

    [JsonPropertyName("venueSelector")] public string VenueSelector { get; set; } = string.Empty;

    [JsonPropertyName("abstractSelector")] public string AbstractSelector { get; set; } = string.Empty;

    [JsonPropertyName("nextPageSelector")] public string NextPageSelector { get; set; } = string.Empty;

    /// <summary><c>heuristic</c>, <c>ai</c> or <c>user</c>.</summary>
    [JsonPropertyName("generatedBy")] public string GeneratedBy { get; set; } = "heuristic";

    [JsonPropertyName("confidence")] public double Confidence { get; set; }

    [JsonPropertyName("aiModel")] public string AiModel { get; set; } = string.Empty;

    [JsonPropertyName("capturedAt")] public string CapturedAt { get; set; } = string.Empty;

    [JsonPropertyName("notes")] public string Notes { get; set; } = string.Empty;

    public string GetSelector(string field) => field switch
    {
        "queryInputSelector" => QueryInputSelector,
        "submitSelector" => SubmitSelector,
        "itemSelector" => ItemSelector,
        "titleSelector" => TitleSelector,
        "linkSelector" => LinkSelector,
        "authorsSelector" => AuthorsSelector,
        "yearSelector" => YearSelector,
        "venueSelector" => VenueSelector,
        "abstractSelector" => AbstractSelector,
        "nextPageSelector" => NextPageSelector,
        _ => string.Empty,
    };
}

/// <summary>Result of <c>campus.proposePageSchema</c>.</summary>
public sealed class CampusPageSchemaProposal
{
    [JsonPropertyName("schema")] public CampusPageSchema? Schema { get; set; }

    [JsonPropertyName("confidence")] public double Confidence { get; set; }

    [JsonPropertyName("notes")] public string Notes { get; set; } = string.Empty;
}

public sealed class CampusPageSchemaList
{
    [JsonPropertyName("schemas")] public List<CampusPageSchema> Schemas { get; set; } = new();
}

public sealed class CampusPageSchemaSaveResult
{
    [JsonPropertyName("schema")] public CampusPageSchema? Schema { get; set; }

    [JsonPropertyName("schemas")] public List<CampusPageSchema> Schemas { get; set; } = new();
}

public sealed class CampusPageSchemaDeleteResult
{
    [JsonPropertyName("deleted")] public bool Deleted { get; set; }

    [JsonPropertyName("schemas")] public List<CampusPageSchema> Schemas { get; set; } = new();
}
