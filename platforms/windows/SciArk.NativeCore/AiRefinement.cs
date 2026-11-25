using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>Outcome of one "用 AI 细化" attempt. On failure the heuristic schema is untouched.</summary>
public sealed class AiRefinementResult
{
    public CampusPageSchema Schema { get; init; } = new();

    public int AppliedCount { get; init; }

    public int KeptCount { get; init; }

    public int DroppedCount { get; init; }

    public string Notes { get; init; } = string.Empty;

    /// <summary>Chinese failure explanation; null on success.</summary>
    public string? Error { get; init; }

    public bool Success => Error is null;
}

/// <summary>
/// Gate M4 client-side refinement: builds a strictly bounded probe summary, asks the model for the
/// ten selectors, and only accepts selectors that literally appeared in the probe. The heuristic
/// value stays for every field the model skipped, invented, or mangled.
/// </summary>
public static class AiRefinement
{
    /// <summary>Upper bound for the whole prompt, matching the protocol's 2500-character budget.</summary>
    public const int MaxPromptChars = 2500;

    private const int MaxNotesChars = 500;

    private static readonly JsonSerializerOptions SummaryJsonOptions = new()
    {
        WriteIndented = false,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    };

    /// <summary>
    /// Builds the compact, JSON-only probe summary. It never reads <see cref="CampusPageProbe.Text"/>;
    /// fields shrink progressively until the serialized summary fits <paramref name="maxChars"/>.
    /// </summary>
    public static string BuildProbeSummary(CampusPageProbe probe, int maxChars = MaxPromptChars)
    {
        ArgumentNullException.ThrowIfNull(probe);
        var budget = Math.Max(240, maxChars);

        for (var level = 0; level <= 8; level++)
        {
            var summary = SerializeSummary(probe, level);
            if (summary.Length <= budget)
            {
                return summary;
            }
        }

        // Level 8 contains only trimmed title/url/source, so this branch is effectively unreachable.
        return SerializeSummary(probe, 9);
    }

    /// <summary>The exact user message sent to the model (summary JSON plus constant instructions).</summary>
    public static string BuildPrompt(CampusPageProbe probe)
    {
        ArgumentNullException.ThrowIfNull(probe);

        const string prefix =
            "你是网页结构分析助手。下面 JSON 是校园检索结果页的 DOM 探测摘要（只有标题、URL、来源、表单和候选容器，没有页面正文）。\n" +
            "请只根据摘要推断 CSS 选择器，输出严格 JSON，不要 Markdown、解释或多余文字：\n" +
            "{\"fields\":{\"queryInputSelector\":null,\"submitSelector\":null,\"itemSelector\":null,\"titleSelector\":null,\"linkSelector\":null,\"authorsSelector\":null,\"yearSelector\":null,\"venueSelector\":null,\"abstractSelector\":null,\"nextPageSelector\":null},\"notes\":\"...\"}\n" +
            "规则：\n" +
            "1. fields 只能包含上面十个键；无法判断时填 null。\n" +
            "2. 每个选择器必须直接来自摘要中出现过的 selector 字符串，不得编造、拼接或改写。\n" +
            "3. notes 用一句中文说明不确定的地方。\n" +
            "摘要：";

        const string suffix = "\n只输出 JSON。";
        var summaryBudget = MaxPromptChars - prefix.Length - suffix.Length;
        var summary = BuildProbeSummary(probe, summaryBudget);
        return prefix + summary + suffix;
    }

    /// <summary>
    /// Parses the model reply and applies it over <paramref name="heuristic"/>. The input schema is
    /// never mutated; the returned schema is a copy.
    /// </summary>
    public static AiRefinementResult Apply(
        CampusPageProbe probe,
        CampusPageSchema heuristic,
        string replyContent,
        string model)
    {
        ArgumentNullException.ThrowIfNull(probe);
        ArgumentNullException.ThrowIfNull(heuristic);

        if (string.IsNullOrWhiteSpace(replyContent))
        {
            return Failure("AI 返回为空，未做修改。", heuristic);
        }

        var json = ExtractFirstJsonObject(replyContent);
        if (json is null)
        {
            return Failure("AI 返回的内容不是 JSON 对象，未做修改。", heuristic);
        }

        JsonDocument document;
        try
        {
            document = JsonDocument.Parse(json);
        }
        catch (JsonException ex)
        {
            return Failure($"AI 返回的 JSON 无法解析：{ex.Message}", heuristic);
        }

        using (document)
        {
            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object
                || !root.TryGetProperty("fields", out var fields)
                || fields.ValueKind != JsonValueKind.Object)
            {
                return Failure("AI 返回缺少 fields 对象，未做修改。", heuristic);
            }

            var notes = root.TryGetProperty("notes", out var notesElement)
                        && notesElement.ValueKind == JsonValueKind.String
                ? (notesElement.GetString() ?? string.Empty).Trim()
                : string.Empty;

            var grounded = ProbeSelectors(probe);
            var schema = Clone(heuristic);
            var applied = 0;
            var dropped = 0;
            var droppedNames = new List<string>();

            foreach (var field in CampusPageSchema.SelectorFieldNames)
            {
                if (!fields.TryGetProperty(field, out var value) || value.ValueKind != JsonValueKind.String)
                {
                    continue;
                }

                var selector = (value.GetString() ?? string.Empty).Trim();
                if (selector.Length == 0)
                {
                    continue;
                }

                if (!grounded.Contains(NormalizeSelector(selector)))
                {
                    dropped++;
                    droppedNames.Add(field);
                    continue;
                }

                SetSelector(schema, field, selector);
                applied++;
            }

            if (applied == 0)
            {
                return Failure("AI 没有返回探测结果中出现过的选择器，已保留启发式结果。", heuristic);
            }

            schema.GeneratedBy = "ai";
            schema.AiModel = string.IsNullOrWhiteSpace(model) ? "unknown" : model.Trim();
            schema.Notes = BuildNotes(notes, dropped, droppedNames);

            return new AiRefinementResult
            {
                Schema = schema,
                AppliedCount = applied,
                KeptCount = CampusPageSchema.SelectorFieldNames.Length - applied,
                DroppedCount = dropped,
                Notes = schema.Notes,
            };
        }
    }

    /// <summary>True when the selector literally appears in one of the probe's selector fields.</summary>
    public static bool IsGroundedSelector(string? selector, CampusPageProbe probe)
    {
        if (string.IsNullOrWhiteSpace(selector))
        {
            return false;
        }

        return ProbeSelectors(probe).Contains(NormalizeSelector(selector));
    }

    /// <summary>All selectors the probe reported (forms, form inputs, candidate containers).</summary>
    public static IReadOnlySet<string> ProbeSelectors(CampusPageProbe probe)
    {
        ArgumentNullException.ThrowIfNull(probe);
        var selectors = new HashSet<string>(StringComparer.Ordinal);

        void Add(string? selector)
        {
            var normalized = NormalizeSelector(selector);
            if (normalized.Length > 0)
            {
                selectors.Add(normalized);
            }
        }

        foreach (var form in probe.Forms)
        {
            Add(form.Selector);
            foreach (var input in form.Inputs)
            {
                Add(input.Selector);
            }
        }

        foreach (var candidate in probe.Candidates)
        {
            Add(candidate.Selector);
        }

        return selectors;
    }

    private static string SerializeSummary(CampusPageProbe probe, int level)
    {
        var formCount = level switch
        {
            0 => 10,
            1 => 7,
            2 => 4,
            3 => 1,
            _ => 0,
        };
        var candidateCount = level switch
        {
            0 => 8,
            1 => 6,
            2 => 4,
            3 => 2,
            _ => 0,
        };
        var inputCount = level switch
        {
            0 => 6,
            1 => 3,
            _ => 1,
        };
        var sampleCount = level switch
        {
            0 => 3,
            1 => 1,
            _ => 0,
        };
        var selectorCap = level switch
        {
            0 => 160,
            1 => 120,
            2 => 90,
            3 => 60,
            _ => 40,
        };
        var titleCap = level switch
        {
            0 => 160,
            1 => 120,
            2 => 90,
            _ => 60,
        };

        var summary = new
        {
            title = Clip(probe.Title, titleCap),
            url = Clip(probe.Url, level <= 1 ? 240 : 160),
            source = Clip(probe.Source, 60),
            forms = probe.Forms.Take(formCount).Select(form => new
            {
                selector = Clip(form.Selector, selectorCap),
                method = Clip(form.Method, 8),
                inputs = form.Inputs.Take(inputCount).Select(input => new
                {
                    name = Clip(input.Name, 40),
                    type = Clip(input.Type, 16),
                    selector = Clip(input.Selector, selectorCap),
                }).ToList(),
            }).ToList(),
            candidates = probe.Candidates.Take(candidateCount).Select(candidate => new
            {
                selector = Clip(candidate.Selector, selectorCap),
                count = candidate.Count,
                sampleTitles = candidate.SampleTitles.Take(sampleCount).Select(title => Clip(title, 90)).ToList(),
            }).ToList(),
        };

        return JsonSerializer.Serialize(summary, SummaryJsonOptions);
    }

    private static string Clip(string? value, int maxChars)
    {
        var text = (value ?? string.Empty).Trim();
        if (text.Length <= maxChars)
        {
            return text;
        }

        var cut = maxChars;
        if (cut > 0 && char.IsHighSurrogate(text[cut - 1]))
        {
            cut--;
        }

        return text[..cut];
    }

    private static string NormalizeSelector(string? selector) =>
        string.Join(' ', (selector ?? string.Empty).Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries));

    private static CampusPageSchema Clone(CampusPageSchema source) => new()
    {
        Id = source.Id,
        School = source.School,
        Source = source.Source,
        PlatformId = source.PlatformId,
        Url = source.Url,
        Title = source.Title,
        QueryInputSelector = source.QueryInputSelector,
        SubmitSelector = source.SubmitSelector,
        ItemSelector = source.ItemSelector,
        TitleSelector = source.TitleSelector,
        LinkSelector = source.LinkSelector,
        AuthorsSelector = source.AuthorsSelector,
        YearSelector = source.YearSelector,
        VenueSelector = source.VenueSelector,
        AbstractSelector = source.AbstractSelector,
        NextPageSelector = source.NextPageSelector,
        GeneratedBy = source.GeneratedBy,
        Confidence = source.Confidence,
        AiModel = source.AiModel,
        CapturedAt = source.CapturedAt,
        Notes = source.Notes,
    };

    private static void SetSelector(CampusPageSchema schema, string field, string selector)
    {
        switch (field)
        {
            case "queryInputSelector": schema.QueryInputSelector = selector; break;
            case "submitSelector": schema.SubmitSelector = selector; break;
            case "itemSelector": schema.ItemSelector = selector; break;
            case "titleSelector": schema.TitleSelector = selector; break;
            case "linkSelector": schema.LinkSelector = selector; break;
            case "authorsSelector": schema.AuthorsSelector = selector; break;
            case "yearSelector": schema.YearSelector = selector; break;
            case "venueSelector": schema.VenueSelector = selector; break;
            case "abstractSelector": schema.AbstractSelector = selector; break;
            case "nextPageSelector": schema.NextPageSelector = selector; break;
        }
    }

    private static string BuildNotes(string notes, int dropped, IReadOnlyList<string> droppedNames)
    {
        var builder = new StringBuilder(notes);
        if (builder.Length > MaxNotesChars)
        {
            builder.Length = MaxNotesChars;
        }

        if (dropped > 0)
        {
            if (builder.Length > 0 && builder[^1] is not ('。' or '；' or '，' or '.'))
            {
                builder.Append('。');
            }

            builder.Append("已忽略 ").Append(dropped).Append(" 个未在探测结果中出现的选择器");
            if (droppedNames.Count > 0)
            {
                builder.Append("（").Append(string.Join("、", droppedNames)).Append('）');
            }

            builder.Append('。');
        }

        if (builder.Length == 0)
        {
            builder.Append("AI 细化完成。");
        }

        return builder.ToString();
    }

    private static AiRefinementResult Failure(string error, CampusPageSchema heuristic) => new()
    {
        Schema = heuristic,
        Error = error,
    };

    /// <summary>
    /// Finds the first complete JSON object in a reply, tolerating ```json fences or trailing prose.
    /// Returns null when no balanced object exists.
    /// </summary>
    private static string? ExtractFirstJsonObject(string text)
    {
        var start = text.IndexOf('{');
        if (start < 0)
        {
            return null;
        }

        var depth = 0;
        var inString = false;
        var escaped = false;
        for (var index = start; index < text.Length; index++)
        {
            var ch = text[index];
            if (inString)
            {
                if (escaped)
                {
                    escaped = false;
                }
                else if (ch == '\\')
                {
                    escaped = true;
                }
                else if (ch == '"')
                {
                    inString = false;
                }

                continue;
            }

            switch (ch)
            {
                case '"':
                    inString = true;
                    break;
                case '{':
                    depth++;
                    break;
                case '}':
                    depth--;
                    if (depth == 0)
                    {
                        return text[start..(index + 1)];
                    }

                    break;
            }
        }

        return null;
    }
}
