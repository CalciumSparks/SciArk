using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// M9 / ED-1 editor: paragraph diagnostics, the suggestion ledger, provenance and the audit
/// events. Diagnostics and rule proposals run inside the core; <c>editor.decide</c> is the only
/// writer of draft text. The client renders the before/after diff and never overwrites a paragraph
/// on its own.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>Rule diagnostics for one section; only flagged paragraphs are returned.</summary>
    public DiagnosticsResult EditorDiagnostics(string projectId, string draftId, string sectionKey)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sectionKey);

        return Invoke<DiagnosticsResult>("editor.diagnostics", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["sectionKey"] = sectionKey,
        });
    }

    /// <summary>Writes rule proposals (stock phrases, long sentences) for one section.</summary>
    public SuggestResult EditorSuggest(string projectId, string draftId, string sectionKey)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sectionKey);

        return Invoke<SuggestResult>("editor.suggest", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["sectionKey"] = sectionKey,
        });
    }

    /// <summary>
    /// Stored suggestions for one draft, newest first. <paramref name="status"/> filters to one
    /// lifecycle value; the core rejects an unknown value, so the caller passes a known one or null.
    /// </summary>
    public ListSuggestionsResult EditorListSuggestions(
        string projectId,
        string draftId,
        string? status = null,
        int limit = 50)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        if (limit is < 1 or > 100)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), limit, "limit must be between 1 and 100");
        }

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["limit"] = limit,
        };

        if (!string.IsNullOrWhiteSpace(status))
        {
            parameters["status"] = status;
        }

        return Invoke<ListSuggestionsResult>("editor.listSuggestions", parameters);
    }

    /// <summary>
    /// Accept or reject one suggestion. Accepting re-reads the draft and applies the proposal to
    /// exactly one paragraph; when the paragraph changed the core marks the record stale, returns
    /// <c>applied: false</c> and leaves the draft untouched.
    /// </summary>
    public DecideResult EditorDecide(
        string projectId,
        string draftId,
        string suggestionId,
        string decision)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(suggestionId);
        ArgumentException.ThrowIfNullOrWhiteSpace(decision);

        if (decision is not ("accept" or "reject"))
        {
            throw new ArgumentOutOfRangeException(nameof(decision), decision, "decision must be accept or reject");
        }

        return Invoke<DecideResult>("editor.decide", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["suggestionId"] = suggestionId,
            ["decision"] = decision,
        });
    }

    /// <summary>Per-paragraph provenance totals and rows for one draft.</summary>
    public ProvenanceResult EditorProvenance(string projectId, string draftId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);

        return Invoke<ProvenanceResult>("editor.provenance", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
        });
    }

    /// <summary>Newest editor audit events for one draft.</summary>
    public EventsResult EditorEvents(string projectId, string draftId, int limit = 50)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        if (limit is < 1 or > 100)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), limit, "limit must be between 1 and 100");
        }

        return Invoke<EventsResult>("editor.events", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["limit"] = limit,
        });
    }
}
