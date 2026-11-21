using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// M3.2 drafting contract: templates, history and citations.
//
// The shapes mirror protocol/native-core-v1.md (contract 1). "Templates" are fully static in the
// core; the view turns each template's sectionTitles into real empty sections before it saves the
// first revision. Version summaries never carry the snapshot body: restore returns the whole
// DraftDocument, exactly like drafts.get.
// ---------------------------------------------------------------------------------------------

/// <summary>One of the four static draft templates returned by <c>drafts.templates</c>.</summary>
public sealed class DraftTemplate
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("language")]
    public string Language { get; set; } = string.Empty;

    [JsonPropertyName("latexSource")]
    public string LatexSource { get; set; } = string.Empty;

    [JsonPropertyName("sectionTitles")]
    public List<string> SectionTitles { get; set; } = [];
}

/// <summary><c>drafts.templates</c> result. The order is fixed and deterministic.</summary>
public sealed class DraftTemplateListResult
{
    [JsonPropertyName("templates")]
    public List<DraftTemplate> Templates { get; set; } = [];
}

/// <summary>One stored revision from <c>drafts.versions</c> / <c>drafts.snapshot</c>.</summary>
public sealed class DraftVersionSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("wordCount")]
    public int WordCount { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary><c>drafts.versions</c> result, newest first.</summary>
public sealed class DraftVersionListResult
{
    [JsonPropertyName("versions")]
    public List<DraftVersionSummary> Versions { get; set; } = [];
}

/// <summary><c>drafts.snapshot</c> result.</summary>
public sealed class DraftSnapshotResult
{
    [JsonPropertyName("version")]
    public DraftVersionSummary Version { get; set; } = new();
}

/// <summary><c>drafts.restore</c> result: the draft document after restoring the revision.</summary>
public sealed class DraftRestoreResult
{
    [JsonPropertyName("draft")]
    public DraftDocument Draft { get; set; } = new();
}

/// <summary>One selected paper's BibTeX entry.</summary>
public sealed class BibtexEntry
{
    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    [JsonPropertyName("key")]
    public string Key { get; set; } = string.Empty;

    [JsonPropertyName("bibtex")]
    public string Bibtex { get; set; } = string.Empty;
}

/// <summary><c>papers.bibtex</c> result.</summary>
public sealed class BibtexResult
{
    [JsonPropertyName("entries")]
    public List<BibtexEntry> Entries { get; set; } = [];

    /// <summary>A self-contained <c>thebibliography</c> block; empty when no papers were selected.</summary>
    [JsonPropertyName("thebibliography")]
    public string Thebibliography { get; set; } = string.Empty;
}
