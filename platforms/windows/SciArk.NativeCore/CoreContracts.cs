using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// Wire types from <c>protocol/native-core-v1.md</c>. Property names are camelCase on the wire
/// and mapped explicitly so a future contract revision is a deliberate change.
/// </summary>
public sealed class ProjectSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("field")]
    public string Field { get; set; } = string.Empty;

    [JsonPropertyName("question")]
    public string Question { get; set; } = string.Empty;

    [JsonPropertyName("summary")]
    public string Summary { get; set; } = string.Empty;

    /// <summary>empirical | review | theoretical | secondary | case</summary>
    [JsonPropertyName("researchType")]
    public string ResearchType { get; set; } = "empirical";

    /// <summary>question | literature | design | data | writing | done</summary>
    [JsonPropertyName("stage")]
    public string Stage { get; set; } = "question";

    [JsonPropertyName("filePath")]
    public string? FilePath { get; set; }

    /// <summary>
    /// Absolute folder that owns this project's on-disk materials (core 0.24.0). Null on older
    /// cores, which omit the field; clients must not invent a path in that case.
    /// </summary>
    [JsonPropertyName("workspaceDir")]
    public string? WorkspaceDir { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class CoreSettings
{
    [JsonPropertyName("theme")]
    public string Theme { get; set; } = "voyage";

    [JsonPropertyName("locale")]
    public string Locale { get; set; } = "zh-CN";

    [JsonPropertyName("onboarded")]
    public bool Onboarded { get; set; }
}

public sealed class BootstrapResult
{
    [JsonPropertyName("projects")]
    public List<ProjectSummary> Projects { get; set; } = [];

    [JsonPropertyName("settings")]
    public CoreSettings Settings { get; set; } = new();

    [JsonPropertyName("dataDir")]
    public string DataDir { get; set; } = string.Empty;
}

public sealed class CoreVersionInfo
{
    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("contract")]
    public int Contract { get; set; }
}

/// <summary>Parameters for <c>projects.create</c>.</summary>
public sealed class CreateProjectRequest
{
    public string Title { get; set; } = string.Empty;
    public string Field { get; set; } = string.Empty;
    public string Question { get; set; } = string.Empty;
    public string Summary { get; set; } = string.Empty;
    public string ResearchType { get; set; } = "empirical";
    public string Stage { get; set; } = "question";

    /// <summary>
    /// Optional absolute project folder (core 0.24.0). Blank/omitted keeps the core's default
    /// <c>&lt;dataDir&gt;/projects/&lt;id&gt;</c>.
    /// </summary>
    public string WorkspaceDir { get; set; } = string.Empty;
}

// -------------------------------------------------------------------------------------------
// M2: literature radar and paper import. Additive to contract v1 (core 0.2.x).
// -------------------------------------------------------------------------------------------

/// <summary>One source reported by <c>literature.sources</c>.</summary>
public sealed class LiteratureSourceInfo
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    /// <summary>True for campus-only connectors (not available in native M2).</summary>
    [JsonPropertyName("campus")]
    public bool Campus { get; set; }

    /// <summary>Present only when <see cref="Enabled"/> is false.</summary>
    [JsonPropertyName("reason")]
    public string? Reason { get; set; }
}


public sealed class CampusSourceInfo
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("group")]
    public string Group { get; set; } = string.Empty;

    [JsonPropertyName("searchUrl")]
    public string? SearchUrl { get; set; }

    [JsonPropertyName("manual")]
    public bool Manual { get; set; }
}

public sealed class CampusSourceList
{
    [JsonPropertyName("sources")]
    public List<CampusSourceInfo> Sources { get; set; } = [];
}

public sealed class LiteratureSourceList
{
    [JsonPropertyName("sources")]
    public List<LiteratureSourceInfo> Sources { get; set; } = [];
}

/// <summary>Per-source diagnostic returned alongside a <c>literature.search</c> result.</summary>
public sealed class LiteratureSourceReport
{
    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    /// <summary>ok | empty | error</summary>
    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("count")]
    public int Count { get; set; }

    [JsonPropertyName("ms")]
    public long Ms { get; set; }

    [JsonPropertyName("message")]
    public string? Message { get; set; }

    /// <summary>True when the provider throttled the request (core 0.23.0); older cores omit it.</summary>
    [JsonPropertyName("rateLimited")]
    public bool RateLimited { get; set; }

    /// <summary>Optional hint for the user when a source failed or was rate limited.</summary>
    [JsonPropertyName("suggestion")]
    public string? Suggestion { get; set; }
}

/// <summary>How many records one source contributed before/after de-duplication (core 0.23.0).</summary>
public sealed class LiteratureSourceContribution
{
    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    [JsonPropertyName("beforeDedupe")]
    public int BeforeDedupe { get; set; }

    [JsonPropertyName("unique")]
    public int Unique { get; set; }

    [JsonPropertyName("merged")]
    public int Merged { get; set; }
}

/// <summary>Normalized bibliographic record (same shape used by <c>papers.import</c>).</summary>
public sealed class PaperRecord
{
    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("authors")]
    public List<string> Authors { get; set; } = [];

    [JsonPropertyName("year")]
    public int? Year { get; set; }

    [JsonPropertyName("venue")]
    public string Venue { get; set; } = string.Empty;

    [JsonPropertyName("doi")]
    public string? Doi { get; set; }

    [JsonPropertyName("abstract")]
    public string Abstract { get; set; } = string.Empty;

    [JsonPropertyName("url")]
    public string? Url { get; set; }

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;
}

public sealed class LiteratureSearchResult
{
    [JsonPropertyName("query")]
    public string Query { get; set; } = string.Empty;

    [JsonPropertyName("results")]
    public List<PaperRecord> Results { get; set; } = [];

    [JsonPropertyName("reports")]
    public List<LiteratureSourceReport> Reports { get; set; } = [];

    [JsonPropertyName("totalBeforeDedupe")]
    public int TotalBeforeDedupe { get; set; }

    [JsonPropertyName("duplicatesRemoved")]
    public int DuplicatesRemoved { get; set; }

    /// <summary>Per-source contribution breakdown (core 0.23.0); empty on older cores.</summary>
    [JsonPropertyName("contributions")]
    public List<LiteratureSourceContribution> Contributions { get; set; } = [];

    /// <summary>Distinct records across all selected sources (core 0.23.0); zero on older cores.</summary>
    [JsonPropertyName("totalUnique")]
    public int TotalUnique { get; set; }
}

public sealed class PapersImportResult
{
    [JsonPropertyName("imported")]
    public int Imported { get; set; }

    [JsonPropertyName("duplicates")]
    public int Duplicates { get; set; }
}

/// <summary>
/// Wire payload for <c>papers.importRis</c> (core 0.7.0 / M2.3a). The RIS text is forwarded
/// verbatim; <see cref="Source"/> and <see cref="Tags"/> are only emitted when supplied so callers
/// that omit them keep the core's own defaults (for example a WOS accession detected from
/// <c>AN</c>).
/// </summary>
public sealed class RisImportRequest
{
    public string ProjectId { get; init; } = string.Empty;

    public string Ris { get; init; } = string.Empty;

    /// <summary>Stored record source, e.g. <c>campus</c> for campus-database exports.</summary>
    public string? Source { get; init; }

    /// <summary>Tags applied to newly imported rows; blank entries are dropped.</summary>
    public IReadOnlyList<string>? Tags { get; init; }

    /// <summary>
    /// Wire shape of <c>params</c>. Optional values are omitted instead of sent as null so the core
    /// can distinguish "caller said nothing" from "caller explicitly wants the default".
    /// </summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId,
            ["ris"] = Ris
        };

        if (!string.IsNullOrWhiteSpace(Source))
        {
            wire["source"] = Source.Trim();
        }

        if (Tags is { Count: > 0 })
        {
            var cleaned = Tags
                .Where(tag => !string.IsNullOrWhiteSpace(tag))
                .Select(tag => tag.Trim())
                .ToArray();
            if (cleaned.Length > 0)
            {
                wire["tags"] = cleaned;
            }
        }

        return wire;
    }
}

/// <summary>
/// One stored row of a project's native <c>papers</c> table (<c>papers.list</c>, core 0.3.0).
/// Fields that older or legacy desktop-shaped databases cannot supply fall back to the documented
/// defaults: <see cref="CitationCount"/> is 0, <see cref="Tags"/> is empty and
/// <see cref="AddedAt"/> may be empty.
/// </summary>
public sealed class PaperSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("authors")]
    public List<string> Authors { get; set; } = [];

    [JsonPropertyName("year")]
    public int? Year { get; set; }

    [JsonPropertyName("venue")]
    public string Venue { get; set; } = string.Empty;

    [JsonPropertyName("doi")]
    public string? Doi { get; set; }

    [JsonPropertyName("abstract")]
    public string Abstract { get; set; } = string.Empty;

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    [JsonPropertyName("citationCount")]
    public int CitationCount { get; set; }

    [JsonPropertyName("tags")]
    public List<string> Tags { get; set; } = [];

    /// <summary>ISO-8601 timestamp; empty when the database predates the native schema.</summary>
    [JsonPropertyName("addedAt")]
    public string AddedAt { get; set; } = string.Empty;

    /// <summary>
    /// True when the core stored a PDF attachment for this paper (core 0.6.0 / M2.2). Older cores
    /// omit the field and it stays false, so the UI shows no PDF affordance instead of inventing one.
    /// </summary>
    [JsonPropertyName("hasPdf")]
    public bool HasPdf { get; set; }

    /// <summary>Size of the stored PDF in bytes; zero when the paper has no attachment.</summary>
    [JsonPropertyName("pdfSize")]
    public long PdfSize { get; set; }
}

/// <summary>Result of <c>papers.list</c>: a page of stored papers plus the project's total.</summary>
public sealed class PaperListResult
{
    [JsonPropertyName("total")]
    public int Total { get; set; }

    [JsonPropertyName("papers")]
    public List<PaperSummary> Papers { get; set; } = [];
}

/// <summary>
/// Structured payload of a <c>storage_error</c> (canonical location: <c>error.data</c>). Only present
/// in M2 cores; older cores return <c>{code,message}</c> only, so callers must treat every field as
/// best effort and fall back to <see cref="DataDirectoryPreference.DescribeCurrentTarget"/>.
/// </summary>
public sealed class StorageErrorInfo
{
    [JsonPropertyName("dataDir")]
    public string DataDir { get; set; } = string.Empty;

    [JsonPropertyName("dbPath")]
    public string DbPath { get; set; } = string.Empty;

    [JsonPropertyName("storage")]
    public StorageErrorDetail Storage { get; set; } = new();

    /// <summary>Best-effort recent-index projects, so a recovery screen is not blank.</summary>
    [JsonPropertyName("projects")]
    public List<ProjectSummary> Projects { get; set; } = [];

    /// <summary>The core's English diagnostic message (logs and support only).</summary>
    [JsonIgnore]
    public string? Message { get; set; }

    public static StorageErrorInfo? TryParse(JsonElement? data, string? message)
    {
        if (data is not { ValueKind: JsonValueKind.Object } payload)
        {
            return null;
        }

        try
        {
            var info = payload.Deserialize<StorageErrorInfo>(JsonDefaults.Options) ?? new StorageErrorInfo();
            info.Message = message;
            return info;
        }
        catch (JsonException)
        {
            return null;
        }
    }
}

public sealed class StorageErrorDetail
{
    /// <summary>open_failed | permission_denied | schema_missing | query_failed</summary>
    [JsonPropertyName("kind")]
    public string? Kind { get; set; }

    [JsonPropertyName("writable")]
    public bool? Writable { get; set; }

    [JsonPropertyName("dbExists")]
    public bool? DbExists { get; set; }
}

/// <summary>Shared serializer options for wire snapshots.</summary>
internal static class JsonDefaults
{
    public static readonly JsonSerializerOptions Options = new()
    {
        PropertyNameCaseInsensitive = true
    };
}
