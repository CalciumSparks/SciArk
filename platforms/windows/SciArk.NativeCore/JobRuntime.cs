// ---------------------------------------------------------------------------
// M4.2 计算任务：本机运行时探测（Python / R）。
//
// 协议规定运行时由桌面端自己识别：core 只认识 kind = python / r，不关心解释器
// 装在哪里。探测顺序与参考实现一致：
//   python → 手动指定路径 → PATH 里的 python → python3 → py -3
//   r      → 手动指定路径 → PATH 里的 Rscript
// 识别失败不报错，而是给出可操作的中文提示（安装 / 加 PATH / 手动指定）。
// 手动路径保存在 %LOCALAPPDATA%\SciArk\compute.json。
// ---------------------------------------------------------------------------

using System.Diagnostics;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>一种运行时的探测结果。</summary>
public sealed class JobRuntimeInfo
{
    /// <summary>python / r，与任务 kind 对应。</summary>
    public string Kind { get; init; } = JobKinds.Python;

    /// <summary>界面名称，如 "Python" / "Rscript"。</summary>
    public string DisplayName { get; init; } = string.Empty;

    public bool Available { get; init; }

    /// <summary>可执行的完整路径；PATH 解析失败时可能只是命令名。</summary>
    public string ExecutablePath { get; init; } = string.Empty;

    /// <summary>启动时放在脚本前面的参数（例如 py 启动器需要 "-3"）。</summary>
    public IReadOnlyList<string> PrefixArguments { get; init; } = [];

    /// <summary>形如 "Python 3.13.18" / "Rscript (R) version 4.4.1" 的版本行。</summary>
    public string Version { get; init; } = string.Empty;

    /// <summary>不可用时给用户看的中文提示。</summary>
    public string Hint { get; init; } = string.Empty;

    /// <summary>是否使用用户手动指定的路径。</summary>
    public bool IsManual { get; init; }

    /// <summary>界面上展示的命令行（不含脚本）。</summary>
    public string CommandLine =>
        (string.IsNullOrEmpty(ExecutablePath) ? string.Empty : ExecutablePath)
        + (PrefixArguments.Count == 0 ? string.Empty : " " + string.Join(' ', PrefixArguments));

    internal static JobRuntimeInfo Missing(string kind, string displayName, string hint) => new()
    {
        Kind = kind,
        DisplayName = displayName,
        Available = false,
        Hint = hint,
    };
}

/// <summary>手动指定的解释器路径，持久化在 %LOCALAPPDATA%\SciArk\compute.json。</summary>
public sealed class JobRuntimesSettings
{
    public string? PythonPath { get; set; }

    public string? RPath { get; set; }

    public string Normalize(string? value) => (value ?? string.Empty).Trim();
}

/// <summary>探测本机可用的 Python / R 运行时。</summary>
public static class JobRuntimeDetector
{
    /// <summary>探测单个候选命令的超时时间。</summary>
    public const int DetectTimeoutMs = 5_000;

    public const string PythonMissingHint =
        "未检测到 Python。请安装 Python 3（安装时勾选加入 PATH），或在「计算任务」面板里手动指定 python.exe 路径。";

    public const string PythonManualInvalidHint =
        "手动指定的 Python 无法执行。请检查路径（应指向 python.exe）。";

    public const string RMissingHint =
        "未检测到 Rscript。安装 R 后把 bin 目录加入 PATH，或在「计算任务」面板里手动指定 Rscript.exe 路径。";

    public const string RManualInvalidHint =
        "手动指定的 Rscript 无法执行。请检查路径（应指向 Rscript.exe）。";

    /// <summary>探测 Python。</summary>
    public static JobRuntimeInfo DetectPython(string? manualPath = null)
    {
        if (!string.IsNullOrWhiteSpace(manualPath))
        {
            var manual = TryProbe(JobKinds.Python, "Python", manualPath.Trim(), [], manual: true);
            return manual.Available ? manual : JobRuntimeInfo.Missing(JobKinds.Python, "Python", PythonManualInvalidHint);
        }

        var candidates = new (string Command, string[] Prefix)[]
        {
            ("python", []),
            ("python3", []),
            ("py", ["-3"]),
        };

        foreach (var (command, prefix) in candidates)
        {
            var resolved = ResolveOnPath(command);
            if (resolved is null)
            {
                continue;
            }

            var info = TryProbe(JobKinds.Python, "Python", resolved, prefix, manual: false);
            if (info.Available)
            {
                return info;
            }
        }

        return JobRuntimeInfo.Missing(JobKinds.Python, "Python", PythonMissingHint);
    }

    /// <summary>探测 R。</summary>
    public static JobRuntimeInfo DetectR(string? manualPath = null)
    {
        if (!string.IsNullOrWhiteSpace(manualPath))
        {
            var manual = TryProbe(JobKinds.R, "Rscript", manualPath.Trim(), [], manual: true);
            return manual.Available ? manual : JobRuntimeInfo.Missing(JobKinds.R, "Rscript", RManualInvalidHint);
        }

        foreach (var command in new[] { "Rscript", "Rscript.exe" })
        {
            var resolved = ResolveOnPath(command);
            if (resolved is null)
            {
                continue;
            }

            var info = TryProbe(JobKinds.R, "Rscript", resolved, [], manual: false);
            if (info.Available)
            {
                return info;
            }
        }

        return JobRuntimeInfo.Missing(JobKinds.R, "Rscript", RMissingHint);
    }

    /// <summary>同时探测 Python 与 R。</summary>
    public static IReadOnlyList<JobRuntimeInfo> DetectAll(JobRuntimesSettings? settings = null)
    {
        var pythonPath = settings?.PythonPath;
        var rPath = settings?.RPath;
        return [DetectPython(pythonPath), DetectR(rPath)];
    }

    /// <summary>按 kind 取对应的运行时；kind 不是 python/r 时返回 null（例如 shell 不需要运行时）。</summary>
    public static JobRuntimeInfo? DetectForKind(string? kind, JobRuntimesSettings? settings = null) => kind switch
    {
        JobKinds.Python => DetectPython(settings?.PythonPath),
        JobKinds.R => DetectR(settings?.RPath),
        _ => null,
    };

    /// <summary>在 PATH 中查找可执行文件，找到则返回绝对路径。</summary>
    public static string? ResolveOnPath(string command)
    {
        if (string.IsNullOrWhiteSpace(command))
        {
            return null;
        }

        if (Path.IsPathRooted(command))
        {
            return File.Exists(command) ? Path.GetFullPath(command) : null;
        }

        var pathVariable = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
        var extensions = new[] { string.Empty, ".exe", ".cmd", ".bat", ".ps1" };

        foreach (var directory in pathVariable.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            foreach (var extension in extensions)
            {
                try
                {
                    var candidate = Path.Combine(directory, command + extension);
                    if (File.Exists(candidate))
                    {
                        return candidate;
                    }
                }
                catch (ArgumentException)
                {
                    // PATH 里有非法路径字符时跳过。
                }
            }
        }

        return null;
    }

    private static JobRuntimeInfo TryProbe(string kind, string displayName, string executable, IReadOnlyList<string> prefix,
        bool manual)
    {
        if (!TryRunVersion(executable, prefix, kind, out var version))
        {
            return manual
                ? JobRuntimeInfo.Missing(kind, displayName, kind == JobKinds.Python ? PythonManualInvalidHint : RManualInvalidHint)
                : JobRuntimeInfo.Missing(kind, displayName, kind == JobKinds.Python ? PythonMissingHint : RMissingHint);
        }

        return new JobRuntimeInfo
        {
            Kind = kind,
            DisplayName = displayName,
            Available = true,
            ExecutablePath = executable,
            PrefixArguments = prefix,
            Version = version,
            Hint = string.Empty,
            IsManual = manual,
        };
    }

    /// <summary>运行 <c>--version</c>；成功时返回第一行非空输出。</summary>
    public static bool TryRunVersion(string executable, IReadOnlyList<string> prefix, string kind, out string version)
    {
        version = string.Empty;

        var arguments = new List<string>(prefix);
        if (kind == JobKinds.R)
        {
            arguments.Add("--version");
        }
        else
        {
            arguments.Add("--version");
        }

        if (!TryRun(executable, arguments, out var stdout, out var stderr, out var exitCode))
        {
            return false;
        }

        var text = string.IsNullOrWhiteSpace(stdout) ? stderr : stdout;
        var line = text.Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .FirstOrDefault(l => l.Length > 0);

        if (exitCode != 0 || string.IsNullOrWhiteSpace(line))
        {
            return false;
        }

        version = line;
        return true;
    }

    /// <summary>运行一个命令并收集输出；失败（找不到 / 超时）返回 false。</summary>
    public static bool TryRun(string executable, IReadOnlyList<string> arguments, out string stdout, out string stderr,
        out int exitCode, int timeoutMs = DetectTimeoutMs)
    {
        stdout = string.Empty;
        stderr = string.Empty;
        exitCode = -1;

        try
        {
            var startInfo = new ProcessStartInfo(executable)
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true,
                StandardOutputEncoding = System.Text.Encoding.UTF8,
                StandardErrorEncoding = System.Text.Encoding.UTF8,
            };

            foreach (var argument in arguments)
            {
                startInfo.ArgumentList.Add(argument);
            }

            using var process = new Process { StartInfo = startInfo };
            if (!process.Start())
            {
                return false;
            }

            var output = process.StandardOutput.ReadToEndAsync();
            var error = process.StandardError.ReadToEndAsync();

            if (!process.WaitForExit(timeoutMs))
            {
                try
                {
                    process.Kill(entireProcessTree: true);
                }
                catch (InvalidOperationException)
                {
                    // 已经退出。
                }

                return false;
            }

            stdout = output.GetAwaiter().GetResult();
            stderr = error.GetAwaiter().GetResult();
            exitCode = process.ExitCode;
            return true;
        }
        catch (Exception ex) when (ex is System.ComponentModel.Win32Exception or InvalidOperationException or IOException)
        {
            return false;
        }
    }
}

/// <summary>手动指定的运行时路径（%LOCALAPPDATA%\SciArk\compute.json）。</summary>
public static class JobRuntimeSettingsStore
{
    /// <summary>配置目录，与密钥文件一致：%LOCALAPPDATA%\SciArk。</summary>
    public static string PreferenceDirectory =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "SciArk");

    /// <summary>配置文件完整路径。</summary>
    public static string FilePath => Path.Combine(PreferenceDirectory, "compute.json");

    private static readonly JsonSerializerOptions Options = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    /// <summary>读取配置；文件不存在或损坏时返回空配置。</summary>
    public static JobRuntimesSettings Load()
    {
        try
        {
            if (!File.Exists(FilePath))
            {
                return new JobRuntimesSettings();
            }

            var json = File.ReadAllText(FilePath);
            return JsonSerializer.Deserialize<JobRuntimesSettings>(json, Options) ?? new JobRuntimesSettings();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return new JobRuntimesSettings();
        }
    }

    /// <summary>保存配置；失败时返回中文说明。</summary>
    public static bool TrySave(JobRuntimesSettings settings, out string? error)
    {
        ArgumentNullException.ThrowIfNull(settings);

        try
        {
            Directory.CreateDirectory(PreferenceDirectory);
            var json = JsonSerializer.Serialize(settings, Options);
            File.WriteAllText(FilePath, json, new System.Text.UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
            error = null;
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            error = $"无法保存运行时设置：{ex.Message}";
            return false;
        }
    }
}
