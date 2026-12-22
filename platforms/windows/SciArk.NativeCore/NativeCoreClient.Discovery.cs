using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// Core 0.23.0 discovery surface: campus calibration status and local discovery reports. Like
/// other newer RPCs, callers should treat <c>unknown_method</c> as "older core" via
/// <see cref="NativeCoreClient.IsOlderCore"/>.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>Adapter calibration status for the bundled campus fixtures (<c>campus.calibration</c>).</summary>
    public CampusCalibrationResult CampusCalibration() =>
        Invoke<CampusCalibrationResult>("campus.calibration");

    /// <summary>
    /// Persists a discovery report (<c>discover.report.save</c>). <paramref name="kind"/> must be
    /// one of <c>search</c>, <c>campus</c> or <c>ai_rank</c>; the core validates it and answers
    /// <c>invalid_params</c> otherwise. <paramref name="projectId"/> is omitted when blank so the
    /// core stores a project-less report.
    /// </summary>
    public DiscoveryReport SaveDiscoveryReport(
        string? projectId,
        string kind,
        string query,
        Dictionary<string, object?> payload)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(kind);
        ArgumentNullException.ThrowIfNull(query);
        ArgumentNullException.ThrowIfNull(payload);

        var parameters = new Dictionary<string, object?>
        {
            ["kind"] = kind,
            ["query"] = query,
            ["payload"] = payload
        };

        if (!string.IsNullOrWhiteSpace(projectId))
        {
            parameters["projectId"] = projectId.Trim();
        }

        var result = Invoke<DiscoveryReportSaveResult>("discover.report.save", parameters).Report
                     ?? throw new NativeCoreInvocationException(0, "discover.report.save 没有返回报告。", null);

        if (string.IsNullOrWhiteSpace(result.Id))
        {
            throw new NativeCoreInvocationException(0, "discover.report.save 没有返回报告 id。", null);
        }

        return result;
    }

    /// <summary>
    /// Runs the core's deterministic verifier for one AI task contract (<c>ai.verify</c>). The
    /// literature tasks include <c>suggestions</c> on failure in core 0.23.0; older cores omit the
    /// array and <see cref="AiVerifyResult.Suggestions"/> stays empty.
    /// </summary>
    public AiVerifyResult VerifyAiTask(string taskId, IReadOnlyDictionary<string, object?> payload)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(taskId);
        ArgumentNullException.ThrowIfNull(payload);

        return Invoke<AiVerifyResult>("ai.verify", new Dictionary<string, object?>
        {
            ["taskId"] = taskId,
            ["payload"] = payload
        });
    }

    /// <summary>
    /// Lists stored discovery reports, newest first (<c>discover.reports.list</c>).
    /// </summary>
    public DiscoveryReportList ListDiscoveryReports(string? projectId, int limit = 20)
    {
        if (limit is < 1 or > 200)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), limit, "limit must be between 1 and 200.");
        }

        var parameters = new Dictionary<string, object?>
        {
            ["limit"] = limit
        };

        if (!string.IsNullOrWhiteSpace(projectId))
        {
            parameters["projectId"] = projectId.Trim();
        }

        var raw = Invoke("discover.reports.list", parameters);

        // Documented shape is {reports:[…]}; accepting a bare array keeps the client tolerant of
        // preview builds without inventing data.
        try
        {
            if (raw.ValueKind == JsonValueKind.Array)
            {
                return new DiscoveryReportList
                {
                    Reports = raw.Deserialize<List<DiscoveryReport>>(JsonOptions) ?? []
                };
            }

            return raw.Deserialize<DiscoveryReportList>(JsonOptions) ?? new DiscoveryReportList();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 discover.reports.list 的返回结果：{ex.Message}", raw.GetRawText(), ex);
        }
    }
}
