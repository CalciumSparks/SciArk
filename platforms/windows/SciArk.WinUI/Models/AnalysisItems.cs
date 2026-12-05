using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Microsoft.UI.Xaml;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>Chinese labels for the M8 analysis enums. Unknown values pass through unchanged.</summary>
public static class AnalysisLabels
{
    public static string Design(string value) => value switch
    {
        "meta_analysis" => "元分析",
        "systematic_review" => "系统综述",
        "rct" => "随机对照试验",
        "cohort" => "队列研究",
        "case_control" => "病例对照",
        "cross_sectional" => "横断面",
        "experiment" => "实验",
        "qualitative" => "质性研究",
        "review" => "综述",
        "theoretical" => "理论",
        "unknown" => "未识别",
        _ => value,
    };

    public static string Stance(string value) => value switch
    {
        "supports" => "支持",
        "mixed" => "混合",
        "refutes" => "否定",
        "unclear" => "不明确",
        _ => value,
    };

    public static string Evidence(string value) => value switch
    {
        "high" => "高",
        "moderate" => "中",
        "low" => "低",
        "unknown" => "未知",
        _ => value,
    };

    public static string Replicability(string value) => value switch
    {
        "high" => "高",
        "medium" => "中",
        "low" => "低",
        "unknown" => "未知",
        _ => value,
    };

    public static string Axis(string value) => value switch
    {
        "design" => "设计",
        "topic" => "主题",
        "direction" => "方向",
        "population" => "人群",
        "evidence" => "证据",
        _ => value,
    };

    public static string Source(string value) => value switch
    {
        "rule" => "规则",
        "ai" => "模型",
        "manual" => "人工",
        _ => value,
    };

    public static string Engine(string value) => value switch
    {
        "rule" => "规则引擎",
        "ai" => "模型生成",
        "manual" => "人工录入",
        _ => value,
    };

    public static string GapKind(string value) => value switch
    {
        "thin" => "证据偏薄",
        "no_support" => "无支持证据",
        "weak_design" => "设计偏弱",
        "missing_analysis" => "尚未分析",
        "no_abstract" => "缺摘要",
        _ => value,
    };

    /// <summary>0..1 confidence rendered as a whole percentage.</summary>
    public static string Confidence(double value) =>
        ((int)Math.Round(Math.Clamp(value, 0d, 1d) * 100d)).ToString(CultureInfo.InvariantCulture) + "%";

    public static string LocalTime(string value)
    {
        if (!DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.None, out var parsed))
        {
            return string.IsNullOrWhiteSpace(value) ? "—" : value;
        }
        return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
    }
}

/// <summary>One paper row in the left list, marked with whether it already has an analysis.</summary>
public sealed class AnalysisPaperItem
{
    public AnalysisPaperItem(string paperId, string title, StoredAnalysisRecord? stored)
    {
        PaperId = paperId;
        Title = string.IsNullOrWhiteSpace(title) ? $"文献 {Short(paperId)}" : title;
        Stored = stored;
        StatusText = stored is null ? "未分析" : "已分析";
        StatusBrush = stored is null ? "Ink" : "Pine";
    }

    public string PaperId { get; }

    public string Title { get; }

    public StoredAnalysisRecord? Stored { get; }

    public string StatusText { get; }

    /// <summary>Palette key the shell maps to a brush; "Pine" for analysed papers.</summary>
    public string StatusBrush { get; }

    public string ShortId => Short(PaperId);

    public string MetaText => Stored is null
        ? "尚未生成结构化分析"
        : $"{AnalysisLabels.Design(Stored.Analysis.Design)} · {AnalysisLabels.Stance(Stored.Analysis.Stance)}"
          + $" · 置信度 {AnalysisLabels.Confidence(Stored.Analysis.Confidence)}";

    private static string Short(string value, int length = 8) =>
        string.IsNullOrWhiteSpace(value) ? "—" : value.Length <= length ? value : value[..length];
}

/// <summary>One label chip on the analysis card.</summary>
public sealed class AnalysisLabelItem
{
    public AnalysisLabelItem(AnalysisLabelRecord label)
    {
        Text = string.IsNullOrWhiteSpace(label.Label) ? "未命名" : label.Label;
        Tooltip = $"{AnalysisLabels.Axis(label.Axis)} · 置信度 {AnalysisLabels.Confidence(label.Confidence)}"
            + $" · 来源 {AnalysisLabels.Source(label.Source)}";
    }

    public string Text { get; }

    public string Tooltip { get; }
}

/// <summary>One titled bullet block (methods / findings / limitations / missing).</summary>
public sealed class AnalysisSectionItem
{
    public AnalysisSectionItem(string title, IReadOnlyList<string> lines)
    {
        Title = title;
        Body = lines.Count == 0
            ? "未记录"
            : string.Join("\n", lines.Select(line => $"· {line}"));
    }

    public string Title { get; }

    public string Body { get; }
}

/// <summary>One topic row in the coverage card.</summary>
public sealed class CoverageTopicItem
{
    public CoverageTopicItem(CoverageRowRecord row)
    {
        Topic = string.IsNullOrWhiteSpace(row.Topic) ? "未归类" : row.Topic;
        CountsText = $"{row.Total} 篇 · 支持 {row.Supports} · 混合 {row.Mixed}"
            + $" · 否定 {row.Refutes} · 不明确 {row.Unclear} · 未分析 {row.MissingAnalysis}";
        DesignsText = row.Designs.Count == 0
            ? "设计：未识别"
            : "设计：" + string.Join("、", row.Designs.Select(AnalysisLabels.Design));
    }

    public string Topic { get; }

    public string CountsText { get; }

    public string DesignsText { get; }
}

/// <summary>One coverage gap row.</summary>
public sealed class CoverageGapItem
{
    public CoverageGapItem(CoverageGapRecord gap)
    {
        Title = $"{gap.Topic} · {AnalysisLabels.GapKind(gap.Kind)}";
        Detail = string.IsNullOrWhiteSpace(gap.Detail) ? "—" : gap.Detail;
    }

    public string Title { get; }

    public string Detail { get; }

    public Visibility DetailVisibility =>
        string.IsNullOrWhiteSpace(Detail) ? Visibility.Collapsed : Visibility.Visible;
}
