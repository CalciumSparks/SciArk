using System;
using System.Globalization;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>Display helpers shared by the version-control list items; wire values may be null.</summary>
public static class VcsText
{
    public const string Empty = "—";

    public static string ShortHash(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return Empty;
        }

        var trimmed = value.Trim();
        return trimmed.Length <= 8 ? trimmed : trimmed[..8];
    }

    public static string Author(string? value) =>
        string.IsNullOrWhiteSpace(value) ? "未知作者" : value.Trim();

    public static string CommitMessage(string? value) =>
        string.IsNullOrWhiteSpace(value) ? "（无提交说明）" : value.Trim();

    public static string EventMessage(string? value) =>
        string.IsNullOrWhiteSpace(value) ? "（无事件说明）" : value.Trim();

    public static string Time(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return Empty;
        }

        return DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out var stamp)
            ? stamp.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture)
            : value;
    }

    /// <summary>Maps the core's event kind to a short Chinese label; unknown kinds pass through.</summary>
    public static string Kind(string? value) => value?.Trim() switch
    {
        "init" => "初始化",
        "commit" => "提交",
        "restore" => "恢复",
        null or "" => "事件",
        var other => other,
    };
}

/// <summary>One row of the commit history list.</summary>
public sealed class VcsCommitItem
{
    public VcsCommitItem(CommitEntry entry)
    {
        Hash = entry.Hash;
        HashShort = VcsText.ShortHash(entry.ShortHash.Length > 0 ? entry.ShortHash : entry.Hash);
        Message = VcsText.CommitMessage(entry.Message);
        AuthorText = VcsText.Author(entry.Author);
        TimeText = VcsText.Time(entry.At);
    }

    /// <summary>Full hash used for vcs.diff / vcs.restore.</summary>
    public string Hash { get; }

    public string HashShort { get; }

    public string Message { get; }

    public string AuthorText { get; }

    public string TimeText { get; }

    /// <summary>“作者 · 时间”, the secondary line of a history row.</summary>
    public string MetaText => $"{AuthorText} · {TimeText}";
}

/// <summary>One row of the recent version-control events list.</summary>
public sealed class VcsEventItem
{
    public VcsEventItem(VcsEvent entry)
    {
        Kind = entry.Kind;
        KindText = VcsText.Kind(entry.Kind);
        Message = VcsText.EventMessage(entry.Message);
        TimeText = VcsText.Time(entry.CreatedAt);
        HashShort = VcsText.ShortHash(entry.Hash);
    }

    public string Kind { get; }

    public string KindText { get; }

    public string Message { get; }

    public string TimeText { get; }

    public string HashShort { get; }

    public string MetaText => $"{TimeText} · {HashShort}";
}

/// <summary>
/// Render-ready view of <see cref="VcsStatus"/> for the status card. Built fresh on every refresh,
/// so the card needs no property-change plumbing.
/// </summary>
public sealed class VcsStatusView
{
    public bool IsInitialized { get; init; }

    public bool GitAvailable { get; init; }

    public string RepoPathText { get; init; } = VcsText.Empty;

    public string StateText { get; init; } = "未初始化";

    public string BranchText { get; init; } = VcsText.Empty;

    public string HeadText { get; init; } = VcsText.Empty;

    public string HeadMessageText { get; init; } = string.Empty;

    public string DirtyText { get; init; } = VcsText.Empty;

    public string CountsText { get; init; } = "0 个提交";

    public static VcsStatusView From(VcsStatus status)
    {
        var headShort = string.IsNullOrWhiteSpace(status.HeadShort)
            ? VcsText.ShortHash(status.Head)
            : VcsText.ShortHash(status.HeadShort);

        return new VcsStatusView
        {
            IsInitialized = status.Initialized,
            GitAvailable = status.GitAvailable,
            RepoPathText = string.IsNullOrWhiteSpace(status.RepoPath) ? VcsText.Empty : status.RepoPath,
            StateText = !status.GitAvailable
                ? "未检测到 git"
                : !status.Initialized
                    ? "未初始化"
                    : "已初始化",
            BranchText = string.IsNullOrWhiteSpace(status.Branch) ? VcsText.Empty : status.Branch,
            HeadText = headShort,
            HeadMessageText = string.IsNullOrWhiteSpace(status.HeadMessage) ? string.Empty : status.HeadMessage.Trim(),
            DirtyText = !status.Initialized
                ? VcsText.Empty
                : status.Dirty
                    ? "有未提交的变更"
                    : "工作区干净",
            CountsText = $"{status.Commits} 个提交",
        };
    }
}
