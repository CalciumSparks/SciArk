using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>One literature source's full-text acquisition capability (M7, core 0.17.0).</summary>
public sealed class FullTextSourceCapability
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("campus")]
    public bool Campus { get; set; }

    [JsonPropertyName("access")]
    public string Access { get; set; } = string.Empty;

    [JsonPropertyName("acquisition")]
    public string Acquisition { get; set; } = string.Empty;

    [JsonPropertyName("note")]
    public string Note { get; set; } = string.Empty;
}

/// <summary>Result of <c>fulltext.capabilities</c>.</summary>
public sealed class FullTextCapabilities
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("minChars")]
    public int MinChars { get; set; }

    [JsonPropertyName("maxChars")]
    public int MaxChars { get; set; }

    [JsonPropertyName("sources")]
    public List<FullTextSourceCapability> Sources { get; set; } = [];
}

/// <summary>One paper's full-text ledger record, without the text.</summary>
public sealed class FullTextRecord
{
    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    [JsonPropertyName("state")]
    public string State { get; set; } = string.Empty;

    [JsonPropertyName("acquisition")]
    public string Acquisition { get; set; } = string.Empty;

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    [JsonPropertyName("url")]
    public string Url { get; set; } = string.Empty;

    [JsonPropertyName("sha256")]
    public string Sha256 { get; set; } = string.Empty;

    [JsonPropertyName("bytes")]
    public long Bytes { get; set; }

    [JsonPropertyName("pages")]
    public long Pages { get; set; }

    [JsonPropertyName("chars")]
    public long Chars { get; set; }

    [JsonPropertyName("errorCode")]
    public string ErrorCode { get; set; } = string.Empty;

    [JsonPropertyName("errorMessage")]
    public string ErrorMessage { get; set; } = string.Empty;

    [JsonPropertyName("attempts")]
    public long Attempts { get; set; }

    [JsonPropertyName("fetchedAt")]
    public string? FetchedAt { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>fulltext.get</c>; <see cref="Record"/> is null before the first try.</summary>
public sealed class FullTextRecordResult
{
    [JsonPropertyName("record")]
    public FullTextRecord? Record { get; set; }
}

/// <summary>Result of <c>fulltext.list</c>, newest update first.</summary>
public sealed class FullTextListResult
{
    [JsonPropertyName("records")]
    public List<FullTextRecord> Records { get; set; } = [];
}

/// <summary>One fetch attempt.</summary>
public sealed class FullTextAttempt
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    [JsonPropertyName("attempt")]
    public long Attempt { get; set; }

    [JsonPropertyName("outcome")]
    public string Outcome { get; set; } = string.Empty;

    [JsonPropertyName("httpStatus")]
    public long? HttpStatus { get; set; }

    [JsonPropertyName("url")]
    public string Url { get; set; } = string.Empty;

    [JsonPropertyName("errorCode")]
    public string ErrorCode { get; set; } = string.Empty;

    [JsonPropertyName("note")]
    public string Note { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>fulltext.attempts</c>, newest first.</summary>
public sealed class FullTextAttemptsResult
{
    [JsonPropertyName("attempts")]
    public List<FullTextAttempt> Attempts { get; set; } = [];
}
