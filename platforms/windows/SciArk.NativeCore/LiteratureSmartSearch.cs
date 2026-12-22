using System.Text.Json;
using System.Text.RegularExpressions;

namespace SciArk.NativeCore;

/// <summary>
/// Pure client-side planning helpers for aggregated literature search. The Rust core owns the
/// network search, prompt assembly and deterministic verification; this type only parses bounded
/// model replies, provides a local lexical fallback, merges already-fetched records and resolves
/// campus source templates. No credentials, cookies or page contents are persisted here.
/// </summary>
public sealed class LiteratureExpandPlan
{
    public string English { get; set; } = string.Empty;

    public string Chinese { get; set; } = string.Empty;

    public List<string> Concepts { get; set; } = [];

    /// <summary>Ordered, de-duplicated provider queries derived from the plan.</summary>
    public List<string> Queries(string original)
    {
        var queries = new List<string>();
        void Add(string? value)
        {
            var trimmed = value?.Trim();
            if (string.IsNullOrEmpty(trimmed) || trimmed.Length > 500)
            {
                return;
            }

            if (!queries.Contains(trimmed, StringComparer.OrdinalIgnoreCase))
            {
                queries.Add(trimmed);
            }
        }

        Add(original);
        Add(English);
        Add(Chinese);
        return queries.Take(3).ToList();
    }
}

public sealed class LiteratureRankEntry
{
    public int Index { get; set; }

    public double Score { get; set; }

    public string Reason { get; set; } = string.Empty;
}

public sealed class LiteratureRankPlan
{
    public string Summary { get; set; } = string.Empty;

    public List<LiteratureRankEntry> Items { get; set; } = [];
}

public sealed class RankedPaper
{
    public PaperRecord Record { get; set; } = new();

    public double Score { get; set; }

    public string Reason { get; set; } = string.Empty;
}

public sealed class CampusSearchTarget
{
    public string SourceId { get; set; } = string.Empty;

    public string Label { get; set; } = string.Empty;

    public string Url { get; set; } = string.Empty;

    /// <summary>True when the resolved URL already has the URL-encoded query substituted for {q}.</summary>
    public bool EmbeddedQuery { get; set; }

    /// <summary>True when the browser should fill and submit the page's own search box.</summary>
    public bool NeedsAutoSearch { get; set; }

    public bool IsManual { get; set; }
}

public static partial class LiteratureSmartSearch
{
    private const int MaxExpandQueries = 3;
    private const int MaxConceptCount = 8;
    private const int MaxRankCandidates = 30;

    [GeneratedRegex(@"[a-z0-9]{2,}|[\u4e00-\u9fff]{2,}", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex TermRegex();

    public static string? ExtractJsonObject(string? reply)
    {
        if (string.IsNullOrWhiteSpace(reply))
        {
            return null;
        }

        var start = reply.IndexOf('{');
        var end = reply.LastIndexOf('}');
        return start >= 0 && end > start ? reply[start..(end + 1)] : null;
    }

    public static bool TryParseExpand(string? reply, out LiteratureExpandPlan plan)
    {
        plan = new LiteratureExpandPlan();
        var slice = ExtractJsonObject(reply);
        if (slice is null)
        {
            return false;
        }

        try
        {
            using var document = JsonDocument.Parse(slice);
            if (document.RootElement.ValueKind != JsonValueKind.Object)
            {
                return false;
            }

            var root = document.RootElement;
            var english = ReadString(root, "english").Trim();
            var chinese = ReadString(root, "chinese").Trim();
            if (english.Length == 0 && chinese.Length == 0)
            {
                return false;
            }

            if (english.Length > 500 || chinese.Length > 500)
            {
                return false;
            }

            var concepts = new List<string>();
            if (root.TryGetProperty("concepts", out var conceptsElement)
                && conceptsElement.ValueKind != JsonValueKind.Null)
            {
                if (conceptsElement.ValueKind != JsonValueKind.Array)
                {
                    return false;
                }

                foreach (var item in conceptsElement.EnumerateArray())
                {
                    if (item.ValueKind != JsonValueKind.String)
                    {
                        return false;
                    }

                    var value = (item.GetString() ?? string.Empty).Trim();
                    if (value.Length is > 0 and <= 120 && !concepts.Contains(value, StringComparer.OrdinalIgnoreCase))
                    {
                        concepts.Add(value);
                    }

                    if (concepts.Count >= MaxConceptCount)
                    {
                        break;
                    }
                }
            }

            plan = new LiteratureExpandPlan
            {
                English = english,
                Chinese = chinese,
                Concepts = concepts,
            };
            return true;
        }
        catch (JsonException)
        {
            return false;
        }
    }

    public static bool TryParseRank(string? reply, int candidateCount, out LiteratureRankPlan plan)
    {
        plan = new LiteratureRankPlan();
        if (candidateCount <= 0 || candidateCount > MaxRankCandidates * 2)
        {
            return false;
        }

        var slice = ExtractJsonObject(reply);
        if (slice is null)
        {
            return false;
        }

        try
        {
            using var document = JsonDocument.Parse(slice);
            if (document.RootElement.ValueKind != JsonValueKind.Object)
            {
                return false;
            }

            var root = document.RootElement;
            var summary = ReadString(root, "summary").Trim();
            if (summary.Length > 600
                || !root.TryGetProperty("items", out var itemsElement)
                || itemsElement.ValueKind != JsonValueKind.Array)
            {
                return false;
            }

            if (!root.TryGetProperty("summary", out var summaryElement)
                || summaryElement.ValueKind != JsonValueKind.String
                || summary.Length == 0)
            {
                return false;
            }

            var seen = new HashSet<int>();
            var items = new List<LiteratureRankEntry>();
            foreach (var item in itemsElement.EnumerateArray())
            {
                if (item.ValueKind != JsonValueKind.Object)
                {
                    return false;
                }

                if (!item.TryGetProperty("index", out var indexElement)
                    || !indexElement.TryGetInt32(out var index)
                    || index < 0
                    || index >= candidateCount
                    || !seen.Add(index))
                {
                    return false;
                }

                if (!item.TryGetProperty("score", out var scoreElement)
                    || scoreElement.ValueKind != JsonValueKind.Number
                    || !scoreElement.TryGetDouble(out var score)
                    || double.IsNaN(score)
                    || score < 0.0
                    || score > 1.0)
                {
                    return false;
                }

                var reason = ReadString(item, "reason").Trim();
                if (reason.Length == 0 || reason.Length > 400)
                {
                    return false;
                }

                items.Add(new LiteratureRankEntry
                {
                    Index = index,
                    Score = score,
                    Reason = reason,
                });
            }

            if (items.Count == 0 || items.Count > MaxRankCandidates * 2)
            {
                return false;
            }

            plan = new LiteratureRankPlan
            {
                Summary = summary,
                Items = items,
            };
            return true;
        }
        catch (JsonException)
        {
            return false;
        }
    }

    /// <summary>
    /// Deterministic source credibility priority used only to break equal-score ties (lower wins).
    /// Unknown sources rank between the named providers and the campus connectors.
    /// </summary>
    public static int SourcePriority(string? source)
    {
        var normalized = (source ?? string.Empty).Trim().ToLowerInvariant();
        if (normalized.Length == 0)
        {
            return 15;
        }

        if (normalized.StartsWith("campus-", StringComparison.Ordinal))
        {
            return 20;
        }

        return normalized switch
        {
            "crossref" => 0,
            "openalex" => 1,
            "europepmc" => 2,
            "pubmed" => 3,
            "arxiv" => 4,
            "doaj" => 5,
            "semanticscholar" => 6,
            "google-scholar" => 7,
            "google-research" => 8,
            _ => 15,
        };
    }

    /// <summary>True when the record carries an http(s) link the user can follow.</summary>
    public static bool SupportsOpenAccessLink(PaperRecord record)
    {
        if (record is null || string.IsNullOrWhiteSpace(record.Url))
        {
            return false;
        }

        return Uri.TryCreate(record.Url.Trim(), UriKind.Absolute, out var uri)
            && (uri.Scheme == Uri.UriSchemeHttp || uri.Scheme == Uri.UriSchemeHttps);
    }

    /// <summary>Deterministic fallback when no chat model profile is configured or the call fails.</summary>
    public static List<RankedPaper> HeuristicRank(string question, IReadOnlyList<PaperRecord> records)
    {
        var queryTerms = Tokenize(question);
        var ranked = new List<RankedPaper>(records.Count);
        for (var index = 0; index < records.Count; index++)
        {
            ranked.Add(HeuristicScore(records[index], queryTerms));
        }

        return ranked
            .Select((item, index) => (item, index))
            .OrderByDescending(pair => pair.item.Score)
            .ThenBy(pair => SourcePriority(pair.item.Record.Source))
            .ThenBy(pair => pair.item.Record.Year is null ? 1 : 0)
            .ThenByDescending(pair => pair.item.Record.Year ?? int.MinValue)
            .ThenBy(pair => SupportsOpenAccessLink(pair.item.Record) ? 0 : 1)
            .ThenBy(pair => pair.index)
            .Select(pair => pair.item)
            .ToList();
    }

    public static List<RankedPaper> ApplyRankPlan(
        string question,
        IReadOnlyList<PaperRecord> records,
        LiteratureRankPlan plan)
    {
        var byIndex = plan.Items
            .Where(item => item.Index >= 0 && item.Index < records.Count)
            .GroupBy(item => item.Index)
            .ToDictionary(group => group.Key, group => group.First());
        var local = HeuristicRank(question, records);
        var result = new List<RankedPaper>(records.Count);
        for (var index = 0; index < records.Count; index++)
        {
            if (byIndex.TryGetValue(index, out var item))
            {
                result.Add(new RankedPaper
                {
                    Record = records[index],
                    Score = Math.Clamp(item.Score, 0.0, 1.0),
                    Reason = item.Reason,
                });
            }
            else
            {
                result.Add(new RankedPaper
                {
                    Record = records[index],
                    Score = Math.Clamp(local[index].Score * 0.5, 0.0, 1.0),
                    Reason = "模型未给出评分；按本地关键词匹配保留。",
                });
            }
        }

        return result
            .Select((item, index) => (item, index))
            .OrderByDescending(pair => pair.item.Score)
            .ThenBy(pair => SourcePriority(pair.item.Record.Source))
            .ThenBy(pair => pair.item.Record.Year is null ? 1 : 0)
            .ThenByDescending(pair => pair.item.Record.Year ?? int.MinValue)
            .ThenBy(pair => SupportsOpenAccessLink(pair.item.Record) ? 0 : 1)
            .ThenBy(pair => pair.index)
            .Select(pair => pair.item)
            .ToList();
    }

    /// <summary>
    /// Builds the camelCase JSON object stored by <c>discover.report.save</c> for a finished search.
    /// <c>generatedAt</c>/<c>createdAt</c> are omitted: the core stamps the timestamp.
    /// </summary>
    public static Dictionary<string, object?> BuildSearchReportPayload(
        string query,
        IReadOnlyList<string> queries,
        bool smart,
        bool modelExpandUsed,
        bool modelRankUsed,
        IReadOnlyList<LiteratureSourceReport> reports,
        IReadOnlyList<LiteratureSourceContribution> contributions,
        int totalBeforeDedupe,
        int duplicatesRemoved,
        int totalUnique,
        int returned,
        IReadOnlyList<string> notes)
    {
        return new Dictionary<string, object?>
        {
            ["query"] = query ?? string.Empty,
            ["queries"] = queries is null ? new List<string>() : [.. queries],
            ["smart"] = smart,
            ["modelExpandUsed"] = modelExpandUsed,
            ["modelRankUsed"] = modelRankUsed,
            ["reports"] = reports is null ? new List<LiteratureSourceReport>() : [.. reports],
            ["contributions"] = contributions is null
                ? new List<LiteratureSourceContribution>()
                : [.. contributions],
            ["totalBeforeDedupe"] = totalBeforeDedupe,
            ["duplicatesRemoved"] = duplicatesRemoved,
            ["totalUnique"] = totalUnique,
            ["returned"] = returned,
            ["notes"] = notes is null ? new List<string>() : [.. notes],
        };
    }

    /// <summary>Build the bounded candidate list expected by the core's literature.rank task.</summary>
    public static List<Dictionary<string, object?>> BuildRankCandidates(
        IReadOnlyList<PaperRecord> records,
        int max = MaxRankCandidates)
    {
        var safeMax = Math.Clamp(max, 1, MaxRankCandidates);
        var candidates = new List<Dictionary<string, object?>>();
        for (var index = 0; index < records.Count && index < safeMax; index++)
        {
            var record = records[index];
            candidates.Add(new Dictionary<string, object?>
            {
                ["index"] = index,
                ["title"] = (record.Title ?? string.Empty).Trim(),
                ["authors"] = record.Authors ?? [],
                ["year"] = record.Year,
                ["venue"] = record.Venue ?? string.Empty,
                ["abstract"] = record.Abstract ?? string.Empty,
                ["source"] = record.Source ?? string.Empty,
            });
        }

        return candidates;
    }

    /// <summary>Merge provider and campus records, merging duplicates and keeping longer abstracts.</summary>
    public static List<PaperRecord> MergeAndDedupe(IEnumerable<PaperRecord> records)
    {
        var merged = new List<PaperRecord>();
        var byDoi = new Dictionary<string, int>(StringComparer.Ordinal);
        var byTitle = new Dictionary<string, int>(StringComparer.Ordinal);

        foreach (var source in records)
        {
            var title = (source.Title ?? string.Empty).Trim();
            if (title.Length == 0)
            {
                continue;
            }

            var doi = NormalizeDoi(source.Doi);
            var titleKey = TitleKey(source, title);
            var matchIndex = -1;
            if (doi.Length > 0 && byDoi.TryGetValue(doi, out var doiIndex))
            {
                matchIndex = doiIndex;
            }
            else if (titleKey.Length > 0 && byTitle.TryGetValue(titleKey, out var titleIndex))
            {
                matchIndex = titleIndex;
            }

            if (matchIndex < 0)
            {
                var copy = Clone(source);
                copy.Title = title;
                copy.Doi = doi.Length > 0 ? doi : source.Doi;
                var position = merged.Count;
                merged.Add(copy);
                if (doi.Length > 0)
                {
                    byDoi[doi] = position;
                }

                if (titleKey.Length > 0)
                {
                    byTitle[titleKey] = position;
                }

                continue;
            }

            MergeInto(merged[matchIndex], source, doi, titleKey, byDoi, byTitle, matchIndex);
        }

        return merged;
    }

    /// <summary>Resolve one campus source to a query URL or an entry page for page-level auto search.</summary>
    public static CampusSearchTarget? BuildCampusTarget(
        CampusSourceInfo source,
        CampusSchoolSelection? school,
        string query)
    {
        var templateKey = source.Id switch
        {
            "campus-cnki" => "cnki",
            "campus-wanfang" => "wanfang",
            "campus-scholar" => "scholar",
            _ => source.Id,
        };
        var template = string.Empty;
        if (school is not null
            && school.Templates.TryGetValue(templateKey, out var derived)
            && !string.IsNullOrWhiteSpace(derived))
        {
            template = derived.Trim();
        }
        else if (!string.IsNullOrWhiteSpace(source.SearchUrl))
        {
            template = source.SearchUrl.Trim();
        }

        if (template.Length == 0 || !Uri.TryCreate(template.Replace("{q}", "query", StringComparison.Ordinal), UriKind.Absolute, out _))
        {
            return null;
        }

        var encoded = Uri.EscapeDataString((query ?? string.Empty).Trim());
        var hasPlaceholder = template.Contains("{q}", StringComparison.Ordinal);
        var url = hasPlaceholder ? template.Replace("{q}", encoded, StringComparison.Ordinal) : template;
        return new CampusSearchTarget
        {
            SourceId = source.Id,
            Label = source.Label,
            Url = url,
            EmbeddedQuery = hasPlaceholder,
            NeedsAutoSearch = !hasPlaceholder,
            IsManual = source.Manual || !hasPlaceholder,
        };
    }

    private static RankedPaper HeuristicScore(PaperRecord record, IReadOnlyList<string> queryTerms)
    {
        if (queryTerms.Count == 0)
        {
            return new RankedPaper
            {
                Record = record,
                Score = 0.1,
                Reason = "本地回退：检索词没有可匹配的字母或中文词。",
            };
        }

        var title = (record.Title ?? string.Empty).ToLowerInvariant();
        var abstractText = (record.Abstract ?? string.Empty).ToLowerInvariant();
        var venue = (record.Venue ?? string.Empty).ToLowerInvariant();
        var matched = 0;
        double total = 0;
        foreach (var term in queryTerms)
        {
            var weight = 0;
            if (title.Contains(term, StringComparison.Ordinal))
            {
                weight = 3;
            }
            else if (abstractText.Contains(term, StringComparison.Ordinal))
            {
                weight = 1;
            }
            else if (venue.Contains(term, StringComparison.Ordinal))
            {
                weight = 1;
            }

            if (weight > 0)
            {
                matched++;
                total += weight;
            }
        }

        var maxWeight = queryTerms.Count * 3.0;
        var score = maxWeight > 0 ? Math.Clamp(total / maxWeight, 0.0, 1.0) : 0.0;
        if (score > 0)
        {
            score = Math.Clamp(0.15 + score * 0.85, 0.0, 1.0);
        }
        else
        {
            score = 0.05;
        }

        return new RankedPaper
        {
            Record = record,
            Score = Math.Round(score, 3),
            Reason = matched > 0
                ? $"本地关键词匹配：命中 {matched}/{queryTerms.Count} 个检索词。"
                : "本地回退：标题与摘要未命中检索词。",
        };
    }

    private static List<string> Tokenize(string? text)
    {
        var terms = new List<string>();
        if (string.IsNullOrWhiteSpace(text))
        {
            return terms;
        }

        foreach (Match match in TermRegex().Matches(text.ToLowerInvariant()))
        {
            var token = match.Value;
            if (token.Length == 0)
            {
                continue;
            }

            if (token[0] is >= '\u4e00' and <= '\u9fff' && token.Length >= 2)
            {
                for (var i = 0; i < token.Length - 1; i++)
                {
                    Add(token.Substring(i, 2));
                }

                if (token.Length <= 8)
                {
                    Add(token);
                }
            }
            else
            {
                Add(token);
            }
        }

        return terms;

        void Add(string term)
        {
            if (!terms.Contains(term, StringComparer.Ordinal))
            {
                terms.Add(term);
            }
        }
    }

    private static string NormalizeDoi(string? value)
    {
        var doi = (value ?? string.Empty).Trim().ToLowerInvariant();
        foreach (var prefix in new[] { "https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "doi:" })
        {
            if (doi.StartsWith(prefix, StringComparison.Ordinal))
            {
                doi = doi[prefix.Length..].Trim();
                break;
            }
        }

        return doi.TrimEnd('.', ',', ';');
    }

    private static string TitleKey(PaperRecord record, string title)
    {
        var normalized = Regex.Replace(title.ToLowerInvariant(), @"[^\p{L}\p{N}]+", string.Empty);
        if (normalized.Length == 0)
        {
            return string.Empty;
        }

        var author = (record.Authors ?? [])
            .Select(name => (name ?? string.Empty).Trim())
            .FirstOrDefault(name => name.Length > 0) ?? string.Empty;
        var surname = author.Split([' ', ',', '，', '　'], StringSplitOptions.RemoveEmptyEntries).LastOrDefault()?.ToLowerInvariant() ?? string.Empty;
        return normalized + "|" + surname + "|" + (record.Year?.ToString() ?? string.Empty);
    }

    private static PaperRecord Clone(PaperRecord source) => new()
    {
        Title = source.Title,
        Authors = source.Authors is null ? [] : [.. source.Authors],
        Year = source.Year,
        Venue = source.Venue,
        Doi = source.Doi,
        Abstract = source.Abstract,
        Url = source.Url,
        Source = source.Source,
    };

    private static void MergeInto(
        PaperRecord target,
        PaperRecord source,
        string doi,
        string titleKey,
        Dictionary<string, int> byDoi,
        Dictionary<string, int> byTitle,
        int index)
    {
        if (string.IsNullOrWhiteSpace(target.Venue) && !string.IsNullOrWhiteSpace(source.Venue))
        {
            target.Venue = source.Venue;
        }

        if (target.Year is null && source.Year is not null)
        {
            target.Year = source.Year;
        }

        if (string.IsNullOrWhiteSpace(target.Url) && !string.IsNullOrWhiteSpace(source.Url))
        {
            target.Url = source.Url;
        }

        if (target.Authors is null || target.Authors.Count == 0)
        {
            target.Authors = source.Authors is null ? [] : [.. source.Authors];
        }

        if ((source.Abstract ?? string.Empty).Length > (target.Abstract ?? string.Empty).Length)
        {
            target.Abstract = source.Abstract ?? string.Empty;
        }

        if (string.IsNullOrWhiteSpace(target.Doi) && doi.Length > 0)
        {
            target.Doi = doi;
            byDoi[doi] = index;
        }

        if (titleKey.Length > 0 && !byTitle.ContainsKey(titleKey))
        {
            byTitle[titleKey] = index;
        }
    }

    private static string ReadString(JsonElement element, string property)
    {
        return element.TryGetProperty(property, out var value) && value.ValueKind == JsonValueKind.String
            ? value.GetString() ?? string.Empty
            : string.Empty;
    }
}
