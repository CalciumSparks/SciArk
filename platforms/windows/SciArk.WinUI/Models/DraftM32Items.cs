using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// Row model for one static draft template (<c>drafts.templates</c>, M3.2). The template's
/// <see cref="DraftTemplate.SectionTitles"/> are shown as a preview; the actual empty sections are
/// created when the user picks the template.
/// </summary>
public sealed class DraftTemplateItem
{
    public DraftTemplateItem(DraftTemplate template)
    {
        Template = template;
        Id = template.Id;
        Name = string.IsNullOrWhiteSpace(template.Name) ? template.Id : template.Name.Trim();
        Description = string.IsNullOrWhiteSpace(template.Description) ? "（没有说明）" : template.Description.Trim();
        LanguageLabel = template.Language switch
        {
            "zh" => "中文",
            "en" => "English",
            _ => string.IsNullOrWhiteSpace(template.Language) ? "语言未注明" : template.Language
        };
        SectionsLine = template.SectionTitles.Count == 0
            ? "章节：无（模板不预设结构）"
            : "章节：" + string.Join(" · ", template.SectionTitles.Select(title => string.IsNullOrWhiteSpace(title) ? "未命名" : title.Trim()));
    }

    public DraftTemplate Template { get; }

    public string Id { get; }

    public string Name { get; }

    public string Description { get; }

    public string LanguageLabel { get; }

    public string SectionsLine { get; }
}

/// <summary>Row model for one stored revision (<c>drafts.versions</c>, M3.2).</summary>
public sealed class DraftVersionItem
{
    public DraftVersionItem(DraftVersionSummary version)
    {
        Version = version;
        Id = version.Id;
        LabelLine = string.IsNullOrWhiteSpace(version.Label) ? "未命名快照" : version.Label.Trim();
        MetaLine = $"{version.WordCount} 字 · {UiText.UpdatedLabel(version.CreatedAt)} · {Short(version.Id)}";
    }

    public DraftVersionSummary Version { get; }

    public string Id { get; }

    public string LabelLine { get; }

    public string MetaLine { get; }

    private static string Short(string id)
        => string.IsNullOrWhiteSpace(id) ? "无 id" : id.Length <= 8 ? id : id[..8];
}
