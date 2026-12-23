using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.WinUI.Models;

// Wire DTOs for the 0.22 workspace/evidence RPCs. Names mirror protocol/native-core-v1.md;
// keeping them in one file makes drift obvious during protocol reviews.

public sealed class DeskSection
{
    [JsonPropertyName("key")] public string Key { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("content")] public string Content { get; set; } = string.Empty;
    [JsonPropertyName("wordCount")] public long WordCount { get; set; }
}

public sealed class DeskSectionInput
{
    [JsonPropertyName("key")] public string Key { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("content")] public string Content { get; set; } = string.Empty;
}

public sealed class DeskDocument
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("sections")] public List<DeskSection> Sections { get; set; } = [];
    [JsonPropertyName("latexSource")] public string LatexSource { get; set; } = string.Empty;
    [JsonPropertyName("templateId")] public string? TemplateId { get; set; }
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("headRevisionId")] public string? HeadRevisionId { get; set; }
    [JsonPropertyName("mode")] public string Mode { get; set; } = "structured";
}

public sealed class DeskRevision
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("parentId")] public string? ParentId { get; set; }
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("contentHash")] public string ContentHash { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
}

public sealed class DeskHistoryResult
{
    [JsonPropertyName("revisions")] public List<DeskRevision> Revisions { get; set; } = [];
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("headRevisionId")] public string? HeadRevisionId { get; set; }
}

public sealed class DeskScores
{
    [JsonPropertyName("lexical")] public double Lexical { get; set; }
    [JsonPropertyName("vector")] public double Vector { get; set; }
    [JsonPropertyName("fused")] public double Fused { get; set; }
}

public sealed class DeskSearchHit
{
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("sourceId")] public string SourceId { get; set; } = string.Empty;
    [JsonPropertyName("ordinal")] public long Ordinal { get; set; }
    [JsonPropertyName("locator")] public JsonElement Locator { get; set; }
    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;
    [JsonPropertyName("textHash")] public string TextHash { get; set; } = string.Empty;
    [JsonPropertyName("matchedBy")] public List<string> MatchedBy { get; set; } = [];
    [JsonPropertyName("scores")] public DeskScores Scores { get; set; } = new();
}

public sealed class DeskSearchResult
{
    [JsonPropertyName("hits")] public List<DeskSearchHit> Hits { get; set; } = [];
    [JsonPropertyName("totalPassages")] public int TotalPassages { get; set; }
    [JsonPropertyName("lexicalCandidates")] public int LexicalCandidates { get; set; }
    [JsonPropertyName("vectorCandidates")] public int VectorCandidates { get; set; }
    [JsonPropertyName("fusion")] public string Fusion { get; set; } = string.Empty;
}

public sealed class DeskEvidenceCard
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("quote")] public string Quote { get; set; } = string.Empty;
    [JsonPropertyName("quoteHash")] public string QuoteHash { get; set; } = string.Empty;
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
    [JsonPropertyName("tags")] public List<string> Tags { get; set; } = [];
    [JsonPropertyName("status")] public string Status { get; set; } = "active";
    [JsonPropertyName("sourceType")] public string? SourceType { get; set; }
    [JsonPropertyName("sourceId")] public string? SourceId { get; set; }
    [JsonPropertyName("locator")] public JsonElement? Locator { get; set; }
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
    // Core 0.25.0 additive fields; older cores omit them and the defaults apply.
    [JsonPropertyName("paperTitle")] public string PaperTitle { get; set; } = string.Empty;
    [JsonPropertyName("paperAuthors")] public List<string> PaperAuthors { get; set; } = [];
    [JsonPropertyName("paperYear")] public int? PaperYear { get; set; }
    [JsonPropertyName("citationKey")] public string CitationKey { get; set; } = string.Empty;
    [JsonPropertyName("page")] public int? Page { get; set; }
    [JsonPropertyName("linkedNoteIds")] public List<string> LinkedNoteIds { get; set; } = [];
}

public sealed class DeskEvidenceList
{
    [JsonPropertyName("cards")] public List<DeskEvidenceCard> Cards { get; set; } = [];
}

public sealed class DeskClaimLink
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("blockIndex")] public long BlockIndex { get; set; }
    [JsonPropertyName("claimText")] public string ClaimText { get; set; } = string.Empty;
    [JsonPropertyName("claimHash")] public string ClaimHash { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("evidenceCardId")] public string? EvidenceCardId { get; set; }
    [JsonPropertyName("relation")] public string Relation { get; set; } = "mention";
    [JsonPropertyName("score")] public double Score { get; set; }
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = "proposed";
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class DeskClaimList
{
    [JsonPropertyName("claims")] public List<DeskClaimLink> Claims { get; set; } = [];
}

public sealed class DeskModelProfile
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("transport")] public string Transport { get; set; } = string.Empty;
    [JsonPropertyName("baseUrl")] public string BaseUrl { get; set; } = string.Empty;
    [JsonPropertyName("model")] public string Model { get; set; } = string.Empty;
    [JsonPropertyName("enabled")] public bool Enabled { get; set; } = true;
    [JsonPropertyName("dimensions")] public uint? Dimensions { get; set; }
    [JsonPropertyName("cliAgent")] public string? CliAgent { get; set; }
}

public sealed class DeskProfilesResult
{
    [JsonPropertyName("profiles")] public List<DeskModelProfile> Profiles { get; set; } = [];
}

public sealed class DeskProfileSaveResult
{
    [JsonPropertyName("profile")] public DeskModelProfile Profile { get; set; } = new();
}

public sealed class DeskPendingVectorItem
{
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;
    [JsonPropertyName("textHash")] public string TextHash { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
}

public sealed class DeskPendingVectors
{
    [JsonPropertyName("pending")] public List<DeskPendingVectorItem> Pending { get; set; } = [];
}

public sealed class DeskTaskMessage
{
    [JsonPropertyName("role")] public string Role { get; set; } = "user";
    [JsonPropertyName("content")] public string Content { get; set; } = string.Empty;
}

public sealed class DeskTaskEgress
{
    [JsonPropertyName("totalChars")] public int TotalChars { get; set; }
    [JsonPropertyName("evidenceCount")] public int EvidenceCount { get; set; }
    [JsonPropertyName("evidenceChars")] public int EvidenceChars { get; set; }
    [JsonPropertyName("hasFulltext")] public bool HasFulltext { get; set; }
    [JsonPropertyName("passageIds")] public List<string> PassageIds { get; set; } = [];
    // Core 0.25.0 additive egress fields for copilot.explain kinds and reference notes.
    [JsonPropertyName("kind")] public string? Kind { get; set; }
    [JsonPropertyName("referenceNoteChars")] public int? ReferenceNoteChars { get; set; }
}

public sealed class DeskPreparedTask
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("taskId")] public string TaskId { get; set; } = string.Empty;
    [JsonPropertyName("version")] public string Version { get; set; } = string.Empty;
    [JsonPropertyName("temperature")] public double Temperature { get; set; } = 0.2;
    [JsonPropertyName("maxTokens")] public int MaxTokens { get; set; } = 1600;
    [JsonPropertyName("output")] public string Output { get; set; } = "text";
    [JsonPropertyName("messages")] public List<DeskTaskMessage> Messages { get; set; } = [];
    [JsonPropertyName("egress")] public DeskTaskEgress Egress { get; set; } = new();
}

public sealed class DeskVerifyViolation
{
    [JsonPropertyName("code")] public string Code { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
}

public sealed class DeskVerifyResult
{
    [JsonPropertyName("ok")] public bool Ok { get; set; }
    [JsonPropertyName("citations")] public List<int> Citations { get; set; } = [];
    [JsonPropertyName("invalidCitations")] public List<string> InvalidCitations { get; set; } = [];
    [JsonPropertyName("violations")] public List<DeskVerifyViolation> Violations { get; set; } = [];
    // Core 0.23.0: Chinese repair hints for literature.expand / literature.rank; absent on older cores.
    [JsonPropertyName("suggestions")] public List<string> Suggestions { get; set; } = [];
}

public sealed class DeskBudgetInfo
{
    [JsonPropertyName("dailyTokenLimit")] public long DailyTokenLimit { get; set; }
    [JsonPropertyName("usedInWindow")] public long UsedInWindow { get; set; }
    [JsonPropertyName("remaining")] public long? Remaining { get; set; }
    [JsonPropertyName("exceeded")] public bool Exceeded { get; set; }
}

public sealed class DeskUsageSummary
{
    [JsonPropertyName("calls")] public long Calls { get; set; }
    [JsonPropertyName("totalTokens")] public long TotalTokens { get; set; }
    [JsonPropertyName("budget")] public DeskBudgetInfo Budget { get; set; } = new();
}

public sealed class DeskBudgetResult
{
    [JsonPropertyName("budget")] public DeskBudgetInfo Budget { get; set; } = new();
}

public sealed class DeskEditorSuggestion
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("blockIndex")] public long BlockIndex { get; set; }
    [JsonPropertyName("originalText")] public string OriginalText { get; set; } = string.Empty;
    [JsonPropertyName("proposedText")] public string ProposedText { get; set; } = string.Empty;
    [JsonPropertyName("rationale")] public string Rationale { get; set; } = string.Empty;
    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
}

public sealed class DeskSuggestionList
{
    [JsonPropertyName("suggestions")] public List<DeskEditorSuggestion> Suggestions { get; set; } = [];
}

public sealed class DeskSuggestionProposal
{
    [JsonPropertyName("proposedText")] public string ProposedText { get; set; } = string.Empty;
    [JsonPropertyName("rationale")] public string Rationale { get; set; } = string.Empty;
    [JsonPropertyName("claimText")] public string ClaimText { get; set; } = string.Empty;
    [JsonPropertyName("relation")] public string Relation { get; set; } = string.Empty;
    [JsonPropertyName("evidencePassageId")] public string EvidencePassageId { get; set; } = string.Empty;
    [JsonPropertyName("score")] public double Score { get; set; }
}
