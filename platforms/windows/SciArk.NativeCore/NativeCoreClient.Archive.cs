using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// Typed wrappers for the Phase 2 (core 0.25.0) archive surface: materials &amp; snapshots,
/// notes, glossary, explain history, and evidence summary/revalidateAll/diff. Optional
/// parameters are omitted from the wire when null/blank. Older cores answer unknown_method;
/// callers use <see cref="NativeCoreClient.IsOlderCore"/> to phrase the hint.
/// </summary>
public sealed partial class NativeCoreClient
{
    // -------------------------------------------------------------------------------------
    // Materials
    // -------------------------------------------------------------------------------------

    /// <summary>Static material import capability matrix (<c>materials.capabilities</c>).</summary>
    public MaterialCapabilities IngestCapabilities() =>
        Invoke<MaterialCapabilities>("materials.capabilities", new Dictionary<string, object?>());

    /// <summary>Imports a material from text or a local path (<c>materials.import</c>).</summary>
    public MaterialImportResult ImportMaterial(MaterialImportRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<MaterialImportResult>("materials.import", request.ToWire());
    }

    /// <summary>Lists materials newest first (<c>materials.list</c>).</summary>
    public List<MaterialSummary> ListMaterials(string projectId, string? kind = null, string? paperId = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(kind)) parameters["kind"] = kind.Trim();
        if (!string.IsNullOrWhiteSpace(paperId)) parameters["paperId"] = paperId.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<MaterialListResult>("materials.list", parameters).Materials;
    }

    /// <summary>Reads material metadata (<c>materials.get</c>).</summary>
    public MaterialSummary GetMaterial(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<MaterialResult>("materials.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Material;
    }

    /// <summary>Reads material metadata and extracted text (<c>materials.read</c>).</summary>
    public MaterialReadResult ReadMaterial(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<MaterialReadResult>("materials.read", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
    }

    /// <summary>Deletes one material (<c>materials.delete</c>); false is never returned on success.</summary>
    public bool DeleteMaterial(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("materials.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "materials.delete");
    }

    /// <summary>Snapshot metadata for a project or one material (<c>materials.snapshots</c>).</summary>
    public List<SnapshotMeta> ListMaterialSnapshots(string projectId, string? materialId = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(materialId)) parameters["materialId"] = materialId.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<SnapshotListResult>("materials.snapshots", parameters).Snapshots;
    }

    /// <summary>Captures a new immutable snapshot of a material (<c>materials.snapshot</c>).</summary>
    public SnapshotMeta SnapshotMaterial(string projectId, string materialId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(materialId);
        return Invoke<SnapshotResult>("materials.snapshot", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["materialId"] = materialId.Trim(),
        }).Snapshot;
    }

    /// <summary>Diffs two snapshots of one material (<c>materials.diff</c>); omitted ids default to the newest vs previous snapshot.</summary>
    public MaterialDiff DiffMaterial(string projectId, string materialId, string? fromSnapshotId = null, string? toSnapshotId = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(materialId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["materialId"] = materialId.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(fromSnapshotId)) parameters["fromSnapshotId"] = fromSnapshotId.Trim();
        if (!string.IsNullOrWhiteSpace(toSnapshotId)) parameters["toSnapshotId"] = toSnapshotId.Trim();
        return Invoke<MaterialDiff>("materials.diff", parameters);
    }

    // -------------------------------------------------------------------------------------
    // Notes / screenshots / archives
    // -------------------------------------------------------------------------------------

    public NoteDto CreateNote(NoteCreateRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<NoteResult>("notes.create", request.ToWire()).Note;
    }

    public NoteDto UpdateNote(NoteUpdateRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<NoteResult>("notes.update", request.ToWire()).Note;
    }

    public bool DeleteNote(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("notes.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "notes.delete");
    }

    public NoteDto GetNote(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<NoteResult>("notes.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Note;
    }

    public List<NoteDto> ListNotes(
        string projectId,
        string? kind = null,
        string? folder = null,
        string? paperId = null,
        string? evidenceCardId = null,
        string? targetType = null,
        string? targetId = null,
        string? query = null,
        int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(kind)) parameters["kind"] = kind.Trim();
        if (!string.IsNullOrWhiteSpace(folder)) parameters["folder"] = folder.Trim();
        if (!string.IsNullOrWhiteSpace(paperId)) parameters["paperId"] = paperId.Trim();
        if (!string.IsNullOrWhiteSpace(evidenceCardId)) parameters["evidenceCardId"] = evidenceCardId.Trim();
        if (!string.IsNullOrWhiteSpace(targetType)) parameters["targetType"] = targetType.Trim();
        if (!string.IsNullOrWhiteSpace(targetId)) parameters["targetId"] = targetId.Trim();
        if (!string.IsNullOrWhiteSpace(query)) parameters["query"] = query.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<NoteListResult>("notes.list", parameters).Notes;
    }

    public NoteFoldersResult ListNoteFolders(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<NoteFoldersResult>("notes.folders", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    public NoteDto LinkNote(string projectId, string noteId, string targetType, string targetId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(noteId);
        ArgumentException.ThrowIfNullOrWhiteSpace(targetType);
        ArgumentException.ThrowIfNullOrWhiteSpace(targetId);
        return Invoke<NoteResult>("notes.link", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["noteId"] = noteId.Trim(),
            ["targetType"] = targetType.Trim(),
            ["targetId"] = targetId.Trim(),
        }).Note;
    }

    public NoteDto UnlinkNote(string projectId, string noteId, string targetType, string targetId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(noteId);
        ArgumentException.ThrowIfNullOrWhiteSpace(targetType);
        ArgumentException.ThrowIfNullOrWhiteSpace(targetId);
        return Invoke<NoteResult>("notes.unlink", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["noteId"] = noteId.Trim(),
            ["targetType"] = targetType.Trim(),
            ["targetId"] = targetId.Trim(),
        }).Note;
    }

    // -------------------------------------------------------------------------------------
    // Glossary
    // -------------------------------------------------------------------------------------

    public GlossaryTerm AddGlossaryTerm(GlossaryTermRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<GlossaryTermResult>("glossary.add", request.ToWire()).Term;
    }

    public List<GlossaryTerm> ListGlossaryTerms(string projectId, string? query = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(query)) parameters["query"] = query.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<GlossaryListResult>("glossary.list", parameters).Terms;
    }

    public bool DeleteGlossaryTerm(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("glossary.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "glossary.delete");
    }

    // -------------------------------------------------------------------------------------
    // Explain history
    // -------------------------------------------------------------------------------------

    public ExplainEntry RecordExplain(ExplainRecordRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<ExplainEntryResult>("explain.record", request.ToWire()).Entry;
    }

    public List<ExplainEntry> ListExplainHistory(string projectId, string? passageId = null, string? paperId = null, string? kind = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 200, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(passageId)) parameters["passageId"] = passageId.Trim();
        if (!string.IsNullOrWhiteSpace(paperId)) parameters["paperId"] = paperId.Trim();
        if (!string.IsNullOrWhiteSpace(kind)) parameters["kind"] = kind.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<ExplainHistoryResult>("explain.history", parameters).Entries;
    }

    public ExplainEntry GetExplain(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<ExplainEntryResult>("explain.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        }).Entry;
    }

    // -------------------------------------------------------------------------------------
    // Evidence summary / revalidateAll / diff
    // -------------------------------------------------------------------------------------

    public EvidenceSummary EvidenceSummary(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<EvidenceSummary>("evidence.summary", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    public EvidenceRevalidateAllResult RevalidateAllEvidence(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<EvidenceRevalidateAllResult>("evidence.revalidateAll", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    public EvidenceDiff EvidenceDiff(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<EvidenceDiff>("evidence.diff", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
    }
}
