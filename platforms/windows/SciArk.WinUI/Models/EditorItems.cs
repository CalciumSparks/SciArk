using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Globalization;
using System.Linq;
using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>Chinese labels for the M9 editor enums. Unknown values pass through unchanged.</summary>
public static class EditorLabels
{
    public static string Kind(string value) => value switch
    {
        "long_sentence" => "长句",
        "hedge_stack" => "模糊限制词",
        "stock_phrase" => "套语",
        "list_of_three" => "首先其次最后",
        // Phase 4 (core 0.27.0): additive diagnostic kinds.
        "template_tone" => "模板化表达",
        "repeated_sentence" => "重复句",
        "repeated_phrase" => "重复词组",
        "long_paragraph" => "段落过长",
        _ => string.IsNullOrWhiteSpace(value) ? "未分类" : value,
    };

    public static string Severity(string value) => value switch
    {
        "warn" => "警告",
        "info" => "提示",
        "error" => "严重",
        _ => string.IsNullOrWhiteSpace(value) ? "提示" : value,
    };

    public static string Status(string value) => value switch
    {
        "pending" => "待处理",
        "accepted" => "已接受",
        "rejected" => "已拒绝",
        "stale" => "原文已改动",
        _ => string.IsNullOrWhiteSpace(value) ? "未知" : value,
    };

    public static string Source(string value) => value switch
    {
        "rule" => "规则",
        "ai" => "模型",
        "manual" => "人工",
        _ => string.IsNullOrWhiteSpace(value) ? "未知" : value,
    };

    public static string Provenance(string value) => value switch
    {
        "ai_draft" => "AI 草稿",
        "human_edited" => "人工修改",
        "mixed" => "混合",
        "accepted_suggestion" => "接受建议",
        "untracked" => "未记录",
        _ => string.IsNullOrWhiteSpace(value) ? "未记录" : value,
    };

    public static string EventKind(string value) => value switch
    {
        "accepted" => "已接受",
        "rejected" => "已拒绝",
        "stale" => "过期",
        "suggested" => "已生成",
        "created" => "已创建",
        _ => string.IsNullOrWhiteSpace(value) ? "事件" : value,
    };

    public static string LocalTime(string value)
    {
        if (!DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.None, out var parsed))
        {
            return string.IsNullOrWhiteSpace(value) ? "—" : value;
        }

        return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
    }
}

/// <summary>Paragraph counting that matches the core: split on a blank line, no normalisation.</summary>
public static class EditorText
{
    public static int CountParagraphs(string? content) =>
        string.IsNullOrEmpty(content) ? 1 : content.Split("\n\n").Length;

    public static string Excerpt(string? text, int limit = 60)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return "（空段落）";
        }

        var trimmed = text.Trim();
        return trimmed.Length <= limit ? trimmed : trimmed[..limit] + "…";
    }

    public static string ShortId(string? value, int length = 8) =>
        string.IsNullOrWhiteSpace(value) ? "—" : value.Length <= length ? value : value[..length];
}

/// <summary>One draft row in the left list.</summary>
public sealed class DraftItem : INotifyPropertyChanged
{
    private int _paragraphCount = -1;

    public DraftItem(DraftSummary summary)
    {
        Id = summary.Id;
        ShortId = EditorText.ShortId(summary.Id);
        Title = string.IsNullOrWhiteSpace(summary.Title) ? $"草稿 {ShortId}" : summary.Title;
        SectionCount = summary.SectionCount;
        WordCount = summary.WordCount;
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public string Id { get; }

    public string Title { get; }

    public string ShortId { get; }

    public int SectionCount { get; }

    public int WordCount { get; }

    public string MetaText => $"{SectionCount} 章 · {WordCount} 字";

    /// <summary>Paragraph count is only known after <c>drafts.get</c>; the list row updates.</summary>
    public string ParagraphText => _paragraphCount < 0 ? "段数待载入" : $"{_paragraphCount} 段";

    public void SetParagraphCount(int count)
    {
        if (_paragraphCount == count)
        {
            return;
        }

        _paragraphCount = count;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(ParagraphText)));
    }
}

/// <summary>One section row under the selected draft.</summary>
public sealed class SectionItem
{
    public SectionItem(DraftSection section)
    {
        Key = section.Key;
        Title = string.IsNullOrWhiteSpace(section.Title) ? section.Key : section.Title;
        WordCount = section.WordCount ?? 0;
        ParagraphCount = EditorText.CountParagraphs(section.Content);
    }

    public string Key { get; }

    public string Title { get; }

    public int WordCount { get; }

    public int ParagraphCount { get; }

    public string MetaText => $"{WordCount} 字 · {ParagraphCount} 段";
}

/// <summary>One diagnostic chip plus its message and hint.</summary>
public sealed class DiagnosticItem
{
    public DiagnosticItem(Diagnostic diagnostic)
    {
        KindLabel = EditorLabels.Kind(diagnostic.Kind);
        SeverityLabel = EditorLabels.Severity(diagnostic.Severity);
        ChipText = $"{KindLabel} · {SeverityLabel}";
        Message = string.IsNullOrWhiteSpace(diagnostic.Message) ? "未提供说明。" : diagnostic.Message.Trim();
        Hint = string.IsNullOrWhiteSpace(diagnostic.Hint) ? "未提供改写提示。" : diagnostic.Hint.Trim();
    }

    public string KindLabel { get; }

    public string SeverityLabel { get; }

    public string ChipText { get; }

    public string Message { get; }

    public string Hint { get; }

    public string DetailText => $"{Message}\n→ {Hint}";
}

/// <summary>One flagged paragraph card: index, size, excerpt, diagnostic chips and hints.</summary>
public sealed class ParagraphDiagnosticItem
{
    public ParagraphDiagnosticItem(ParagraphDiagnostics paragraph, string sectionTitle)
    {
        BlockIndex = paragraph.BlockIndex;
        IndexText = $"第 {paragraph.BlockIndex + 1} 段";
        MetaText = $"{paragraph.Chars} 字符 · {paragraph.SentenceCount} 句 · {sectionTitle}";
        Excerpt = EditorText.Excerpt(paragraph.Excerpt);
        Issues = paragraph.Diagnostics.Select(diagnostic => new DiagnosticItem(diagnostic)).ToList();
    }

    public int BlockIndex { get; }

    public string IndexText { get; }

    public string MetaText { get; }

    public string Excerpt { get; }

    public IReadOnlyList<DiagnosticItem> Issues { get; }
}

/// <summary>One suggestion card: original, proposal, rationale and the decision buttons.</summary>
public sealed class SuggestionItem
{
    public SuggestionItem(Suggestion suggestion, string? sectionTitle = null)
    {
        Id = suggestion.Id;
        SectionKey = suggestion.SectionKey;
        BlockIndex = suggestion.BlockIndex;
        SectionText = string.IsNullOrWhiteSpace(sectionTitle) ? suggestion.SectionKey : sectionTitle;
        OriginalText = string.IsNullOrWhiteSpace(suggestion.OriginalText) ? "（空段落）" : suggestion.OriginalText;
        ProposedText = string.IsNullOrWhiteSpace(suggestion.ProposedText) ? "（空建议）" : suggestion.ProposedText;
        Rationale = string.IsNullOrWhiteSpace(suggestion.Rationale) ? "未提供理由。" : suggestion.Rationale.Trim();
        SourceLabel = EditorLabels.Source(suggestion.Source);
        StatusLabel = EditorLabels.Status(suggestion.Status);
        MetaText = $"{SectionText} · 第 {suggestion.BlockIndex + 1} 段 · {SourceLabel} · {StatusLabel}";
        CanDecide = string.Equals(suggestion.Status, "pending", StringComparison.Ordinal);
    }

    public string Id { get; }

    public string SectionKey { get; }

    public string SectionText { get; }

    public int BlockIndex { get; }

    public string OriginalText { get; }

    public string ProposedText { get; }

    public string Rationale { get; }

    public string SourceLabel { get; }

    public string StatusLabel { get; }

    public string MetaText { get; }

    public bool CanDecide { get; }

    public Visibility DecisionVisibility => CanDecide ? Visibility.Visible : Visibility.Collapsed;

    public Visibility StaleVisibility => string.Equals(StatusLabel, "原文已改动", StringComparison.Ordinal)
        ? Visibility.Visible
        : Visibility.Collapsed;

    public string StaleText => "原文已改动，未应用";
}

/// <summary>One row in the bottom provenance summary.</summary>
public sealed class ProvenanceMetricItem
{
    public ProvenanceMetricItem(string label, int count, string hint)
    {
        Label = label;
        Count = count;
        CountText = count.ToString(CultureInfo.InvariantCulture);
        Hint = hint;
    }

    public string Label { get; }

    public int Count { get; }

    public string CountText { get; }

    public string Hint { get; }
}

/// <summary>One editor audit event row.</summary>
public sealed class EventItem
{
    public EventItem(EditorEvent editorEvent)
    {
        KindLabel = EditorLabels.EventKind(editorEvent.Kind);
        Detail = string.IsNullOrWhiteSpace(editorEvent.Detail) ? "—" : editorEvent.Detail;
        TimeText = EditorLabels.LocalTime(editorEvent.CreatedAt);
        SuggestionText = string.IsNullOrWhiteSpace(editorEvent.SuggestionId)
            ? string.Empty
            : $"建议 {EditorText.ShortId(editorEvent.SuggestionId)}";
    }

    public string KindLabel { get; }

    public string Detail { get; }

    public string TimeText { get; }

    public string SuggestionText { get; }

    public string Title => string.IsNullOrWhiteSpace(SuggestionText)
        ? KindLabel
        : $"{KindLabel} · {SuggestionText}";

    public string MetaText => $"{TimeText} · {Detail}";
}
