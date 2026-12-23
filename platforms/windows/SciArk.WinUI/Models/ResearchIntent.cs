using System;
using System.Collections.Generic;

namespace SciArk.WinUI.Models;

public sealed record ResearchIntentSuggestion(string Label, string Target);

// Deterministic, local-only routing for the desk task entry. Mirrors Android's
// `com.sciark.android.ui.companion.ResearchIntent`: no model is consulted, only a small keyword
// table maps a phrase onto a research route. Unrecognised input returns null.
public static class ResearchIntent
{
    public const string UnrecognizedMessage = "本地规则没有识别出对应的研究动作。可以试试：检索文献、摘录证据、裁决断言、继续成稿、提交前复核或连接模型。";

    public static IReadOnlyList<ResearchIntentSuggestion> Suggestions { get; } =
    [
        new("检索文献", "discover"),
        new("摘录段落证据", "read"),
        new("裁决断言连接", "synthesize"),
        new("继续成稿", "write"),
        new("提交前复核", "review"),
        new("连接模型", "models"),
        // Phase 3 (core 0.26.0): synthesis workbench shortcuts.
        new("重算数字与引用", "synthesize"),
        new("生成研究地图", "synthesize"),
        // Phase 4 (core 0.27.0): writing workbench shortcuts.
        new("写作诊断", "write"),
        new("双语对照", "write"),
        // Phase 5 (core 0.28.0): review reports, statcheck, integrity, figure & PDF preflight.
        new("统计一致性核查", "review"),
        new("PDF 预检", "review"),
    ];

    private static readonly (string Target, string[] Keywords)[] Rules =
    [
        ("review", [
            "复核", "核查", "审稿", "校对", "检查", "投稿前", "提交前",
            // Phase 5 (core 0.28.0): predictions, statcheck, integrity report and PDF preflight.
            "预检", "GRIM", "GRIMMER", "统计核查", "完整性", "statcheck", "integrity",
        ]),
        ("synthesize", [
            "综合", "断言", "论证", "证据矩阵", "矩阵", "裁决", "确认连接",
            // Phase 3 (core 0.26.0): deterministic recompute and research-map workbench.
            "重算", "研究地图", "地图", "冲突", "矛盾", "矩阵快照", "研究地图快照",
        ]),
        ("read", ["研读", "摘录", "摘为证据", "证据卡", "证据", "段落", "原文", "全文"]),
        ("write", [
            "成稿", "写作", "章节", "文稿", "继续写", "改稿", "润色",
            // Phase 4 (core 0.27.0): writing diagnostics, long-form blueprint audit and bilingual pairs.
            "诊断", "蓝图", "长文", "双语", "译文", "对照", "术语表",
        ]),
        ("discover", ["发现", "检索", "搜索", "文献", "找论文", "查文献", "收入"]),
        ("models", ["模型", "密钥", "预算", "token", "设置", "账户", "TokenDance", "BYOK", "本地 CLI", "Claude Code", "Codex", "自带密钥", "API Key"]),
    ];

    public static string? Route(string? input)
    {
        if (string.IsNullOrWhiteSpace(input))
        {
            return null;
        }

        var text = input.Trim();
        foreach (var (target, keywords) in Rules)
        {
            foreach (var keyword in keywords)
            {
                if (text.Contains(keyword, StringComparison.OrdinalIgnoreCase))
                {
                    return target;
                }
            }
        }

        return null;
    }

    public static string RouteStepForStage(string? stage) => stage switch
    {
        "literature" => "discover",
        "design" or "data" => "read",
        "writing" => "write",
        "done" => "review",
        _ => "desk",
    };
}
