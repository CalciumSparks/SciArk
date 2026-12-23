using System;
using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// LG-1 long-form planning (core 0.21.0). The core stores the blueprint and the digest ledger and
/// owns every number; this wrapper only shapes camelCase parameters and reads the contracts.
/// <para>Every write is a plan edit: <c>longform.build</c> derives chapters from the newest draft,
/// <c>longform.chapter</c> is a partial chapter update, and <c>longform.digest</c> appends a
/// checkpoint. None of them writes prose.</para>
/// </summary>
public sealed partial class NativeCoreClient
{
    private const int LongformMinDigestLimit = 1;
    private const int LongformMaxDigestLimit = 100;

    /// <summary>The stored plan for one project; <see cref="LongformBlueprintResult.Blueprint"/> is null when unbuilt.</summary>
    public LongformBlueprintResult LongformGet(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<LongformBlueprintResult>("longform.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        });
    }

    /// <summary>
    /// Builds a deterministic plan from the newest draft's sections: one chapter per section, one
    /// <c>main</c> volume, a target of twice the section length and a fixed 5/3/1 budget. An empty
    /// draft still yields a single 正文 chapter, so this never fails for a missing draft.
    /// </summary>
    public LongformBlueprintResult LongformBuild(string projectId, string? title = null, string? draftId = null, int? targetWords = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        };
        if (!string.IsNullOrWhiteSpace(title))
        {
            parameters["title"] = title.Trim();
        }
        if (!string.IsNullOrWhiteSpace(draftId))
        {
            parameters["draftId"] = draftId.Trim();
        }
        if (targetWords is { } target)
        {
            if (target is < 100 or > 200_000)
            {
                throw new ArgumentOutOfRangeException(nameof(targetWords), target, "targetWords must be between 100 and 200000.");
            }
            parameters["targetWords"] = target;
        }

        return Invoke<LongformBlueprintResult>("longform.build", parameters);
    }

    /// <summary>Plan totals, plan percent and the resume pointer; unbuilt plans report zeroes.</summary>
    public SciArk.NativeCore.LongformProgress LongformProgress(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<SciArk.NativeCore.LongformProgress>("longform.progress", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        });
    }

    /// <summary>Newest-first checkpoints, optionally filtered to one chapter.</summary>
    public LongformDigestsResult LongformDigests(string projectId, string? chapterId = null, int limit = 20)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureLongformDigestLimit(limit);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        };
        if (!string.IsNullOrWhiteSpace(chapterId))
        {
            parameters["chapterId"] = chapterId.Trim();
        }

        return Invoke<LongformDigestsResult>("longform.digests", parameters);
    }

    /// <summary>
    /// Appends an immutable checkpoint. <paramref name="words"/> only raises the chapter's stored
    /// count (the core takes the larger value) and <paramref name="markDone"/> is the only thing that
    /// moves the chapter to <c>done</c>; neither rewrites draft text.
    /// </summary>
    public LongformDigestResult LongformDigest(
        string projectId,
        string chapterId,
        string summary,
        int citations,
        int words,
        bool markDone)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(chapterId);
        ArgumentException.ThrowIfNullOrWhiteSpace(summary);
        ArgumentOutOfRangeException.ThrowIfNegative(citations);
        ArgumentOutOfRangeException.ThrowIfNegative(words);

        return Invoke<LongformDigestResult>("longform.digest", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["chapterId"] = chapterId,
            ["summary"] = summary.Trim(),
            ["citations"] = citations,
            ["words"] = words,
            ["markDone"] = markDone,
        });
    }

    /// <summary>
    /// Partial update of one chapter. Omitted fields keep their stored values; <paramref name="status"/>
    /// must be <c>planned</c>, <c>drafting</c> or <c>done</c>.
    /// </summary>
    public LongformChapterResult LongformChapter(
        string projectId,
        string chapterId,
        string status,
        int? targetWords = null,
        string? purpose = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(chapterId);
        ArgumentException.ThrowIfNullOrWhiteSpace(status);

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["chapterId"] = chapterId,
            ["status"] = status.Trim(),
        };
        if (targetWords is { } target)
        {
            parameters["targetWords"] = target;
        }

        if (!string.IsNullOrWhiteSpace(purpose))
        {
            parameters["purpose"] = purpose.Trim();
        }

        return Invoke<SciArk.NativeCore.LongformChapterResult>("longform.chapter", parameters);
    }

    private static void EnsureLongformDigestLimit(int limit)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(limit, LongformMinDigestLimit);
        ArgumentOutOfRangeException.ThrowIfGreaterThan(limit, LongformMaxDigestLimit);
    }
}
