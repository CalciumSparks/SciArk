namespace SciArk.NativeCore;

/// <summary>
/// Typed wrappers for the Phase 3 (core 0.26.0) synthesis &amp; research-map surface:
/// <c>synthesis.matrix</c>, <c>synthesis.graph</c>, <c>synthesis.conflicts</c>,
/// <c>synthesis.recompute</c>, and <c>researchmap.generate/save/list/get/delete/diff</c>.
/// Optional parameters are omitted from the wire when null/blank. Older cores answer
/// unknown_method; callers use <see cref="NativeCoreClient.IsOlderCore"/> to phrase the hint.
/// </summary>
public sealed partial class NativeCoreClient
{
    private static Dictionary<string, object?> DraftScope(string projectId, string? draftId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        return parameters;
    }

    // -------------------------------------------------------------------------------------
    // Synthesis
    // -------------------------------------------------------------------------------------

    /// <summary>Evidence matrix with claim rows, conflicts and evidence details (<c>synthesis.matrix</c>).</summary>
    public SynthesisMatrixResult GetSynthesisMatrix(string projectId, string? draftId = null) =>
        Invoke<SynthesisMatrixResult>("synthesis.matrix", DraftScope(projectId, draftId));

    /// <summary>Claim/evidence graph summary (<c>synthesis.graph</c>).</summary>
    public SynthesisGraphResult GetSynthesisGraph(string projectId, string? draftId = null) =>
        Invoke<SynthesisGraphResult>("synthesis.graph", DraftScope(projectId, draftId));

    /// <summary>Support/contradiction conflicts (<c>synthesis.conflicts</c>).</summary>
    public SynthesisConflictsResult GetSynthesisConflicts(string projectId, string? draftId = null) =>
        Invoke<SynthesisConflictsResult>("synthesis.conflicts", DraftScope(projectId, draftId));

    /// <summary>
    /// Deterministic number/citation recompute (<c>synthesis.recompute</c>). Optional sectionKey
    /// and blockIndex scope the check; both are omitted when null/blank.
    /// </summary>
    public SynthesisRecomputeResult RecomputeSynthesis(
        string projectId,
        string? draftId = null,
        string? sectionKey = null,
        int? blockIndex = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(sectionKey)) parameters["sectionKey"] = sectionKey.Trim();
        if (blockIndex is { } block)
        {
            if (block < 0) throw new ArgumentOutOfRangeException(nameof(blockIndex), block, "blockIndex must be zero or greater.");
            parameters["blockIndex"] = block;
        }
        return Invoke<SynthesisRecomputeResult>("synthesis.recompute", parameters);
    }

    // -------------------------------------------------------------------------------------
    // Research map
    // -------------------------------------------------------------------------------------

    /// <summary>Generates a read-only research map without persisting it (<c>researchmap.generate</c>).</summary>
    public ResearchMap GenerateResearchMap(string projectId, string? label = null, string? draftId = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(label)) parameters["label"] = label.Trim();
        return Invoke<ResearchMapResult>("researchmap.generate", parameters).Map;
    }

    /// <summary>Saves a research-map snapshot and returns its metadata (<c>researchmap.save</c>).</summary>
    public ResearchMapMeta SaveResearchMap(string projectId, string? label = null, string? draftId = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(label)) parameters["label"] = label.Trim();
        return Invoke<ResearchMapSaveResult>("researchmap.save", parameters).Snapshot;
    }

    /// <summary>Lists saved research-map snapshots newest first (<c>researchmap.list</c>).</summary>
    public List<ResearchMapMeta> ListResearchMaps(string projectId, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<ResearchMapListResult>("researchmap.list", parameters).Snapshots;
    }

    /// <summary>Reads one saved snapshot including its payload (<c>researchmap.get</c>).</summary>
    public ResearchMapSnapshot GetResearchMap(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<ResearchMapSnapshotResult>("researchmap.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Snapshot;
    }

    /// <summary>Deletes one saved research-map snapshot (<c>researchmap.delete</c>).</summary>
    public bool DeleteResearchMap(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("researchmap.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "researchmap.delete");
    }

    /// <summary>Diffs two saved snapshots (<c>researchmap.diff</c>).</summary>
    public ResearchMapDiffResult DiffResearchMaps(string projectId, string fromId, string toId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(fromId);
        ArgumentException.ThrowIfNullOrWhiteSpace(toId);
        return Invoke<ResearchMapDiffResult>("researchmap.diff", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["fromId"] = fromId.Trim(),
            ["toId"] = toId.Trim(),
        });
    }
}
