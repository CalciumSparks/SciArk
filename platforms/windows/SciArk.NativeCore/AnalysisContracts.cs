using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>One classification label attached to a stored analysis (M8, core 0.18.0).</summary>
public sealed class AnalysisLabelRecord
{
    [JsonPropertyName("axis")]
    public string Axis { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("confidence")]
    public double Confidence { get; set; }

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;
}

/// <summary>The structured fields of one paper's analysis. Choices are validated by the core.</summary>
public sealed class PaperAnalysisRecord
{
    [JsonPropertyName("question")]
    public string Question { get; set; } = string.Empty;

    [JsonPropertyName("design")]
    public string Design { get; set; } = "unknown";

    [JsonPropertyName("sample")]
    public string Sample { get; set; } = string.Empty;

    [JsonPropertyName("stance")]
    public string Stance { get; set; } = "unclear";

    [JsonPropertyName("evidence")]
    public string Evidence { get; set; } = "unknown";

    [JsonPropertyName("replicability")]
    public string Replicability { get; set; } = "unknown";

    [JsonPropertyName("methods")]
    public List<string> Methods { get; set; } = [];

    [JsonPropertyName("findings")]
    public List<string> Findings { get; set; } = [];

    [JsonPropertyName("limitations")]
    public List<string> Limitations { get; set; } = [];

    [JsonPropertyName("missing")]
    public List<string> Missing { get; set; } = [];

    [JsonPropertyName("labels")]
    public List<AnalysisLabelRecord> Labels { get; set; } = [];

    [JsonPropertyName("confidence")]
    public double Confidence { get; set; }

    [JsonPropertyName("engine")]
    public string Engine { get; set; } = "manual";

    [JsonPropertyName("model")]
    public string Model { get; set; } = string.Empty;
}

/// <summary>A stored analysis together with the paper title captured at run time.</summary>
public sealed class StoredAnalysisRecord
{
    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    [JsonPropertyName("paperTitle")]
    public string PaperTitle { get; set; } = string.Empty;

    [JsonPropertyName("analysis")]
    public PaperAnalysisRecord Analysis { get; set; } = new();

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>analysis.get</c>; <see cref="Analysis"/> is null before the first run.</summary>
public sealed class AnalysisResult
{
    [JsonPropertyName("analysis")]
    public StoredAnalysisRecord? Analysis { get; set; }
}

/// <summary>Result of <c>analysis.list</c>, newest update first.</summary>
public sealed class AnalysisListResult
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("total")]
    public long Total { get; set; }

    [JsonPropertyName("records")]
    public List<StoredAnalysisRecord> Records { get; set; } = [];
}

/// <summary>One topic row in the coverage report.</summary>
public sealed class CoverageRowRecord
{
    [JsonPropertyName("topic")]
    public string Topic { get; set; } = string.Empty;

    [JsonPropertyName("total")]
    public long Total { get; set; }

    [JsonPropertyName("supports")]
    public long Supports { get; set; }

    [JsonPropertyName("mixed")]
    public long Mixed { get; set; }

    [JsonPropertyName("refutes")]
    public long Refutes { get; set; }

    [JsonPropertyName("unclear")]
    public long Unclear { get; set; }

    [JsonPropertyName("missingAnalysis")]
    public long MissingAnalysis { get; set; }

    [JsonPropertyName("designs")]
    public List<string> Designs { get; set; } = [];
}

/// <summary>One gap in the coverage report. Kinds: thin, no_support, weak_design, missing_analysis, no_abstract.</summary>
public sealed class CoverageGapRecord
{
    [JsonPropertyName("topic")]
    public string Topic { get; set; } = string.Empty;

    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;
}

/// <summary>Result of <c>analysis.coverage</c>: per-topic counts, gaps and the Markdown statement.</summary>
public sealed class CoverageReportRecord
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("totalPapers")]
    public long TotalPapers { get; set; }

    [JsonPropertyName("analyzed")]
    public long Analyzed { get; set; }

    [JsonPropertyName("missingAnalysis")]
    public long MissingAnalysis { get; set; }

    [JsonPropertyName("noAbstract")]
    public long NoAbstract { get; set; }

    [JsonPropertyName("rows")]
    public List<CoverageRowRecord> Rows { get; set; } = [];

    [JsonPropertyName("gaps")]
    public List<CoverageGapRecord> Gaps { get; set; } = [];

    [JsonPropertyName("markdown")]
    public string Markdown { get; set; } = string.Empty;

    [JsonPropertyName("generatedAt")]
    public string GeneratedAt { get; set; } = string.Empty;
}
