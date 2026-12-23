using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// Phase 5 (core 0.28.0) audit & publishing-prep wire contracts: saved review reports
// (`review.report` / `review.reports` / `review.reportGet` / `review.reportDelete`),
// deterministic local statcheck (`statcheck.run`), integrity report (`integrity.report`),
// figure color contrast (`figure.colorCheck`), figure provenance (`figure.save/list/get/delete`)
// and PDF preflight (`papers.preflight`). All types are additive to the v1 contract; older cores
// answer unknown_method and callers use NativeCoreClient.IsOlderCore. Absent fields keep
// tolerant defaults so a newer core that adds fields (or an older one omits them) still
// deserializes.
// ---------------------------------------------------------------------------------------------

/// <summary>Metadata of one saved review report (<c>review.report</c> / <c>review.reports</c>).</summary>
public class ReviewReportMeta
{
    /// <summary>Empty when the report was rendered with <c>save:false</c>.</summary>
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("draftTitle")] public string DraftTitle { get; set; } = string.Empty;
    /// <summary><c>json</c> / <c>html</c> / <c>markdown</c>.</summary>
    [JsonPropertyName("format")] public string Format { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("contentHash")] public string ContentHash { get; set; } = string.Empty;
    [JsonPropertyName("ruleVersion")] public string RuleVersion { get; set; } = string.Empty;
    [JsonPropertyName("inputHash")] public string InputHash { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("findings")] public int Findings { get; set; }
    [JsonPropertyName("reviewed")] public int Reviewed { get; set; }
}

/// <summary>Result of <c>review.report</c>: report metadata plus the rendered text in the requested format.</summary>
public sealed class ReviewReportCreateResult
{
    [JsonPropertyName("report")] public ReviewReportMeta Report { get; set; } = new();
    [JsonPropertyName("content")] public string Content { get; set; } = string.Empty;
}

/// <summary>Result of <c>review.reports</c>.</summary>
public sealed class ReviewReportListResult
{
    [JsonPropertyName("reports")] public List<ReviewReportMeta> Reports { get; set; } = [];
}

/// <summary>One saved report with its canonical JSON payload (<c>review.reportGet</c>).</summary>
public sealed class ReviewReportSnapshot : ReviewReportMeta
{
    /// <summary>The canonical JSON report object; kept raw so format additions stay forward compatible.</summary>
    [JsonPropertyName("payload")] public JsonElement Payload { get; set; }
}

/// <summary>Envelope of <c>review.reportGet</c>.</summary>
public sealed class ReviewReportSnapshotResult
{
    [JsonPropertyName("report")] public ReviewReportSnapshot Report { get; set; } = new();
}

// -------------------------------------------------------------------------------------
// statcheck.run
// -------------------------------------------------------------------------------------

/// <summary>Anchor of one statcheck item; mirrors the review anchor shape.</summary>
public sealed class StatCheckAnchor
{
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("sectionTitle")] public string SectionTitle { get; set; } = string.Empty;
    [JsonPropertyName("paragraphIndex")] public long ParagraphIndex { get; set; }
    [JsonPropertyName("snippet")] public string Snippet { get; set; } = string.Empty;
}

/// <summary>One local statistical recomputation clue.</summary>
public sealed class StatCheckItem
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    /// <summary><c>grim</c> / <c>grimmer</c> / <c>p_value</c> / <c>arithmetic</c> / <c>percentage</c> / <c>group_sum</c> / <c>sample_size</c>.</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    /// <summary><c>compatible</c> / <c>incompatible</c> / <c>cannot_verify</c>.</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("claim")] public string Claim { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
    [JsonPropertyName("inputs")] public List<string> Inputs { get; set; } = [];
    [JsonPropertyName("anchor")] public StatCheckAnchor Anchor { get; set; } = new();
}

/// <summary>Item counts of <c>statcheck.run</c>.</summary>
public sealed class StatCheckSummary
{
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("compatible")] public int Compatible { get; set; }
    [JsonPropertyName("incompatible")] public int Incompatible { get; set; }
    [JsonPropertyName("cannotVerify")] public int CannotVerify { get; set; }
}

/// <summary>Result of <c>statcheck.run</c>.</summary>
public sealed class StatCheckRunResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("ruleVersion")] public string RuleVersion { get; set; } = string.Empty;
    [JsonPropertyName("items")] public List<StatCheckItem> Items { get; set; } = [];
    [JsonPropertyName("summary")] public StatCheckSummary Summary { get; set; } = new();
}

// -------------------------------------------------------------------------------------
// integrity.report
// -------------------------------------------------------------------------------------

/// <summary>Anchor of one integrity report item; mirrors the review anchor shape.</summary>
public sealed class AuditAnchor
{
    [JsonPropertyName("sectionKey")] public string SectionKey { get; set; } = string.Empty;
    [JsonPropertyName("sectionTitle")] public string SectionTitle { get; set; } = string.Empty;
    [JsonPropertyName("paragraphIndex")] public long ParagraphIndex { get; set; }
    [JsonPropertyName("snippet")] public string Snippet { get; set; } = string.Empty;
}

/// <summary>One item inside an integrity report section.</summary>
public sealed class IntegrityItem
{
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    /// <summary><c>warning</c> / <c>verified_finding</c>.</summary>
    [JsonPropertyName("level")] public string Level { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
    [JsonPropertyName("referenceId")] public string ReferenceId { get; set; } = string.Empty;
    /// <summary>Null for document-level items.</summary>
    [JsonPropertyName("anchor")] public AuditAnchor? Anchor { get; set; }
}

/// <summary>Counts for one integrity report section.</summary>
public sealed class IntegritySectionCounts
{
    [JsonPropertyName("warnings")] public int Warnings { get; set; }
    [JsonPropertyName("verifiedFindings")] public int VerifiedFindings { get; set; }
}

/// <summary>One named integrity report section (<c>evidence</c> / <c>claims</c> / <c>suggestions</c> / <c>review</c> / <c>sources</c> / <c>pdf</c>).</summary>
public sealed class IntegritySection
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("items")] public List<IntegrityItem> Items { get; set; } = [];
    [JsonPropertyName("counts")] public IntegritySectionCounts Counts { get; set; } = new();
}

/// <summary>Aggregate counts of <c>integrity.report</c>.</summary>
public sealed class IntegritySummary
{
    [JsonPropertyName("warnings")] public int Warnings { get; set; }
    [JsonPropertyName("verifiedFindings")] public int VerifiedFindings { get; set; }
    [JsonPropertyName("high")] public int High { get; set; }
    [JsonPropertyName("clarify")] public int Clarify { get; set; }
    [JsonPropertyName("note")] public int Note { get; set; }
}

/// <summary>Result of <c>integrity.report</c>.</summary>
public sealed class IntegrityReportResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("generatedAt")] public string GeneratedAt { get; set; } = string.Empty;
    [JsonPropertyName("ruleVersion")] public string RuleVersion { get; set; } = string.Empty;
    /// <summary><c>warning</c> / <c>verified</c>.</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("sections")] public List<IntegritySection> Sections { get; set; } = [];
    [JsonPropertyName("summary")] public IntegritySummary Summary { get; set; } = new();
}

// -------------------------------------------------------------------------------------
// Color contrast (figure.colorCheck + FigureRecord.contrast)
// -------------------------------------------------------------------------------------

/// <summary>Contrast ratio of one color against the background.</summary>
public sealed class ColorContrastEntry
{
    [JsonPropertyName("color")] public string Color { get; set; } = string.Empty;
    [JsonPropertyName("ratio")] public double Ratio { get; set; }
    /// <summary><c>AA</c> / <c>AA_large</c> / <c>fail</c>.</summary>
    [JsonPropertyName("level")] public string Level { get; set; } = string.Empty;
}

/// <summary>Pairwise distinguishability of two colors (not color-vision-deficiency proof).</summary>
public sealed class ColorPairwiseEntry
{
    [JsonPropertyName("first")] public string First { get; set; } = string.Empty;
    [JsonPropertyName("second")] public string Second { get; set; } = string.Empty;
    [JsonPropertyName("ratio")] public double Ratio { get; set; }
    [JsonPropertyName("distinguishable")] public bool Distinguishable { get; set; }
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
}

/// <summary>Color contrast summary counts.</summary>
public sealed class ColorContrastSummary
{
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("aa")] public int Aa { get; set; }
    [JsonPropertyName("aaLarge")] public int AaLarge { get; set; }
    [JsonPropertyName("fail")] public int Fail { get; set; }
    [JsonPropertyName("similarPairs")] public int SimilarPairs { get; set; }
}

/// <summary>
/// The reusable contrast core: background, per-color ratios, pairwise distinguishability, a
/// color-vision boundary caption and summary counts. Used by <c>figure.colorCheck</c> and by
/// <see cref="FigureRecord.Contrast"/>.
/// </summary>
public sealed class ColorContrastReport
{
    [JsonPropertyName("background")] public string Background { get; set; } = string.Empty;
    [JsonPropertyName("colors")] public List<ColorContrastEntry> Colors { get; set; } = [];
    [JsonPropertyName("pairwise")] public List<ColorPairwiseEntry> Pairwise { get; set; } = [];
    [JsonPropertyName("cvdBoundary")] public string CvdBoundary { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public ColorContrastSummary Summary { get; set; } = new();
}

/// <summary>Result of <c>figure.colorCheck</c>: schema plus the contrast report fields.</summary>
public sealed class ColorCheckResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("background")] public string Background { get; set; } = string.Empty;
    [JsonPropertyName("colors")] public List<ColorContrastEntry> Colors { get; set; } = [];
    [JsonPropertyName("pairwise")] public List<ColorPairwiseEntry> Pairwise { get; set; } = [];
    [JsonPropertyName("cvdBoundary")] public string CvdBoundary { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public ColorContrastSummary Summary { get; set; } = new();

    /// <summary>The contrast part without the schema, for reuse by figure cards.</summary>
    public ColorContrastReport ToReport() => new()
    {
        Background = Background,
        Colors = Colors,
        Pairwise = Pairwise,
        CvdBoundary = CvdBoundary,
        Summary = Summary,
    };
}

// -------------------------------------------------------------------------------------
// figure.* provenance records
// -------------------------------------------------------------------------------------

/// <summary>One saved figure/table/chart provenance record.</summary>
public sealed class FigureRecord
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("figureKey")] public string FigureKey { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    /// <summary><c>figure</c> / <c>table</c> / <c>chart</c>.</summary>
    [JsonPropertyName("kind")] public string Kind { get; set; } = "figure";
    [JsonPropertyName("sourceData")] public string SourceData { get; set; } = string.Empty;
    [JsonPropertyName("evidenceCardIds")] public List<string> EvidenceCardIds { get; set; } = [];
    [JsonPropertyName("materialId")] public string MaterialId { get; set; } = string.Empty;
    /// <summary>Free-form parameters object; tolerant of absent/null values.</summary>
    [JsonPropertyName("parameters")] public JsonElement Parameters { get; set; }
    [JsonPropertyName("colors")] public List<string> Colors { get; set; } = [];
    [JsonPropertyName("notes")] public string Notes { get; set; } = string.Empty;
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
    [JsonPropertyName("contrast")] public ColorContrastReport Contrast { get; set; } = new();
}

/// <summary>
/// Partial figure provenance record for <c>figure.save</c> (upsert by <c>figureKey</c> within the
/// project/draft). <see cref="FigureKey"/> is required; blank optional strings are omitted from
/// the wire so the core keeps existing values. Pass an explicit non-blank value to set them.
/// </summary>
public sealed class FigureSaveRequest
{
    public string ProjectId { get; set; } = string.Empty;
    public string? DraftId { get; set; }
    public string FigureKey { get; set; } = string.Empty;
    public string? Title { get; set; }
    /// <summary><c>figure</c> / <c>table</c> / <c>chart</c>.</summary>
    public string? Kind { get; set; }
    public string? SourceData { get; set; }
    public List<string>? EvidenceCardIds { get; set; }
    public string? MaterialId { get; set; }
    /// <summary>Free-form parameter object; must be an object when supplied.</summary>
    public JsonElement? Parameters { get; set; }
    public List<string>? Colors { get; set; }
    public string? Notes { get; set; }

    /// <summary>Builds <c>params</c> for <c>figure.save</c>; required fields are validated.</summary>
    public Dictionary<string, object?> ToWire()
    {
        if (string.IsNullOrWhiteSpace(ProjectId)) throw new ArgumentException("projectId is required.", nameof(ProjectId));
        if (string.IsNullOrWhiteSpace(FigureKey)) throw new ArgumentException("figureKey is required.", nameof(FigureKey));
        var wire = new Dictionary<string, object?>
        {
            ["projectId"] = ProjectId.Trim(),
            ["figureKey"] = FigureKey.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(DraftId)) wire["draftId"] = DraftId.Trim();
        if (!string.IsNullOrWhiteSpace(Title)) wire["title"] = Title.Trim();
        if (!string.IsNullOrWhiteSpace(Kind)) wire["kind"] = Kind.Trim();
        if (!string.IsNullOrWhiteSpace(SourceData)) wire["sourceData"] = SourceData.Trim();
        if (EvidenceCardIds is not null)
        {
            wire["evidenceCardIds"] = EvidenceCardIds
                .Where(id => !string.IsNullOrWhiteSpace(id))
                .Select(id => id.Trim())
                .ToArray();
        }
        if (!string.IsNullOrWhiteSpace(MaterialId)) wire["materialId"] = MaterialId.Trim();
        if (Parameters is { } parameters)
        {
            if (parameters.ValueKind != JsonValueKind.Object)
            {
                throw new ArgumentException("parameters must be a JSON object.", nameof(Parameters));
            }
            wire["parameters"] = parameters;
        }
        if (Colors is not null)
        {
            wire["colors"] = Colors
                .Where(color => !string.IsNullOrWhiteSpace(color))
                .Select(color => color.Trim())
                .ToArray();
        }
        if (!string.IsNullOrWhiteSpace(Notes)) wire["notes"] = Notes.Trim();
        return wire;
    }
}

/// <summary>Envelope of <c>figure.save</c> / <c>figure.get</c>.</summary>
public sealed class FigureSaveResult
{
    [JsonPropertyName("figure")] public FigureRecord Figure { get; set; } = new();
}

/// <summary>Result of <c>figure.list</c>.</summary>
public sealed class FigureListResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("draftId")] public string DraftId { get; set; } = string.Empty;
    [JsonPropertyName("figures")] public List<FigureRecord> Figures { get; set; } = [];
}

// -------------------------------------------------------------------------------------
// papers.preflight
// -------------------------------------------------------------------------------------

/// <summary>One PDF preflight check row.</summary>
public sealed class PdfPreflightCheck
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    /// <summary><c>pass</c> / <c>warn</c> / <c>fail</c>.</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("detail")] public string Detail { get; set; } = string.Empty;
}

/// <summary>Document-info metadata read from the PDF (empty strings when absent).</summary>
public sealed class PdfPreflightMetadata
{
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("author")] public string Author { get; set; } = string.Empty;
    [JsonPropertyName("subject")] public string Subject { get; set; } = string.Empty;
    [JsonPropertyName("creator")] public string Creator { get; set; } = string.Empty;
    [JsonPropertyName("producer")] public string Producer { get; set; } = string.Empty;
}

/// <summary>Result of <c>papers.preflight</c>.</summary>
public sealed class PdfPreflightResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperId")] public string PaperId { get; set; } = string.Empty;
    [JsonPropertyName("fileName")] public string FileName { get; set; } = string.Empty;
    [JsonPropertyName("bytes")] public long Bytes { get; set; }
    [JsonPropertyName("pages")] public long Pages { get; set; }
    [JsonPropertyName("sha256")] public string Sha256 { get; set; } = string.Empty;
    /// <summary><c>ok</c> / <c>warning</c> / <c>failed</c>.</summary>
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("checks")] public List<PdfPreflightCheck> Checks { get; set; } = [];
    [JsonPropertyName("metadata")] public PdfPreflightMetadata Metadata { get; set; } = new();
    [JsonPropertyName("boundary")] public string Boundary { get; set; } = string.Empty;
}
