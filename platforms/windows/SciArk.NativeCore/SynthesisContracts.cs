using System.Text.Json;
using System.Text.Json.Serialization;


namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// Phase 3 (core 0.26.0) synthesis & research-map wire contracts: evidence matrix, claim graph,
// conflict list, deterministic recompute, and research-map generate/save/list/get/delete/diff.
// All types are additive to the v1 contract; older cores answer unknown_method and callers use
// NativeCoreClient.IsOlderCore. Unknown/absent fields keep tolerant defaults so a newer core
// that adds fields (or an older one that omits them) still deserializes.
// ---------------------------------------------------------------------------------------------

/// <summary>Result of <c>synthesis.matrix</c>.</summary>
public sealed class SynthesisMatrixResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("draftTitle")] public string DraftTitle { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("summary")] public SynthesisMatrixSummary Summary { get; set; } = new();
    [JsonPropertyName("rows")] public List<SynthesisClaimRow> Rows { get; set; } = [];
    [JsonPropertyName("conflicts")] public List<SynthesisConflict> Conflicts { get; set; } = [];
    [JsonPropertyName("evidence")] public List<SynthesisMatrixEvidence> Evidence { get; set; } = [];
}

public sealed class SynthesisMatrixSummary
{
    [JsonPropertyName("claims")] public int Claims { get; set; }
    [JsonPropertyName("accepted")] public int Accepted { get; set; }
    [JsonPropertyName("proposed")] public int Proposed { get; set; }
    [JsonPropertyName("rejected")] public int Rejected { get; set; }
    [JsonPropertyName("stale")] public int Stale { get; set; }
    [JsonPropertyName("evidenceCards")] public int EvidenceCards { get; set; }
    [JsonPropertyName("activeEvidence")] public int ActiveEvidence { get; set; }
    [JsonPropertyName("staleEvidence")] public int StaleEvidence { get; set; }
    [JsonPropertyName("papers")] public int Papers { get; set; }
    [JsonPropertyName("conflicts")] public int Conflicts { get; set; }
}

/// <summary>One claim row in the synthesis matrix.</summary>
public sealed class SynthesisClaimRow
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("claimText")] public string ClaimText { get; set; } = string.Empty;
    [JsonPropertyName("claimHash")] public string ClaimHash { get; set; } = string.Empty;
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("sectionTitle")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SectionTitle { get; set; }
    [JsonPropertyName("blockIndex")] public long BlockIndex { get; set; }
    /// <summary>support | contradict | mention</summary>
    [JsonPropertyName("relation")] public string Relation { get; set; } = string.Empty;
    [JsonPropertyName("confidence")] public double Confidence { get; set; }
    /// <summary>proposed | accepted | rejected | stale</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("anchorInRange")] public bool AnchorInRange { get; set; }
    [JsonPropertyName("evidenceCardId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? EvidenceCardId { get; set; }
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("evidence")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public SynthesisMatrixEvidence? Evidence { get; set; }
    /// <summary>ok | evidence_missing | anchor_out_of_range | claim_stale</summary>
    [JsonPropertyName("sourceStatus")] public string SourceStatus { get; set; } = string.Empty;
}

public sealed class SynthesisMatrixEvidence
{
    [JsonPropertyName("cardId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? CardId { get; set; }
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("passageText")] public string PassageText { get; set; } = string.Empty;
    [JsonPropertyName("passageHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? PassageHash { get; set; }
    [JsonPropertyName("quote")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? Quote { get; set; }
    [JsonPropertyName("quoteHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? QuoteHash { get; set; }
    [JsonPropertyName("evidenceStatus")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? EvidenceStatus { get; set; }
    [JsonPropertyName("sourceType")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SourceType { get; set; }
    [JsonPropertyName("sourceId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SourceId { get; set; }
    [JsonPropertyName("locator")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Locator { get; set; }
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("paperTitle")] public string PaperTitle { get; set; } = string.Empty;
    [JsonPropertyName("paperAuthors")] public List<string> PaperAuthors { get; set; } = [];
    [JsonPropertyName("paperYear")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? PaperYear { get; set; }
    [JsonPropertyName("citationKey")] public string CitationKey { get; set; } = string.Empty;
    [JsonPropertyName("page")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Page { get; set; }
    [JsonPropertyName("linkedNoteIds")] public List<string> LinkedNoteIds { get; set; } = [];
}

/// <summary>A support/contradiction conflict surfaced by the matrix or map.</summary>
public sealed class SynthesisConflict
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("claimText")] public string ClaimText { get; set; } = string.Empty;
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("blockIndex")] public long BlockIndex { get; set; }
    [JsonPropertyName("summary")] public string Summary { get; set; } = string.Empty;
    [JsonPropertyName("alternative")] public string Alternative { get; set; } = string.Empty;
    [JsonPropertyName("question")] public string Question { get; set; } = string.Empty;
    [JsonPropertyName("supports")] public List<SynthesisConflictSource> Supports { get; set; } = [];
    [JsonPropertyName("contradicts")] public List<SynthesisConflictSource> Contradicts { get; set; } = [];
    [JsonPropertyName("needsMaterial")] public List<string> NeedsMaterial { get; set; } = [];
}

public sealed class SynthesisConflictSource
{
    [JsonPropertyName("claimId")] public string ClaimId { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("evidenceCardId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? EvidenceCardId { get; set; }
    [JsonPropertyName("relation")] public string Relation { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("paperTitle")] public string PaperTitle { get; set; } = string.Empty;
    [JsonPropertyName("quote")] public string Quote { get; set; } = string.Empty;
}

/// <summary>Result of <c>synthesis.graph</c>.</summary>
public sealed class SynthesisGraphResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("nodes")] public List<SynthesisGraphNode> Nodes { get; set; } = [];
    [JsonPropertyName("edges")] public List<SynthesisGraphEdge> Edges { get; set; } = [];
    [JsonPropertyName("summary")] public SynthesisGraphSummary Summary { get; set; } = new();
}

public sealed class SynthesisGraphNode
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("type")] public string Type { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? PaperId { get; set; }
    [JsonPropertyName("sectionKey")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SectionKey { get; set; }
    [JsonPropertyName("blockIndex")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public long? BlockIndex { get; set; }
    [JsonPropertyName("status")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? Status { get; set; }
    [JsonPropertyName("meta")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Meta { get; set; }
}

public sealed class SynthesisGraphEdge
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("from")] public string From { get; set; } = string.Empty;
    [JsonPropertyName("to")] public string To { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
}

public sealed class SynthesisGraphSummary
{
    [JsonPropertyName("nodes")] public int Nodes { get; set; }
    [JsonPropertyName("edges")] public int Edges { get; set; }
    [JsonPropertyName("claims")] public int Claims { get; set; }
    [JsonPropertyName("evidence")] public int Evidence { get; set; }
    [JsonPropertyName("papers")] public int Papers { get; set; }
    [JsonPropertyName("conflicts")] public int Conflicts { get; set; }
}

/// <summary>Result of <c>synthesis.conflicts</c>.</summary>
public sealed class SynthesisConflictsResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("conflicts")] public List<SynthesisConflict> Conflicts { get; set; } = [];
    [JsonPropertyName("summary")] public SynthesisConflictsSummary Summary { get; set; } = new();
}

public sealed class SynthesisConflictsSummary
{
    [JsonPropertyName("conflicts")] public int Conflicts { get; set; }
}

/// <summary>Result of <c>synthesis.recompute</c> (deterministic number/citation check).</summary>
public sealed class SynthesisRecomputeResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("items")] public List<SynthesisRecomputeItem> Items { get; set; } = [];
    [JsonPropertyName("summary")] public SynthesisRecomputeSummary Summary { get; set; } = new();
    [JsonPropertyName("filters")] public SynthesisRecomputeFilters Filters { get; set; } = new();
}

public sealed class SynthesisRecomputeSummary
{
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("match")] public int Match { get; set; }
    [JsonPropertyName("mismatch")] public int Mismatch { get; set; }
    [JsonPropertyName("cannotVerify")] public int CannotVerify { get; set; }
}

public sealed class SynthesisRecomputeFilters
{
    [JsonPropertyName("sectionKey")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SectionKey { get; set; }
    [JsonPropertyName("blockIndex")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public long? BlockIndex { get; set; }
}

public sealed class SynthesisRecomputeItem
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    /// <summary>arithmetic | percentage | sample_size | number | citation_p | citation_key</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    /// <summary>match | mismatch | cannot_verify</summary>
    [JsonPropertyName("verdict")] public string Verdict { get; set; } = string.Empty;
    [JsonPropertyName("claim")] public string Claim { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
    [JsonPropertyName("inputs")] public List<string> Inputs { get; set; } = [];
    [JsonPropertyName("source")] public SynthesisRecomputeSource Source { get; set; } = new();
    [JsonPropertyName("anchor")] public SynthesisRecomputeAnchor Anchor { get; set; } = new();
}

public sealed class SynthesisRecomputeSource
{
    [JsonPropertyName("passageId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? PassageId { get; set; }
    [JsonPropertyName("evidenceCardId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? EvidenceCardId { get; set; }
    [JsonPropertyName("paperTitle")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? PaperTitle { get; set; }
}

public sealed class SynthesisRecomputeAnchor
{
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("sectionTitle")] public string SectionTitle { get; set; } = string.Empty;
    [JsonPropertyName("paragraphIndex")] public int ParagraphIndex { get; set; }
    [JsonPropertyName("snippet")] public string Snippet { get; set; } = string.Empty;
}

/// <summary>Result of <c>researchmap.generate</c>.</summary>
public sealed class ResearchMapResult
{
    [JsonPropertyName("map")] public ResearchMap Map { get; set; } = new();
}

public sealed class ResearchMap
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("topics")] public List<ResearchMapTopic> Topics { get; set; } = [];
    [JsonPropertyName("methods")] public List<ResearchMapCount> Methods { get; set; } = [];
    [JsonPropertyName("populations")] public List<ResearchMapCount> Populations { get; set; } = [];
    [JsonPropertyName("controversies")] public List<SynthesisConflict> Controversies { get; set; } = [];
    [JsonPropertyName("gaps")] public List<ResearchMapGap> Gaps { get; set; } = [];
    [JsonPropertyName("evidenceGaps")] public List<ResearchMapGap> EvidenceGaps { get; set; } = [];
    [JsonPropertyName("counts")] public ResearchMapCounts Counts { get; set; } = new();
}

public sealed class ResearchMapTopic
{
    [JsonPropertyName("topic")] public string Topic { get; set; } = string.Empty;
    [JsonPropertyName("paperCount")] public int PaperCount { get; set; }
    [JsonPropertyName("analyzed")] public int Analyzed { get; set; }
    [JsonPropertyName("missingAnalysis")] public int MissingAnalysis { get; set; }
    [JsonPropertyName("stances")] public ResearchMapStances Stances { get; set; } = new();
    [JsonPropertyName("designs")] public List<string> Designs { get; set; } = [];
    [JsonPropertyName("methods")] public List<string> Methods { get; set; } = [];
    [JsonPropertyName("populations")] public List<string> Populations { get; set; } = [];
    [JsonPropertyName("evidenceCount")] public int EvidenceCount { get; set; }
    [JsonPropertyName("activeEvidence")] public int ActiveEvidence { get; set; }
    [JsonPropertyName("claimCount")] public int ClaimCount { get; set; }
    [JsonPropertyName("papers")] public List<ResearchMapTopicPaper> Papers { get; set; } = [];
}

public sealed class ResearchMapStances
{
    [JsonPropertyName("supports")] public int Supports { get; set; }
    [JsonPropertyName("mixed")] public int Mixed { get; set; }
    [JsonPropertyName("refutes")] public int Refutes { get; set; }
    [JsonPropertyName("unclear")] public int Unclear { get; set; }
}

public sealed class ResearchMapTopicPaper
{
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("year")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Year { get; set; }
    [JsonPropertyName("stance")] public string Stance { get; set; } = string.Empty;
    [JsonPropertyName("design")] public string Design { get; set; } = string.Empty;
}

public sealed class ResearchMapCount
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("count")] public int Count { get; set; }
    [JsonPropertyName("paperIds")] public List<string> PaperIds { get; set; } = [];
}

public sealed class ResearchMapGap
{
    [JsonPropertyName("topic")] public string Topic { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
}

public sealed class ResearchMapCounts
{
    [JsonPropertyName("papers")] public int Papers { get; set; }
    [JsonPropertyName("analyzed")] public int Analyzed { get; set; }
    [JsonPropertyName("missingAnalysis")] public int MissingAnalysis { get; set; }
    [JsonPropertyName("evidence")] public int Evidence { get; set; }
    [JsonPropertyName("activeEvidence")] public int ActiveEvidence { get; set; }
    [JsonPropertyName("staleEvidence")] public int StaleEvidence { get; set; }
    [JsonPropertyName("claims")] public int Claims { get; set; }
    [JsonPropertyName("acceptedClaims")] public int AcceptedClaims { get; set; }
    [JsonPropertyName("pendingClaims")] public int PendingClaims { get; set; }
    [JsonPropertyName("materials")] public int Materials { get; set; }
    [JsonPropertyName("notes")] public int Notes { get; set; }
    [JsonPropertyName("glossaryTerms")] public int GlossaryTerms { get; set; }
}

/// <summary>Snapshot metadata returned by <c>researchmap.save</c> / <c>researchmap.list</c>.</summary>
public class ResearchMapMeta
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("revision")] public long Revision { get; set; }
    [JsonPropertyName("contentHash")] public string ContentHash { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("counts")] public ResearchMapCounts Counts { get; set; } = new();
}

public sealed class ResearchMapSnapshot : ResearchMapMeta
{
    [JsonPropertyName("payload")] public ResearchMap Payload { get; set; } = new();
}

public sealed class ResearchMapSaveResult
{
    [JsonPropertyName("snapshot")] public ResearchMapMeta Snapshot { get; set; } = new();
}

public sealed class ResearchMapListResult
{
    [JsonPropertyName("snapshots")] public List<ResearchMapMeta> Snapshots { get; set; } = [];
}

public sealed class ResearchMapSnapshotResult
{
    [JsonPropertyName("snapshot")] public ResearchMapSnapshot Snapshot { get; set; } = new();
}

/// <summary>Result of <c>researchmap.diff</c>.</summary>
public sealed class ResearchMapDiffResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("from")] public ResearchMapMeta From { get; set; } = new();
    [JsonPropertyName("to")] public ResearchMapMeta To { get; set; } = new();
    [JsonPropertyName("sameContent")] public bool SameContent { get; set; }
    [JsonPropertyName("topicsAdded")] public List<string> TopicsAdded { get; set; } = [];
    [JsonPropertyName("topicsRemoved")] public List<string> TopicsRemoved { get; set; } = [];
    [JsonPropertyName("topicChanges")] public List<ResearchMapTopicChange> TopicChanges { get; set; } = [];
    [JsonPropertyName("methodsAdded")] public List<string> MethodsAdded { get; set; } = [];
    [JsonPropertyName("methodsRemoved")] public List<string> MethodsRemoved { get; set; } = [];
    [JsonPropertyName("gapsAdded")] public List<ResearchMapGap> GapsAdded { get; set; } = [];
    [JsonPropertyName("gapsRemoved")] public List<ResearchMapGap> GapsRemoved { get; set; } = [];
    [JsonPropertyName("controversiesAdded")] public List<SynthesisConflict> ControversiesAdded { get; set; } = [];
    [JsonPropertyName("controversiesRemoved")] public List<SynthesisConflict> ControversiesRemoved { get; set; } = [];
    [JsonPropertyName("counts")] public List<ResearchMapCountDiff> Counts { get; set; } = [];
    /// <summary>May be a human-readable string or a structured object; accepted as raw JSON.</summary>
    [JsonPropertyName("summary")] public JsonElement Summary { get; set; }
}

public sealed class ResearchMapTopicChange
{
    [JsonPropertyName("topic")] public string Topic { get; set; } = string.Empty;
    /// <summary>added | removed | changed</summary>
    [JsonPropertyName("change")] public string Change { get; set; } = string.Empty;
    [JsonPropertyName("fields")] public List<ResearchMapFieldChange> Fields { get; set; } = [];
}

public sealed class ResearchMapFieldChange
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("before")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Before { get; set; }
    [JsonPropertyName("after")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? After { get; set; }
}

public sealed class ResearchMapCountDiff
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("before")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Before { get; set; }
    [JsonPropertyName("after")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? After { get; set; }
}
