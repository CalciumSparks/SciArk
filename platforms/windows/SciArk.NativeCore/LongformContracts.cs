using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// LG-1 long-form planning contracts (core 0.21.0). A blueprint is a deterministic plan derived
// from the project's newest draft: one volume, one chapter per draft section, an evidence budget
// per chapter. Digests are append-only checkpoints. Nothing here is prose, and the core never
// invents a section, a citation or a result. Wire names are camelCase; `draftId`, `blueprint` and
// `nextChapter` are absent (not null) when the core has no value.

/// <summary>Evidence budget of one chapter: how many papers, citations and figures it allows.</summary>
public sealed class LongformEvidenceBudget
{
    [JsonPropertyName("papers")]
    public int Papers { get; set; }

    [JsonPropertyName("citations")]
    public int Citations { get; set; }

    [JsonPropertyName("figures")]
    public int Figures { get; set; }
}

/// <summary>One volume (part) of the plan. Core-built plans always use a single <c>main</c> volume.</summary>
public sealed class LongformVolume
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }
}

/// <summary>
/// One chapter contract. <see cref="SectionKey"/> links it to a draft section and may be empty for a
/// plan that is not tied to a draft. <see cref="Status"/> is <c>planned</c>, <c>drafting</c> or
/// <c>done</c>.
/// </summary>
public sealed class LongformChapter
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("order")]
    public int Order { get; set; }

    [JsonPropertyName("volumeId")]
    public string VolumeId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("sectionKey")]
    public string SectionKey { get; set; } = string.Empty;

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("contract")]
    public LongformEvidenceBudget Contract { get; set; } = new();

    [JsonPropertyName("purpose")]
    public string Purpose { get; set; } = string.Empty;

    [JsonPropertyName("note")]
    public string Note { get; set; } = string.Empty;

    /// <summary>Last word count the plan knows about; only a digest raises it.</summary>
    [JsonPropertyName("words")]
    public int Words { get; set; }
}

/// <summary>The stored plan as returned by <c>longform.get</c> / <c>longform.build</c>.</summary>
public sealed class LongformBlueprint
{
    /// <summary>Always <c>sciark-longform@1</c> for this contract version.</summary>
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    /// <summary>Draft the chapters were derived from; absent when the plan is not tied to one.</summary>
    [JsonPropertyName("draftId")]
    public string? DraftId { get; set; }

    [JsonPropertyName("volumes")]
    public List<LongformVolume> Volumes { get; set; } = [];

    [JsonPropertyName("chapters")]
    public List<LongformChapter> Chapters { get; set; } = [];

    [JsonPropertyName("generatedAt")]
    public string GeneratedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>longform.get</c>; <see cref="Blueprint"/> is null before the first build.</summary>
public sealed class LongformBlueprintResult
{
    [JsonPropertyName("blueprint")]
    public LongformBlueprint? Blueprint { get; set; }
}

/// <summary>Resume pointer: the first chapter that is not <c>done</c>.</summary>
public sealed class LongformNextChapter
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("volumeId")]
    public string VolumeId { get; set; } = string.Empty;

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }
}

/// <summary>
/// Result of <c>longform.progress</c>: plan totals, plan percent and the resume pointer. An unbuilt
/// plan reports <see cref="Built"/> false and zeroed counters.
/// </summary>
public sealed class LongformProgress
{
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("built")]
    public bool Built { get; set; }

    [JsonPropertyName("chapters")]
    public int Chapters { get; set; }

    [JsonPropertyName("planned")]
    public int Planned { get; set; }

    [JsonPropertyName("drafting")]
    public int Drafting { get; set; }

    [JsonPropertyName("done")]
    public int Done { get; set; }

    [JsonPropertyName("words")]
    public int Words { get; set; }

    [JsonPropertyName("targetWords")]
    public int TargetWords { get; set; }

    /// <summary>Plan progress, clamped to 0..100 by the core; not a manuscript-quality claim.</summary>
    [JsonPropertyName("percent")]
    public int Percent { get; set; }

    /// <summary>Sum of every chapter's contract, not a verified count of papers.</summary>
    [JsonPropertyName("evidence")]
    public LongformEvidenceBudget Evidence { get; set; } = new();

    [JsonPropertyName("nextChapter")]
    public LongformNextChapter? NextChapter { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>One append-only chapter checkpoint.</summary>
public sealed class LongformDigest
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("chapterId")]
    public string ChapterId { get; set; } = string.Empty;

    [JsonPropertyName("summary")]
    public string Summary { get; set; } = string.Empty;

    [JsonPropertyName("citations")]
    public int Citations { get; set; }

    [JsonPropertyName("words")]
    public int Words { get; set; }

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>longform.digests</c>, newest first.</summary>
public sealed class LongformDigestsResult
{
    [JsonPropertyName("digests")]
    public List<LongformDigest> Digests { get; set; } = [];
}

/// <summary>
/// Result of <c>longform.digest</c>: the new checkpoint plus the chapter as it now stands (its word
/// count may have been raised and its status may have moved to <c>done</c>).
/// </summary>
public sealed class LongformDigestResult
{
    [JsonPropertyName("digest")]
    public LongformDigest Digest { get; set; } = new();

    [JsonPropertyName("chapter")]
    public LongformChapter Chapter { get; set; } = new();

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>longform.chapter</c>: the updated chapter and the plan's new timestamp.</summary>
public sealed class LongformChapterResult
{
    [JsonPropertyName("chapter")]
    public LongformChapter Chapter { get; set; } = new();

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}
