using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// Phase 4 (core 0.27.0) writing workbench wire contracts: paragraph diff preview / partial
// adoption / revert, long-form chapter audit, bilingual paragraph pairs and citations,
// and external reference clue check. All types are additive to the v1 contract; older cores
// answer unknown_method and callers use NativeCoreClient.IsOlderCore. Absent fields keep
// tolerant defaults so a newer core that adds fields (or an older one that omits them) still
// deserializes.
// ---------------------------------------------------------------------------------------------

/// <summary>One diff hunk of <c>editor.previewDiff</c>.</summary>
public sealed class DiffHunk
{
    [JsonPropertyName("index")]
    public int Index { get; set; }

    /// <summary><c>equal</c> / <c>insert</c> / <c>delete</c>.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("original")]
    public string Original { get; set; } = string.Empty;

    [JsonPropertyName("proposed")]
    public string Proposed { get; set; } = string.Empty;
}

/// <summary>Character statistics of one paragraph diff.</summary>
public sealed class PreviewDiffStats
{
    [JsonPropertyName("originalChars")]
    public int OriginalChars { get; set; }

    [JsonPropertyName("proposedChars")]
    public int ProposedChars { get; set; }

    [JsonPropertyName("equalChars")]
    public int EqualChars { get; set; }

    [JsonPropertyName("insertedChars")]
    public int InsertedChars { get; set; }

    [JsonPropertyName("deletedChars")]
    public int DeletedChars { get; set; }
}

/// <summary>One fidelity-guard violation reported by <c>editor.previewDiff</c>.</summary>
public sealed class PreviewGuardViolation
{
    [JsonPropertyName("code")]
    public string Code { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;
}

/// <summary>Deterministic fidelity guard summary for a proposed paragraph rewrite.</summary>
public sealed class PreviewGuard
{
    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("violations")]
    public List<PreviewGuardViolation> Violations { get; set; } = [];

    [JsonPropertyName("summary")]
    public string Summary { get; set; } = string.Empty;
}

/// <summary>Result of <c>editor.previewDiff</c>.</summary>
public sealed class PreviewDiffResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("same")]
    public bool Same { get; set; }

    [JsonPropertyName("hunks")]
    public List<DiffHunk> Hunks { get; set; } = [];

    [JsonPropertyName("stats")]
    public PreviewDiffStats Stats { get; set; } = new();

    [JsonPropertyName("guard")]
    public PreviewGuard Guard { get; set; } = new();

    /// <summary>True when at least one hunk changes the paragraph text.</summary>
    [JsonIgnore]
    public bool HasChanges => Hunks.Any(hunk => !string.Equals(hunk.Kind, "equal", StringComparison.Ordinal));
}

/// <summary>Result of <c>editor.applyPartial</c>. <see cref="Applied"/> is false when the paragraph went stale.</summary>
public sealed class ApplyPartialResult
{
    [JsonPropertyName("suggestion")]
    public Suggestion Suggestion { get; set; } = new();

    [JsonPropertyName("applied")]
    public bool Applied { get; set; }

    [JsonPropertyName("draft")]
    public WorkspaceDocument? Draft { get; set; }

    [JsonPropertyName("appliedHunks")]
    public List<int> AppliedHunks { get; set; } = [];

    [JsonPropertyName("skippedHunks")]
    public List<int> SkippedHunks { get; set; } = [];

    [JsonPropertyName("mergedText")]
    public string MergedText { get; set; } = string.Empty;
}

/// <summary>Result of <c>editor.revert</c>; <see cref="Reverted"/> is false when nothing was restored.</summary>
public sealed class RevertResult
{
    [JsonPropertyName("suggestion")]
    public Suggestion Suggestion { get; set; } = new();

    [JsonPropertyName("reverted")]
    public bool Reverted { get; set; }

    [JsonPropertyName("draft")]
    public WorkspaceDocument? Draft { get; set; }

    [JsonPropertyName("reason")]
    public string Reason { get; set; } = string.Empty;
}

// ---------------------------------------------------------------------------------------------
// Long-form chapter audit (longform.audit)
// ---------------------------------------------------------------------------------------------

/// <summary>One audit warning attached to a chapter.</summary>
public sealed class LongformAuditWarning
{
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;
}

/// <summary>One audited chapter: plan budget vs actual counts, words and warnings.</summary>
public sealed class LongformAuditChapter
{
    [JsonPropertyName("chapterId")]
    public string ChapterId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("order")]
    public int Order { get; set; }

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    /// <summary><c>planned</c> / <c>drafting</c> / <c>done</c>.</summary>
    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    /// <summary>Plan-known word count (only a digest raises it).</summary>
    [JsonPropertyName("words")]
    public int Words { get; set; }

    /// <summary>Actual words measured from the draft section.</summary>
    [JsonPropertyName("actualWords")]
    public int ActualWords { get; set; }

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }

    [JsonPropertyName("percent")]
    public int Percent { get; set; }

    [JsonPropertyName("contract")]
    public LongformEvidenceBudget Contract { get; set; } = new();

    [JsonPropertyName("actual")]
    public LongformEvidenceBudget Actual { get; set; } = new();

    [JsonPropertyName("warnings")]
    public List<LongformAuditWarning> Warnings { get; set; } = [];
}

/// <summary>Totals of <c>longform.audit</c>.</summary>
public sealed class LongformAuditSummary
{
    [JsonPropertyName("chapters")]
    public int Chapters { get; set; }

    [JsonPropertyName("done")]
    public int Done { get; set; }

    [JsonPropertyName("planned")]
    public int Planned { get; set; }

    [JsonPropertyName("drafting")]
    public int Drafting { get; set; }

    [JsonPropertyName("words")]
    public int Words { get; set; }

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }

    [JsonPropertyName("percent")]
    public int Percent { get; set; }
}

/// <summary>Result of <c>longform.audit</c>.</summary>
public sealed class LongformAuditResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("built")]
    public bool Built { get; set; }

    [JsonPropertyName("chapters")]
    public List<LongformAuditChapter> Chapters { get; set; } = [];

    [JsonPropertyName("warnings")]
    public List<string> Warnings { get; set; } = [];

    [JsonPropertyName("completeBlocked")]
    public bool CompleteBlocked { get; set; }

    [JsonPropertyName("summary")]
    public LongformAuditSummary Summary { get; set; } = new();
}

// ---------------------------------------------------------------------------------------------
// Bilingual paragraph pairs (bilingual.*)
// ---------------------------------------------------------------------------------------------

/// <summary>One stored bilingual paragraph pair.</summary>
public sealed class BilingualPair
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    [JsonPropertyName("sectionTitle")]
    public string SectionTitle { get; set; } = string.Empty;

    [JsonPropertyName("blockIndex")]
    public int BlockIndex { get; set; }

    [JsonPropertyName("lang")]
    public string Lang { get; set; } = string.Empty;

    [JsonPropertyName("text")]
    public string Text { get; set; } = string.Empty;

    [JsonPropertyName("textHash")]
    public string TextHash { get; set; } = string.Empty;

    [JsonPropertyName("sourceText")]
    public string SourceText { get; set; } = string.Empty;

    [JsonPropertyName("sourceHash")]
    public string SourceHash { get; set; } = string.Empty;

    [JsonPropertyName("currentSourceHash")]
    public string CurrentSourceHash { get; set; } = string.Empty;

    [JsonPropertyName("sourceChanged")]
    public bool SourceChanged { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>bilingual.save</c>.</summary>
public sealed class BilingualSaveResult
{
    [JsonPropertyName("pair")]
    public BilingualPair Pair { get; set; } = new();
}

/// <summary>Summary counts of <c>bilingual.list</c>.</summary>
public sealed class BilingualListSummary
{
    [JsonPropertyName("pairs")]
    public int Pairs { get; set; }

    [JsonPropertyName("sourceChanged")]
    public int SourceChanged { get; set; }
}

/// <summary>Result of <c>bilingual.list</c>.</summary>
public sealed class BilingualListResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("pairs")]
    public List<BilingualPair> Pairs { get; set; } = [];

    [JsonPropertyName("summary")]
    public BilingualListSummary Summary { get; set; } = new();
}

/// <summary>One alignment/consistency issue reported by <c>bilingual.compare</c>.</summary>
public sealed class BilingualIssue
{
    /// <summary>missing_translation / source_changed / number / citation / url / term / negation / possibility / reporting / limitation / other.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;

    [JsonPropertyName("source")]
    public string? Source { get; set; }

    [JsonPropertyName("target")]
    public string? Target { get; set; }
}

/// <summary>One source paragraph compared against its translation.</summary>
public sealed class BilingualComparison
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    [JsonPropertyName("sectionTitle")]
    public string SectionTitle { get; set; } = string.Empty;

    [JsonPropertyName("blockIndex")]
    public int BlockIndex { get; set; }

    [JsonPropertyName("lang")]
    public string Lang { get; set; } = string.Empty;

    [JsonPropertyName("sourceLang")]
    public string SourceLang { get; set; } = string.Empty;

    [JsonPropertyName("sourceText")]
    public string SourceText { get; set; } = string.Empty;

    [JsonPropertyName("translatedText")]
    public string TranslatedText { get; set; } = string.Empty;

    [JsonPropertyName("sourceHash")]
    public string SourceHash { get; set; } = string.Empty;

    [JsonPropertyName("currentSourceHash")]
    public string CurrentSourceHash { get; set; } = string.Empty;

    [JsonPropertyName("sourceChanged")]
    public bool SourceChanged { get; set; }

    /// <summary><c>missing</c> / <c>aligned</c> / <c>needs_review</c>.</summary>
    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("issues")]
    public List<BilingualIssue> Issues { get; set; } = [];
}

/// <summary>Summary counts of <c>bilingual.compare</c>.</summary>
public sealed class BilingualCompareSummary
{
    [JsonPropertyName("paragraphs")]
    public int Paragraphs { get; set; }

    [JsonPropertyName("translated")]
    public int Translated { get; set; }

    [JsonPropertyName("missing")]
    public int Missing { get; set; }

    [JsonPropertyName("aligned")]
    public int Aligned { get; set; }

    [JsonPropertyName("needsReview")]
    public int NeedsReview { get; set; }
}

/// <summary>Result of <c>bilingual.compare</c>.</summary>
public sealed class BilingualCompareResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("pairs")]
    public List<BilingualComparison> Pairs { get; set; } = [];

    [JsonPropertyName("summary")]
    public BilingualCompareSummary Summary { get; set; } = new();
}

// ---------------------------------------------------------------------------------------------
// External reference clue check (reference.check)
// ---------------------------------------------------------------------------------------------

/// <summary>One bibliographic candidate returned by <c>reference.check</c>.</summary>
public sealed class ReferenceCandidate
{
    [JsonPropertyName("index")]
    public int Index { get; set; }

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

    [JsonPropertyName("url")]
    public string? Url { get; set; }

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    /// <summary><c>doi_match</c> / <c>title_match</c> / <c>unconfirmed</c>.</summary>
    [JsonPropertyName("match")]
    public string Match { get; set; } = string.Empty;
}

/// <summary>Result of <c>reference.check</c>.</summary>
public sealed class ReferenceCheckResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("query")]
    public string Query { get; set; } = string.Empty;

    [JsonPropertyName("doi")]
    public string Doi { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("candidates")]
    public List<ReferenceCandidate> Candidates { get; set; } = [];

    [JsonPropertyName("reports")]
    public List<LiteratureSourceReport> Reports { get; set; } = [];

    [JsonPropertyName("savedReportId")]
    public string? SavedReportId { get; set; }

    /// <summary>Core-provided boundary statement; empty on older/unknown shapes.</summary>
    [JsonPropertyName("boundary")]
    public string Boundary { get; set; } = string.Empty;
}
