using System;
using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// Display helpers for the LG-1 long-form page. Every number here is a plan number the core
/// reported; nothing is recomputed from draft text, and a missing value renders as an em dash
/// rather than a zero that could be mistaken for real progress.
/// </summary>
public static class LongformText
{
    public const string Empty = "—";

    /// <summary>Maps the core's chapter status to its Chinese label; unknown values pass through.</summary>
    public static string StatusLabel(string? status) => status?.Trim() switch
    {
        "planned" => "计划中",
        "drafting" => "写作中",
        "done" => "已完成",
        null or "" => "计划中",
        var other => other,
    };

    /// <summary>Resource key of the status pill background, looked up by the view.</summary>
    public static string StatusBrushKey(string? status) => status?.Trim() switch
    {
        "done" => "PineSoftBrush",
        "drafting" => "GoldSoftBrush",
        _ => "PaperWarmBrush",
    };

    /// <summary>Thousands-separated integer, invariant so the grouping matches the core's numbers.</summary>
    public static string Number(int value) => value.ToString("N0", CultureInfo.InvariantCulture);

    /// <summary>“目标 3,000 字 · 已写 900 字”.</summary>
    public static string WordsText(int targetWords, int words) =>
        $"目标 {Number(targetWords)} 字 · 已写 {Number(words)} 字";

    /// <summary>“5 篇 · 3 引用 · 1 图”.</summary>
    public static string ContractText(LongformEvidenceBudget? budget) => budget is null
        ? Empty
        : $"{Number(budget.Papers)} 篇 · {Number(budget.Citations)} 引用 · {Number(budget.Figures)} 图";

    /// <summary>“12 章 · 已完成 3 · 2,400 / 18,000 字 · 13%”, the top-bar progress line.</summary>
    public static string ProgressText(LongformProgress? progress)
    {
        if (progress is null || !progress.Built)
        {
            return "还没有生成长文蓝图。";
        }

        return $"{progress.Chapters} 章 · 已完成 {progress.Done} · "
            + $"{Number(progress.Words)} / {Number(progress.TargetWords)} 字 · {progress.Percent}%";
    }

    /// <summary>Resume pointer line; empty when every chapter is done.</summary>
    public static string NextChapterText(LongformProgress? progress) => progress?.NextChapter is { } next
        ? $"下一章：{Title(next.Title, next.TargetWords)}（{StatusLabel(next.Status)}）"
        : string.Empty;

    /// <summary>ProgressBar value: the core's clamped plan percent, 0 when unbuilt.</summary>
    public static double PercentValue(LongformProgress? progress) =>
        progress is { Built: true } ? Math.Clamp(progress.Percent, 0, 100) : 0;

    /// <summary>Compact local time: HH:mm for today, MM-dd HH:mm for older checkpoints.</summary>
    public static string Time(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return Empty;
        }

        if (!DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out var stamp))
        {
            return value;
        }

        var local = stamp.ToLocalTime();
        return local.Date == DateTimeOffset.Now.Date
            ? local.ToString("HH:mm", CultureInfo.InvariantCulture)
            : local.ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
    }

    /// <summary>Chapter row title: the stored title, else “第 N 章”.</summary>
    public static string Title(string? title, int order) =>
        string.IsNullOrWhiteSpace(title) ? $"第 {order} 章" : title.Trim();
}

/// <summary>One row of the volume list; the core currently emits a single “main” volume.</summary>
public sealed class LongformVolumeItem
{
    public LongformVolumeItem(LongformVolume volume, int chapterCount)
    {
        Volume = volume;
        Title = string.IsNullOrWhiteSpace(volume.Title) ? "未命名卷" : volume.Title.Trim();
        MetaText = $"{chapterCount} 章 · 目标 {LongformText.Number(volume.TargetWords)} 字";
    }

    public LongformVolume Volume { get; }

    public string VolumeId => Volume.Id;

    public string Title { get; }

    public string MetaText { get; }
}

/// <summary>One row of the chapter list; built fresh on every refresh so no change plumbing is needed.</summary>
public sealed class LongformChapterItem
{
    public LongformChapterItem(LongformChapter chapter, Brush? statusBrush = null)
    {
        Chapter = chapter;
        Title = LongformText.Title(chapter.Title, chapter.Order);
        OrderText = $"第 {chapter.Order} 章";
        Status = chapter.Status;
        StatusText = LongformText.StatusLabel(chapter.Status);
        StatusBrush = statusBrush;
        WordsText = LongformText.WordsText(chapter.TargetWords, chapter.Words);
        ContractText = LongformText.ContractText(chapter.Contract);
        PurposeText = chapter.Purpose?.Trim() ?? string.Empty;
    }

    public LongformChapter Chapter { get; }

    public string ChapterId => Chapter.Id;

    public string Title { get; }

    public string OrderText { get; }

    public string Status { get; }

    public string StatusText { get; }

    public Brush? StatusBrush { get; }

    public string WordsText { get; }

    public string ContractText { get; }

    public string PurposeText { get; }

    public Visibility PurposeVisibility =>
        PurposeText.Length > 0 ? Visibility.Visible : Visibility.Collapsed;

    /// <summary>“开始写作” only applies to a chapter that has not started yet.</summary>
    public bool CanStartWriting => string.Equals(Status, "planned", StringComparison.Ordinal);
}

/// <summary>One row of the digest list.</summary>
public sealed class LongformDigestItem
{
    public LongformDigestItem(LongformDigest digest, string chapterTitle)
    {
        Digest = digest;
        Summary = digest.Summary.Trim();
        ChapterText = string.IsNullOrWhiteSpace(chapterTitle) ? "未命名章节" : chapterTitle.Trim();
        MetaText = $"{ChapterText} · {LongformText.Number(digest.Citations)} 引用 · "
            + $"{LongformText.Number(digest.Words)} 字 · {LongformText.Time(digest.CreatedAt)}";
    }

    public LongformDigest Digest { get; }

    public string DigestId => Digest.Id;

    public string Summary { get; }

    public string ChapterText { get; }

    public string MetaText { get; }
}
