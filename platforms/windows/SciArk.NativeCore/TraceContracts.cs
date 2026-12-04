using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>One connector entry from `connector.registry`.</summary>
public sealed class ConnectorSpecRecord
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("mode")]
    public string Mode { get; set; } = string.Empty;

    [JsonPropertyName("requiresConfirmation")]
    public bool RequiresConfirmation { get; set; }

    [JsonPropertyName("requiresAccount")]
    public bool RequiresAccount { get; set; }

    [JsonPropertyName("lines")]
    public List<string> Lines { get; set; } = [];

    [JsonPropertyName("boundary")]
    public string Boundary { get; set; } = string.Empty;
}

/// <summary>`connector.registry` result.</summary>
public sealed class ConnectorRegistryResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("connectors")]
    public List<ConnectorSpecRecord> Connectors { get; set; } = [];
}

/// <summary>One recorded connector audit event.</summary>
public sealed class ConnectorEventRecord
{
    [JsonPropertyName("eventId")]
    public string EventId { get; set; } = string.Empty;

    [JsonPropertyName("connectorId")]
    public string ConnectorId { get; set; } = string.Empty;

    [JsonPropertyName("action")]
    public string Action { get; set; } = string.Empty;

    [JsonPropertyName("target")]
    public string Target { get; set; } = string.Empty;

    [JsonPropertyName("paramsSummary")]
    public string ParamsSummary { get; set; } = string.Empty;

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("userConfirmed")]
    public bool UserConfirmed { get; set; }

    [JsonPropertyName("resultPath")]
    public string? ResultPath { get; set; }

    [JsonPropertyName("errorCode")]
    public string? ErrorCode { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>`connector.events` result.</summary>
public sealed class ConnectorEventsResult
{
    [JsonPropertyName("events")]
    public List<ConnectorEventRecord> Events { get; set; } = [];
}

/// <summary>One run or connector entry of `trace.timeline`.</summary>
public sealed class TimelineEntryRecord
{
    [JsonPropertyName("entryType")]
    public string EntryType { get; set; } = string.Empty;

    [JsonPropertyName("at")]
    public string At { get; set; } = string.Empty;

    [JsonPropertyName("refId")]
    public string RefId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;
}

/// <summary>`trace.timeline` result.</summary>
public sealed class TimelineResult
{
    [JsonPropertyName("entries")]
    public List<TimelineEntryRecord> Entries { get; set; } = [];
}
