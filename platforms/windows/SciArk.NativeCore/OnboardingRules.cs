using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// One step of the local first-run guide ("研究入门"). Steps map the research route:
/// connect a model, discover literature, collect it into the project, extract evidence,
/// produce claims/suggestions and finally accept/review.
/// </summary>
public sealed class OnboardingStep
{
    public string Id { get; init; } = string.Empty;
    public string Number { get; init; } = string.Empty;
    public string Title { get; init; } = string.Empty;
    public string Description { get; init; } = string.Empty;
    public string ActionLabel { get; init; } = string.Empty;
    /// <summary>ResearchDeskPage tab or dialog target: models | discover | read | synthesize | write | review.</summary>
    public string Target { get; init; } = string.Empty;
}

/// <summary>
/// Data-derived facts used to compute onboarding progress. Higher-level flags are only set from
/// data the desk has actually loaded; unavailable/unknown data leaves the step incomplete instead
/// of guessing.
/// </summary>
public sealed class OnboardingFacts
{
    public bool ProfilesKnown { get; init; }
    public int ProfilesCount { get; init; }
    public bool HasEnabledProfile { get; init; }
    public bool PapersKnown { get; init; }
    public int PapersTotal { get; init; }
    /// <summary>True when the project has a structured draft whose content or claims exist.</summary>
    public bool DraftKnown { get; init; }
    public bool HasDraft { get; init; }
    public bool EvidenceKnown { get; init; }
    public int EvidenceCount { get; init; }
    public int ActiveEvidenceCount { get; init; }
    public bool ClaimsKnown { get; init; }
    public int ClaimsCount { get; init; }
    public bool SuggestionsKnown { get; init; }
    public int SuggestionsCount { get; init; }
    public int AcceptedSuggestionsCount { get; init; }
    public bool ReviewKnown { get; init; }
    public bool ReviewCompleted { get; init; }
}

/// <summary>Progress summary; nextTarget is null once every step is complete.</summary>
public sealed class OnboardingProgress
{
    public int Completed { get; init; }
    public int Total { get; init; }
    public bool AllComplete => Total > 0 && Completed >= Total;
    public int NextStepIndex { get; init; }
    public string? NextTarget { get; init; }
    public string? NextTitle { get; init; }
    public List<bool> StepCompletion { get; init; } = [];
}

/// <summary>Pure, offline rules for the first-run guide. Shared with the probe (no UI framework).</summary>
public static class OnboardingRules
{
    public const string PrivacyLine = "所有步骤都在本机完成；模型密钥/令牌只保存在本机凭据存储，不会上传文稿。";

    public static IReadOnlyList<OnboardingStep> Steps { get; } =
    [
        new()
        {
            Id = "connect-model",
            Number = "01",
            Title = "连接模型",
            Description = "登录 TokenDance 账户，或配置 BYOK（自填 API Key）或本地 CLI（Claude Code / Codex，仅 Windows 本机、按 Agent 订阅或 API 计费），也可安装本地 ONNX 嵌入包；密钥只保存在本机。",
            ActionLabel = "去连接模型",
            Target = "models",
        },
        new()
        {
            Id = "discover-papers",
            Number = "02",
            Title = "检索或聚合文献",
            Description = "在「发现」检索 Crossref、OpenAlex 等免费来源与校园数据库，或导入已有参考文献。",
            ActionLabel = "去发现",
            Target = "discover",
        },
        new()
        {
            Id = "collect-papers",
            Number = "03",
            Title = "收入文献到课题",
            Description = "把检索结果里真正相关的记录收入当前课题的文献库。",
            ActionLabel = "去发现",
            Target = "discover",
        },
        new()
        {
            Id = "extract-evidence",
            Number = "04",
            Title = "摘录证据卡",
            Description = "在「研读」检索摘要或全文段落，把需要的原句摘为可溯源的证据卡。",
            ActionLabel = "去研读",
            Target = "read",
        },
        new()
        {
            Id = "generate-claims",
            Number = "05",
            Title = "生成断言/综合建议",
            Description = "在「综合」确认断言—证据连接，或在「成稿」让 Copilot 生成建议收件箱条目。",
            ActionLabel = "去综合",
            Target = "synthesize",
        },
        new()
        {
            Id = "accept-review",
            Number = "06",
            Title = "采纳建议并复核",
            Description = "采纳一条建议写入成稿，并在「复核」运行本地确定性检查，逐条处置发现。",
            ActionLabel = "去成稿 / 去复核",
            Target = "write",
        },
    ];

    /// <summary>Completion per step against facts; unknown data never counts as complete.</summary>
    public static List<bool> EvaluateSteps(OnboardingFacts facts)
    {
        ArgumentNullException.ThrowIfNull(facts);
        return
        [
            facts.ProfilesKnown && (facts.HasEnabledProfile || facts.ProfilesCount > 0),
            facts.PapersKnown && facts.PapersTotal > 0,
            facts.PapersKnown && facts.PapersTotal > 0,
            facts.EvidenceKnown && (facts.EvidenceCount > 0 || facts.ActiveEvidenceCount > 0),
            (facts.ClaimsKnown && facts.ClaimsCount > 0)
                || (facts.SuggestionsKnown && facts.SuggestionsCount > 0),
            (facts.ReviewKnown && facts.ReviewCompleted)
                || (facts.SuggestionsKnown && facts.AcceptedSuggestionsCount > 0),
        ];
    }

    public static OnboardingProgress ComputeProgress(OnboardingFacts facts)
    {
        var completion = EvaluateSteps(facts);
        var completed = completion.Count(done => done);
        var nextIndex = completion.FindIndex(done => !done);
        var nextTarget = nextIndex >= 0 ? Steps[nextIndex].Target : null;
        var nextTitle = nextIndex >= 0 ? Steps[nextIndex].Title : null;
        return new OnboardingProgress
        {
            Completed = completed,
            Total = Steps.Count,
            NextStepIndex = nextIndex >= 0 ? nextIndex : Steps.Count,
            NextTarget = nextTarget,
            NextTitle = nextTitle,
            StepCompletion = completion,
        };
    }
}

/// <summary>Persisted onboarding state: <c>{ "dismissed": true, "updatedAt": "..." }</c>.</summary>
public sealed class OnboardingState
{
    public const string FileName = "onboarding.json";
    public const string DirectoryVariable = "SCIARK_ONBOARDING_DIR";

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    [JsonPropertyName("dismissed")]
    public bool Dismissed { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    /// <summary>
    /// Directory override: SCIARK_ONBOARDING_DIR, else SCIARK_DATA_DIR, else %LOCALAPPDATA%\SciArk.
    /// This file lives outside the core database and is never written by the Rust core.
    /// </summary>
    public static string ResolveDirectory(string? dataDirOverride = null)
    {
        var explicitOverride = Environment.GetEnvironmentVariable(DirectoryVariable);
        if (!string.IsNullOrWhiteSpace(explicitOverride))
        {
            return Path.GetFullPath(explicitOverride.Trim());
        }
        if (!string.IsNullOrWhiteSpace(dataDirOverride))
        {
            return Path.GetFullPath(dataDirOverride.Trim());
        }
        var dataDir = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
        if (!string.IsNullOrWhiteSpace(dataDir))
        {
            return Path.GetFullPath(dataDir.Trim());
        }
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Path.Combine(local, "SciArk");
    }

    public static string ResolveFilePath(string? dataDirOverride = null) =>
        Path.Combine(ResolveDirectory(dataDirOverride), FileName);

    /// <summary>Tolerant load: missing, unreadable, or malformed files return a fresh default state.</summary>
    public static OnboardingState Load(string? dataDirOverride = null)
    {
        var path = ResolveFilePath(dataDirOverride);
        try
        {
            if (!File.Exists(path))
            {
                return new OnboardingState();
            }
            var parsed = JsonSerializer.Deserialize<OnboardingState>(File.ReadAllText(path, Encoding.UTF8), JsonOptions);
            return parsed ?? new OnboardingState();
        }
        catch (Exception)
        {
            return new OnboardingState();
        }
    }

    /// <summary>Writes the JSON state; returns false with a reason when the directory is not writable.</summary>
    public static bool TrySave(OnboardingState state, string? dataDirOverride, out string? error)
    {
        try
        {
            var path = ResolveFilePath(dataDirOverride);
            var directory = Path.GetDirectoryName(path);
            if (!string.IsNullOrWhiteSpace(directory))
            {
                Directory.CreateDirectory(directory);
            }
            File.WriteAllText(path, JsonSerializer.Serialize(state, JsonOptions), new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
            error = null;
            return true;
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    /// <summary>Dismisses the embedded guide (header button / F1 can still reopen it).</summary>
    public static bool TrySetDismissed(bool dismissed, string? dataDirOverride, out OnboardingState state, out string? error)
    {
        state = new OnboardingState
        {
            Dismissed = dismissed,
            UpdatedAt = DateTimeOffset.UtcNow.ToString("O"),
        };
        return TrySave(state, dataDirOverride, out error);
    }
}
