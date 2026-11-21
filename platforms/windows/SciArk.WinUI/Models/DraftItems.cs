using System.ComponentModel;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>Row model for the writing cabin's draft list (<c>drafts.list</c> entries).</summary>
public sealed class DraftListItem
{
    public DraftListItem(DraftSummary summary)
    {
        Id = summary.Id;
        Title = string.IsNullOrWhiteSpace(summary.Title) ? "未命名文稿" : summary.Title.Trim();
        WordCount = summary.WordCount;
        SectionCount = summary.SectionCount;
        MetaLine = $"{WordCount} 字 · {SectionCount} 章节 · 更新于 {UiText.UpdatedLabel(summary.UpdatedAt)}";
    }

    public string Id { get; }

    public string Title { get; }

    public int WordCount { get; }

    public int SectionCount { get; }

    public string MetaLine { get; }
}

/// <summary>
/// One editable section in the cabin. Content edits are pushed by the page; the derived word count
/// raises <see cref="PropertyChanged"/> so the section list stays truthful while typing.
/// </summary>
public sealed class DraftSectionItem : INotifyPropertyChanged
{
    private string _content;

    public DraftSectionItem(DraftSection section)
    {
        Key = string.IsNullOrWhiteSpace(section.Key) ? "section" : section.Key;
        Title = string.IsNullOrWhiteSpace(section.Title) ? "未命名章节" : section.Title;
        _content = section.Content ?? string.Empty;
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public string Key { get; }

    public string Title { get; }

    public string Content => _content;

    public string MetaLine => string.IsNullOrWhiteSpace(_content) ? "空白章节" : $"{DraftWordCounter.Count(_content)} 字";

    public void SetContent(string? content)
    {
        var next = content ?? string.Empty;
        if (string.Equals(next, _content, StringComparison.Ordinal))
        {
            return;
        }

        _content = next;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Content)));
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(MetaLine)));
    }

    public DraftSection ToSection() => new()
    {
        Key = Key,
        Title = Title,
        Content = _content
    };
}

/// <summary>
/// CJK-aware word counting used for the live "约 N 字" hint while editing. The authoritative count
/// after a save comes from the core (same rule: one CJK character plus one Latin word token).
/// </summary>
public static class DraftWordCounter
{
    public static int Count(string? text)
    {
        if (string.IsNullOrEmpty(text))
        {
            return 0;
        }

        var count = 0;
        var inLatinWord = false;

        foreach (var character in text)
        {
            if (IsCjk(character))
            {
                count++;
                inLatinWord = false;
                continue;
            }

            if (char.IsLetterOrDigit(character))
            {
                if (!inLatinWord)
                {
                    count++;
                    inLatinWord = true;
                }

                continue;
            }

            inLatinWord = false;
        }

        return count;
    }

    private static bool IsCjk(char character) =>
        character is >= '\u3400' and <= '\u4DBF'   // CJK Extension A
            or >= '\u4E00' and <= '\u9FFF'        // CJK Unified Ideographs
            or >= '\uF900' and <= '\uFAFF'        // Compatibility ideographs
            or >= '\u3040' and <= '\u30FF'        // Hiragana + Katakana
            or >= '\uAC00' and <= '\uD7AF';       // Hangul syllables
}
