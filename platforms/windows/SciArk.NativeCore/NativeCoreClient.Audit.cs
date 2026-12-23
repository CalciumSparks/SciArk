namespace SciArk.NativeCore;

/// <summary>
/// Typed wrappers for the Phase 5 (core 0.28.0) review &amp; publishing-prep surface: saved review
/// reports, local statcheck, integrity report, figure color contrast / provenance records and PDF
/// preflight. Optional parameters are omitted from the wire when null/blank. Older cores answer
/// unknown_method; callers use <see cref="NativeCoreClient.IsOlderCore"/> to phrase the hint.
/// All of these methods are local-only (no network).
/// </summary>
public sealed partial class NativeCoreClient
{
    // -------------------------------------------------------------------------------------
    // Review reports (review.report / review.reports / review.reportGet / review.reportDelete)
    // -------------------------------------------------------------------------------------

    /// <summary>
    /// Renders the review report for a draft in <c>json</c>, <c>html</c> or <c>markdown</c>
    /// (<c>review.report</c>). With <paramref name="save"/> true the report is stored and its id
    /// is returned; otherwise <see cref="ReviewReportMeta.Id"/> is empty. Blank optional fields
    /// are omitted.
    /// </summary>
    public ReviewReportCreateResult CreateReviewReport(
        string projectId,
        string? draftId,
        string format,
        string? label = null,
        bool save = false)
    {
        var parameters = DraftScope(projectId, draftId);
        if (string.IsNullOrWhiteSpace(format)) throw new ArgumentException("format is required.", nameof(format));
        parameters["format"] = format.Trim();
        if (!string.IsNullOrWhiteSpace(label)) parameters["label"] = label.Trim();
        parameters["save"] = save;
        return Invoke<ReviewReportCreateResult>("review.report", parameters);
    }

    /// <summary>Lists saved review reports newest first (<c>review.reports</c>).</summary>
    public List<ReviewReportMeta> ListReviewReports(string projectId, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<ReviewReportListResult>("review.reports", parameters).Reports;
    }

    /// <summary>Reads one saved review report including its canonical JSON payload (<c>review.reportGet</c>).</summary>
    public ReviewReportSnapshot GetReviewReport(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<ReviewReportSnapshotResult>("review.reportGet", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Report;
    }

    /// <summary>Deletes one saved review report (<c>review.reportDelete</c>).</summary>
    public bool DeleteReviewReport(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("review.reportDelete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "review.reportDelete");
    }

    // -------------------------------------------------------------------------------------
    // statcheck.run & integrity.report
    // -------------------------------------------------------------------------------------

    /// <summary>
    /// Deterministic local statistical recomputation clues (<c>statcheck.run</c>). Optional
    /// sectionKey/blockIndex scope the check and are omitted when unset.
    /// </summary>
    public StatCheckRunResult RunStatcheck(
        string projectId,
        string? draftId = null,
        string? sectionKey = null,
        int? blockIndex = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(sectionKey)) parameters["sectionKey"] = sectionKey.Trim();
        if (blockIndex is { } index)
        {
            if (index < 0) throw new ArgumentOutOfRangeException(nameof(blockIndex), index, "blockIndex must be zero or greater.");
            parameters["blockIndex"] = index;
        }
        return Invoke<StatCheckRunResult>("statcheck.run", parameters);
    }

    /// <summary>Aggregated local integrity report across evidence, claims, suggestions, review, sources and PDF (<c>integrity.report</c>).</summary>
    public IntegrityReportResult GetIntegrityReport(string projectId, string? draftId = null) =>
        Invoke<IntegrityReportResult>("integrity.report", DraftScope(projectId, draftId));

    // -------------------------------------------------------------------------------------
    // Figure color contrast & provenance
    // -------------------------------------------------------------------------------------

    /// <summary>
    /// Checks contrast ratios and pairwise distinguishability for figure colors (<c>figure.colorCheck</c>).
    /// A blank background is omitted so the core uses its default.
    /// </summary>
    public ColorCheckResult CheckFigureColors(IReadOnlyList<string> colors, string? background = null)
    {
        ArgumentNullException.ThrowIfNull(colors);
        var parameters = new Dictionary<string, object?>
        {
            ["colors"] = colors.Select(color => color?.Trim() ?? string.Empty).ToArray(),
        };
        if (!string.IsNullOrWhiteSpace(background)) parameters["background"] = background.Trim();
        return Invoke<ColorCheckResult>("figure.colorCheck", parameters);
    }

    /// <summary>Creates or updates one figure provenance record (<c>figure.save</c>).</summary>
    public FigureRecord SaveFigure(FigureSaveRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<FigureSaveResult>("figure.save", request.ToWire()).Figure;
    }

    /// <summary>Lists saved figure provenance records for a draft or the whole project (<c>figure.list</c>).</summary>
    public FigureListResult ListFigures(string projectId, string? draftId = null) =>
        Invoke<FigureListResult>("figure.list", DraftScope(projectId, draftId));

    /// <summary>Reads one figure provenance record (<c>figure.get</c>).</summary>
    public FigureRecord GetFigure(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<FigureSaveResult>("figure.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Figure;
    }

    /// <summary>Deletes one figure provenance record (<c>figure.delete</c>).</summary>
    public bool DeleteFigure(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("figure.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "figure.delete");
    }

    // -------------------------------------------------------------------------------------
    // PDF preflight
    // -------------------------------------------------------------------------------------

    /// <summary>Runs local structural preflight checks on a paper's stored PDF (<c>papers.preflight</c>).</summary>
    public PdfPreflightResult PreflightPdf(string projectId, string paperId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);
        return Invoke<PdfPreflightResult>("papers.preflight", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["paperId"] = paperId.Trim(),
        });
    }
}
