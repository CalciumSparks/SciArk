using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// M9 / ED-1 native editor contract (core 0.19.0). Wire names are camelCase. The client renders
// diagnostics and the before/after diff; the core owns the rule pass, the suggestion ledger and
// the apply/stale decision, so every platform behaves the same.

/// <summary>One paragraph-level diagnostic emitted by the core rule pass.</summary>
public sealed class Diagnostic
{
    /// <summary><c>long_sentence</c> / <c>hedge_stack</c> / <c>stock_phrase</c> / <c>list_of_three</c>.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    /// <summary><c>warn</c> or <c>info</c>; unknown severities pass through.</summary>
    [JsonPropertyName("severity")]
    public string Severity { get; set; } = string.Empty;

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;

    [JsonPropertyName("hint")]
    public string Hint { get; set; } = string.Empty;
}

/// <summary>Diagnostics for one paragraph; the core returns only flagged paragraphs.</summary>
public sealed class ParagraphDiagnostics
{
    /// <summary>Zero-based paragraph index inside the section content (<c>\n\n</c> separated).</summary>
    [JsonPropertyName("blockIndex")]
    public int BlockIndex { get; set; }

    [JsonPropertyName("chars")]
    public int Chars { get; set; }

    [JsonPropertyName("sentenceCount")]
    public int SentenceCount { get; set; }

    [JsonPropertyName("excerpt")]
    public string Excerpt { get; set; } = string.Empty;

    [JsonPropertyName("diagnostics")]
    public List<Diagnostic> Diagnostics { get; set; } = [];
}

/// <summary>Result of <c>editor.diagnostics</c> for one section.</summary>
public sealed class DiagnosticsResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    /// <summary>Total paragraphs in the section, not just the flagged ones.</summary>
    [JsonPropertyName("paragraphCount")]
    public int ParagraphCount { get; set; }

    [JsonPropertyName("flaggedCount")]
    public int FlaggedCount { get; set; }

    [JsonPropertyName("paragraphs")]
    public List<ParagraphDiagnostics> Paragraphs { get; set; } = [];
}

/// <summary>
/// A stored suggestion anchored to one paragraph. <c>status</c> is
/// <c>pending|accepted|rejected|stale</c>, <c>source</c> is <c>rule|ai|manual</c>.
/// </summary>
public sealed class Suggestion
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    [JsonPropertyName("blockIndex")]
    public int BlockIndex { get; set; }

    /// <summary>SHA-256 of the paragraph at write time; accept refuses when it no longer matches.</summary>
    [JsonPropertyName("baseHash")]
    public string BaseHash { get; set; } = string.Empty;

    [JsonPropertyName("originalText")]
    public string OriginalText { get; set; } = string.Empty;

    [JsonPropertyName("proposedText")]
    public string ProposedText { get; set; } = string.Empty;

    [JsonPropertyName("rationale")]
    public string Rationale { get; set; } = string.Empty;

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    [JsonPropertyName("decidedAt")]
    public string? DecidedAt { get; set; }
}

/// <summary>Result of <c>editor.suggest</c>: rule proposals written for one section.</summary>
public sealed class SuggestResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    /// <summary>New records written by this call.</summary>
    [JsonPropertyName("created")]
    public int Created { get; set; }

    /// <summary>Identical pending records reused instead of duplicated.</summary>
    [JsonPropertyName("skipped")]
    public int Skipped { get; set; }

    [JsonPropertyName("suggestions")]
    public List<Suggestion> Suggestions { get; set; } = [];
}

/// <summary>Result of <c>editor.listSuggestions</c>.</summary>
public sealed class ListSuggestionsResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    /// <summary>Present on core 0.19.0; omitted by the compact documented shape.</summary>
    [JsonPropertyName("draftId")]
    public string? DraftId { get; set; }

    /// <summary>All stored suggestions for the draft, not just the returned page.</summary>
    [JsonPropertyName("total")]
    public int? Total { get; set; }

    [JsonPropertyName("suggestions")]
    public List<Suggestion> Suggestions { get; set; } = [];
}

/// <summary>Result of <c>editor.decide</c>. <see cref="Applied"/> is false for reject and stale.</summary>
public sealed class DecideResult
{
    [JsonPropertyName("suggestion")]
    public Suggestion Suggestion { get; set; } = new();

    /// <summary>False when the paragraph changed under the suggestion; the draft is then untouched.</summary>
    [JsonPropertyName("applied")]
    public bool Applied { get; set; }

    /// <summary>The full draft after an accepted write; null for reject and stale.</summary>
    [JsonPropertyName("draft")]
    public DraftDocument? Draft { get; set; }
}

/// <summary>
/// Provenance totals for one draft. Core 0.19.0 emits the four tracked counters; the documented
/// shape also carries <c>paragraphs</c> and <c>untracked</c>, kept nullable so either core works.
/// </summary>
public sealed class ProvenanceSummary
{
    [JsonPropertyName("aiDraft")]
    public int AiDraft { get; set; }

    [JsonPropertyName("humanEdited")]
    public int HumanEdited { get; set; }

    [JsonPropertyName("mixed")]
    public int Mixed { get; set; }

    [JsonPropertyName("acceptedSuggestion")]
    public int AcceptedSuggestion { get; set; }

    [JsonPropertyName("paragraphs")]
    public int? Paragraphs { get; set; }

    [JsonPropertyName("untracked")]
    public int? Untracked { get; set; }
}

/// <summary>One tracked paragraph in the provenance ledger.</summary>
public sealed class ProvenanceRow
{
    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    [JsonPropertyName("blockIndex")]
    public int BlockIndex { get; set; }

    /// <summary><c>ai_draft</c> / <c>human_edited</c> / <c>mixed</c> / <c>accepted_suggestion</c>.</summary>
    [JsonPropertyName("provenance")]
    public string Provenance { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>editor.provenance</c>.</summary>
public sealed class ProvenanceResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("summary")]
    public ProvenanceSummary Summary { get; set; } = new();

    [JsonPropertyName("paragraphs")]
    public List<ProvenanceRow> Paragraphs { get; set; } = [];
}

/// <summary>
/// One audit event. Core 0.19.0 serializes <c>eventId</c>; the documented compact shape uses
/// <c>id</c>. Both are read and <see cref="Identifier"/> picks whichever arrived.
/// </summary>
public sealed class EditorEvent
{
    [JsonPropertyName("id")]
    public string? Id { get; set; }

    [JsonPropertyName("eventId")]
    public string? EventId { get; set; }

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("suggestionId")]
    public string SuggestionId { get; set; } = string.Empty;

    /// <summary><c>accepted</c> / <c>rejected</c> / <c>stale</c>; future kinds pass through.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    /// <summary>Whichever identifier the core emitted, empty when neither was present.</summary>
    [JsonIgnore]
    public string Identifier => string.IsNullOrWhiteSpace(EventId) ? (Id ?? string.Empty) : EventId;
}

/// <summary>Result of <c>editor.events</c> (newest first).</summary>
public sealed class EventsResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("events")]
    public List<EditorEvent> Events { get; set; } = [];
}
