using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 13 (0.37.0) contracts: chat sessions, paper governance, redaction wordlist, print HTML.

public sealed class ChatSessionDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("mode")] public string Mode { get; set; } = "answer";
}

public static class Phase13Rules
{
    public const int MaxRedactionTerms = 200;

    public static bool IsValidSessionMode(string mode) =>
        mode.Trim().ToLowerInvariant() is "answer" or "explain";
}
