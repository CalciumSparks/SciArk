using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// One row of <c>drafts.list</c> (core 0.4.0). Counts are computed by the core so every client
/// reports the same numbers for the same draft.
/// </summary>
public sealed class DraftSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    /// <summary>ISO-8601 timestamp of the last successful <c>drafts.save</c>.</summary>
    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    [JsonPropertyName("templateId")]
    public string? TemplateId { get; set; }

    /// <summary>
    /// Sum of the core-recomputed section <c>wordCount</c> values; LaTeX source is not counted.
    /// </summary>
    [JsonPropertyName("wordCount")]
    public int WordCount { get; set; }

    [JsonPropertyName("sectionCount")]
    public int SectionCount { get; set; }
}

/// <summary>Result of <c>drafts.list</c>; the list may legitimately be empty.</summary>
public sealed class DraftListResult
{
    [JsonPropertyName("drafts")]
    public List<DraftSummary> Drafts { get; set; } = [];
}

/// <summary>One editable section of a draft.</summary>
public sealed class DraftSection
{
    [JsonPropertyName("key")]
    public string Key { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("content")]
    public string Content { get; set; } = string.Empty;

    /// <summary>Optional per-section count; the core may omit it on input.</summary>
    [JsonPropertyName("wordCount")]
    public int? WordCount { get; set; }
}

/// <summary>
/// A full draft as returned by <c>drafts.get</c> / <c>drafts.save</c> (core 0.4.0). The LaTeX
/// source and the structured sections are stored side by side: this milestone does not compile
/// either one, so the two editors must not pretend to be views of the same rendered document.
/// </summary>
public sealed class DraftDocument
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("sections")]
    public List<DraftSection> Sections { get; set; } = [];

    [JsonPropertyName("latexSource")]
    public string LatexSource { get; set; } = string.Empty;

    [JsonPropertyName("templateId")]
    public string? TemplateId { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    /// <summary>
    /// Not part of the 0.4 contract (only per-section counts are returned); kept optional so a
    /// tolerant reader still works if a future core adds a document-level count.
    /// </summary>
    [JsonPropertyName("wordCount")]
    public int? WordCount { get; set; }
}

/// <summary>Payload of <c>drafts.save</c>; the id is optional on create.</summary>
public sealed class DraftSaveRequest
{
    public DraftSaveRequest()
    {
    }

    public DraftSaveRequest(DraftDocument draft)
    {
        Id = string.IsNullOrWhiteSpace(draft.Id) ? null : draft.Id;
        Title = draft.Title;
        Sections = draft.Sections;
        LatexSource = draft.LatexSource;
        TemplateId = draft.TemplateId;
    }

    public string? Id { get; init; }

    public string Title { get; init; } = string.Empty;

    public List<DraftSection> Sections { get; init; } = [];

    public string LatexSource { get; init; } = string.Empty;

    public string? TemplateId { get; init; }

    /// <summary>
    /// Wire shape for the nested <c>draft</c> object. Kept explicit (instead of serializing the CLR
    /// object directly) so the client never sends read-only fields such as timestamps.
    /// </summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>
        {
            ["title"] = Title,
            ["sections"] = Sections.Select(section => new Dictionary<string, object?>
            {
                ["key"] = section.Key,
                ["title"] = section.Title,
                ["content"] = section.Content
            }).ToArray(),
            ["latexSource"] = LatexSource
        };

        if (!string.IsNullOrWhiteSpace(Id))
        {
            wire["id"] = Id;
        }

        if (!string.IsNullOrWhiteSpace(TemplateId))
        {
            wire["templateId"] = TemplateId;
        }

        return wire;
    }
}
