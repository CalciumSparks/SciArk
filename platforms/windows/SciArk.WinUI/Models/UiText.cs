using System.Globalization;
using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>Presentation strings for core enums. Kept in one place so pages stay declarative.</summary>
public static class UiText
{
    public static string StageLabel(string? stage) => stage switch
    {
        "question" => "选题",
        "literature" => "文献",
        "design" => "方案",
        "data" => "数据",
        "writing" => "成稿",
        "done" => "完成",
        _ => string.IsNullOrWhiteSpace(stage) ? "选题" : stage
    };

    public static string ResearchTypeLabel(string? researchType) => researchType switch
    {
        "empirical" => "实证研究",
        "review" => "文献综述",
        "theoretical" => "理论思辨",
        "secondary" => "二次数据分析",
        "case" => "案例研究",
        _ => string.IsNullOrWhiteSpace(researchType) ? "实证研究" : researchType
    };

    /// <summary>Relative timestamp such as "3 小时前", else a compact date, else the raw value.</summary>
    public static string UpdatedLabel(string? updatedAt)
    {
        if (string.IsNullOrWhiteSpace(updatedAt))
        {
            return "尚未保存";
        }

        if (!DateTimeOffset.TryParse(
                updatedAt,
                CultureInfo.InvariantCulture,
                DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal,
                out var timestamp))
        {
            return updatedAt;
        }

        var delta = DateTimeOffset.Now - timestamp.ToLocalTime();
        if (delta < TimeSpan.Zero)
        {
            return "刚刚";
        }

        if (delta < TimeSpan.FromMinutes(1))
        {
            return "刚刚";
        }

        if (delta < TimeSpan.FromHours(1))
        {
            return $"{(int)delta.TotalMinutes} 分钟前";
        }

        if (delta < TimeSpan.FromDays(1))
        {
            return $"{(int)delta.TotalHours} 小时前";
        }

        if (delta < TimeSpan.FromDays(30))
        {
            return $"{(int)delta.TotalDays} 天前";
        }

        return timestamp.ToLocalTime().ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    }

    public static string InitialOf(string? title)
    {
        var trimmed = title?.Trim();
        return string.IsNullOrEmpty(trimmed) ? "课" : trimmed[..1].ToUpperInvariant();
    }

    public static string LiteratureSourceLabel(string? source) => source switch
    {
        "crossref" => "Crossref",
        "openalex" => "OpenAlex",
        "europepmc" => "Europe PMC",
        "arxiv" => "arXiv",
        "pubmed" => "PubMed",
        "doaj" => "DOAJ",
        "semanticscholar" => "Semantic Scholar",
        "google-scholar" => "Google Scholar",
        "google-research" => "Google Research",
        "campus" => "校园数据库",
        "manual" => "手动添加",
        _ => string.IsNullOrWhiteSpace(source) ? "未知来源" : source
    };

    public static string ProjectMetaLine(ProjectSummary project)
    {
        var field = string.IsNullOrWhiteSpace(project.Field) ? "未填写领域" : project.Field.Trim();
        return $"{field} · {ResearchTypeLabel(project.ResearchType)} · 更新于 {UpdatedLabel(project.UpdatedAt)}";
    }
}

/// <summary>Row model for the launcher's recent-project card.</summary>
public sealed class ProjectCardItem
{
    public ProjectCardItem(ProjectSummary project, bool recentFallback = false)
    {
        Project = project;
        Id = project.Id;
        Title = string.IsNullOrWhiteSpace(project.Title) ? "未命名课题" : project.Title;
        Badge = UiText.InitialOf(project.Title);
        StageLabel = recentFallback
            ? $"{UiText.StageLabel(project.Stage)} · 最近记录"
            : UiText.StageLabel(project.Stage);
        Question = string.IsNullOrWhiteSpace(project.Question)
            ? "还没有写下研究问题。"
            : project.Question.Trim();
        MetaLine = UiText.ProjectMetaLine(project);
        UpdatedLine = UiText.UpdatedLabel(project.UpdatedAt);
        WorkspaceLine = string.IsNullOrWhiteSpace(project.WorkspaceDir)
            ? string.Empty
            : $"文件夹：{project.WorkspaceDir.Trim()}";
    }

    public ProjectSummary Project { get; }

    public string Id { get; }

    public string Title { get; }

    public string Badge { get; }

    public string StageLabel { get; }

    public string Question { get; }

    public string MetaLine { get; }

    public string UpdatedLine { get; }

    /// <summary>Project folder caption; empty when the core does not report workspaceDir.</summary>
    public string WorkspaceLine { get; }

    public Visibility WorkspaceLineVisibility =>
        string.IsNullOrEmpty(WorkspaceLine) ? Visibility.Collapsed : Visibility.Visible;
}

/// <summary>Navigation payload from the launcher into the workspace shell.</summary>
public sealed class WorkspaceNavigationArgs
{
    public WorkspaceNavigationArgs(ProjectSummary project, string? descriptorPath = null, string? initialModuleNumber = null)
    {
        Project = project;
        DescriptorPath = descriptorPath;
        InitialModuleNumber = initialModuleNumber;
    }

    public ProjectSummary Project { get; }

    /// <summary>Set when the project was opened through a <c>.sciarkproj</c> file.</summary>
    public string? DescriptorPath { get; }

    /// <summary>Optional module to select instead of the workbench (used by deep links/previews).</summary>
    public string? InitialModuleNumber { get; }
}

/// <summary>One entry in the workspace's left module sidebar.</summary>
public sealed class WorkspaceModule
{
    public WorkspaceModule(string number, string name, string english, string description, string milestone)
    {
        Number = number;
        Name = name;
        English = english;
        Description = description;
        Milestone = milestone;
    }

    public string Number { get; }

    public string Name { get; }

    public string English { get; }

    public string Description { get; }

    /// <summary>Empty for modules implemented in this build; otherwise the planned milestone.</summary>
    public string Milestone { get; }

    public bool IsAvailable => string.IsNullOrEmpty(Milestone);
}

public static class WorkspaceModules
{
    public static IReadOnlyList<WorkspaceModule> All { get; } = new List<WorkspaceModule>
    {
        new("00", "研究工作台", "Workbench", "查看课题档案，确认原生核心已接管项目存储。", string.Empty),
        new("01", "研究航图", "Voyage", "把研究问题拆成可执行的阶段、任务与里程碑。", "M2"),
        new("02", "文献雷达", "Radar", "旧版兼容入口：聚合检索 9 个免费学术来源与校园数据库，AI 可改写检索式并筛选排序，选中后收入当前课题。推荐路径：研究工作台 → 发现。", string.Empty),
        new("03", "方案设计", "Design", "研究方法、抽样与分析策略的设计台。", "M2"),
        new("04", "数据工作台", "Data", "数据集、变量与清洗记录的统一入口。", "M3"),
        new("05", "图表工坊", "Atlas", "可复现的图表草稿与导出。", "M3"),
        new("06", "写作舱", "Cabin", "旧版兼容入口：编辑 LaTeX 源码与结构化章节，草稿由原生 drafts 契约保存。推荐路径：研究工作台 → 成稿。", string.Empty),
        new("07", "知识库", "Library", "概念、笔记与引用网络。", "M4"),
        new("08", "协作台", "Studio", "局域网内发现同事的设备、配对授权并共享只读摘要，附审计日志。", string.Empty),
        new("09", "研究代理", "Agents", "AI 研究代理与后台任务队列。", "M4"),
        new("10", "计算任务", "Compute", "把项目里的 Python / R / Shell 脚本交给本机执行，跟踪日志与产物。", string.Empty),
        new("11", "连接器与轨迹", "Trace", "只读查看内核内置的外部工具连接器，以及本课题的操作与运行时间线。", string.Empty),
        new("12", "全文获取", "Full text", "按来源查看开放获取能力，以及本课题的全文记录与抓取尝试（只读）。", string.Empty),
        new("13", "结构化分析", "Analysis", "从题录与摘要生成结构化分析，并汇总主题覆盖（只读面；规则引擎在核心内）。", string.Empty),
        new("14", "写作诊断", "Writing", "旧版兼容入口：段落诊断、规则建议与逐条接受；接受前不覆盖原文，拒绝只改状态。推荐路径：研究工作台 → 成稿 / 复核。", string.Empty),
        new("15", "版本控制", "Versions", "把课题草稿提交到本机 Git 仓库，查看历史、差异并恢复到某个版本。", string.Empty),
        new("16", "长文规划", "Long form", "旧版兼容入口：按章节查看长文蓝图、证据预算与写作摘要（LG-1）。推荐路径：研究工作台 → 成稿。", string.Empty)
    };
}
