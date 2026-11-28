// ---------------------------------------------------------------------------
// M4.2 计算任务（compute jobs）契约。
//
// 与 protocol/native-core-v1.md 末尾「## M4.2 additions (compute jobs,
// contract still 1)」以及 core/sciark-core/src/jobs.rs 一一对应：
//
//   jobs.create { projectId, job }        -> { job }
//   jobs.list   { projectId, limit? }     -> { jobs }
//   jobs.get    { projectId, jobId }      -> { job }
//   jobs.update { projectId, jobId, patch}-> { job }
//   jobs.clear  { projectId, jobIds? }    -> { removed }
//   jobs.reconcileInterrupted { projectId }-> { interrupted }
//
// 桌面端负责：识别本机运行时、同一项目串行执行、按 ≤4 Hz 批量上报日志、
// 超时终止子进程、进程结束后扫描产物目录。这里只放纯数据契约，
// 不依赖 WinUI，便于 Probe 直接引用。
// ---------------------------------------------------------------------------

using System.Globalization;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>任务各字段的长度 / 数量限制，与 core 的 jobs.rs 常量保持一致。</summary>
public static class JobLimits
{
    public const int DefaultTimeoutSeconds = 900;
    public const int MinTimeoutSeconds = 1;
    public const int MaxTimeoutSeconds = 86_400;

    public const int DefaultListLimit = 50;
    public const int MaxListLimit = 200;

    public const int MaxTitleChars = 120;
    public const int MaxScriptPathChars = 1_000;
    public const int MaxArgs = 20;
    public const int MaxArgChars = 300;
    public const int MaxArtifactsDirChars = 1_000;
    public const int MaxMessageChars = 2_000;

    public const int MaxArtifacts = 200;
    public const int MaxArtifactNameChars = 300;
    public const long MaxArtifactBytes = 1_000_000_000_000L;

    public const int MaxExitCode = 2_147_483_647;
    public const int MinExitCode = -1;

    /// <summary>单次 jobs.update 允许的 logChunk 上限（字符）。</summary>
    public const int MaxLogChunkChars = 60_000;

    /// <summary>core 保留的日志尾部上限（字符），超出后从头截断。</summary>
    public const int MaxLogTailChars = 200_000;

    /// <summary>日志被截断时 core 加到日志开头的标记。</summary>
    public const string LogTruncationMarker = "[日志已截断，仅保留最后 200000 字符]\n";

    /// <summary>core 在 reconcileInterrupted 时写入的说明。</summary>
    public const string InterruptedMessage = "客户端上次退出时任务仍在运行";
}

/// <summary>任务类型：python / r / shell。</summary>
public static class JobKinds
{
    public const string Python = "python";
    public const string R = "r";
    public const string Shell = "shell";

    public static readonly string[] All = [Python, R, Shell];

    public static bool IsKnown(string? kind) =>
        kind is Python or R or Shell;

    /// <summary>界面用中文名称。</summary>
    public static string Label(string? kind) => kind switch
    {
        Python => "Python",
        R => "R",
        Shell => "Shell",
        _ => "未知类型",
    };

    /// <summary>根据脚本扩展名推断任务类型；无法判断时按 shell 处理（shell 接受无扩展名脚本）。</summary>
    public static string FromScriptPath(string? scriptPath)
    {
        var extension = Path.GetExtension(scriptPath ?? string.Empty).ToLowerInvariant();
        return extension switch
        {
            ".py" or ".pyw" => Python,
            ".r" => R,
            _ => Shell,
        };
    }

    /// <summary>
    /// 与 core 的 <c>JobKind::accepts_script_path</c> 对齐：
    /// python → .py/.pyw，r → .r/.R，shell → 无扩展名或 .sh/.ps1/.bat/.cmd。
    /// </summary>
    public static bool AcceptsScriptPath(string? kind, string? scriptPath)
    {
        var extension = Path.GetExtension(scriptPath ?? string.Empty);
        return kind switch
        {
            Python => extension.Equals(".py", StringComparison.OrdinalIgnoreCase)
                      || extension.Equals(".pyw", StringComparison.OrdinalIgnoreCase),
            R => extension.Equals(".r", StringComparison.OrdinalIgnoreCase),
            Shell => extension.Length == 0
                     || extension.Equals(".sh", StringComparison.OrdinalIgnoreCase)
                     || extension.Equals(".ps1", StringComparison.OrdinalIgnoreCase)
                     || extension.Equals(".bat", StringComparison.OrdinalIgnoreCase)
                     || extension.Equals(".cmd", StringComparison.OrdinalIgnoreCase),
            _ => false,
        };
    }

    /// <summary>脚本扩展名不匹配时给用户看的说明。</summary>
    public static string ScriptPathRequirement(string? kind) => kind switch
    {
        Python => "Python 任务的脚本需要是 .py 或 .pyw 文件。",
        R => "R 任务的脚本需要是 .r 或 .R 文件。",
        Shell => "Shell 任务的脚本需要是 .sh、.ps1、.bat、.cmd，或者没有扩展名。",
        _ => "请选择 python、r 或 shell 任务类型。",
    };
}

/// <summary>任务状态：queued / running / succeeded / failed / cancelled / interrupted。</summary>
public static class JobStatuses
{
    public const string Queued = "queued";
    public const string Running = "running";
    public const string Succeeded = "succeeded";
    public const string Failed = "failed";
    public const string Cancelled = "cancelled";
    public const string Interrupted = "interrupted";

    public static readonly string[] All = [Queued, Running, Succeeded, Failed, Cancelled, Interrupted];

    public static bool IsTerminal(string? status) =>
        status is Succeeded or Failed or Cancelled or Interrupted;

    /// <summary>与 core 的 <c>JobStatus::can_transition_to</c> 一致。</summary>
    public static bool CanTransition(string? from, string? to) => from switch
    {
        Queued => to is Running or Cancelled or Failed or Interrupted,
        Running => to is Succeeded or Failed or Cancelled or Interrupted,
        _ => false,
    };

    /// <summary>界面用中文状态。</summary>
    public static string Label(string? status) => status switch
    {
        Queued => "排队中",
        Running => "运行中",
        Succeeded => "已完成",
        Failed => "失败",
        Cancelled => "已取消",
        Interrupted => "已中断",
        _ => "未知状态",
    };
}

/// <summary>任务产物，相对产物目录的路径 + 字节数。</summary>
public sealed class JobArtifact
{
    /// <summary>相对产物目录的路径，使用 '/' 分隔，1..300 个字符。</summary>
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    /// <summary>文件字节数，0..1e12。</summary>
    [JsonPropertyName("bytes")]
    public long Bytes { get; set; }

    public JobArtifact() { }

    public JobArtifact(string name, long bytes)
    {
        Name = name;
        Bytes = bytes;
    }

    public JobArtifact Clone() => new(Name, Bytes);
}

/// <summary>core 存储的完整任务记录。</summary>
public sealed class ComputeJob
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("kind")]
    public string Kind { get; set; } = JobKinds.Python;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    /// <summary>项目相对路径，core 原样保存。</summary>
    [JsonPropertyName("scriptPath")]
    public string ScriptPath { get; set; } = string.Empty;

    [JsonPropertyName("args")]
    public List<string> Args { get; set; } = [];

    [JsonPropertyName("timeoutSeconds")]
    public int TimeoutSeconds { get; set; } = JobLimits.DefaultTimeoutSeconds;

    /// <summary>产物目录（项目相对路径）；null 表示使用默认任务目录。</summary>
    [JsonPropertyName("artifactsDir")]
    public string? ArtifactsDir { get; set; }

    [JsonPropertyName("status")]
    public string Status { get; set; } = JobStatuses.Queued;

    [JsonPropertyName("exitCode")]
    public int? ExitCode { get; set; }

    [JsonPropertyName("message")]
    public string Message { get; set; } = string.Empty;

    /// <summary>日志尾部（最多 200000 字符）。</summary>
    [JsonPropertyName("logTail")]
    public string LogTail { get; set; } = string.Empty;

    /// <summary>累计收到的日志字节数（UTF-8），包含已被截断的部分。</summary>
    [JsonPropertyName("logBytes")]
    public long LogBytes { get; set; }

    [JsonPropertyName("artifacts")]
    public List<JobArtifact> Artifacts { get; set; } = [];

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("startedAt")]
    public string? StartedAt { get; set; }

    [JsonPropertyName("finishedAt")]
    public string? FinishedAt { get; set; }

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;

    [JsonIgnore]
    public bool IsTerminal => JobStatuses.IsTerminal(Status);

    [JsonIgnore]
    public bool IsActive => Status is JobStatuses.Queued or JobStatuses.Running;

    [JsonIgnore]
    public string StatusLabel => JobStatuses.Label(Status);

    [JsonIgnore]
    public string KindLabel => JobKinds.Label(Kind);

    public ComputeJob Clone()
    {
        var clone = (ComputeJob)MemberwiseClone();
        clone.Args = [.. Args];
        clone.Artifacts = [.. Artifacts.Select(a => a.Clone())];
        return clone;
    }
}

/// <summary>jobs.create 的 <c>job</c> 参数。</summary>
public sealed class CreateJobRequest
{
    /// <summary>python / r / shell。</summary>
    public string Kind { get; set; } = JobKinds.Python;

    /// <summary>任务标题，1..120 个字符。</summary>
    public string Title { get; set; } = string.Empty;

    /// <summary>项目相对脚本路径，1..1000 个字符，由桌面端解析到项目目录内。</summary>
    public string ScriptPath { get; set; } = string.Empty;

    /// <summary>脚本参数，最多 20 个，每个最多 300 个字符。</summary>
    public List<string> Args { get; set; } = [];

    /// <summary>超时秒数，1..86400，默认 900。</summary>
    public int TimeoutSeconds { get; set; } = JobLimits.DefaultTimeoutSeconds;

    /// <summary>产物目录（项目相对路径），可空；默认使用 tasks 目录下的任务文件夹。</summary>
    public string? ArtifactsDir { get; set; }

    public static CreateJobRequest CreateDefault(string kind, string title, string scriptPath) => new()
    {
        Kind = kind,
        Title = title,
        ScriptPath = scriptPath,
        TimeoutSeconds = JobLimits.DefaultTimeoutSeconds,
    };

    /// <summary>去掉首尾空白、滤掉空参数，便于直接提交。</summary>
    public void Normalize()
    {
        Kind = (Kind ?? string.Empty).Trim().ToLowerInvariant();
        Title = (Title ?? string.Empty).Trim();
        ScriptPath = (ScriptPath ?? string.Empty).Trim();
        ArtifactsDir = string.IsNullOrWhiteSpace(ArtifactsDir) ? null : ArtifactsDir.Trim();
        Args = (Args ?? []).Where(a => a is not null).Select(a => a.Trim()).ToList();
    }

    /// <summary>本地预校验（与 core 的 validate_create 规则一致），返回中文说明。</summary>
    public bool TryValidate(out string? error)
    {
        if (!JobKinds.IsKnown(Kind))
        {
            error = "任务类型必须是 python、r 或 shell。";
            return false;
        }

        var length = (Title ?? string.Empty).Length;
        if (length is < 1 || length > JobLimits.MaxTitleChars)
        {
            error = $"任务标题需要 1–{JobLimits.MaxTitleChars} 个字符。";
            return false;
        }

        var scriptLength = (ScriptPath ?? string.Empty).Length;
        if (scriptLength is < 1 || scriptLength > JobLimits.MaxScriptPathChars)
        {
            error = $"脚本路径需要 1–{JobLimits.MaxScriptPathChars} 个字符。";
            return false;
        }

        if (!JobKinds.AcceptsScriptPath(Kind, ScriptPath))
        {
            error = JobKinds.ScriptPathRequirement(Kind);
            return false;
        }

        var args = Args ?? [];
        if (args.Count > JobLimits.MaxArgs)
        {
            error = $"脚本参数最多 {JobLimits.MaxArgs} 个。";
            return false;
        }

        for (var i = 0; i < args.Count; i++)
        {
            if ((args[i] ?? string.Empty).Length > JobLimits.MaxArgChars)
            {
                error = $"第 {i + 1} 个脚本参数超过 {JobLimits.MaxArgChars} 个字符。";
                return false;
            }
        }

        if (TimeoutSeconds is < JobLimits.MinTimeoutSeconds or > JobLimits.MaxTimeoutSeconds)
        {
            error = $"超时需要是 {JobLimits.MinTimeoutSeconds}–{JobLimits.MaxTimeoutSeconds} 秒之间的整数。";
            return false;
        }

        if ((ArtifactsDir ?? string.Empty).Length > JobLimits.MaxArtifactsDirChars)
        {
            error = $"产物目录最多 {JobLimits.MaxArtifactsDirChars} 个字符。";
            return false;
        }

        error = null;
        return true;
    }

    /// <summary>转成 jobs.create 的 <c>job</c> 参数对象。</summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>
        {
            ["kind"] = Kind,
            ["title"] = Title,
            ["scriptPath"] = ScriptPath,
            ["args"] = Args ?? [],
            ["timeoutSeconds"] = TimeoutSeconds,
        };

        if (!string.IsNullOrWhiteSpace(ArtifactsDir))
        {
            wire["artifactsDir"] = ArtifactsDir;
        }

        return wire;
    }

    public CreateJobRequest Clone() => new()
    {
        Kind = Kind,
        Title = Title,
        ScriptPath = ScriptPath,
        Args = [.. Args ?? []],
        TimeoutSeconds = TimeoutSeconds,
        ArtifactsDir = ArtifactsDir,
    };
}

/// <summary>jobs.update 的 <c>patch</c> 参数；未设置（null）的字段不会发送。</summary>
public sealed class JobPatch
{
    /// <summary>目标状态；必须满足状态机（queued→running/…、running→终态）。</summary>
    public string? Status { get; set; }

    /// <summary>进程退出码；终结任务时写入。</summary>
    public int? ExitCode { get; set; }

    /// <summary>给用户看的说明，最多 2000 个字符。</summary>
    public string? Message { get; set; }

    /// <summary>ISO 8601 开始时间。</summary>
    public string? StartedAt { get; set; }

    /// <summary>ISO 8601 结束时间。</summary>
    public string? FinishedAt { get; set; }

    /// <summary>产物清单（≤200 项）；显式设置空列表可清空。</summary>
    public List<JobArtifact>? Artifacts { get; set; }

    /// <summary>本次追加的日志片段，最多 60000 个字符。</summary>
    public string? LogChunk { get; set; }

    public JobPatch WithStatus(string status) { Status = status; return this; }

    public JobPatch WithExitCode(int? exitCode) { ExitCode = exitCode; return this; }

    public JobPatch WithMessage(string? message) { Message = message; return this; }

    public JobPatch WithStartedAt(string? startedAt) { StartedAt = startedAt; return this; }

    public JobPatch WithFinishedAt(string? finishedAt) { FinishedAt = finishedAt; return this; }

    public JobPatch WithArtifacts(IEnumerable<JobArtifact>? artifacts)
    {
        Artifacts = artifacts is null ? null : [.. artifacts.Select(a => a.Clone())];
        return this;
    }

    public JobPatch WithLogChunk(string? logChunk) { LogChunk = logChunk; return this; }

    /// <summary>本地预校验，返回中文说明。</summary>
    public bool TryValidate(out string? error)
    {
        if (Status is not null && !JobStatuses.All.Contains(Status))
        {
            error = "任务状态无效。";
            return false;
        }

        if (ExitCode is < JobLimits.MinExitCode or > JobLimits.MaxExitCode)
        {
            error = $"退出码需要是 {JobLimits.MinExitCode}–{JobLimits.MaxExitCode} 之间的整数。";
            return false;
        }

        if ((Message ?? string.Empty).Length > JobLimits.MaxMessageChars)
        {
            error = $"任务说明最多 {JobLimits.MaxMessageChars} 个字符。";
            return false;
        }

        if (Artifacts is { Count: > JobLimits.MaxArtifacts })
        {
            error = $"产物最多 {JobLimits.MaxArtifacts} 项。";
            return false;
        }

        if (Artifacts is not null)
        {
            foreach (var artifact in Artifacts)
            {
                if (string.IsNullOrWhiteSpace(artifact.Name) || artifact.Name.Length > JobLimits.MaxArtifactNameChars)
                {
                    error = $"产物名称需要 1–{JobLimits.MaxArtifactNameChars} 个字符。";
                    return false;
                }

                if (artifact.Bytes is < 0 or > JobLimits.MaxArtifactBytes)
                {
                    error = "产物大小超出允许范围。";
                    return false;
                }
            }
        }

        if ((LogChunk ?? string.Empty).Length > JobLimits.MaxLogChunkChars)
        {
            error = $"单次日志不能超过 {JobLimits.MaxLogChunkChars} 个字符。";
            return false;
        }

        error = null;
        return true;
    }

    /// <summary>转成 jobs.update 的 <c>patch</c> 参数对象（null 字段不出现）。</summary>
    public Dictionary<string, object?> ToWire()
    {
        var wire = new Dictionary<string, object?>();

        if (Status is not null) wire["status"] = Status;
        if (ExitCode is not null) wire["exitCode"] = ExitCode.Value;
        if (Message is not null) wire["message"] = Message;
        if (StartedAt is not null) wire["startedAt"] = StartedAt;
        if (FinishedAt is not null) wire["finishedAt"] = FinishedAt;

        if (Artifacts is not null)
        {
            wire["artifacts"] = Artifacts
                .Select(a => new Dictionary<string, object?>
                {
                    ["name"] = a.Name,
                    ["bytes"] = a.Bytes,
                })
                .ToList();
        }

        if (LogChunk is not null) wire["logChunk"] = LogChunk;

        return wire;
    }
}

/// <summary>jobs.list 的结果。</summary>
public sealed class JobListResult
{
    [JsonPropertyName("jobs")]
    public List<ComputeJob> Jobs { get; set; } = [];
}

/// <summary>jobs.create / jobs.get / jobs.update 的结果包裹。</summary>
public sealed class JobResult
{
    [JsonPropertyName("job")]
    public ComputeJob? Job { get; set; }
}

/// <summary>jobs.clear 的结果。</summary>
public sealed class JobClearResult
{
    [JsonPropertyName("removed")]
    public int Removed { get; set; }
}

/// <summary>jobs.reconcileInterrupted 的结果。</summary>
public sealed class JobReconcileResult
{
    [JsonPropertyName("interrupted")]
    public int Interrupted { get; set; }
}

/// <summary>桌面端需要的 jobs.* 能力；NativeCoreClient 走真实 core，测试里可替换为 fake。</summary>
public interface IComputeJobGateway
{
    ComputeJob CreateJob(string projectId, CreateJobRequest request);

    IReadOnlyList<ComputeJob> ListJobs(string projectId, int limit = JobLimits.DefaultListLimit);

    ComputeJob GetJob(string projectId, string jobId);

    ComputeJob UpdateJob(string projectId, string jobId, JobPatch patch);

    int ClearJobs(string projectId, IReadOnlyList<string>? jobIds = null);

    int ReconcileInterruptedJobs(string projectId);
}

/// <summary>时间工具：ISO 8601 生成与耗时显示。</summary>
public static class JobTimes
{
    private static readonly string[] IsoFormats =
    [
        "yyyy-MM-dd'T'HH:mm:ss.FFFFFFFzzz",
        "yyyy-MM-dd'T'HH:mm:ss.FFFFFFF'Z'",
        "yyyy-MM-dd'T'HH:mm:sszzz",
        "yyyy-MM-dd'T'HH:mm:ss'Z'",
    ];

    public static string NowIso() => DateTimeOffset.UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", CultureInfo.InvariantCulture);

    public static bool TryParse(string? value, out DateTimeOffset parsed)
    {
        parsed = default;
        if (string.IsNullOrWhiteSpace(value))
        {
            return false;
        }

        if (DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture,
                DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal, out parsed))
        {
            return true;
        }

        return DateTimeOffset.TryParseExact(value, IsoFormats, CultureInfo.InvariantCulture,
            DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal, out parsed);
    }

    /// <summary>把 startedAt/finishedAt 转成「12.3 秒」这样的耗时；缺失时返回空串。</summary>
    public static string FormatDuration(string? startedAt, string? finishedAt)
    {
        if (!TryParse(startedAt, out var start) || !TryParse(finishedAt, out var finish))
        {
            return string.Empty;
        }

        var span = finish - start;
        if (span < TimeSpan.Zero)
        {
            span = TimeSpan.Zero;
        }

        if (span.TotalSeconds < 60)
        {
            return $"{span.TotalSeconds:0.0} 秒";
        }

        if (span.TotalMinutes < 60)
        {
            return $"{(int)span.TotalMinutes} 分 {span.Seconds} 秒";
        }

        return $"{(int)span.TotalHours} 时 {span.Minutes} 分";
    }

    public static string FormatBytes(long bytes) => bytes switch
    {
        < 1024 => $"{bytes} B",
        < 1024 * 1024 => $"{bytes / 1024.0:0.0} KB",
        < 1024L * 1024 * 1024 => $"{bytes / (1024.0 * 1024):0.0} MB",
        _ => $"{bytes / (1024.0 * 1024 * 1024):0.0} GB",
    };
}
