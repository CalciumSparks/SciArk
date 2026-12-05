using System;
using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// GV-1 project-level local Git (core 0.20.0). The core owns the repository path, runs the git
/// commands and records events; the wrapper only shapes camelCase parameters and contracts.
/// <para>Restore is destructive by design, so the core refuses any call without
/// <c>confirm: true</c>; <see cref="VcsRestore"/> always sends the explicit confirmation and the
/// view asks the operator through a ContentDialog before it reaches here.</para>
/// </summary>
public sealed partial class NativeCoreClient
{
    private const int VcsMinLimit = 1;
    private const int VcsMaxLimit = 200;

    /// <summary>Repository state for one project; safe to call before the first init.</summary>
    public VcsStatus VcsStatus(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<VcsStatus>("vcs.status", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        });
    }

    /// <summary>
    /// Creates the repository (and its .gitignore) and writes the first commit
    /// “初始化版本库”. Already-initialized projects return their current status unchanged.
    /// </summary>
    public VcsStatus VcsInit(string projectId, string? author = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        };
        if (!string.IsNullOrWhiteSpace(author))
        {
            parameters["author"] = author.Trim();
        }

        return Invoke<VcsStatus>("vcs.init", parameters);
    }

    /// <summary>
    /// Commits pending draft changes. With no changes the core returns
    /// <see cref="CommitResult.Created"/> = false and the current HEAD, not an error.
    /// </summary>
    public CommitResult VcsCommit(string projectId, string? message = null, string? author = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        };
        if (message is not null)
        {
            parameters["message"] = message;
        }

        if (!string.IsNullOrWhiteSpace(author))
        {
            parameters["author"] = author.Trim();
        }

        return Invoke<CommitResult>("vcs.commit", parameters);
    }

    /// <summary>Newest-first commit history, capped by <paramref name="limit"/>.</summary>
    public VcsLog VcsLog(string projectId, int limit = 50)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureVcsLimit(limit);
        return Invoke<VcsLog>("vcs.log", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        });
    }

    /// <summary>Patch text for one commit; the core caps large patches and flags the truncation.</summary>
    public VcsDiff VcsDiff(string projectId, string hash)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(hash);
        return Invoke<VcsDiff>("vcs.diff", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["hash"] = hash,
        });
    }

    /// <summary>
    /// Checks drafts out of <paramref name="hash"/>. The core commits the current state first, so
    /// newer drafts survive; never call this without an explicit user confirmation in the UI.
    /// </summary>
    public RestoreResult VcsRestore(string projectId, string hash, string? author = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(hash);
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["hash"] = hash,
            ["confirm"] = true,
        };
        if (!string.IsNullOrWhiteSpace(author))
        {
            parameters["author"] = author.Trim();
        }

        return Invoke<RestoreResult>("vcs.restore", parameters);
    }

    /// <summary>Newest-first version-control events (init / commit / restore) for one project.</summary>
    public VcsEvents VcsEvents(string projectId, int limit = 20)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        EnsureVcsLimit(limit);
        return Invoke<VcsEvents>("vcs.events", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        });
    }

    private static void EnsureVcsLimit(int limit)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(limit, VcsMinLimit);
        ArgumentOutOfRangeException.ThrowIfGreaterThan(limit, VcsMaxLimit);
    }
}
