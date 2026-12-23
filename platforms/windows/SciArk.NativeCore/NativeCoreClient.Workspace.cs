using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// Typed wrappers for workspace v2, hybrid retrieval, the evidence ledger and non-secret model
/// profiles. All optimistic-concurrency writes send the caller's <c>baseRevision</c>; conflicts
/// surface as <see cref="NativeCoreException"/> with code <c>conflict</c>.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>Partial project metadata update (<c>projects.update</c>); omitted fields are preserved.</summary>
    public ProjectSummary UpdateProject(string projectId, ProjectUpdate update)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentNullException.ThrowIfNull(update);
        return Invoke<ProjectSummary>("projects.update", update.ToWire(projectId.Trim()));
    }

    /// <summary>
    /// Reads a document and its optimistic revision (<c>document.get</c>). A null or blank
    /// <paramref name="draftId"/> selects the newest draft. A missing draft is a core <c>not_found</c>.
    /// </summary>
    public WorkspaceDocument GetDocument(string projectId, string? draftId = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        return Invoke<WorkspaceDocument>("document.get", parameters);
    }

    /// <summary>
    /// Full-document compare-and-swap save (<c>document.apply</c>). Omit <c>DraftId</c> with
    /// <c>BaseRevision = 0</c> to create a draft. The returned document carries the next revision.
    /// </summary>
    public WorkspaceDocument ApplyDocument(DocumentApplyRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        return Invoke<WorkspaceDocument>("document.apply", request.ToWire());
    }

    /// <summary>
    /// Compare-and-swap update of exactly one existing section (<c>document.patchSection</c>),
    /// intended for autosave. Omitted optional values keep the core's defaults/current title.
    /// </summary>
    public WorkspaceDocument PatchSection(
        string projectId,
        string draftId,
        string sectionKey,
        string content,
        long baseRevision,
        string? title = null,
        string? kind = null,
        string? label = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sectionKey);
        ArgumentNullException.ThrowIfNull(content);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["draftId"] = draftId.Trim(),
            ["sectionKey"] = sectionKey.Trim(),
            ["baseRevision"] = baseRevision,
            ["content"] = content,
        };
        if (title is not null) parameters["title"] = title;
        if (kind is not null) parameters["kind"] = kind;
        if (label is not null) parameters["label"] = label;
        return Invoke<WorkspaceDocument>("document.patchSection", parameters);
    }

    /// <summary>Newest-first revision history (<c>document.history</c>); limit is 1..200 and defaults to 50.</summary>
    public DocumentHistory GetDocumentHistory(string projectId, string? draftId = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 200, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<DocumentHistory>("document.history", parameters);
    }

    /// <summary>
    /// Appends a new revision from an older snapshot (<c>document.restore</c>). History is never
    /// rewritten. <paramref name="baseRevision"/> must equal the draft's current revision.
    /// </summary>
    public WorkspaceDocument RestoreRevision(
        string projectId,
        string revisionId,
        long baseRevision,
        string? draftId = null,
        string? label = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(revisionId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["revisionId"] = revisionId.Trim(),
            ["baseRevision"] = baseRevision,
        };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        if (label is not null) parameters["label"] = label;
        return Invoke<WorkspaceDocument>("document.restore", parameters);
    }

    /// <summary>Convenience overload mirroring the core's draftId-before-revisionId field order.</summary>
    public WorkspaceDocument RestoreRevision(
        string projectId,
        string draftId,
        string revisionId,
        long baseRevision,
        string? label = null) =>
        RestoreRevision(projectId, revisionId, baseRevision, draftId, label);

    /// <summary>Rebuilds deterministic paper/fulltext passages for the project (<c>index.sync</c>).</summary>
    public IndexSyncResult SyncIndex(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<IndexSyncResult>("index.sync", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    /// <summary>Passage and vector counts per embedding model (<c>index.status</c>).</summary>
    public IndexStatus GetIndexStatus(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<IndexStatus>("index.status", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    /// <summary>Passages that still need an embedding for one model id (<c>index.pending</c>).</summary>
    public PendingVectorsResult GetPendingVectors(string projectId, string modelId, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(modelId);
        EnsureOptionalRange(limit, 1, 128, nameof(limit));
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["modelId"] = modelId.Trim(),
        };
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<PendingVectorsResult>("index.pending", parameters);
    }

    /// <summary>Stores client-computed vectors for passages whose text hash still matches (<c>index.putVectors</c>).</summary>
    public PutVectorsResult PutVectors(string projectId, string modelId, IReadOnlyList<VectorItemInput> items)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(modelId);
        ArgumentNullException.ThrowIfNull(items);
        if (items.Count is < 1 or > 256)
        {
            throw new ArgumentOutOfRangeException(nameof(items), items.Count, "items must contain 1..256 vectors.");
        }

        return Invoke<PutVectorsResult>("index.putVectors", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["modelId"] = modelId.Trim(),
            ["items"] = items.ToArray(),
        });
    }

    /// <summary>
    /// Hybrid lexical + optional client-vector search (<c>search.query</c>). <paramref name="limit"/>
    /// is 1..50 (core default 10); a <paramref name="queryVector"/> requires a <paramref name="modelId"/>.
    /// </summary>
    public SearchResult QuerySearch(
        string projectId,
        string query,
        int? limit = null,
        string? modelId = null,
        IReadOnlyList<float>? queryVector = null,
        string? paperId = null,
        string? sourceType = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(query);
        EnsureOptionalRange(limit, 1, 50, nameof(limit));
        if (queryVector is not null && string.IsNullOrWhiteSpace(modelId))
        {
            throw new ArgumentException("modelId is required when queryVector is supplied.", nameof(modelId));
        }

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["query"] = query.Trim(),
        };
        if (limit is { } value) parameters["limit"] = value;
        if (!string.IsNullOrWhiteSpace(modelId)) parameters["modelId"] = modelId.Trim();
        if (queryVector is not null) parameters["queryVector"] = queryVector.ToArray();
        if (!string.IsNullOrWhiteSpace(paperId)) parameters["paperId"] = paperId.Trim();
        if (!string.IsNullOrWhiteSpace(sourceType)) parameters["sourceType"] = sourceType.Trim();
        return Invoke<SearchResult>("search.query", parameters);
    }

    /// <summary>
    /// Creates an evidence card from a passage (<c>evidence.create</c>). When <paramref name="quote"/>
    /// is omitted the core uses the entire passage; supplied quotes must be an exact substring.
    /// </summary>
    public EvidenceCard CreateEvidence(
        string projectId,
        string passageId,
        string? quote = null,
        string? note = null,
        IReadOnlyList<string>? tags = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(passageId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["passageId"] = passageId.Trim(),
        };
        if (quote is not null) parameters["quote"] = quote;
        if (note is not null) parameters["note"] = note;
        if (tags is not null) parameters["tags"] = tags.ToArray();
        return Invoke<EvidenceCard>("evidence.create", parameters);
    }

    /// <summary>Lists evidence cards newest first, optionally filtered by paper/status (<c>evidence.list</c>).</summary>
    public EvidenceList ListEvidence(string projectId, string? paperId = null, string? status = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 200, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(paperId)) parameters["paperId"] = paperId.Trim();
        if (!string.IsNullOrWhiteSpace(status)) parameters["status"] = status.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<EvidenceList>("evidence.list", parameters);
    }

    /// <summary>
    /// Updates note and/or tags (<c>evidence.update</c>). A null argument leaves that field
    /// unchanged; an empty string/array clears it. Quote/passage linkage is immutable.
    /// </summary>
    public EvidenceCard UpdateEvidence(
        string projectId,
        string id,
        string? note = null,
        IReadOnlyList<string>? tags = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        };
        if (note is not null) parameters["note"] = note;
        if (tags is not null) parameters["tags"] = tags.ToArray();
        return Invoke<EvidenceCard>("evidence.update", parameters);
    }

    /// <summary>Deletes one evidence card (<c>evidence.delete</c>); false is never returned on success.</summary>
    public bool DeleteEvidence(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("evidence.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "evidence.delete");
    }

    /// <summary>Re-checks a quote against the current passage and returns the active/stale card (<c>evidence.revalidate</c>).</summary>
    public EvidenceCard RevalidateEvidence(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<EvidenceCard>("evidence.revalidate", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
    }

    /// <summary>
    /// Proposes a claim-to-source anchor (<c>claims.create</c>). <paramref name="blockIndex"/> is the
    /// zero-based paragraph in the section; <paramref name="relation"/> defaults to <c>mention</c> in
    /// the core. Optional values are sent only when supplied.
    /// </summary>
    public ClaimLink CreateClaim(
        string projectId,
        string draftId,
        string sectionKey,
        int blockIndex,
        string claimText,
        string passageId,
        string? evidenceCardId = null,
        string? relation = null,
        double? score = null,
        string? modelId = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sectionKey);
        ArgumentException.ThrowIfNullOrWhiteSpace(claimText);
        ArgumentException.ThrowIfNullOrWhiteSpace(passageId);
        if (blockIndex < 0) throw new ArgumentOutOfRangeException(nameof(blockIndex), blockIndex, "blockIndex must be zero or greater.");
        if (score is { } suppliedScore && (!double.IsFinite(suppliedScore) || suppliedScore is < 0 or > 1))
        {
            throw new ArgumentOutOfRangeException(nameof(score), score, "score must be between 0 and 1.");
        }

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["draftId"] = draftId.Trim(),
            ["sectionKey"] = sectionKey.Trim(),
            ["blockIndex"] = blockIndex,
            ["claimText"] = claimText,
            ["passageId"] = passageId.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(evidenceCardId)) parameters["evidenceCardId"] = evidenceCardId.Trim();
        if (!string.IsNullOrWhiteSpace(relation)) parameters["relation"] = relation.Trim();
        if (score is { } value) parameters["score"] = value;
        if (!string.IsNullOrWhiteSpace(modelId)) parameters["modelId"] = modelId.Trim();
        return Invoke<ClaimLink>("claims.create", parameters);
    }

    /// <summary>Lists claim anchors filtered by draft/status (<c>claims.list</c>); limit is 1..500.</summary>
    public ClaimList ListClaims(string projectId, string? draftId = null, string? status = null, int? limit = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureOptionalRange(limit, 1, 500, nameof(limit));
        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId.Trim() };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        if (!string.IsNullOrWhiteSpace(status)) parameters["status"] = status.Trim();
        if (limit is { } value) parameters["limit"] = value;
        return Invoke<ClaimList>("claims.list", parameters);
    }

    /// <summary>Accepts or rejects a proposed claim link (<c>claims.decide</c>); decision is accept | reject.</summary>
    public ClaimLink DecideClaim(string projectId, string id, string decision)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        ArgumentException.ThrowIfNullOrWhiteSpace(decision);
        return Invoke<ClaimLink>("claims.decide", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
            ["decision"] = decision.Trim(),
        });
    }

    /// <summary>All non-secret chat/embedding/rerank/layout profiles (<c>models.profiles.get</c>).</summary>
    public ProfileList GetModelProfiles() =>
        Invoke<ProfileList>("models.profiles.get") ?? new ProfileList();

    /// <summary>
    /// Creates or updates a profile (<c>models.profiles.save</c>). Null/blank <see cref="ModelProfile.Id"/>
    /// creates a new profile. The API key is never part of this payload; keep it in
    /// <see cref="ModelKeyVault"/>.
    /// </summary>
    public ModelProfile SaveModelProfile(ModelProfile profile)
    {
        ArgumentNullException.ThrowIfNull(profile);
        var parameters = new Dictionary<string, object?>
        {
            ["label"] = profile.Label ?? string.Empty,
            ["kind"] = profile.Kind ?? string.Empty,
            ["transport"] = profile.Transport ?? string.Empty,
            ["baseUrl"] = profile.BaseUrl ?? string.Empty,
            ["model"] = profile.Model ?? string.Empty,
            ["enabled"] = profile.Enabled,
        };
        if (!string.IsNullOrWhiteSpace(profile.Id)) parameters["id"] = profile.Id.Trim();
        if (profile.Dimensions is { } dimensions) parameters["dimensions"] = dimensions;
        if (!string.IsNullOrWhiteSpace(profile.CliAgent)) parameters["cliAgent"] = profile.CliAgent.Trim();

        var result = Invoke("models.profiles.save", parameters);
        if (result.ValueKind == JsonValueKind.Object
            && result.TryGetProperty("profile", out var nested)
            && nested.ValueKind == JsonValueKind.Object)
        {
            try
            {
                var saved = nested.Deserialize<ModelProfile>(JsonOptions);
                if (saved is not null) return saved;
            }
            catch (JsonException ex)
            {
                throw new NativeCoreInvocationException(0, $"无法解析 models.profiles.save 的返回结果：{ex.Message}", result.GetRawText(), ex);
            }
        }

        throw new NativeCoreInvocationException(0, "models.profiles.save 没有返回模型配置。", result.GetRawText());
    }

    /// <summary>Convenience overload building a <see cref="ModelProfile"/> for <c>models.profiles.save</c>.</summary>
    public ModelProfile SaveModelProfile(
        string? id,
        string label,
        string kind,
        string transport,
        string baseUrl,
        string model,
        bool enabled = true,
        int? dimensions = null,
        string? cliAgent = null) =>
        SaveModelProfile(new ModelProfile
        {
            Id = id ?? string.Empty,
            Label = label,
            Kind = kind,
            Transport = transport,
            BaseUrl = baseUrl,
            Model = model,
            Enabled = enabled,
            Dimensions = dimensions,
            CliAgent = cliAgent,
        });

    /// <summary>Deletes one profile (<c>models.profiles.delete</c>). The caller should also clear its <see cref="ModelKeyVault"/> entries.</summary>
    public bool DeleteModelProfile(string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("models.profiles.delete", new Dictionary<string, object?> { ["id"] = id.Trim() });
        return RequireDeleted(result, "models.profiles.delete");
    }

    private static void EnsureOptionalRange(int? value, int minimum, int maximum, string parameterName)
    {
        if (value is { } number && (number < minimum || number > maximum))
        {
            throw new ArgumentOutOfRangeException(parameterName, number, $"{parameterName} must be between {minimum} and {maximum}.");
        }
    }

    private static bool RequireDeleted(JsonElement result, string method)
    {
        if (result.ValueKind == JsonValueKind.Object
            && result.TryGetProperty("deleted", out var deleted)
            && deleted.ValueKind == JsonValueKind.True)
        {
            return true;
        }

        throw new NativeCoreInvocationException(0, $"{method} 没有确认删除。", result.GetRawText());
    }
}
