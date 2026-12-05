using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// Portable <c>.sciarkproj</c> descriptor (format <c>sciark-project</c>, version 1), as written by
/// the legacy desktop reference app. The descriptor carries project identity only; working data stays in
/// the local SQLite database owned by the core. Protocol v1 has no "open by path" method, so the
/// Windows client reads the descriptor itself and then calls <c>projects.open</c> with its id.
/// </summary>
public sealed class ProjectFileDescriptor
{
    public const string FormatName = "sciark-project";
    public const string FileExtension = ".sciarkproj";

    [JsonPropertyName("format")]
    public string Format { get; set; } = string.Empty;

    [JsonPropertyName("version")]
    public int Version { get; set; }

    [JsonPropertyName("savedAt")]
    public string? SavedAt { get; set; }

    [JsonPropertyName("project")]
    public ProjectFileProject Project { get; set; } = new();
}

public sealed class ProjectFileProject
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

    [JsonPropertyName("stage")]
    public string Stage { get; set; } = "question";

    [JsonPropertyName("researchType")]
    public string ResearchType { get; set; } = "empirical";

    [JsonPropertyName("color")]
    public string? Color { get; set; }

    [JsonPropertyName("createdAt")]
    public string? CreatedAt { get; set; }
}

public sealed class ProjectFileException : Exception
{
    public ProjectFileException(string message) : base(message)
    {
    }

    public ProjectFileException(string message, Exception inner) : base(message, inner)
    {
    }
}

/// <summary>Reads and validates <c>.sciarkproj</c> descriptors without touching the database.</summary>
public static class ProjectFileReader
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true
    };

    public static ProjectFileDescriptor Read(string filePath)
    {
        if (string.IsNullOrWhiteSpace(filePath))
        {
            throw new ProjectFileException("没有选择课题文件。");
        }

        string raw;
        try
        {
            raw = File.ReadAllText(filePath);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new ProjectFileException($"无法读取课题文件：{ex.Message}", ex);
        }

        ProjectFileDescriptor? descriptor;
        try
        {
            descriptor = JsonSerializer.Deserialize<ProjectFileDescriptor>(raw, JsonOptions);
        }
        catch (JsonException ex)
        {
            throw new ProjectFileException($"课题文件不是合法 JSON：{ex.Message}", ex);
        }

        if (descriptor is null)
        {
            throw new ProjectFileException("课题文件为空。");
        }

        if (!string.Equals(descriptor.Format, ProjectFileDescriptor.FormatName, StringComparison.Ordinal))
        {
            throw new ProjectFileException("这不是 SciArk 课题文件（缺少 sciark-project 标记）。");
        }

        if (string.IsNullOrWhiteSpace(descriptor.Project.Id) || string.IsNullOrWhiteSpace(descriptor.Project.Title))
        {
            throw new ProjectFileException("课题文件缺少必要的 id 或标题。");
        }

        descriptor.Project.Title = descriptor.Project.Title.Trim();
        return descriptor;
    }
}
