using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// Phase 8 (0.32.0) contracts: cross-model adversarial review and local workflow checkpoints.

public sealed class WorkflowOptionDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("label")] public string Label { get; set; } = string.Empty;
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;
    [JsonPropertyName("recommended")] public bool Recommended { get; set; }
}

public sealed class WorkflowStepSpecDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("group")] public string Group { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public string Summary { get; set; } = string.Empty;
    [JsonPropertyName("options")] public List<WorkflowOptionDto> Options { get; set; } = [];
}

public sealed class WorkflowTemplateDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("description")] public string Description { get; set; } = string.Empty;
    [JsonPropertyName("steps")] public List<WorkflowStepSpecDto> Steps { get; set; } = [];
}

public sealed class StepArtifactVersionDto
{
    [JsonPropertyName("attempt")] public int Attempt { get; set; }
    [JsonPropertyName("at")] public string At { get; set; } = string.Empty;
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public string Summary { get; set; } = string.Empty;
    [JsonPropertyName("selectedOption")] public string? SelectedOption { get; set; }
    [JsonPropertyName("profileId")] public string? ProfileId { get; set; }
}

public sealed class WorkflowStepStateDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("title")] public string Title { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public string Kind { get; set; } = string.Empty;
    [JsonPropertyName("group")] public string Group { get; set; } = string.Empty;
    [JsonPropertyName("summary")] public string Summary { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = "pending";
    [JsonPropertyName("attempt")] public int Attempt { get; set; } = 1;
    [JsonPropertyName("note")] public string Note { get; set; } = string.Empty;
    [JsonPropertyName("profileId")] public string? ProfileId { get; set; }
    [JsonPropertyName("selectedOption")] public string? SelectedOption { get; set; }
    [JsonPropertyName("options")] public List<WorkflowOptionDto> Options { get; set; } = [];
    [JsonPropertyName("artifacts")] public List<StepArtifactVersionDto> Artifacts { get; set; } = [];
}

public sealed class WorkflowRunDto
{
    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("projectId")] public string ProjectId { get; set; } = string.Empty;
    [JsonPropertyName("templateId")] public string TemplateId { get; set; } = string.Empty;
    [JsonPropertyName("status")] public string Status { get; set; } = string.Empty;
    [JsonPropertyName("currentStep")] public int CurrentStep { get; set; }
    [JsonPropertyName("steps")] public List<WorkflowStepStateDto> Steps { get; set; } = [];
}

public static class AdversarialReviewRules
{
    /// <summary>Reject independent adversarial review when executor and reviewer share model + host.</summary>
    public static bool AreIndependent(
        string executorTransport,
        string executorBaseUrl,
        string executorModel,
        string reviewerTransport,
        string reviewerBaseUrl,
        string reviewerModel)
    {
        if (string.Equals(reviewerTransport, "local-cli", StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }
        return !string.Equals(executorTransport.Trim(), reviewerTransport.Trim(), StringComparison.OrdinalIgnoreCase)
            || !string.Equals(executorBaseUrl.Trim().TrimEnd('/'), reviewerBaseUrl.Trim().TrimEnd('/'), StringComparison.OrdinalIgnoreCase)
            || !string.Equals(executorModel.Trim(), reviewerModel.Trim(), StringComparison.OrdinalIgnoreCase);
    }
}
