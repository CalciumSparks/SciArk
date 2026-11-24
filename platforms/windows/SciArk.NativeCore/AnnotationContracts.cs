using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// M3.3 additions (core 0.10.0): PDF annotations and structured citation nodes.
// Geometry is normalized to the page box (0..1) so every client can scale it to whatever size it
// renders the page at; the core rejects malformed geometry with CORE_INVALID_PARAMS instead of
// silently storing it. See protocol/native-core-v1.md, "M3.3 additions".
// ---------------------------------------------------------------------------------------------

/// <summary>Normalized rectangle on a PDF page (all values in 0..1 of the page box).</summary>
public sealed class AnnotationRect
{
    [JsonPropertyName("x")]
    public double X { get; set; }

    [JsonPropertyName("y")]
    public double Y { get; set; }

    [JsonPropertyName("w")]
    public double W { get; set; }

    [JsonPropertyName("h")]
    public double H { get; set; }

    public Dictionary<string, object?> ToWire() => new()
    {
        ["x"] = X,
        ["y"] = Y,
        ["w"] = W,
        ["h"] = H
    };
}

/// <summary>One normalized point of an ink stroke (0..1 of the page box).</summary>
public sealed class AnnotationPoint
{
    [JsonPropertyName("x")]
    public double X { get; set; }

    [JsonPropertyName("y")]
    public double Y { get; set; }

    public Dictionary<string, object?> ToWire() => new()
    {
        ["x"] = X,
        ["y"] = Y
    };
}

/// <summary>
/// One PDF annotation as stored by the core (<c>papers.annotations</c>). <see cref="Id"/> is empty
/// on create; the core then generates a UUID and returns the stored record.
/// </summary>
public sealed class PaperAnnotation
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    /// <summary>1-based page number.</summary>
    [JsonPropertyName("page")]
    public int Page { get; set; }

    /// <summary>One of <c>highlight</c>, <c>ink</c>, <c>note</c>, <c>rect</c>.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    /// <summary><c>#rrggbb</c>; the core normalizes and validates the case.</summary>
    [JsonPropertyName("color")]
    public string Color { get; set; } = string.Empty;

    /// <summary>Fill opacity, clamped by the core to 0.05..1.0.</summary>
    [JsonPropertyName("opacity")]
    public double Opacity { get; set; }

    /// <summary>Required for <c>highlight</c>, <c>rect</c> and <c>note</c>; null for ink strokes.</summary>
    [JsonPropertyName("rect")]
    public AnnotationRect? Rect { get; set; }

    /// <summary>Multi-line highlight boxes; the core stores <c>[rect]</c> when this is omitted.</summary>
    [JsonPropertyName("quads")]
    public List<AnnotationRect>? Quads { get; set; }

    /// <summary>Ink stroke points (2..4000); required for <c>ink</c>.</summary>
    [JsonPropertyName("points")]
    public List<AnnotationPoint>? Points { get; set; }

    /// <summary>Stroke width in page-normalized units; the core clamps it to 0.0005..0.02.</summary>
    [JsonPropertyName("strokeWidth")]
    public double StrokeWidth { get; set; }

    /// <summary>Free-text note attached to the annotation (core trims to 2000 characters).</summary>
    [JsonPropertyName("note")]
    public string? Note { get; set; }

    /// <summary>Quoted page text for a highlight (core trims to 2000 characters).</summary>
    [JsonPropertyName("quote")]
    public string? Quote { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    /// <summary>
    /// Wire shape for the nested <c>annotation</c> object of <c>papers.saveAnnotation</c>. Only
    /// fields the client owns are sent: ids, geometry and prose. Server-stamped fields such as
    /// <see cref="PaperId"/> and timestamps are never echoed back.
    /// </summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>
        {
            ["page"] = Page,
            ["kind"] = Kind,
            ["color"] = Color,
            ["opacity"] = Opacity
        };

        if (!string.IsNullOrWhiteSpace(Id))
        {
            wire["id"] = Id;
        }

        if (Rect is not null)
        {
            wire["rect"] = Rect.ToWire();
        }

        if (Quads is { Count: > 0 })
        {
            wire["quads"] = Quads.Select(quad => quad.ToWire()).ToArray();
        }

        if (Points is { Count: > 0 })
        {
            wire["points"] = Points.Select(point => point.ToWire()).ToArray();
        }

        if (StrokeWidth > 0)
        {
            wire["strokeWidth"] = StrokeWidth;
        }

        if (!string.IsNullOrWhiteSpace(Note))
        {
            wire["note"] = Note;
        }

        if (!string.IsNullOrWhiteSpace(Quote))
        {
            wire["quote"] = Quote;
        }

        return wire;
    }
}

/// <summary>Result of <c>papers.annotations</c>; a paper without annotations returns an empty list.</summary>
public sealed class PaperAnnotationListResult
{
    [JsonPropertyName("annotations")]
    public List<PaperAnnotation> Annotations { get; set; } = [];
}

/// <summary>Result of <c>papers.saveAnnotation</c>: the stored record plus the refreshed list.</summary>
public sealed class PaperAnnotationSaveResult
{
    [JsonPropertyName("annotation")]
    public PaperAnnotation? Annotation { get; set; }

    [JsonPropertyName("annotations")]
    public List<PaperAnnotation> Annotations { get; set; } = [];
}

/// <summary>
/// Result of <c>papers.deleteAnnotation</c>. Deleting an id that is not there is idempotent:
/// <see cref="Deleted"/> is false and the list is unchanged.
/// </summary>
public sealed class PaperAnnotationDeleteResult
{
    [JsonPropertyName("deleted")]
    public bool Deleted { get; set; }

    [JsonPropertyName("annotations")]
    public List<PaperAnnotation> Annotations { get; set; } = [];
}

/// <summary>
/// Result of <c>papers.annotatedPdf</c>: absolute path of the flattened copy, its page count and
/// how many annotations were drawn into it. The stored original is never modified.
/// </summary>
public sealed class AnnotatedPdfResult
{
    [JsonPropertyName("path")]
    public string Path { get; set; } = string.Empty;

    [JsonPropertyName("pages")]
    public int Pages { get; set; }

    [JsonPropertyName("annotations")]
    public int Annotations { get; set; }

    /// <summary>
    /// M3.4: the 1-based page numbers that actually made it into the copy, in output order. Empty
    /// when the core predates 0.11.0 or when the whole document was exported.
    /// </summary>
    [JsonPropertyName("includedPages")]
    public List<int> IncludedPages { get; set; } = [];
}

/// <summary>
/// Structured sibling of an inline <c>[P#]</c> marker (<c>drafts.citations</c>). The marker keeps
/// working in plain text while this node carries the paper, the locator and the surrounding prose.
/// </summary>
public sealed class CitationNode
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    /// <summary>Inline marker, defaulted by the core to <c>[P&lt;n&gt;]</c> (1-based papers.list position).</summary>
    [JsonPropertyName("marker")]
    public string Marker { get; set; } = string.Empty;

    /// <summary>BibTeX key when the paper has one; informational for the marker.</summary>
    [JsonPropertyName("key")]
    public string? Key { get; set; }

    [JsonPropertyName("prefix")]
    public string? Prefix { get; set; }

    [JsonPropertyName("suffix")]
    public string? Suffix { get; set; }

    [JsonPropertyName("locator")]
    public string? Locator { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>drafts.citations</c>; a draft without citation nodes returns an empty list.</summary>
public sealed class CitationListResult
{
    [JsonPropertyName("citations")]
    public List<CitationNode> Citations { get; set; } = [];
}

/// <summary>Result of <c>drafts.saveCitation</c>: the stored node plus the refreshed list.</summary>
public sealed class CitationSaveResult
{
    [JsonPropertyName("citation")]
    public CitationNode? Citation { get; set; }

    [JsonPropertyName("citations")]
    public List<CitationNode> Citations { get; set; } = [];
}

/// <summary>Result of <c>drafts.deleteCitation</c>; unknown ids are idempotent (<c>deleted:false</c>).</summary>
public sealed class CitationDeleteResult
{
    [JsonPropertyName("deleted")]
    public bool Deleted { get; set; }

    [JsonPropertyName("citations")]
    public List<CitationNode> Citations { get; set; } = [];
}

/// <summary>
/// Payload of <c>drafts.saveCitation</c>. <see cref="Marker"/> is normally left empty so the core
/// can derive <c>[P&lt;n&gt;]</c> from the paper's position in <c>papers.list</c>.
/// </summary>
public sealed class CitationSaveRequest
{
    public CitationSaveRequest()
    {
    }

    public string PaperId { get; init; } = string.Empty;

    public string? Marker { get; init; }

    public string? Prefix { get; init; }

    public string? Suffix { get; init; }

    public string? Locator { get; init; }

    /// <summary>
    /// Wire shape for the nested <c>citation</c> object. Blank prose fields are omitted so the core
    /// stores them as absent instead of empty strings; the id is always server-generated.
    /// </summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>
        {
            ["paperId"] = PaperId
        };

        if (!string.IsNullOrWhiteSpace(Marker))
        {
            wire["marker"] = Marker.Trim();
        }

        if (!string.IsNullOrWhiteSpace(Prefix))
        {
            wire["prefix"] = Prefix.Trim();
        }

        if (!string.IsNullOrWhiteSpace(Suffix))
        {
            wire["suffix"] = Suffix.Trim();
        }

        if (!string.IsNullOrWhiteSpace(Locator))
        {
            wire["locator"] = Locator.Trim();
        }

        return wire;
    }
}
