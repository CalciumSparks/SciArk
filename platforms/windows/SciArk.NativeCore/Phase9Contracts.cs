using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 9 (0.33.0) contracts: research plan calendar, read-only replay, and figure pack revisions.

public sealed class PlanItemDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = "task";
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("dueAt")] public string DueAt { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = "open";
    [JsonPropertyName("linkedTarget")] public string LinkedTarget { get; set; } = string.Empty;
    [JsonPropertyName("notes")] public string Notes { get; set; } = string.Empty;
}

public sealed class FigureRevisionDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("figureId")] public string FigureId { get; set; } = string.Empty;
    [JsonPropertyName("version")] public int Version { get; set; }
    [JsonPropertyName("item")] public string Item { get; set; } = string.Empty;
    [JsonPropertyName("anchor")] public string Anchor { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = "open";
}

public sealed class FigurePackExportDto
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("sha256")] public string Sha256 { get; set; } = string.Empty;
    [JsonPropertyName("bytes")] public int Bytes { get; set; }
}
