using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// Typed wrappers for the Phase 4 (core 0.27.0) writing surface: paragraph diff preview,
/// partial adoption and revert, long-form chapter audit, bilingual paragraph pairs and the
/// explicit external reference clue check. Optional parameters are omitted from the wire when
/// null/blank. Older cores answer unknown_method; callers use
/// <see cref="NativeCoreClient.IsOlderCore"/> to phrase the hint.
/// <para><c>reference.check</c> performs real network calls inside the core (Crossref and arXiv);
/// callers must invoke it only on an explicit user action.</para>
/// </summary>
public sealed partial class NativeCoreClient
{
    // -------------------------------------------------------------------------------------
    // Editor: diff preview, partial adoption, revert
    // -------------------------------------------------------------------------------------

    /// <summary>
    /// Read-only paragraph diff preview (<c>editor.previewDiff</c>). Either a stored
    /// <paramref name="suggestionId"/> or explicit <paramref name="originalText"/> /
    /// <paramref name="proposedText"/> are supplied; explicit text wins when present and is sent
    /// only when supplied.
    /// </summary>
    public PreviewDiffResult PreviewEditorDiff(
        string projectId,
        string? suggestionId = null,
        string? originalText = null,
        string? proposedText = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(suggestionId)) parameters["suggestionId"] = suggestionId.Trim();
        if (originalText is not null) parameters["originalText"] = originalText;
        if (proposedText is not null) parameters["proposedText"] = proposedText;
        return Invoke<PreviewDiffResult>("editor.previewDiff", parameters);
    }

    /// <summary>
    /// Applies only the selected changed hunks of a suggestion (<c>editor.applyPartial</c>).
    /// <paramref name="selectedHunks"/> is always sent as an array. A stale suggestion returns
    /// <c>applied: false</c> with status <c>stale</c> and leaves the draft untouched.
    /// </summary>
    public ApplyPartialResult ApplyEditorPartial(
        string projectId,
        string suggestionId,
        IReadOnlyList<int> selectedHunks,
        string? draftId = null,
        string? label = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(suggestionId);
        ArgumentNullException.ThrowIfNull(selectedHunks);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["suggestionId"] = suggestionId.Trim(),
            ["selectedHunks"] = selectedHunks.ToArray(),
        };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        if (!string.IsNullOrWhiteSpace(label)) parameters["label"] = label.Trim();
        return Invoke<ApplyPartialResult>("editor.applyPartial", parameters);
    }

    /// <summary>
    /// Reverts an accepted suggestion, restoring the paragraph as it was before the write and
    /// appending a restore revision (<c>editor.revert</c>). A conflict error carries code
    /// <c>conflict</c> and <c>data.currentRevision</c>; use
    /// <see cref="TryGetConflictCurrentRevision"/> to read it.
    /// </summary>
    public RevertResult RevertEditorSuggestion(
        string projectId,
        string suggestionId,
        string? draftId = null,
        long? baseRevision = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(suggestionId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["suggestionId"] = suggestionId.Trim(),
        };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        if (baseRevision is { } revision)
        {
            if (revision < 0) throw new ArgumentOutOfRangeException(nameof(baseRevision), revision, "baseRevision must be zero or greater.");
            parameters["baseRevision"] = revision;
        }
        return Invoke<RevertResult>("editor.revert", parameters);
    }

    /// <summary>Reads <c>error.data.currentRevision</c> from a conflict error, or null when absent.</summary>
    public static long? TryGetConflictCurrentRevision(NativeCoreException exception)
    {
        if (exception.ErrorData is not { ValueKind: JsonValueKind.Object } data) return null;
        if (!data.TryGetProperty("currentRevision", out var revision)) return null;
        return revision.ValueKind switch
        {
            JsonValueKind.Number when revision.TryGetInt64(out var value) => value,
            JsonValueKind.String when long.TryParse(revision.GetString(), out var parsed) => parsed,
            _ => null,
        };
    }

    // -------------------------------------------------------------------------------------
    // Long-form chapter audit
    // -------------------------------------------------------------------------------------

    /// <summary>Chapter-level audit against the plan budgets and draft state (<c>longform.audit</c>).</summary>
    public LongformAuditResult AuditLongform(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<LongformAuditResult>("longform.audit", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
        });
    }

    // -------------------------------------------------------------------------------------
    // Bilingual paragraph pairs
    // -------------------------------------------------------------------------------------

    /// <summary>Stores or updates one translated paragraph (<c>bilingual.save</c>).</summary>
    public BilingualSaveResult SaveBilingualPair(
        string projectId,
        string? draftId,
        string sectionKey,
        int blockIndex,
        string lang,
        string text)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sectionKey);
        ArgumentException.ThrowIfNullOrWhiteSpace(lang);
        ArgumentNullException.ThrowIfNull(text);
        if (blockIndex < 0) throw new ArgumentOutOfRangeException(nameof(blockIndex), blockIndex, "blockIndex must be zero or greater.");
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["sectionKey"] = sectionKey.Trim(),
            ["blockIndex"] = blockIndex,
            ["lang"] = lang.Trim(),
            ["text"] = text,
        };
        if (!string.IsNullOrWhiteSpace(draftId)) parameters["draftId"] = draftId.Trim();
        return Invoke<BilingualSaveResult>("bilingual.save", parameters);
    }

    /// <summary>Lists stored bilingual pairs for a draft, optionally filtered to one language (<c>bilingual.list</c>).</summary>
    public BilingualListResult ListBilingualPairs(string projectId, string? draftId = null, string? lang = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(lang)) parameters["lang"] = lang.Trim();
        return Invoke<BilingualListResult>("bilingual.list", parameters);
    }

    /// <summary>Deletes one stored bilingual pair (<c>bilingual.delete</c>).</summary>
    public bool DeleteBilingualPair(string projectId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        var result = Invoke("bilingual.delete", new Dictionary<string, object?>
        {
            ["projectId"] = projectId.Trim(),
            ["id"] = id.Trim(),
        });
        return RequireDeleted(result, "bilingual.delete");
    }

    /// <summary>Compares each source paragraph against its translation and reports alignment issues (<c>bilingual.compare</c>).</summary>
    public BilingualCompareResult CompareBilingual(string projectId, string? draftId = null, string? lang = null)
    {
        var parameters = DraftScope(projectId, draftId);
        if (!string.IsNullOrWhiteSpace(lang)) parameters["lang"] = lang.Trim();
        return Invoke<BilingualCompareResult>("bilingual.compare", parameters);
    }

    // -------------------------------------------------------------------------------------
    // External reference clue check (real network through the core; explicit click only)
    // -------------------------------------------------------------------------------------

    /// <summary>
    /// Queries Crossref and arXiv for bibliographic clues (<c>reference.check</c>). Blank optional
    /// fields are omitted. This performs network calls inside the core: clients call it only on an
    /// explicit user click, and probe checks must not invoke it against the network.
    /// </summary>
    public ReferenceCheckResult CheckReference(
        string? projectId = null,
        string? doi = null,
        string? title = null,
        string? query = null)
    {
        var parameters = new Dictionary<string, object?>();
        if (!string.IsNullOrWhiteSpace(projectId)) parameters["projectId"] = projectId.Trim();
        if (!string.IsNullOrWhiteSpace(doi)) parameters["doi"] = doi.Trim();
        if (!string.IsNullOrWhiteSpace(title)) parameters["title"] = title.Trim();
        if (!string.IsNullOrWhiteSpace(query)) parameters["query"] = query.Trim();
        return Invoke<ReferenceCheckResult>("reference.check", parameters);
    }
}
