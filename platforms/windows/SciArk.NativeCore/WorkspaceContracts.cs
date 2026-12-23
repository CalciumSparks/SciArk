using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// Workspace v2 / evidence ledger / model-profile wire contracts. Property names are mapped
// explicitly to the core's camelCase JSON; nullable optional fields are omitted when null by
// NativeCoreClient.JsonOptions and by the JsonIgnore attributes on output-only DTOs.
// ---------------------------------------------------------------------------------------------

/// <summary>
/// Partial project metadata update for <c>projects.update</c>. Every field is optional; only
/// non-null fields are sent so the core keeps the stored values for omitted fields. Empty strings
/// are intentional values (for example clearing <see cref="Question"/>).
/// </summary>
public sealed class ProjectUpdate
{
    [JsonPropertyName("title")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Title { get; set; }

    [JsonPropertyName("field")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Field { get; set; }

    [JsonPropertyName("question")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Question { get; set; }

    [JsonPropertyName("summary")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Summary { get; set; }

    /// <summary>empirical | review | theoretical | secondary | case</summary>
    [JsonPropertyName("researchType")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? ResearchType { get; set; }

    /// <summary>question | literature | design | data | writing | done</summary>
    [JsonPropertyName("stage")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Stage { get; set; }

    /// <summary>
    /// Absolute project folder (core 0.24.0). An empty string clears the recorded folder back to
    /// the core's default <c>&lt;dataDir&gt;/projects/&lt;id&gt;</c>; null/omitted leaves it unchanged.
    /// Existing exported files are never moved by the core.
    /// </summary>
    [JsonPropertyName("workspaceDir")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? WorkspaceDir { get; set; }

    /// <summary>Builds <c>params</c> for <c>projects.update</c> with the required <c>id</c>.</summary>
    public Dictionary<string, object?> ToWire(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var wire = new Dictionary<string, object?> { ["id"] = projectId };
        if (Title is not null) wire["title"] = Title;
        if (Field is not null) wire["field"] = Field;
        if (Question is not null) wire["question"] = Question;
        if (Summary is not null) wire["summary"] = Summary;
        if (ResearchType is not null) wire["researchType"] = ResearchType;
        if (Stage is not null) wire["stage"] = Stage;
        if (WorkspaceDir is not null) wire["workspaceDir"] = WorkspaceDir;
        return wire;
    }
}

/// <summary>
/// A draft plus optimistic concurrency metadata, returned by <c>document.get</c>,
/// <c>document.apply</c>, <c>document.patchSection</c> and <c>document.restore</c>. The core
/// flattens the draft fields at the root of the envelope, mirrored here explicitly.
/// </summary>
public sealed class WorkspaceDocument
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
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? TemplateId { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    /// <summary>Monotonic optimistic-concurrency revision; 0 means no revision has been written yet.</summary>
    [JsonPropertyName("revision")]
    public long Revision { get; set; }

    /// <summary>Id of the current head revision, or null before the first revision.</summary>
    [JsonPropertyName("headRevisionId")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? HeadRevisionId { get; set; }

    /// <summary>structured | raw-latex</summary>
    [JsonPropertyName("mode")]
    public string Mode { get; set; } = "structured";
}

/// <summary>One section sent to <c>document.apply</c>; <c>wordCount</c> is optional and recomputed by the core.</summary>
public sealed class DocumentSectionInput
{
    [JsonPropertyName("key")]
    public string Key { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("content")]
    public string Content { get; set; } = string.Empty;

    [JsonPropertyName("wordCount")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public int? WordCount { get; set; }
}

/// <summary>
/// Parameters for <c>document.apply</c>. A null <see cref="DraftId"/> with
/// <see cref="BaseRevision"/> 0 creates a new draft. A non-null <see cref="Sections"/> replaces
/// all sections (an empty list clears them); null omits the field. <see cref="BaseRevision"/> is
/// always sent.
/// </summary>
public sealed class DocumentApplyRequest
{
    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? DraftId { get; set; }

    [JsonPropertyName("title")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Title { get; set; }

    [JsonPropertyName("sections")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public List<DocumentSectionInput>? Sections { get; set; }

    [JsonPropertyName("latexSource")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? LatexSource { get; set; }

    [JsonPropertyName("templateId")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? TemplateId { get; set; }

    [JsonPropertyName("baseRevision")]
    public long BaseRevision { get; set; }

    /// <summary>edit | manual | accept | restore | import | auto</summary>
    [JsonPropertyName("kind")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Kind { get; set; }

    [JsonPropertyName("label")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Label { get; set; }

    /// <summary>Builds <c>params</c> for <c>document.apply</c>, omitting unset optional fields.</summary>
    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId,
            ["baseRevision"] = BaseRevision,
        };
        if (!string.IsNullOrWhiteSpace(DraftId)) wire["draftId"] = DraftId.Trim();
        if (Title is not null) wire["title"] = Title;
        if (Sections is not null) wire["sections"] = Sections;
        if (LatexSource is not null) wire["latexSource"] = LatexSource;
        if (TemplateId is not null) wire["templateId"] = TemplateId;
        if (Kind is not null) wire["kind"] = Kind;
        if (Label is not null) wire["label"] = Label;
        return wire;
    }
}

/// <summary>Newest-first revision timeline for <c>document.history</c>.</summary>
public sealed class DocumentHistory
{
    [JsonPropertyName("revisions")]
    public List<RevisionSummary> Revisions { get; set; } = [];

    /// <summary>Current revision of the requested draft; 0 when no draft was selected.</summary>
    [JsonPropertyName("revision")]
    public long Revision { get; set; }

    [JsonPropertyName("headRevisionId")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? HeadRevisionId { get; set; }
}

/// <summary>One row of <c>document.history</c> (metadata only; snapshots stay in the core).</summary>
public sealed class RevisionSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("draftId")]
    public string DraftId { get; set; } = string.Empty;

    [JsonPropertyName("revision")]
    public long Revision { get; set; }

    [JsonPropertyName("parentId")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? ParentId { get; set; }

    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("contentHash")]
    public string ContentHash { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>index.sync</c>.</summary>
public sealed class IndexSyncResult
{
    [JsonPropertyName("sources")] public int Sources { get; set; }
    [JsonPropertyName("passages")] public int Passages { get; set; }
    [JsonPropertyName("created")] public int Created { get; set; }
    [JsonPropertyName("updated")] public int Updated { get; set; }
    [JsonPropertyName("deleted")] public int Deleted { get; set; }
}

public sealed class IndexModelStatus
{
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("dim")] public int Dim { get; set; }
    [JsonPropertyName("count")] public int Count { get; set; }
}

/// <summary>Passage/vector counts reported by <c>index.status</c>.</summary>
public sealed class IndexStatus
{
    [JsonPropertyName("passages")] public int Passages { get; set; }
    [JsonPropertyName("vectors")] public int Vectors { get; set; }
    [JsonPropertyName("models")] public List<IndexModelStatus> Models { get; set; } = [];
}

public sealed class SearchScores
{
    [JsonPropertyName("lexical")] public double Lexical { get; set; }
    [JsonPropertyName("vector")] public double Vector { get; set; }
    [JsonPropertyName("fused")] public double Fused { get; set; }
}

public sealed class SearchHit
{
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("sourceId")] public string SourceId { get; set; } = string.Empty;
    [JsonPropertyName("ordinal")] public int Ordinal { get; set; }

    /// <summary>Opaque source locator object (for example section and part).</summary>
    [JsonPropertyName("locator")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public JsonElement? Locator { get; set; }

    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;
    [JsonPropertyName("textHash")] public string TextHash { get; set; } = string.Empty;

    /// <summary>Which retrievers matched, e.g. <c>lexical</c> and/or <c>vector</c>.</summary>
    [JsonPropertyName("matchedBy")] public List<string> MatchedBy { get; set; } = [];
    [JsonPropertyName("scores")] public SearchScores Scores { get; set; } = new();
}

/// <summary>Hybrid RRF search result of <c>search.query</c>.</summary>
public sealed class SearchResult
{
    [JsonPropertyName("hits")] public List<SearchHit> Hits { get; set; } = [];
    [JsonPropertyName("totalPassages")] public int TotalPassages { get; set; }
    [JsonPropertyName("lexicalCandidates")] public int LexicalCandidates { get; set; }
    [JsonPropertyName("vectorCandidates")] public int VectorCandidates { get; set; }
    [JsonPropertyName("fusion")] public string Fusion { get; set; } = "rrf";
}

/// <summary>One passage still waiting for an embedding under one model id (<c>index.pending</c>).</summary>
public sealed class PendingVectorItem
{
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;
    [JsonPropertyName("textHash")] public string TextHash { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("sourceId")] public string SourceId { get; set; } = string.Empty;
    [JsonPropertyName("locator")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Locator { get; set; }
}

public sealed class PendingVectorsResult
{
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("pending")] public List<PendingVectorItem> Pending { get; set; } = [];
}

/// <summary>One vector to store through <c>index.putVectors</c>.</summary>
public sealed class VectorItemInput
{
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("textHash")] public string TextHash { get; set; } = string.Empty;
    [JsonPropertyName("vector")] public float[] Vector { get; set; } = [];
}

public sealed class PutVectorsResult
{
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("written")] public int Written { get; set; }
}

/// <summary>A validated evidence card returned by evidence create/update/revalidate.</summary>
public sealed class EvidenceCard
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("quote")] public string Quote { get; set; } = string.Empty;
    [JsonPropertyName("quoteHash")] public string QuoteHash { get; set; } = string.Empty;
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
    [JsonPropertyName("tags")] public List<string> Tags { get; set; } = [];
    /// <summary>active | stale</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SourceType { get; set; }
    [JsonPropertyName("sourceId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? SourceId { get; set; }
    [JsonPropertyName("locator")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public JsonElement? Locator { get; set; }
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
    // Core 0.25.0 additive fields; older cores omit them and the defaults apply.
    [JsonPropertyName("paperTitle")] public string PaperTitle { get; set; } = string.Empty;
    [JsonPropertyName("paperAuthors")] public List<string> PaperAuthors { get; set; } = [];
    [JsonPropertyName("paperYear")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? PaperYear { get; set; }
    [JsonPropertyName("citationKey")] public string CitationKey { get; set; } = string.Empty;
    [JsonPropertyName("page")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Page { get; set; }
    [JsonPropertyName("linkedNoteIds")] public List<string> LinkedNoteIds { get; set; } = [];
}

public sealed class EvidenceList
{
    [JsonPropertyName("cards")] public List<EvidenceCard> Cards { get; set; } = [];
}

/// <summary>A claim-to-source anchor; status is proposed | accepted | rejected | stale.</summary>
public sealed class ClaimLink
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("blockIndex")] public int BlockIndex { get; set; }
    [JsonPropertyName("claimText")] public string ClaimText { get; set; } = string.Empty;
    [JsonPropertyName("claimHash")] public string ClaimHash { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("evidenceCardId")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? EvidenceCardId { get; set; }
    /// <summary>support | contradict | mention</summary>
    [JsonPropertyName("relation")] public string Relation { get; set; } = string.Empty;
    [JsonPropertyName("score")] public double Score { get; set; }
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class ClaimList
{
    [JsonPropertyName("claims")] public List<ClaimLink> Claims { get; set; } = [];
}

/// <summary>
/// Non-secret model profile stored by <c>models.profiles.*</c>. Keys never belong here; the
/// client-side <see cref="ModelGateway"/> and <see cref="ModelKeyVault"/> own secrets.
/// </summary>
public sealed class ModelProfile
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    /// <summary>chat | embedding | rerank | layout</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    /// <summary>openai | byok | local-cli | local-onnx</summary>
    [JsonPropertyName("transport")] public string Transport { get; set; } = string.Empty;
    [JsonPropertyName("baseUrl")] public string BaseUrl { get; set; } = string.Empty;
    [JsonPropertyName("model")] public string Model { get; set; } = string.Empty;
    [JsonPropertyName("enabled")] public bool Enabled { get; set; } = true;
    [JsonPropertyName("dimensions")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Dimensions { get; set; }
    /// <summary>claude | codex; only set for transport local-cli.</summary>
    [JsonPropertyName("cliAgent")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? CliAgent { get; set; }
}

public sealed class ProfileList
{
    [JsonPropertyName("profiles")] public List<ModelProfile> Profiles { get; set; } = [];
}

/// <summary>Envelope returned by <c>models.profiles.save</c>.</summary>
public sealed class ModelProfileSaveResult
{
    [JsonPropertyName("profile")] public ModelProfile Profile { get; set; } = new();
}
