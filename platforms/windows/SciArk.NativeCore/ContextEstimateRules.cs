namespace SciArk.NativeCore;

/// <summary>
/// Deterministic offline token estimate mirroring Phase 7.1 <c>ai.context.estimate</c>.
/// CJK characters are weighted higher than ASCII (~1.1 tokens/char vs ~0.25 tokens/char).
/// Estimates are explicitly heuristic and never truncate user input.
/// </summary>
public sealed record ContextBreakdown(
    int System,
    int TaskPrompt,
    int Evidence,
    int History,
    int Query,
    int OutputBudget
);

public sealed record ContextEstimate(
    string Schema,
    bool IsEstimate,
    ContextBreakdown Breakdown,
    int EstimatedTokens,
    int ContextWindow,
    double UsagePercent,
    string Status,
    IReadOnlyList<string> Advice
);

public static class ContextEstimateRules
{
    public const string SchemaId = "sciark-context@1";
    public const int DefaultContextWindow = 8192;
    public const int DefaultOutputBudget = 1024;

    public static int EstimateTextTokens(string? text)
    {
        if (string.IsNullOrEmpty(text))
        {
            return 0;
        }

        double total = 0;
        foreach (var ch in text)
        {
            total += IsCjk(ch) ? 1.1 : (char.IsWhiteSpace(ch) ? 0.15 : 0.25);
        }
        return Math.Max(1, (int)Math.Ceiling(total));
    }

    public static int EstimateCharsTokens(int chars)
    {
        if (chars <= 0)
        {
            return 0;
        }
        return (int)Math.Ceiling(chars * 0.5);
    }

    public static ContextEstimate Estimate(
        int systemPromptChars = 0,
        int taskPromptChars = 0,
        int evidenceChars = 0,
        int historyChars = 0,
        int queryChars = 0,
        string? queryText = null,
        string? evidenceText = null,
        int outputBudget = DefaultOutputBudget,
        int contextWindow = DefaultContextWindow)
    {
        var window = contextWindow > 0 ? contextWindow : DefaultContextWindow;
        var outBudget = Math.Max(0, outputBudget);
        var sysTokens = EstimateCharsTokens(Math.Max(0, systemPromptChars));
        var taskTokens = EstimateCharsTokens(Math.Max(0, taskPromptChars));
        var evTokens = evidenceText is not null
            ? EstimateTextTokens(evidenceText)
            : EstimateCharsTokens(Math.Max(0, evidenceChars));
        var histTokens = EstimateCharsTokens(Math.Max(0, historyChars));
        var qTokens = queryText is not null
            ? EstimateTextTokens(queryText)
            : EstimateCharsTokens(Math.Max(0, queryChars));

        var estimated = sysTokens + taskTokens + evTokens + histTokens + qTokens + outBudget;
        var usage = Math.Round((double)estimated / window * 100.0, 1);

        var status = usage >= 100.0
            ? "over_limit"
            : usage >= 80.0
                ? "near_limit"
                : "ok";

        var advice = new List<string>();
        if (status == "over_limit")
        {
            advice.Add("估算总 tokens 已超出当前上下文窗口，请减少附加证据或拆分问题；系统不会自动截断你的内容。");
        }
        else if (status == "near_limit")
        {
            advice.Add("估算用量已接近上下文窗口（≥80%），建议精简选区或证据条数以保留充足回答空间。");
        }
        else
        {
            advice.Add("估算用量在安全范围内（估算值与服务商实际分词器可能存在偏差）。");
        }

        return new ContextEstimate(
            Schema: SchemaId,
            IsEstimate: true,
            Breakdown: new ContextBreakdown(sysTokens, taskTokens, evTokens, histTokens, qTokens, outBudget),
            EstimatedTokens: estimated,
            ContextWindow: window,
            UsagePercent: usage,
            Status: status,
            Advice: advice
        );
    }

    public static string FormatChipLabel(ContextEstimate estimate) =>
        $"≈ {estimate.EstimatedTokens:N0} / {estimate.ContextWindow:N0} tok ({estimate.UsagePercent:0.#}%)";

    private static bool IsCjk(char ch) =>
        (ch >= '\u4E00' && ch <= '\u9FFF')
        || (ch >= '\u3400' && ch <= '\u4DBF')
        || (ch >= '\u3000' && ch <= '\u303F')
        || (ch >= '\uFF00' && ch <= '\uFFEF');
}
