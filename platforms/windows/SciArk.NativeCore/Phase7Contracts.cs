using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 7 (0.31.0) contracts: three-layer auditable memory, local Markdown skill library,
// and structured clarification responses.

public sealed class MemoryEntryDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("layer")] public string Layer { get; set; } = "L1";
    [JsonPropertyName("surface")] public string Surface { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("content")] public string Content { get; set; } = string.Empty;
    [JsonPropertyName("sourceRefs")] public List<string> SourceRefs { get; set; } = [];
    [JsonPropertyName("fingerprint")] public string Fingerprint { get; set; } = string.Empty;
    [JsonPropertyName("pinned")] public bool Pinned { get; set; }
    [JsonPropertyName("createdAt")] public string CreatedAt { get; set; } = string.Empty;
    [JsonPropertyName("updatedAt")] public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class MemoryListResult
{
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("entries")] public List<MemoryEntryDto> Entries { get; set; } = [];
    [JsonPropertyName("count")] public int Count { get; set; }
    [JsonPropertyName("changed")] public int Changed { get; set; }
    [JsonPropertyName("refreshed")] public int Refreshed { get; set; }
}

public sealed class MemoryExportResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("format")] public string Format { get; set; } = "json";
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("markdown")] public string? Markdown { get; set; }
    [JsonPropertyName("entries")] public List<MemoryEntryDto>? Entries { get; set; }
}

public sealed class SkillRecordDto
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("description")] public string Description { get; set; } = string.Empty;
    [JsonPropertyName("tags")] public List<string> Tags { get; set; } = [];
    [JsonPropertyName("allowedTools")] public List<string> AllowedTools { get; set; } = [];
    [JsonPropertyName("body")] public string Body { get; set; } = string.Empty;
    [JsonPropertyName("builtin")] public bool Builtin { get; set; }
    [JsonPropertyName("executable")] public bool Executable { get; set; }
}

public sealed class SkillListResult
{
    [JsonPropertyName("schema")] public string Schema { get; set; } = string.Empty;
    [JsonPropertyName("skills")] public List<SkillRecordDto> Skills { get; set; } = [];
    [JsonPropertyName("count")] public int Count { get; set; }
    [JsonPropertyName("executable")] public bool Executable { get; set; }
}

public sealed class SkillValidateResult
{
    [JsonPropertyName("ok")] public bool Ok { get; set; }
    [JsonPropertyName("errors")] public List<string> Errors { get; set; } = [];
    [JsonPropertyName("executable")] public bool Executable { get; set; }
}

public sealed class ClarifyQuestionDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("question")] public string Question { get; set; } = string.Empty;
    [JsonPropertyName("options")] public List<string> Options { get; set; } = [];
}

public sealed class ClarifyResponseDto
{
    [JsonPropertyName("needClarification")] public bool NeedClarification { get; set; }
    [JsonPropertyName("questions")] public List<ClarifyQuestionDto> Questions { get; set; } = [];
}
