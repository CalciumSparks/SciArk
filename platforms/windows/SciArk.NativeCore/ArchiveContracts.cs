using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// Phase 2 (core 0.25.0) archive wire contracts: materials & snapshots, notes, glossary, explain
// history, and the evidence summary/revalidateAll/diff helpers. All types are additive to the
// v1 contract; older cores answer unknown_method and callers use NativeCoreClient.IsOlderCore.
// ---------------------------------------------------------------------------------------------

/// <summary>Result of <c>materials.capabilities</c>.</summary>
public sealed class MaterialCapabilities
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("parserVersion")] public string ParserVersion { get; set; } = string.Empty;
    [JsonPropertyName("formats")] public List<MaterialFormatCapability> Formats { get; set; } = [];
    [JsonPropertyName("ocr")] public MaterialOcrCapability Ocr { get; set; } = new();
    [JsonPropertyName("limits")] public MaterialLimits Limits { get; set; } = new();
    [JsonPropertyName("passageChars")] public int PassageChars { get; set; }
}

public sealed class MaterialFormatCapability
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("input")] public string Input { get; set; } = string.Empty;
    [JsonPropertyName("extractsText")] public bool ExtractsText { get; set; }
}

public sealed class MaterialOcrCapability
{
    [JsonPropertyName("available")] public bool Available { get; set; }
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
}

public sealed class MaterialLimits
{
    [JsonPropertyName("maxBytes")] public long MaxBytes { get; set; }
    [JsonPropertyName("maxTextChars")] public int MaxTextChars { get; set; }
}

/// <summary>One imported material in the project archive (metadata only, without text).</summary>
public sealed class MaterialSummary
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    /// <summary>pdf | docx | md | txt | bibtex | ris</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("fileName")] public string FileName { get; set; } = string.Empty;
    [JsonPropertyName("mime")] public string Mime { get; set; } = string.Empty;
    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;
    [JsonPropertyName("storedPath")] public string StoredPath { get; set; } = string.Empty;
    [JsonPropertyName("sha256")] public string Sha256 { get; set; } = string.Empty;
    [JsonPropertyName("bytes")] public long Bytes { get; set; }
    [JsonPropertyName("parserVersion")] public string ParserVersion { get; set; } = string.Empty;
    /// <summary>parsed | needs_manual | failed</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("errorCode")] public string ErrorCode { get; set; } = string.Empty;
    [JsonPropertyName("errorMessage")] public string ErrorMessage { get; set; } = string.Empty;
    [JsonPropertyName("pageCount")] public int PageCount { get; set; }
    [JsonPropertyName("charCount")] public long CharCount { get; set; }
    [JsonPropertyName("ingestedAt")] public string IngestedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class MaterialListResult
{
    [JsonPropertyName("materials")] public List<MaterialSummary> Materials { get; set; } = [];
}

public sealed class MaterialResult
{
    [JsonPropertyName("material")] public MaterialSummary Material { get; set; } = new();
}

public sealed class MaterialReadResult
{
    [JsonPropertyName("material")] public MaterialSummary Material { get; set; } = new();
    [JsonPropertyName("text")] public string Text { get; set; } = string.Empty;
}

public sealed class MaterialTextPreview
{
    [JsonPropertyName("chars")] public long Chars { get; set; }
    [JsonPropertyName("preview")] public string Preview { get; set; } = string.Empty;
}

/// <summary>Immutable snapshot of a material's parsed passages.</summary>
public sealed class SnapshotMeta
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("materialId")] public string MaterialId { get; set; } = string.Empty;
    [JsonPropertyName("capturedAt")] public string CapturedAt { get; set; } = string.Empty;
    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;
    [JsonPropertyName("sha256")] public string Sha256 { get; set; } = string.Empty;
    [JsonPropertyName("parserVersion")] public string ParserVersion { get; set; } = string.Empty;
    [JsonPropertyName("contentHash")] public string ContentHash { get; set; } = string.Empty;
    [JsonPropertyName("passageCount")] public int PassageCount { get; set; }
}

public sealed class SnapshotListResult
{
    [JsonPropertyName("snapshots")] public List<SnapshotMeta> Snapshots { get; set; } = [];
}

public sealed class SnapshotResult
{
    [JsonPropertyName("snapshot")] public SnapshotMeta Snapshot { get; set; } = new();
}

/// <summary>Parameters for <c>materials.import</c>. Optional fields are omitted from the wire.</summary>
public sealed class MaterialImportRequest
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    /// <summary>pdf | docx | md | txt | bibtex | ris</summary>
    [JsonPropertyName("format")] public string Format { get; set; } = string.Empty;
    [JsonPropertyName("fileName")] public string? FileName { get; set; }
    [JsonPropertyName("sourcePath")] public string? SourcePath { get; set; }
    [JsonPropertyName("text")] public string? Text { get; set; }
    [JsonPropertyName("title")] public string? Title { get; set; }
    [JsonPropertyName("authors")] public List<string>? Authors { get; set; }
    [JsonPropertyName("year")] public int? Year { get; set; }
    [JsonPropertyName("doi")] public string? Doi { get; set; }
    [JsonPropertyName("source")] public string? Source { get; set; }
    [JsonPropertyName("ocr")] public bool? Ocr { get; set; }

    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(Format);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["format"] = Format.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(FileName)) wire["fileName"] = FileName.Trim();
        if (!string.IsNullOrWhiteSpace(SourcePath)) wire["sourcePath"] = SourcePath.Trim();
        if (Text is not null) wire["text"] = Text;
        if (!string.IsNullOrWhiteSpace(Title)) wire["title"] = Title.Trim();
        if (Authors is { Count: > 0 })
        {
            var cleaned = Authors.Where(a => !string.IsNullOrWhiteSpace(a)).Select(a => a.Trim()).ToArray();
            if (cleaned.Length > 0) wire["authors"] = cleaned;
        }
        if (Year is { } year) wire["year"] = year;
        if (!string.IsNullOrWhiteSpace(Doi)) wire["doi"] = Doi.Trim();
        if (!string.IsNullOrWhiteSpace(Source)) wire["source"] = Source.Trim();
        if (Ocr is true) wire["ocr"] = true;
        return wire;
    }
}

/// <summary>Result of <c>materials.import</c>.</summary>
public sealed class MaterialImportResult
{
    [JsonPropertyName("material")] public MaterialSummary Material { get; set; } = new();
    [JsonPropertyName("text")] public MaterialTextPreview Text { get; set; } = new();
    [JsonPropertyName("snapshot")] public SnapshotMeta Snapshot { get; set; } = new();
    [JsonPropertyName("passageCount")] public int PassageCount { get; set; }
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("imported")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Imported { get; set; }
    [JsonPropertyName("duplicates")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Duplicates { get; set; }
    [JsonPropertyName("createdPaper")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public bool? CreatedPaper { get; set; }
}

/// <summary>One added/modified/removed passage in <c>materials.diff</c>.</summary>
public sealed class MaterialDiffItem
{
    [JsonPropertyName("ordinal")] public int Ordinal { get; set; }
    [JsonPropertyName("textHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? TextHash { get; set; }
    [JsonPropertyName("beforeHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? BeforeHash { get; set; }
    [JsonPropertyName("afterHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? AfterHash { get; set; }
    [JsonPropertyName("snippet")] public string Snippet { get; set; } = string.Empty;
}

/// <summary>Passage-level diff between two snapshots of one material.</summary>
public sealed class MaterialDiff
{
    [JsonPropertyName("materialId")] public string MaterialId { get; set; } = string.Empty;
    [JsonPropertyName("from")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public SnapshotMeta? From { get; set; }
    [JsonPropertyName("to")] public SnapshotMeta To { get; set; } = new();
    [JsonPropertyName("added")] public List<MaterialDiffItem> Added { get; set; } = [];
    [JsonPropertyName("modified")] public List<MaterialDiffItem> Modified { get; set; } = [];
    [JsonPropertyName("removed")] public List<MaterialDiffItem> Removed { get; set; } = [];
    [JsonPropertyName("unchanged")] public int Unchanged { get; set; }
    [JsonPropertyName("summary")] public string Summary { get; set; } = string.Empty;
}

// ---------------------------------------------------------------------------------------------
// Notes / screenshots / archives
// ---------------------------------------------------------------------------------------------

public sealed class NoteLink
{
    /// <summary>evidence | material | paper</summary>
    [JsonPropertyName("targetType")] public string TargetType { get; set; } = string.Empty;
    [JsonPropertyName("targetId")] public string TargetId { get; set; } = string.Empty;
}

public sealed class NoteDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    /// <summary>note | screenshot | archive</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = "note";
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("body")] public string Body { get; set; } = string.Empty;
    [JsonPropertyName("folder")] public string Folder { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("evidenceCardId")] public string EvidenceCardId { get; set; } = string.Empty;
    [JsonPropertyName("fileName")] public string FileName { get; set; } = string.Empty;
    [JsonPropertyName("storedPath")] public string StoredPath { get; set; } = string.Empty;
    [JsonPropertyName("sha256")] public string Sha256 { get; set; } = string.Empty;
    [JsonPropertyName("bytes")] public long Bytes { get; set; }
    [JsonPropertyName("mime")] public string Mime { get; set; } = string.Empty;
    [JsonPropertyName("tags")] public List<string> Tags { get; set; } = [];
    [JsonPropertyName("links")] public List<NoteLink> Links { get; set; } = [];
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class NoteResult
{
    [JsonPropertyName("note")] public NoteDto Note { get; set; } = new();
}

public sealed class NoteListResult
{
    [JsonPropertyName("notes")] public List<NoteDto> Notes { get; set; } = [];
}

public sealed class NoteKindCount
{
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("count")] public int Count { get; set; }
}

public sealed class NoteFolderInfo
{
    [JsonPropertyName("folder")] public string Folder { get; set; } = string.Empty;
    [JsonPropertyName("count")] public int Count { get; set; }
    [JsonPropertyName("kinds")] public List<NoteKindCount> Kinds { get; set; } = [];
}

public sealed class NoteFoldersResult
{
    [JsonPropertyName("folders")] public List<NoteFolderInfo> Folders { get; set; } = [];
    [JsonPropertyName("total")] public int Total { get; set; }
}

public sealed class NoteCreateRequest
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string? Kind { get; set; }
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("body")] public string? Body { get; set; }
    [JsonPropertyName("folder")] public string? Folder { get; set; }
    [JsonPropertyName("paperId")] public string? PaperId { get; set; }
    [JsonPropertyName("evidenceCardId")] public string? EvidenceCardId { get; set; }
    [JsonPropertyName("tags")] public List<string>? Tags { get; set; }
    [JsonPropertyName("sourcePath")] public string? SourcePath { get; set; }
    [JsonPropertyName("fileName")] public string? FileName { get; set; }
    [JsonPropertyName("mime")] public string? Mime { get; set; }

    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(Title);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["title"] = Title.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(Kind)) wire["kind"] = Kind.Trim();
        if (Body is not null) wire["body"] = Body;
        if (!string.IsNullOrWhiteSpace(Folder)) wire["folder"] = Folder.Trim();
        if (!string.IsNullOrWhiteSpace(PaperId)) wire["paperId"] = PaperId.Trim();
        if (!string.IsNullOrWhiteSpace(EvidenceCardId)) wire["evidenceCardId"] = EvidenceCardId.Trim();
        if (Tags is { Count: > 0 })
        {
            var cleaned = Tags.Where(t => !string.IsNullOrWhiteSpace(t)).Select(t => t.Trim()).ToArray();
            if (cleaned.Length > 0) wire["tags"] = cleaned;
        }
        if (!string.IsNullOrWhiteSpace(SourcePath)) wire["sourcePath"] = SourcePath.Trim();
        if (!string.IsNullOrWhiteSpace(FileName)) wire["fileName"] = FileName.Trim();
        if (!string.IsNullOrWhiteSpace(Mime)) wire["mime"] = Mime.Trim();
        return wire;
    }
}

public sealed class NoteUpdateRequest
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string? Title { get; set; }
    [JsonPropertyName("body")] public string? Body { get; set; }
    [JsonPropertyName("folder")] public string? Folder { get; set; }
    [JsonPropertyName("tags")] public List<string>? Tags { get; set; }

    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(Id);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["id"] = Id.Trim(),
        };
        if (Title is not null) wire["title"] = Title.Trim();
        if (Body is not null) wire["body"] = Body;
        if (Folder is not null) wire["folder"] = Folder.Trim();
        if (Tags is not null)
        {
            wire["tags"] = Tags.Where(t => !string.IsNullOrWhiteSpace(t)).Select(t => t.Trim()).ToArray();
        }
        return wire;
    }
}

// ---------------------------------------------------------------------------------------------
// Glossary
// ---------------------------------------------------------------------------------------------

public sealed class GlossaryTerm
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("term")] public string Term { get; set; } = string.Empty;
    [JsonPropertyName("definition")] public string Definition { get; set; } = string.Empty;
    [JsonPropertyName("aliases")] public List<string> Aliases { get; set; } = [];
    [JsonPropertyName("sourcePaperId")] public string SourcePaperId { get; set; } = string.Empty;
    [JsonPropertyName("sourcePassageId")] public string SourcePassageId { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class GlossaryTermRequest
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("term")] public string Term { get; set; } = string.Empty;
    [JsonPropertyName("definition")] public string Definition { get; set; } = string.Empty;
    [JsonPropertyName("aliases")] public List<string>? Aliases { get; set; }
    [JsonPropertyName("sourcePaperId")] public string? SourcePaperId { get; set; }
    [JsonPropertyName("sourcePassageId")] public string? SourcePassageId { get; set; }

    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(Term);
        ArgumentException.ThrowIfNullOrWhiteSpace(Definition);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["term"] = Term.Trim(),
            ["definition"] = Definition.Trim(),
        };
        if (Aliases is { Count: > 0 })
        {
            var cleaned = Aliases.Where(a => !string.IsNullOrWhiteSpace(a)).Select(a => a.Trim()).ToArray();
            if (cleaned.Length > 0) wire["aliases"] = cleaned;
        }
        if (!string.IsNullOrWhiteSpace(SourcePaperId)) wire["sourcePaperId"] = SourcePaperId.Trim();
        if (!string.IsNullOrWhiteSpace(SourcePassageId)) wire["sourcePassageId"] = SourcePassageId.Trim();
        return wire;
    }
}

public sealed class GlossaryTermResult
{
    [JsonPropertyName("term")] public GlossaryTerm Term { get; set; } = new();
}

public sealed class GlossaryListResult
{
    [JsonPropertyName("terms")] public List<GlossaryTerm> Terms { get; set; } = [];
}

// ---------------------------------------------------------------------------------------------
// Explain history
// ---------------------------------------------------------------------------------------------

public sealed class ExplainEntry
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("passageId")] public string PassageId { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("sourceId")] public string SourceId { get; set; } = string.Empty;
    [JsonPropertyName("sentence")] public string Sentence { get; set; } = string.Empty;
    /// <summary>sentence | term | formula | figure | table</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = "sentence";
    [JsonPropertyName("context")] public string Context { get; set; } = string.Empty;
    [JsonPropertyName("background")] public string Background { get; set; } = string.Empty;
    [JsonPropertyName("answer")] public string Answer { get; set; } = string.Empty;
    [JsonPropertyName("modelId")] public string ModelId { get; set; } = string.Empty;
    [JsonPropertyName("verified")] public bool Verified { get; set; }
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
}

public sealed class ExplainEntryResult
{
    [JsonPropertyName("entry")] public ExplainEntry Entry { get; set; } = new();
}

public sealed class ExplainHistoryResult
{
    [JsonPropertyName("entries")] public List<ExplainEntry> Entries { get; set; } = [];
}

public sealed class ExplainRecordRequest
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string? PaperId { get; set; }
    [JsonPropertyName("passageId")] public string? PassageId { get; set; }
    [JsonPropertyName("sourceType")] public string? SourceType { get; set; }
    [JsonPropertyName("sourceId")] public string? SourceId { get; set; }
    [JsonPropertyName("sentence")] public string Sentence { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string? Kind { get; set; }
    [JsonPropertyName("context")] public string? Context { get; set; }
    [JsonPropertyName("background")] public string? Background { get; set; }
    [JsonPropertyName("answer")] public string Answer { get; set; } = string.Empty;
    [JsonPropertyName("modelId")] public string? ModelId { get; set; }
    [JsonPropertyName("verified")] public bool? Verified { get; set; }

    public Dictionary<string, object?> ToWire()
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(ProjectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(Sentence);
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["sentence"] = Sentence.Trim(),
            ["answer"] = Answer ?? string.Empty,
        };
        if (!string.IsNullOrWhiteSpace(PaperId)) wire["paperId"] = PaperId.Trim();
        if (!string.IsNullOrWhiteSpace(PassageId)) wire["passageId"] = PassageId.Trim();
        if (!string.IsNullOrWhiteSpace(SourceType)) wire["sourceType"] = SourceType.Trim();
        if (!string.IsNullOrWhiteSpace(SourceId)) wire["sourceId"] = SourceId.Trim();
        if (!string.IsNullOrWhiteSpace(Kind)) wire["kind"] = Kind.Trim();
        if (!string.IsNullOrWhiteSpace(Context)) wire["context"] = Context;
        if (!string.IsNullOrWhiteSpace(Background)) wire["background"] = Background;
        if (!string.IsNullOrWhiteSpace(ModelId)) wire["modelId"] = ModelId.Trim();
        if (Verified is { } verified) wire["verified"] = verified;
        return wire;
    }
}

// ---------------------------------------------------------------------------------------------
// Evidence summary / revalidateAll / diff
// ---------------------------------------------------------------------------------------------

public sealed class EvidenceStatusCount
{
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("count")] public int Count { get; set; }
}

public sealed class EvidenceSourceTypeCount
{
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("count")] public int Count { get; set; }
}

public sealed class EvidencePaperCount
{
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("paperTitle")] public string PaperTitle { get; set; } = string.Empty;
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("active")] public int Active { get; set; }
    [JsonPropertyName("stale")] public int Stale { get; set; }
}

/// <summary>Result of <c>evidence.summary</c>.</summary>
public sealed class EvidenceSummary
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("active")] public int Active { get; set; }
    [JsonPropertyName("stale")] public int Stale { get; set; }
    [JsonPropertyName("byStatus")] public List<EvidenceStatusCount> ByStatus { get; set; } = [];
    [JsonPropertyName("bySourceType")] public List<EvidenceSourceTypeCount> BySourceType { get; set; } = [];
    [JsonPropertyName("byPaper")] public List<EvidencePaperCount> ByPaper { get; set; } = [];
}

public sealed class EvidenceRevalidateItem
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("beforeStatus")] public string BeforeStatus { get; set; } = string.Empty;
    [JsonPropertyName("afterStatus")] public string AfterStatus { get; set; } = string.Empty;
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;
}

/// <summary>Result of <c>evidence.revalidateAll</c>.</summary>
public sealed class EvidenceRevalidateAllResult
{
    [JsonPropertyName("revalidated")] public int Revalidated { get; set; }
    [JsonPropertyName("active")] public int Active { get; set; }
    [JsonPropertyName("stale")] public int Stale { get; set; }
    [JsonPropertyName("items")] public List<EvidenceRevalidateItem> Items { get; set; } = [];
}

public sealed class EvidenceDiffExplanation
{
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;
    [JsonPropertyName("quoteFound")] public bool QuoteFound { get; set; }
    [JsonPropertyName("passageExists")] public bool PassageExists { get; set; }
    [JsonPropertyName("beforeQuoteHash")] public string BeforeQuoteHash { get; set; } = string.Empty;
    [JsonPropertyName("currentPassageHash")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? CurrentPassageHash { get; set; }
    [JsonPropertyName("currentSnippet")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public string? CurrentSnippet { get; set; }
    [JsonPropertyName("message")] public string Message { get; set; } = string.Empty;
}

/// <summary>Result of <c>evidence.diff</c>.</summary>
public sealed class EvidenceDiff
{
    [JsonPropertyName("card")] public EvidenceCard Card { get; set; } = new();
    [JsonPropertyName("explanation")] public EvidenceDiffExplanation Explanation { get; set; } = new();
}
