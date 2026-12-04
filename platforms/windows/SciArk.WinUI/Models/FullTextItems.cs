using System;
using System.Globalization;
using System.Linq;
using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>One row in the full-text capability matrix (M7).</summary>
public sealed class FullTextSourceItem
{
    public FullTextSourceItem(FullTextSourceCapability source)
    {
        Name = source.Name;
        Id = source.Id;
        Access = source.Access switch
        {
            "full" => "开放全文",
            "hybrid" => "混合",
            "metadata" => "仅题录",
            _ => source.Access,
        };
        Acquisition = source.Acquisition switch
        {
            "direct_pdf" => "直链",
            "oa_lookup" => "开放检索",
            "landing" => "落地页",
            "manual" => "人工",
            _ => source.Acquisition,
        };
        Campus = source.Campus ? "校园订阅" : "开放来源";
        Note = source.Note;
    }

    public string Name { get; }

    public string Id { get; }

    public string Access { get; }

    public string Acquisition { get; }

    public string Campus { get; }

    public string Note { get; }

    public string MetaText => $"{Id} · {Campus} · {Access} · {Acquisition}";

    public Visibility NoteVisibility => string.IsNullOrWhiteSpace(Note) ? Visibility.Collapsed : Visibility.Visible;
}

/// <summary>One paper's full-text ledger record, joined with its title (M7).</summary>
public sealed class FullTextRecordItem
{
    public FullTextRecordItem(FullTextRecord record, string title)
    {
        Record = record;
        Title = string.IsNullOrWhiteSpace(title) ? $"文献 {Short(record.PaperId)}" : title;
        StateLabel = record.State switch
        {
            "queued" => "排队中",
            "fetching" => "抓取中",
            "parsed" => "已入库",
            "needs_manual" => "需人工",
            "failed" => "失败",
            "cancelled" => "已取消",
            _ => record.State,
        };
        StateBrush = record.State switch
        {
            "parsed" => "Pine",
            "failed" => "Red",
            "needs_manual" => "Sky",
            _ => "Ink",
        };
    }

    public FullTextRecord Record { get; }

    public string Title { get; }

    public string StateLabel { get; }

    public string StateBrush { get; }

    public Visibility TitleVisibility => Visibility.Visible;

    public Visibility DetailVisibility => Visibility.Visible;

    public string ShortId => Short(Record.PaperId);

    public string MetaText
    {
        get
        {
            var parts = new System.Collections.Generic.List<string>
            {
                $"{Record.Pages} 页",
                $"{Record.Chars:N0} 字",
                $"尝试 {Record.Attempts} 次",
            };
            if (!string.IsNullOrWhiteSpace(Record.ErrorCode))
            {
                parts.Add(Record.ErrorCode);
            }
            return string.Join(" · ", parts);
        }
    }

    public string DetailText
    {
        get
        {
            var source = string.IsNullOrWhiteSpace(Record.Source) ? "人工" : Record.Source;
            var acquisition = Record.Acquisition switch
            {
                "direct_pdf" => "直链",
                "oa_lookup" => "开放检索",
                "landing" => "落地页",
                "manual" => "人工",
                _ => Record.Acquisition,
            };
            var text = $"{source} · {acquisition}";
            if (!string.IsNullOrWhiteSpace(Record.Sha256))
            {
                text += $" · sha256 {Short(Record.Sha256, 12)}";
            }
            if (!string.IsNullOrWhiteSpace(Record.ErrorMessage))
            {
                text += $" · {Record.ErrorMessage}";
            }
            return text;
        }
    }

    public static string Short(string value, int length = 8) =>
        string.IsNullOrWhiteSpace(value)
            ? "—"
            : value.Length <= length ? value : value[..length];
}

/// <summary>One attempt row (M7).</summary>
public sealed class FullTextAttemptItem
{
    public FullTextAttemptItem(FullTextAttempt attempt)
    {
        Outcome = attempt.Outcome;
        MetaText = $"第 {attempt.Attempt} 次 · {attempt.Outcome}"
            + (attempt.HttpStatus is null ? string.Empty : $" · HTTP {attempt.HttpStatus}")
            + (string.IsNullOrWhiteSpace(attempt.ErrorCode) ? string.Empty : $" · {attempt.ErrorCode}");
        TimeText = FormatTime(attempt.CreatedAt);
        Note = string.IsNullOrWhiteSpace(attempt.Note) ? attempt.Url : $"{attempt.Note} · {attempt.Url}";
    }

    public string Outcome { get; }

    public string MetaText { get; }

    public string TimeText { get; }

    public string Note { get; }

    public Visibility NoteVisibility => string.IsNullOrWhiteSpace(Note) ? Visibility.Collapsed : Visibility.Visible;

    private static string FormatTime(string value)
    {
        if (!DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.None, out var parsed))
        {
            return value;
        }
        return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
    }
}
