using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// Wire types from <c>protocol/native-core-v1.md</c>. Property names are camelCase on the wire
/// and mapped explicitly so a future contract revision is a deliberate change.
/// </summary>
public sealed class ProjectSummary
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("field")]
    public string Field { get; set; } = string.Empty;

    [JsonPropertyName("question")]
    public string Question { get; set; } = string.Empty;

    [JsonPropertyName("summary")]
    public string Summary { get; set; } = string.Empty;

    /// <summary>empirical | review | theoretical | secondary | case</summary>
    [JsonPropertyName("researchType")]
    public string ResearchType { get; set; } = "empirical";

    /// <summary>question | literature | design | data | writing | done</summary>
    [JsonPropertyName("stage")]
    public string Stage { get; set; } = "question";

    [JsonPropertyName("filePath")]
    public string? FilePath { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class CoreSettings
{
    [JsonPropertyName("theme")]
    public string Theme { get; set; } = "voyage";

    [JsonPropertyName("locale")]
    public string Locale { get; set; } = "zh-CN";

    [JsonPropertyName("onboarded")]
    public bool Onboarded { get; set; }
}

public sealed class BootstrapResult
{
    [JsonPropertyName("projects")]
    public List<ProjectSummary> Projects { get; set; } = [];

    [JsonPropertyName("settings")]
    public CoreSettings Settings { get; set; } = new();

    [JsonPropertyName("dataDir")]
    public string DataDir { get; set; } = string.Empty;
}

public sealed class CoreVersionInfo
{
    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("contract")]
    public int Contract { get; set; }
}

/// <summary>Parameters for <c>projects.create</c>.</summary>
public sealed class CreateProjectRequest
{
    public string Title { get; set; } = string.Empty;
    public string Field { get; set; } = string.Empty;
    public string Question { get; set; } = string.Empty;
    public string Summary { get; set; } = string.Empty;
    public string ResearchType { get; set; } = "empirical";
    public string Stage { get; set; } = "question";
}
