using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.WinUI.Models;

// Wire DTOs for the deterministic pre-submission review RPCs (`review.run` / `review.decide`).
// Field names mirror `core/sciark-core/src/review.rs` (`camelCase` serde renaming).

public sealed class ReviewAnchor
{
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("sectionTitle")] public string SectionTitle { get; set; } = string.Empty;
    [JsonPropertyName("paragraphIndex")] public long ParagraphIndex { get; set; }
    [JsonPropertyName("snippet")] public string Snippet { get; set; } = string.Empty;
}

public sealed class ReviewFinding
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("fingerprint")] public string Fingerprint { get; set; } = string.Empty;
    [JsonPropertyName("severity")] public string Severity { get; set; } = string.Empty;
    [JsonPropertyName("category")] public string Category { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("anchor")] public ReviewAnchor Anchor { get; set; } = new();
    [JsonPropertyName("observation")] public string Observation { get; set; } = string.Empty;
    [JsonPropertyName("alternative")] public string Alternative { get; set; } = string.Empty;
    [JsonPropertyName("question")] public string Question { get; set; } = string.Empty;
    [JsonPropertyName("disposition")] public string Disposition { get; set; } = "pending";
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
}

public sealed class ReviewCategoryCounts
{
    [JsonPropertyName("citation")] public int Citation { get; set; }
    [JsonPropertyName("statistics")] public int Statistics { get; set; }
    [JsonPropertyName("logic")] public int Logic { get; set; }
    [JsonPropertyName("language")] public int Language { get; set; }
    [JsonPropertyName("structure")] public int Structure { get; set; }
}

public sealed class ReviewDispositionCounts
{
    [JsonPropertyName("pending")] public int Pending { get; set; }
    [JsonPropertyName("resolved")] public int Resolved { get; set; }
    [JsonPropertyName("needsMaterial")] public int NeedsMaterial { get; set; }
    [JsonPropertyName("falsePositive")] public int FalsePositive { get; set; }
    [JsonPropertyName("cannotVerify")] public int CannotVerify { get; set; }
}

public sealed class ReviewSummary
{
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("high")] public int High { get; set; }
    [JsonPropertyName("clarify")] public int Clarify { get; set; }
    [JsonPropertyName("note")] public int Note { get; set; }
    [JsonPropertyName("byCategory")] public ReviewCategoryCounts ByCategory { get; set; } = new();
    [JsonPropertyName("byDisposition")] public ReviewDispositionCounts ByDisposition { get; set; } = new();
    [JsonPropertyName("reviewed")] public int Reviewed { get; set; }
    [JsonPropertyName("truncated")] public bool Truncated { get; set; }
    [JsonPropertyName("sections")] public int Sections { get; set; }
    [JsonPropertyName("paragraphs")] public int Paragraphs { get; set; }
    [JsonPropertyName("claims")] public int Claims { get; set; }
    [JsonPropertyName("acceptedClaims")] public int AcceptedClaims { get; set; }
    [JsonPropertyName("pendingClaims")] public int PendingClaims { get; set; }
    [JsonPropertyName("evidence")] public int Evidence { get; set; }
    [JsonPropertyName("activeEvidence")] public int ActiveEvidence { get; set; }
    [JsonPropertyName("staleEvidence")] public int StaleEvidence { get; set; }
}

public sealed class ReviewResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("draftTitle")] public string DraftTitle { get; set; } = string.Empty;
    [JsonPropertyName("checkedAt")] public string CheckedAt { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public ReviewSummary Summary { get; set; } = new();
    [JsonPropertyName("findings")] public List<ReviewFinding> Findings { get; set; } = [];
    // Core 0.28.0 additive fields; older cores omit them and the defaults apply.
    [JsonPropertyName("ruleVersion")] public string RuleVersion { get; set; } = string.Empty;
    [JsonPropertyName("inputHash")] public string InputHash { get; set; } = string.Empty;
}

public sealed class ReviewDecisionResult
{
    [JsonPropertyName("fingerprint")] public string Fingerprint { get; set; } = string.Empty;
    [JsonPropertyName("disposition")] public string Disposition { get; set; } = string.Empty;
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}
