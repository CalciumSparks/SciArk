using System.Globalization;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>One reranked candidate; Index is the original position in the input list.</summary>
public sealed class RerankItem
{
    public int Index { get; set; }
    public double Score { get; set; }
    public string Text { get; set; } = string.Empty;
}

/// <summary>Deterministic rerank result with an honest fallback marker.</summary>
public sealed class RerankResult
{
    public bool UsedModel { get; set; }
    public string ModelId { get; set; } = string.Empty;
    public string FallbackReason { get; set; } = string.Empty;
    public List<RerankItem> Items { get; set; } = [];
}

/// <summary>
/// Optional local reranker pack status and lexical fallback. The <c>bge-reranker-v2-m3</c> pack
/// has NOT been pinned (no delivered file hashes), so it is never downloaded or claimed installed;
/// every call falls back to a deterministic local lexical scorer.
/// </summary>
public static class LocalRerank
{
    public const string PackId = "bge-reranker-v2-m3";
    public const string PendingPinState = "pending-pin";
    public const string FallbackReasonText = "optional rerank pack pending pinned SHA-256; lexical fallback used";
    public const string DetailText = "可选本地重排包尚未固定模型文件 SHA-256，暂未交付下载；当前检索自动回退到本地词法重排。";

    /// <summary>
    /// Status of the optional pack. Deliberately reports pending-pin / not installed: no file
    /// hashes exist in the catalog, so the pack cannot be verified or downloaded.
    /// </summary>
    public static LocalModelPackStatus GetRerankPackStatus() => new()
    {
        Id = PackId,
        DisplayName = PackId + " · 可选本地重排（尚未固定文件哈希）",
        Description = "可选本地重排模型，用于对检索候选重新排序；模型文件尚未固定 SHA-256，当前不提供下载。",
        License = string.Empty,
        LicenseUrl = string.Empty,
        SourceUrl = string.Empty,
        Revision = string.Empty,
        ModelId = PackId,
        Dimensions = 0,
        TotalBytes = 0,
        State = PendingPinState,
        Installed = false,
        Verified = false,
        Detail = DetailText,
        Directory = string.Empty,
        Files = [],
    };

    /// <summary>
    /// Deterministic lexical rerank over candidates. Scores use lowercase query terms (ASCII words
    /// of length >= 2 and CJK bigrams): term-frequency weighted plus a phrase bonus; ties preserve
    /// the original input order. Always reports the lexical fallback (UsedModel=false).
    /// </summary>
    public static RerankResult RerankCandidates(string query, IReadOnlyList<string> candidates, int topK = 5)
    {
        ArgumentNullException.ThrowIfNull(candidates);
        if (topK < 0) throw new ArgumentOutOfRangeException(nameof(topK), "topK must be non-negative.");
        var trimmedQuery = (query ?? string.Empty).Trim();
        var terms = ExtractTerms(trimmedQuery);
        var phrase = trimmedQuery.ToLowerInvariant();
        var items = new List<RerankItem>(candidates.Count);
        for (var index = 0; index < candidates.Count; index++)
        {
            var text = candidates[index] ?? string.Empty;
            var lower = text.ToLowerInvariant();
            var score = 0d;
            if (terms.Count > 0)
            {
                // Weighted term frequency: each distinct term contributes (1 + 0.1 * (tf - 1)).
                foreach (var (term, weight) in terms)
                {
                    var tf = CountOccurrences(lower, term);
                    if (tf > 0)
                    {
                        score += weight * (1d + 0.1d * (tf - 1));
                    }
                }
                // Query phrase bonus: full phrase match outweighs individual terms.
                if (phrase.Length >= 2 && lower.Contains(phrase, StringComparison.Ordinal))
                {
                    score += 2.0d;
                }
                // Normalize slightly by text length to keep long candidates from dominating; keep 6 decimals.
                if (score > 0 && text.Length > 0)
                {
                    score = Math.Round(score / (1d + Math.Sqrt(text.Length) / 32d), 6, MidpointRounding.AwayFromZero);
                }
            }
            items.Add(new RerankItem
            {
                Index = index,
                Score = Math.Round(score, 6, MidpointRounding.AwayFromZero),
                Text = text,
            });
        }

        var ordered = items
            .Select((item, position) => (item, position))
            .OrderByDescending(pair => pair.item.Score)
            .ThenBy(pair => pair.position)
            .Select(pair => pair.item)
            .ToList();
        if (topK > 0 && ordered.Count > topK)
        {
            ordered = ordered.Take(topK).ToList();
        }
        else if (topK == 0)
        {
            ordered.Clear();
        }
        return new RerankResult
        {
            UsedModel = false,
            ModelId = "lexical-fallback",
            FallbackReason = FallbackReasonText,
            Items = ordered,
        };
    }

    /// <summary>
    /// Future ONNX path placeholder: only runs when a pack is installed and verified against pinned
    /// hashes. No hashes are pinned yet, so this always returns false.
    /// </summary>
    public static bool TryModelRerank(string query, IReadOnlyList<string> candidates, int topK, out RerankResult result)
    {
        _ = query;
        _ = candidates;
        _ = topK;
        result = RerankCandidates(query, candidates, topK);
        return false;
    }

    private sealed record Term(string Text, double Weight);

    private static List<Term> ExtractTerms(string query)
    {
        var terms = new List<Term>();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        if (query.Length == 0) return terms;
        var lower = query.ToLowerInvariant();
        // ASCII words: length >= 2.
        var word = new StringBuilder();
        var cjkRun = new StringBuilder();
        void FlushWord()
        {
            if (word.Length >= 2)
            {
                var w = word.ToString();
                if (seen.Add(w)) terms.Add(new Term(w, 1.0d));
            }
            word.Clear();
        }
        void FlushCjk()
        {
            if (cjkRun.Length == 1)
            {
                var single = cjkRun.ToString();
                if (seen.Add(single)) terms.Add(new Term(single, 0.5d));
            }
            else if (cjkRun.Length > 1)
            {
                for (var i = 0; i + 1 < cjkRun.Length; i++)
                {
                    var bigram = cjkRun.ToString(i, 2);
                    if (seen.Add(bigram)) terms.Add(new Term(bigram, 0.8d));
                }
            }
            cjkRun.Clear();
        }
        foreach (var ch in lower)
        {
            if (IsAsciiWordChar(ch))
            {
                FlushCjk();
                word.Append(ch);
            }
            else if (IsCjk(ch))
            {
                FlushWord();
                cjkRun.Append(ch);
            }
            else
            {
                FlushWord();
                FlushCjk();
            }
        }
        FlushWord();
        FlushCjk();
        return terms;
    }

    private static bool IsAsciiWordChar(char ch) =>
        (ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9');

    private static bool IsCjk(char ch) =>
        (ch >= '\u4E00' && ch <= '\u9FFF') || (ch >= '\u3400' && ch <= '\u4DBF');

    private static int CountOccurrences(string text, string term)
    {
        if (term.Length == 0) return 0;
        var count = 0;
        var index = 0;
        while (true)
        {
            var found = text.IndexOf(term, index, StringComparison.Ordinal);
            if (found < 0) break;
            count++;
            index = found + term.Length;
        }
        return count;
    }
}
