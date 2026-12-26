using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 10 (0.34.0) contracts: screening/PRISMA, deliverables export, and 10-item LaTeX lint.

public sealed class ScreeningDecisionDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("paperKey")] public string PaperKey { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("authors")] public string Authors { get; set; } = string.Empty;
    [JsonPropertyName("year")] public string Year { get; set; } = string.Empty;
    [JsonPropertyName("doi")] public string Doi { get; set; } = string.Empty;
    [JsonPropertyName("source")] public string Source { get; set; } = string.Empty;
    [JsonPropertyName("stage")] public string Stage { get; set; } = "title_abstract";
    [JsonPropertyName("decision")] public string Decision { get; set; } = "maybe";
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;
    [JsonPropertyName("notes")] public string Notes { get; set; } = string.Empty;
}

public sealed class DeliverableTemplateDto
{
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("formats")] public List<string> Formats { get; set; } = [];
}

public sealed class LatexLintFindingDto
{
    [JsonPropertyName("rule")] public string Rule { get; set; } = string.Empty;
    [JsonPropertyName("severity")] public string Severity { get; set; } = "warn";
    [JsonPropertyName("line")] public int Line { get; set; }
    [JsonPropertyName("message")] public string Message { get; set; } = string.Empty;
}

public static class Phase10Rules
{
    public static bool IsValidStage(string stage) =>
        stage.Trim().ToLowerInvariant() is "title_abstract" or "fulltext";

    public static bool IsValidDecision(string decision) =>
        decision.Trim().ToLowerInvariant() is "include" or "exclude" or "maybe";

    public static bool IsValidDeliverableKind(string kind) =>
        kind.Trim().ToLowerInvariant() is
            "research-report" or "policy-brief" or "systematic-review"
            or "response-letter" or "evidence-table" or "submission-pack";
}
