using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 11 (0.35.0) contracts: SRS practice cards and block-level note edit suggestions.

public sealed class PracticeCardDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("sourceType")] public string SourceType { get; set; } = string.Empty;
    [JsonPropertyName("sourceId")] public string SourceId { get; set; } = string.Empty;
    [JsonPropertyName("front")] public string Front { get; set; } = string.Empty;
    [JsonPropertyName("back")] public string Back { get; set; } = string.Empty;
    [JsonPropertyName("dueAt")] public string DueAt { get; set; } = string.Empty;
    [JsonPropertyName("intervalDays")] public int IntervalDays { get; set; } = 1;
    [JsonPropertyName("ease")] public double Ease { get; set; } = 2.5;
    [JsonPropertyName("lapses")] public int Lapses { get; set; }
    [JsonPropertyName("sourceStale")] public bool SourceStale { get; set; }
}

public static class Phase11Rules
{
    public static bool IsValidRating(string rating) =>
        rating.Trim().ToLowerInvariant() is "again" or "hard" or "good" or "easy" or "1" or "2" or "3" or "4";
}
