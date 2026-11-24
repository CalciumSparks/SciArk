using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// M3.4 additions (core 0.11.0): bibliography rendering and citation renumbering.
// Both calls are pure renderers on the core side: they read the draft text plus the citation
// ledger and return derived text. Applying that text is the client's job, after the user
// confirms, via the existing drafts.save. See protocol/native-core-v1.md, "M3.4 additions".
// ---------------------------------------------------------------------------------------------

/// <summary>
/// One rendered bibliography entry (<c>drafts.bibliography</c>). Ordered by the first appearance of
/// <see cref="Marker"/> in the draft text, falling back to insertion order; two citation nodes that
/// point at the same paper collapse into one entry and the later markers land in
/// <see cref="Aliases"/>.
/// </summary>
public sealed class BibliographyEntry
{
    /// <summary>Inline marker, e.g. <c>[P1]</c>.</summary>
    [JsonPropertyName("marker")]
    public string Marker { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    /// <summary>BibTeX key, or the core's <c>p&lt;paperId&gt;</c> fallback.</summary>
    [JsonPropertyName("key")]
    public string? Key { get; set; }

    /// <summary>Authors exactly as stored, already truncated to six plus <c>, et al.</c>.</summary>
    [JsonPropertyName("authors")]
    public string? Authors { get; set; }

    /// <summary>Paper title; missing titles fall back to the paper id and are listed in missingPapers.</summary>
    [JsonPropertyName("title")]
    public string? Title { get; set; }

    [JsonPropertyName("venue")]
    public string? Venue { get; set; }

    [JsonPropertyName("year")]
    public int? Year { get; set; }

    [JsonPropertyName("doi")]
    public string? Doi { get; set; }

    [JsonPropertyName("url")]
    public string? Url { get; set; }

    /// <summary>One-line rendering: "Authors. Title. Venue, Year." (capped at 2000 characters).</summary>
    [JsonPropertyName("text")]
    public string Text { get; set; } = string.Empty;

    /// <summary>Extra markers that resolve to the same paper (deduplicated nodes).</summary>
    [JsonPropertyName("aliases")]
    public List<string> Aliases { get; set; } = [];
}

/// <summary>Result of <c>drafts.bibliography</c>.</summary>
public sealed class BibliographyResult
{
    [JsonPropertyName("entries")]
    public List<BibliographyEntry> Entries { get; set; } = [];

    /// <summary>Complete <c>thebibliography</c> block, ready to append to a LaTeX source.</summary>
    [JsonPropertyName("latex")]
    public string Latex { get; set; } = string.Empty;

    /// <summary>Numbered <c>[1] …</c> lines for DOCX / Markdown exports.</summary>
    [JsonPropertyName("plainText")]
    public string PlainText { get; set; } = string.Empty;

    /// <summary>Pasted-up paper ids whose title could not be resolved; the entry still renders.</summary>
    [JsonPropertyName("missingPapers")]
    public List<string> MissingPapers { get; set; } = [];
}

/// <summary>One marker rewrite produced by <c>drafts.renumberCitations</c>.</summary>
public sealed class RenumberMapping
{
    /// <summary>Citation node id (or the marker itself for ledger-less matches).</summary>
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    /// <summary>Number carried by the marker before the rewrite.</summary>
    [JsonPropertyName("from")]
    public int From { get; set; }

    /// <summary>Contiguous number assigned in first-appearance order.</summary>
    [JsonPropertyName("to")]
    public int To { get; set; }
}

/// <summary>
/// Result of <c>drafts.renumberCitations</c>. The core only rewrites ASCII <c>[P&lt;digits&gt;]</c>
/// tokens outside fenced code blocks and <c>\cite{}</c>; the caller owns applying <see cref="Text"/>
/// through <c>drafts.save</c> once the user confirms.
/// </summary>
public sealed class RenumberResult
{
    [JsonPropertyName("text")]
    public string Text { get; set; } = string.Empty;

    [JsonPropertyName("changed")]
    public bool Changed { get; set; }

    [JsonPropertyName("mapping")]
    public List<RenumberMapping> Mapping { get; set; } = [];

    /// <summary>Markers present in the text but absent from the citation ledger; show, never delete.</summary>
    [JsonPropertyName("orphans")]
    public List<string> Orphans { get; set; } = [];
}
