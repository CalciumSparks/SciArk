using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>One campus adapter row returned by <c>campus.calibration</c> (core 0.23.0).</summary>
public sealed class CampusCalibrationPlatform
{
    [JsonPropertyName("adapter")]
    public string Adapter { get; set; } = string.Empty;

    [JsonPropertyName("database")]
    public string Database { get; set; } = string.Empty;

    [JsonPropertyName("fixture")]
    public string Fixture { get; set; } = string.Empty;

    [JsonPropertyName("rowsSelector")]
    public string RowsSelector { get; set; } = string.Empty;

    /// <summary>template | entry-only</summary>
    [JsonPropertyName("entryMode")]
    public string EntryMode { get; set; } = string.Empty;

    [JsonPropertyName("calibrated")]
    public bool Calibrated { get; set; }

    [JsonPropertyName("calibrationNotes")]
    public string CalibrationNotes { get; set; } = string.Empty;
}

/// <summary>Result of <c>campus.calibration</c> (core 0.23.0).</summary>
public sealed class CampusCalibrationResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("platforms")]
    public List<CampusCalibrationPlatform> Platforms { get; set; } = [];
}

/// <summary>A saved discovery report (<c>discover.report.save</c> / <c>discover.reports.list</c>).</summary>
public sealed class DiscoveryReport
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string? ProjectId { get; set; }

    /// <summary>search | campus | ai_rank</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("query")]
    public string Query { get; set; } = string.Empty;

    [JsonPropertyName("payload")]
    public JsonElement Payload { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>discover.report.save</c>: the stored report.</summary>
public sealed class DiscoveryReportSaveResult
{
    [JsonPropertyName("report")]
    public DiscoveryReport Report { get; set; } = new();
}

/// <summary>Result of <c>discover.reports.list</c>.</summary>
public sealed class DiscoveryReportList
{
    [JsonPropertyName("reports")]
    public List<DiscoveryReport> Reports { get; set; } = [];
}

/// <summary>One <c>ai.verify</c> violation (<c>code</c> + optional <c>detail</c>).</summary>
public sealed class AiVerifyViolation
{
    [JsonPropertyName("code")]
    public string Code { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;
}

/// <summary>
/// Result of <c>ai.verify</c> for deterministic AI task contracts. <see cref="Suggestions"/> carries
/// Chinese repair hints for <c>literature.expand</c> and <c>literature.rank</c> (core 0.23.0); older
/// cores omit it and the list stays empty.
/// </summary>
public sealed class AiVerifyResult
{
    [JsonPropertyName("taskId")]
    public string TaskId { get; set; } = string.Empty;

    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("citations")]
    public List<int> Citations { get; set; } = [];

    [JsonPropertyName("invalidCitations")]
    public List<string> InvalidCitations { get; set; } = [];

    [JsonPropertyName("violations")]
    public List<AiVerifyViolation> Violations { get; set; } = [];

    [JsonPropertyName("suggestions")]
    public List<string> Suggestions { get; set; } = [];
}
