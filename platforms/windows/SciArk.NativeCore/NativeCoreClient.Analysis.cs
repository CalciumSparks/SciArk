using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// M8 structured analysis: one paper's stored analysis plus the project-wide topic coverage
/// statement. The rule engine runs inside the core; this surface reads and triggers it.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>One paper's analysis; <see cref="AnalysisResult.Analysis"/> is null before the first run.</summary>
    public AnalysisResult AnalysisGet(string projectId, string paperId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
        };
        return Invoke<AnalysisResult>("analysis.get", parameters);
    }

    /// <summary>Runs the rule engine over the paper's title and abstract and stores the result.</summary>
    public StoredAnalysisRecord AnalysisRun(string projectId, string paperId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
        };
        return Invoke<StoredAnalysisRecord>("analysis.run", parameters);
    }

    /// <summary>Newest-updated analyses for one project, with the project-wide total.</summary>
    public AnalysisListResult AnalysisList(string projectId, int limit = 50)
    {
        if (limit is < 1 or > 100)
        {
            throw new System.ArgumentOutOfRangeException(nameof(limit), limit, "limit must be between 1 and 100");
        }

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        };
        return Invoke<AnalysisListResult>("analysis.list", parameters);
    }

    /// <summary>Per-topic stance counts, coverage gaps and the Markdown statement.</summary>
    public CoverageReportRecord AnalysisCoverage(string projectId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        };
        return Invoke<CoverageReportRecord>("analysis.coverage", parameters);
    }
}
