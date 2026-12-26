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
    /// <summary>Optional short heading shown in the cross-station interactive coach bar.</summary>
    public string ConceptTitle { get; init; } = string.Empty;
    /// <summary>One-sentence explanation of why this step matters in the evidence chain.</summary>
    public string ConceptSummary { get; init; } = string.Empty;
    /// <summary>Actionable tip shown once the user arrives at the target station.</summary>
    public string CoachTip { get; init; } = string.Empty;
    /// <summary>Recommended sub-tab id inside the target station (null for dialogs/default).</summary>
    public string? SubTabHint { get; init; }
}

/// <summary>One slide of the interactive 4-step concept walkthrough ("概念速览").</summary>
public sealed class OnboardingConceptSlide
{
    public string Id { get; init; } = string.Empty;
    public string Number { get; init; } = string.Empty;
    public string Badge { get; init; } = string.Empty;
    public string Title { get; init; } = string.Empty;
    public string Summary { get; init; } = string.Empty;
    public IReadOnlyList<string> Highlights { get; init; } = [];
    public string ActionLabel { get; init; } = string.Empty;
    /// <summary>Optional station target when the user clicks the slide's quick action.</summary>
    public string? Target { get; init; }
    public string? SubTab { get; init; }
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
            ConceptTitle = "先决定谁来辅助推理",
            ConceptSummary = "三种模型连接方式完全可选：TokenDance、BYOK 自带密钥或本地 CLI（仅 Windows）；不连接模型也能离线检索、摘录与运行本地复核。",
            CoachTip = "打开「模型与隐私」任选一种连接方式；也可先跳过直接去「发现」检索免费来源。",
            SubTabHint = null,
        },
        new()
        {
            Id = "discover-papers",
            Number = "02",
            Title = "检索或聚合文献",
            Description = "在「发现」检索 Crossref、OpenAlex 等免费来源与校园数据库，或导入已有参考文献。",
            ActionLabel = "去发现",
            Target = "discover",
            ConceptTitle = "跨来源聚合与透明报告",
            ConceptSummary = "9 个免费学术来源并行查询并按 DOI 与题名去重；校园数据库通过隔离窗口登录，遇到验证码由本人处理。",
            CoachTip = "在「发现 · 聚合检索」输入英文或中文关键词并点击「聚合检索」，查看逐源状态与去重结果。",
            SubTabHint = "search",
        },
        new()
        {
            Id = "collect-papers",
            Number = "03",
            Title = "收入文献到课题",
            Description = "把检索结果里真正相关的记录收入当前课题的文献库。",
            ActionLabel = "去发现",
            Target = "discover",
            ConceptTitle = "只收入可核验的文献",
            ConceptSummary = "只有收入课题文献库的条目才会被切段、索引并供证据卡引用；重复条目会自动跳过。",
            CoachTip = "在结果列表点击「收入课题」，观察右侧提示条确认已收入篇数，并切到「课题文献库」核对。",
            SubTabHint = "library",
        },
        new()
        {
            Id = "extract-evidence",
            Number = "04",
            Title = "摘录证据卡",
            Description = "在「研读」检索摘要或全文段落，把需要的原句摘为可溯源的证据卡。",
            ActionLabel = "去研读",
            Target = "read",
            ConceptTitle = "字面一致的 [P#] 证据锚点",
            ConceptSummary = "证据卡必须与原文段落字面一致并记录哈希；来源或段落变化后会自动标记为过期，防止误引。",
            CoachTip = "在「研读 · 段落检索与摘录」搜索关键词，命中后点击「摘为证据」或「逐句精讲」。",
            SubTabHint = "search",
        },
        new()
        {
            Id = "generate-claims",
            Number = "05",
            Title = "生成断言/综合建议",
            Description = "在「综合」确认断言—证据连接，或在「成稿」让 Copilot 生成建议收件箱条目。",
            ActionLabel = "去综合",
            Target = "synthesize",
            ConceptTitle = "论证需要显性确认",
            ConceptSummary = "每条断言都显式绑定支持/矛盾/背景证据与状态；冲突与确定性重算帮助你发现数字与结论不一致处。",
            CoachTip = "在「综合 · 矩阵与断言」查看证据矩阵，或切换到「冲突与图谱 / 确定性重算」核查论证。",
            SubTabHint = "claims",
        },
        new()
        {
            Id = "accept-review",
            Number = "06",
            Title = "采纳建议并复核",
            Description = "采纳一条建议写入成稿，并在「复核」运行本地确定性检查，逐条处置发现。",
            ActionLabel = "去成稿 / 去复核",
            Target = "write",
            ConceptTitle = "人机共写与提交前核查",
            ConceptSummary = "AI 建议只进入建议收件箱，采纳前必须通过保真校验；复核由本地确定性规则执行，不上传文稿、不指控意图。",
            CoachTip = "在「成稿 · 章节写作与建议」审阅并采纳建议，随后切到「06 复核」运行本地确定性检查。",
            SubTabHint = "compose",
        },
    ];

    /// <summary>Four-slide interactive concept walkthrough explaining SciArk's core workflow and trust model.</summary>
    public static IReadOnlyList<OnboardingConceptSlide> ConceptSlides { get; } =
    [
        new()
        {
            Id = "route",
            Number = "01",
            Badge = "工作流",
            Title = "六站研究航线：从问题到成稿",
            Summary = "SciArk 不按内部功能堆菜单，而是按科研真实节奏分为 6 个站点；每个站点又通过顶部子标签聚焦当前任务，避免长页滚动。",
            Highlights =
            [
                "01 案头：定研究问题、用一句话本地任务路由与查看进度",
                "02 发现：聚合 9 个免费来源与校园网数据库，筛选后收入课题",
                "03 研读：检索原文段落、摘录字面一致的证据卡与管理资料笔记",
                "04 综合 → 05 成稿 → 06 复核：矩阵/冲突/重算、建议收件箱与提交前核查",
            ],
            ActionLabel = "前往 01 案头",
            Target = "desk",
            SubTab = "overview",
        },
        new()
        {
            Id = "evidence",
            Number = "02",
            Badge = "证据链",
            Title = "[P#] 原文锚点与过期守卫",
            Summary = "每一句引用的背后都有可定位的原文段落与哈希校验，确保你写下的每个数字、断言都能回到原始出处。",
            Highlights =
            [
                "证据卡摘录必须与来源段落字面一致，并记录来源年份与定位",
                "一旦来源或段落发生变动，关联证据卡与断言自动标记「待复核」",
                "复核站只陈述观察、可能的合理解释与核查问题，绝不自动改写正文",
                "无证据或无法核验的数字会如实标出，不伪造参考文献与统计结论",
            ],
            ActionLabel = "前往 03 研读",
            Target = "read",
            SubTab = "evidence",
        },
        new()
        {
            Id = "ai-privacy",
            Number = "03",
            Badge = "隐私与 AI",
            Title = "本地优先，AI 只提建议不代笔",
            Summary = "你的课题库、附件与修订记录默认保存在本机。每次出站调用模型前都会显示目标、模型、字符范围并做本地脱敏。",
            Highlights =
            [
                "三种可选连接：TokenDance 账户、BYOK 自带 API Key、本地 CLI（Claude Code / Codex，仅 Windows）",
                "所有 AI 建议统一以 Iris 紫标示，进入「建议收件箱」经保真校验后才由你决定采纳",
                "Copilot 顶栏实时显示上下文用量估算（ok / 接近上限 / 超限），不悄悄截断内容",
                "密钥只存本机 DPAPI / Keystore 凭据箱，Rust 核心绝不接触或上传密钥",
            ],
            ActionLabel = "打开模型与隐私",
            Target = "models",
            SubTab = null,
        },
        new()
        {
            Id = "shortcuts",
            Number = "04",
            Badge = "高效操作",
            Title = "Ctrl+K 命令面板与全局快捷键",
            Summary = "用键盘就能在六个站点、二十余个子视图与常用工具之间瞬时切换，无需反复滚动寻找按钮。",
            Highlights =
            [
                "Ctrl+K：打开全局命令面板，搜站点、子标签、工具或引导",
                "Ctrl+1 … Ctrl+6：直接切换 01 案头 到 06 复核",
                "Ctrl+Shift+C：展开/收起证据 Copilot；Esc：关闭浮层或停止生成",
                "F1 / Ctrl+Shift+H：随时重开跨站伴随引导条；Ctrl+Shift+M：模型与隐私",
            ],
            ActionLabel = "开始第 1 步",
            Target = "models",
            SubTab = null,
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
