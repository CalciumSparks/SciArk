using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// M7 read-only surface: the full-text capability matrix and the per-paper ledger. Fetching,
/// validation and archiving happen in a desktop workflow that calls `fulltext.begin` / `fulltext.finish`;
/// this client surface only reads them.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>Static per-source acquisition capability matrix.</summary>
    public FullTextCapabilities FullTextCapabilities() =>
        Invoke<FullTextCapabilities>("fulltext.capabilities", new Dictionary<string, object?>());

    /// <summary>Newest-updated full-text records for one project.</summary>
    public IReadOnlyList<FullTextRecord> FullTextList(string projectId, int limit = 50)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        };
        return Invoke<FullTextListResult>("fulltext.list", parameters).Records;
    }

    /// <summary>One paper's record; null before the first attempt.</summary>
    public FullTextRecord? FullTextGet(string projectId, string paperId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
        };
        return Invoke<FullTextRecordResult>("fulltext.get", parameters).Record;
    }

    /// <summary>Newest-first fetch attempts for one paper.</summary>
    public IReadOnlyList<FullTextAttempt> FullTextAttempts(string projectId, string paperId, int limit = 20)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
            ["limit"] = limit,
        };
        return Invoke<FullTextAttemptsResult>("fulltext.attempts", parameters).Attempts;
    }
}
