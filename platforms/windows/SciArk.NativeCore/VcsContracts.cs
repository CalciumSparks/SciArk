using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// GV-1 local Git contract (core 0.20.0). One repository per project, created by the core under
// the data directory; every call takes projectId and the core decides the path. Wire names are
// camelCase. Optional strings are null when the core has no value (uninitialized repo, missing
// HEAD), so the UI can distinguish "no value" from "empty value".

/// <summary>State of a project's local repository as reported by <c>vcs.status</c>.</summary>
public sealed class VcsStatus
{
    /// <summary>Always <c>sciark-vcs@1</c> for this contract version.</summary>
    [JsonPropertyName("schema")]
    public string Schema { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    /// <summary>Absolute path of the repository directory (valid before the first init too).</summary>
    [JsonPropertyName("repoPath")]
    public string RepoPath { get; set; } = string.Empty;

    /// <summary>False when no usable <c>git</c> executable was found; nothing else can be done then.</summary>
    [JsonPropertyName("gitAvailable")]
    public bool GitAvailable { get; set; }

    [JsonPropertyName("initialized")]
    public bool Initialized { get; set; }

    [JsonPropertyName("branch")]
    public string? Branch { get; set; }

    /// <summary>Full hash of HEAD, null for an empty/uninitialized repository.</summary>
    [JsonPropertyName("head")]
    public string? Head { get; set; }

    [JsonPropertyName("headShort")]
    public string? HeadShort { get; set; }

    [JsonPropertyName("headMessage")]
    public string? HeadMessage { get; set; }

    /// <summary>ISO-8601 timestamp of the HEAD commit.</summary>
    [JsonPropertyName("headAt")]
    public string? HeadAt { get; set; }

    /// <summary>True when tracked files or untracked drafts differ from HEAD.</summary>
    [JsonPropertyName("dirty")]
    public bool Dirty { get; set; }

    /// <summary>Commit count reachable from HEAD.</summary>
    [JsonPropertyName("commits")]
    public int Commits { get; set; }
}

/// <summary>One commit in the project's history.</summary>
public sealed class CommitEntry
{
    [JsonPropertyName("hash")]
    public string Hash { get; set; } = string.Empty;

    [JsonPropertyName("shortHash")]
    public string ShortHash { get; set; } = string.Empty;

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;

    [JsonPropertyName("author")]
    public string Author { get; set; } = string.Empty;

    /// <summary>ISO-8601 author timestamp.</summary>
    [JsonPropertyName("at")]
    public string At { get; set; } = string.Empty;
}

/// <summary>Result of <c>vcs.commit</c>; <see cref="Created"/> is false when nothing changed.</summary>
public sealed class CommitResult
{
    [JsonPropertyName("created")]
    public bool Created { get; set; }

    /// <summary>The new commit, or the current HEAD when nothing was committed.</summary>
    [JsonPropertyName("commit")]
    public CommitEntry? Commit { get; set; }
}

/// <summary>Result of <c>vcs.log</c>, newest first.</summary>
public sealed class VcsLog
{
    [JsonPropertyName("commits")]
    public List<CommitEntry> Commits { get; set; } = [];
}

/// <summary>Patch text for one commit; <see cref="Truncated"/> marks a capped patch.</summary>
public sealed class VcsDiff
{
    [JsonPropertyName("hash")]
    public string Hash { get; set; } = string.Empty;

    [JsonPropertyName("patch")]
    public string Patch { get; set; } = string.Empty;

    [JsonPropertyName("truncated")]
    public bool Truncated { get; set; }
}

/// <summary>
/// Result of <c>vcs.restore</c>. The core commits the current state (safety commit) before it
/// checks out drafts from the target commit, so a restore never loses newer drafts.
/// </summary>
public sealed class RestoreResult
{
    [JsonPropertyName("restored")]
    public bool Restored { get; set; }

    /// <summary>The commit that was checked out.</summary>
    [JsonPropertyName("hash")]
    public string Hash { get; set; } = string.Empty;

    /// <summary>Number of drafts written back from the commit.</summary>
    [JsonPropertyName("drafts")]
    public int Drafts { get; set; }

    /// <summary>Commit made from the pre-restore state, so the restore itself is reversible.</summary>
    [JsonPropertyName("safetyCommit")]
    public CommitEntry? SafetyCommit { get; set; }

    /// <summary>Commit recording the restored state, when the core created one.</summary>
    [JsonPropertyName("commit")]
    public CommitEntry? Commit { get; set; }
}

/// <summary>One entry of the project's version-control event log.</summary>
public sealed class VcsEvent
{
    [JsonPropertyName("eventId")]
    public string EventId { get; set; } = string.Empty;

    /// <summary><c>init</c> / <c>commit</c> / <c>restore</c>; unknown kinds pass through.</summary>
    [JsonPropertyName("kind")]
    public string Kind { get; set; } = string.Empty;

    [JsonPropertyName("hash")]
    public string? Hash { get; set; }

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;

    /// <summary>ISO-8601 timestamp.</summary>
    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>vcs.events</c>, newest first.</summary>
public sealed class VcsEvents
{
    [JsonPropertyName("events")]
    public List<VcsEvent> Events { get; set; } = [];
}
