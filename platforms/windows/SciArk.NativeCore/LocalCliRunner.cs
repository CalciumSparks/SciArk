using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace SciArk.NativeCore;

/// <summary>Detection result for one locally installed CLI agent (Claude Code or Codex CLI).</summary>
public sealed class LocalCliStatus
{
    public string Agent { get; init; } = string.Empty;

    public string DisplayName { get; init; } = string.Empty;

    public bool Installed { get; init; }

    public bool LoggedIn { get; init; }

    public string Version { get; init; } = string.Empty;

    public string ExecutablePath { get; init; } = string.Empty;

    /// <summary>Honest Chinese explanation; never contains account e-mail or raw login output.</summary>
    public string Detail { get; init; } = string.Empty;

    public bool Ready => Installed && LoggedIn;
}

/// <summary>
/// Resolves and probes locally installed agent CLIs. Detection is non-interactive, bounded to
/// ~4 seconds per probe and never echoes the raw status output (which may carry account details).
/// </summary>
public static class LocalCliAgents
{
    public const string Claude = "claude";
    public const string Codex = "codex";
    public const int DetectTimeoutMilliseconds = 4_000;

    internal const string ClaudePathVariable = "SCIARK_CLAUDE_CLI_PATH";
    internal const string CodexPathVariable = "SCIARK_CODEX_CLI_PATH";

    private static readonly string[] PreferredWindowsExtensions = [".exe", ".cmd", ".bat", ".com"];
    private static readonly Regex LoggedInTruePattern = new(
        "\"loggedIn\"\\s*:\\s*true",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.Compiled);

    public static IReadOnlyList<string> KnownAgents { get; } = [Claude, Codex];

    public static string DisplayNameFor(string? agent) => NormalizeAgent(agent) switch
    {
        Claude => "Claude Code",
        Codex => "Codex CLI",
        _ => string.IsNullOrWhiteSpace(agent) ? "本地 CLI" : agent!.Trim(),
    };

    /// <summary>Blocking convenience wrapper for UI code that already runs off the UI thread.</summary>
    public static LocalCliStatus Detect(string agent) => DetectAsync(agent).GetAwaiter().GetResult();

    /// <summary>Runs both probes in parallel; order matches <see cref="KnownAgents"/>.</summary>
    public static async Task<IReadOnlyList<LocalCliStatus>> DetectAllAsync(CancellationToken cancellationToken = default)
    {
        var claudeTask = DetectAsync(Claude, cancellationToken);
        var codexTask = DetectAsync(Codex, cancellationToken);
        var results = await Task.WhenAll(claudeTask, codexTask).ConfigureAwait(false);
        return results;
    }

    public static IReadOnlyList<LocalCliStatus> DetectAll() => DetectAllAsync().GetAwaiter().GetResult();

    public static async Task<LocalCliStatus> DetectAsync(string agent, CancellationToken cancellationToken = default)
    {
        var normalized = NormalizeAgent(agent);
        if (normalized is not (Claude or Codex))
        {
            return Failure(string.Empty, normalized, "不支持的本地 CLI Agent；仅支持 claude 或 codex。");
        }

        var displayName = DisplayNameFor(normalized);
        string? executablePath;
        try
        {
            executablePath = ResolveExecutable(normalized);
        }
        catch (Exception)
        {
            executablePath = null;
        }

        if (string.IsNullOrEmpty(executablePath))
        {
            var missing = normalized == Claude
                ? "未找到命令 claude；请先安装并登录 Claude Code。"
                : "未找到命令 codex；请先安装并登录 Codex CLI。";
            return Failure(string.Empty, normalized, missing);
        }

        cancellationToken.ThrowIfCancellationRequested();
        var versionInvocation = BuildInvocation(executablePath, ["--version"]);
        var versionProbe = await LocalCliProcess.RunAsync(
            versionInvocation,
            stdin: null,
            timeoutMs: DetectTimeoutMilliseconds,
            cancellationToken: cancellationToken,
            maxStdoutBytes: 64 * 1024,
            maxStderrBytes: 16 * 1024,
            workingDirectory: null,
            allowStdinRedirect: false).ConfigureAwait(false);
        if (versionProbe.TimedOut || versionProbe.FailedToStart || versionProbe.ExitCode != 0)
        {
            var detail = versionProbe.TimedOut
                ? $"已找到 {displayName}，但运行 --version 超时；请检查安装是否完整。"
                : versionProbe.FailedToStart
                    ? $"已找到 {displayName}，但无法启动；请检查安装是否完整。"
                    : $"已找到 {displayName}，但 --version 返回错误（退出码 {versionProbe.ExitCode}）；请检查安装是否完整。";
            return Failure(executablePath, normalized, detail);
        }

        var version = SanitizeVersion(versionProbe.Stdout);

        cancellationToken.ThrowIfCancellationRequested();
        var loginArgs = normalized == Claude ? new[] { "auth", "status" } : new[] { "login", "status" };
        var loginProbe = await LocalCliProcess.RunAsync(
            BuildInvocation(executablePath, loginArgs),
            stdin: null,
            timeoutMs: DetectTimeoutMilliseconds,
            cancellationToken: cancellationToken,
            maxStdoutBytes: 64 * 1024,
            maxStderrBytes: 16 * 1024,
            workingDirectory: null,
            allowStdinRedirect: false).ConfigureAwait(false);

        if (loginProbe.TimedOut || loginProbe.FailedToStart)
        {
            return new LocalCliStatus
            {
                Agent = normalized,
                DisplayName = displayName,
                Installed = true,
                LoggedIn = false,
                Version = version,
                ExecutablePath = executablePath,
                Detail = loginProbe.TimedOut
                    ? $"已安装 {displayName}，但检测登录状态超时；请在终端确认已登录。"
                    : $"已安装 {displayName}，但无法检测登录状态；请在终端确认已登录。",
            };
        }

        var loggedIn = normalized == Claude
            ? loginProbe.ExitCode == 0 && IsClaudeLoggedIn(loginProbe.Stdout)
            : loginProbe.ExitCode == 0
                && !loginProbe.Stdout.Contains("not logged in", StringComparison.OrdinalIgnoreCase)
                && !loginProbe.Stderr.Contains("not logged in", StringComparison.OrdinalIgnoreCase);

        return new LocalCliStatus
        {
            Agent = normalized,
            DisplayName = displayName,
            Installed = true,
            LoggedIn = loggedIn,
            Version = version,
            ExecutablePath = executablePath,
            Detail = loggedIn
                ? "已安装并已登录；调用会使用该 Agent 自己的登录凭据，并按 Agent 订阅或 API 计费。"
                : normalized == Claude
                    ? "已安装但未登录；请在终端运行 claude auth login。"
                    : "已安装但未登录；请在终端运行 codex login。",
        };
    }

    /// <summary>
    /// True when <c>claude auth status</c> reported <c>"loggedIn": true</c>. Tolerant JSON parse
    /// first; a textual fallback accepts exit-0 output carrying the same boolean. Output is never
    /// surfaced or logged because it can include account details.
    /// </summary>
    internal static bool IsClaudeLoggedIn(string? stdout)
    {
        var text = (stdout ?? string.Empty).Trim();
        if (text.Length == 0) return false;
        try
        {
            using var document = JsonDocument.Parse(text);
            return document.RootElement.ValueKind == JsonValueKind.Object
                && document.RootElement.TryGetProperty("loggedIn", out var property)
                && property.ValueKind == JsonValueKind.True;
        }
        catch (JsonException)
        {
            return LoggedInTruePattern.IsMatch(text);
        }
    }

    internal static string NormalizeAgent(string? agent) => (agent ?? string.Empty).Trim().ToLowerInvariant();

    private static LocalCliStatus Failure(string? executablePath, string agent, string detail) => new()
    {
        Agent = agent,
        DisplayName = DisplayNameFor(agent),
        Installed = false,
        LoggedIn = false,
        Version = string.Empty,
        ExecutablePath = executablePath ?? string.Empty,
        Detail = detail,
    };

    private static string SanitizeVersion(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return string.Empty;
        var firstLine = raw
            .Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries)
            .Select(line => new string(line.Where(ch => !char.IsControl(ch)).ToArray()).Trim())
            .FirstOrDefault(line => line.Length > 0);
        if (string.IsNullOrEmpty(firstLine)) return string.Empty;
        return firstLine.Length <= 60 ? firstLine : firstLine[..60];
    }

    /// <summary>
    /// Resolves the CLI executable: explicit environment override first, then PATH entries with
    /// PATHEXT (Windows). On Windows only .exe/.cmd/.bat/.com candidates are accepted; npm installs
    /// a .cmd wrapper and the extensionless POSIX script is ignored.
    /// </summary>
    internal static string? ResolveExecutable(string agent)
    {
        var normalized = NormalizeAgent(agent);
        if (normalized is not (Claude or Codex)) return null;

        var overrideVariable = normalized == Claude ? ClaudePathVariable : CodexPathVariable;
        var overridePath = Environment.GetEnvironmentVariable(overrideVariable);
        if (!string.IsNullOrWhiteSpace(overridePath))
        {
            var trimmed = overridePath.Trim().Trim('"');
            if (trimmed.Length == 0) return null;
            try
            {
                var full = Path.GetFullPath(trimmed);
                return File.Exists(full) ? full : null;
            }
            catch (Exception)
            {
                return null;
            }
        }

        var pathVariable = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
        var directories = pathVariable.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries);
        if (OperatingSystem.IsWindows())
        {
            foreach (var rawDirectory in directories)
            {
                var directory = rawDirectory.Trim().Trim('"');
                if (directory.Length == 0) continue;
                foreach (var extension in PreferredWindowsExtensions)
                {
                    try
                    {
                        var candidate = Path.Combine(directory, normalized + extension);
                        if (File.Exists(candidate)) return Path.GetFullPath(candidate);
                    }
                    catch (Exception)
                    {
                        // Ignore malformed PATH entries.
                    }
                }
            }

            return null;
        }

        foreach (var rawDirectory in directories)
        {
            var directory = rawDirectory.Trim();
            if (directory.Length == 0) continue;
            try
            {
                var candidate = Path.Combine(directory, normalized);
                if (File.Exists(candidate)) return Path.GetFullPath(candidate);
            }
            catch (Exception)
            {
                // Ignore malformed PATH entries.
            }
        }

        return null;
    }

    /// <summary>
    /// Builds a non-shell invocation. Windows batch wrappers (.cmd/.bat) cannot be started with
    /// UseShellExecute=false directly, so they run via <c>cmd.exe /d /s /c</c> with every token
    /// quoted. Arguments here are always fixed tokens or validated paths; user prompt text is sent
    /// over stdin and never interpolated into a command line.
    /// </summary>
    internal static CliInvocation BuildInvocation(string executablePath, IReadOnlyList<string> arguments)
    {
        if (OperatingSystem.IsWindows())
        {
            var extension = Path.GetExtension(executablePath);
            if (extension.Equals(".cmd", StringComparison.OrdinalIgnoreCase)
                || extension.Equals(".bat", StringComparison.OrdinalIgnoreCase))
            {
                var commandLine = new StringBuilder();
                AppendCmdQuoted(commandLine, executablePath);
                foreach (var argument in arguments)
                {
                    commandLine.Append(' ');
                    AppendCmdQuoted(commandLine, argument ?? string.Empty);
                }

                // cmd.exe /d /s /c expects one verbatim string: the outer quote pair makes /s strip
                // exactly the wrapper while the inner quoted tokens reach the batch script intact.
                // (ProcessStartInfo.ArgumentList would backslash-escape quotes, which cmd ignores.)
                return new CliInvocation("cmd.exe", ["/d", "/s", "/c", commandLine.ToString()], "/d /s /c \"" + commandLine + "\"");
            }
        }

        return new CliInvocation(executablePath, arguments.ToArray());
    }

    private static void AppendCmdQuoted(StringBuilder builder, string value)
    {
        builder.Append('"');
        foreach (var ch in value)
        {
            // Fixed tokens never contain quotes; doubling keeps parity if a path ever did.
            if (ch == '"') builder.Append('"');
            builder.Append(ch);
        }

        builder.Append('"');
    }
}

internal sealed record CliInvocation(string FileName, IReadOnlyList<string> Arguments, string? RawArguments = null);

/// <summary>
/// Runs an agent CLI already installed and logged in on this machine (Claude Code or Codex CLI) to
/// satisfy one chat completion. No keys or TokenDance tokens are passed to the child: the agent
/// uses its own stored login, and fees follow the agent's subscription or API billing.
/// <para>
/// Safety: prompts go over stdin (never a command line), the child runs in a fresh empty temporary
/// working directory that is removed afterwards, Claude runs with <c>--safe-mode</c> plus an empty
/// tool list, Codex runs with a read-only sandbox and <c>--ephemeral</c>, and neither invocation
/// ever passes a permission-bypass flag.
/// </para>
/// </summary>
public static class LocalCliRunner
{
    public const int DefaultTimeoutMilliseconds = 180_000;
    public const int MinTimeoutMilliseconds = 5_000;
    public const int MaxTimeoutMilliseconds = 600_000;
    public const int MaxPromptChars = 400_000;
    public const int MaxModelLength = 160;
    public const int MaxOutputBytes = ModelGateway.MaxChatResponseBytes;
    private const int MaxStderrBytes = 64 * 1024;
    private const int MaxDiagnosticChars = 300;
    private const string CodexOutputFileName = "sciark-codex-last-message.txt";

    private static readonly Regex SecretPattern = new(
        @"(?i)\b(?:sk|rk|pk)-[A-Za-z0-9_\-]{8,}|\bBearer\s+\S+",
        RegexOptions.CultureInvariant | RegexOptions.Compiled);

    public const string TimeoutEnvironmentVariable = "SCIARK_CLI_TIMEOUT_MS";
    public const string WorkRootEnvironmentVariable = "SCIARK_CLI_WORK_ROOT";

    /// <summary>Writable parent for per-run temp working directories: env override else Path.GetTempPath().</summary>
    public static string ResolveWorkRoot()
    {
        var overrideRoot = Environment.GetEnvironmentVariable(WorkRootEnvironmentVariable);
        if (!string.IsNullOrWhiteSpace(overrideRoot)) return Path.GetFullPath(overrideRoot.Trim());
        return Path.GetTempPath();
    }

    /// <summary>Effective timeout in milliseconds: env override clamped to 5s..600s, else 180s.</summary>
    public static int ResolveTimeoutMilliseconds(int? overrideMilliseconds = null)
    {
        var raw = overrideMilliseconds;
        if (raw is null && int.TryParse(Environment.GetEnvironmentVariable(TimeoutEnvironmentVariable), NumberStyles.Integer, CultureInfo.InvariantCulture, out var fromEnvironment))
        {
            raw = fromEnvironment;
        }

        return Math.Clamp(raw ?? DefaultTimeoutMilliseconds, MinTimeoutMilliseconds, MaxTimeoutMilliseconds);
    }

    /// <summary>
    /// Deterministic transcript sent to the CLI: each message is tagged with its role in square
    /// brackets followed by its content, and messages are separated by a single blank line.
    /// </summary>
    public static string BuildPrompt(IReadOnlyList<ModelChatMessage> messages)
    {
        ArgumentNullException.ThrowIfNull(messages);
        var builder = new StringBuilder();
        for (var i = 0; i < messages.Count; i++)
        {
            var message = messages[i];
            if (i > 0) builder.Append("\n\n");
            var role = string.IsNullOrWhiteSpace(message?.Role) ? "user" : message!.Role.Trim().ToLowerInvariant();
            builder.Append('[').Append(role).Append("]\n");
            builder.Append(message?.Content ?? string.Empty);
        }

        return builder.ToString();
    }

    /// <summary>Claude Code arguments (prompt is sent over stdin; no permission-bypass flags).</summary>
    public static IReadOnlyList<string> BuildArgumentsClaude(ModelProfile profile)
    {
        ArgumentNullException.ThrowIfNull(profile);
        var arguments = new List<string>
        {
            "-p",
            "--output-format", "json",
            "--safe-mode",
            "--no-session-persistence",
        };
        var model = (profile.Model ?? string.Empty).Trim();
        if (model.Length > 0)
        {
            arguments.Add("--model");
            arguments.Add(model);
        }

        arguments.Add("--tools");
        arguments.Add(string.Empty);
        return arguments;
    }

    /// <summary>Codex CLI arguments (prompt is sent over stdin; read-only sandbox, ephemeral).</summary>
    public static IReadOnlyList<string> BuildArgumentsCodex(ModelProfile profile, string outputLastMessageFile)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentException.ThrowIfNullOrWhiteSpace(outputLastMessageFile);
        var arguments = new List<string>
        {
            "exec",
            "--skip-git-repo-check",
            "--sandbox", "read-only",
            "--color", "never",
            "--ephemeral",
            "--json",
            "-o", outputLastMessageFile,
        };
        var model = (profile.Model ?? string.Empty).Trim();
        if (model.Length > 0)
        {
            arguments.Add("-m");
            arguments.Add(model);
        }

        arguments.Add("-");
        return arguments;
    }

    /// <summary>
    /// Pure parser for <c>claude -p --output-format json</c>. Never touches the process or network.
    /// </summary>
    public static ModelChatResult ParseClaudeOutput(string stdout, string? profileModel, long elapsedMs, int exitCode)
    {
        var text = (stdout ?? string.Empty).Trim();
        var fallbackModel = string.IsNullOrWhiteSpace(profileModel) ? "claude" : profileModel!.Trim();
        JsonDocument? document = null;
        try
        {
            document = TryParseJsonDocument(text);
            if (document is null)
            {
                return Failure($"本地 Claude Code 调用失败（退出码 {exitCode}）。", elapsedMs, exitCode, fallbackModel);
            }

            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
            {
                return Failure($"本地 Claude Code 调用失败（退出码 {exitCode}）。", elapsedMs, exitCode, fallbackModel);
            }

            var isError = root.TryGetProperty("is_error", out var isErrorElement) && isErrorElement.ValueKind == JsonValueKind.True;
            var result = GetString(root, "result")?.Trim() ?? string.Empty;
            var subtype = GetString(root, "subtype")?.Trim() ?? string.Empty;
            var stopReason = GetString(root, "stop_reason")?.Trim();
            if (string.IsNullOrEmpty(stopReason)) stopReason = GetString(root, "stopReason")?.Trim();
            var model = ResolveClaudeModel(root, profileModel);
            ModelUsage? usage = null;
            if (root.TryGetProperty("usage", out var usageElement) && usageElement.ValueKind == JsonValueKind.Object)
            {
                var promptTokens = GetInt(usageElement, "input_tokens");
                var completionTokens = GetInt(usageElement, "output_tokens");
                if (promptTokens is not null || completionTokens is not null)
                {
                    var prompt = promptTokens ?? 0;
                    var completion = completionTokens ?? 0;
                    usage = new ModelUsage
                    {
                        PromptTokens = prompt,
                        CompletionTokens = completion,
                        TotalTokens = prompt + completion,
                    };
                }
            }

            if (exitCode == 0 && !isError && result.Length > 0 && (subtype.Length == 0 || subtype == "success"))
            {
                return new ModelChatResult
                {
                    Success = true,
                    Content = result,
                    Model = model,
                    Usage = usage,
                    FinishReason = string.IsNullOrEmpty(stopReason) ? null : stopReason,
                    StatusCode = exitCode,
                    ElapsedMilliseconds = elapsedMs,
                };
            }

            var diagnostic = isError || result.Length > 0 ? result : string.Empty;
            var error = exitCode != 0
                ? $"本地 Claude Code 调用失败（退出码 {exitCode}）。" + FormatDiagnosticSuffix(diagnostic)
                : isError
                    ? "本地 Claude Code 返回错误。" + FormatDiagnosticSuffix(diagnostic)
                    : "本地 Claude Code 未返回有效结果。";
            return Failure(error, elapsedMs, exitCode, model, usage, string.IsNullOrEmpty(stopReason) ? null : stopReason);
        }
        catch (Exception)
        {
            return Failure($"本地 Claude Code 调用失败（退出码 {exitCode}）。", elapsedMs, exitCode, string.IsNullOrWhiteSpace(profileModel) ? "claude" : profileModel!.Trim());
        }
        finally
        {
            document?.Dispose();
        }
    }

    /// <summary>
    /// Overload that also receives stderr so a non-zero exit without JSON output can carry a
    /// sanitized diagnostic (at most 300 characters, secrets stripped).
    /// </summary>
    public static ModelChatResult ParseClaudeOutput(string stdout, string stderr, string? profileModel, long elapsedMs, int exitCode)
    {
        var parsed = ParseClaudeOutput(stdout, profileModel, elapsedMs, exitCode);
        if (parsed.Success) return parsed;
        if (parsed.StatusCode == exitCode && parsed.Error is not null
            && (parsed.Error.Contains("调用失败（退出码", StringComparison.Ordinal) || parsed.Error.Contains("未返回有效结果", StringComparison.Ordinal)))
        {
            var diagnostic = SanitizeDiagnostic(stderr);
            if (diagnostic.Length == 0 || parsed.Error.Contains(diagnostic, StringComparison.Ordinal)) return parsed;
            return new ModelChatResult
            {
                Success = false,
                Model = parsed.Model,
                Usage = parsed.Usage,
                FinishReason = parsed.FinishReason,
                StatusCode = parsed.StatusCode,
                ElapsedMilliseconds = parsed.ElapsedMilliseconds,
                Error = parsed.Error + " " + diagnostic,
            };
        }

        return parsed;
    }

    /// <summary>
    /// Pure parser for <c>codex exec --json</c>: prefers the last-message file, otherwise takes the
    /// final assistant message from JSONL events; maps <c>usage.input_tokens/output_tokens</c>.
    /// </summary>
    public static ModelChatResult ParseCodexOutput(
        string stdout,
        string? lastMessageFileContent,
        string? profileModel,
        long elapsedMs,
        int exitCode)
    {
        var model = string.IsNullOrWhiteSpace(profileModel) ? "codex" : profileModel!.Trim();
        var fromFile = (lastMessageFileContent ?? string.Empty).Trim();
        var hasFileContent = fromFile.Length > 0;
        string content = fromFile;
        string? usageSource = null;
        string? lastError = null;
        var sawEvents = false;

        var lines = (stdout ?? string.Empty).Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries);
        foreach (var rawLine in lines)
        {
            var line = rawLine.Trim();
            if (line.Length == 0 || line[0] != '{') continue;
            try
            {
                using var document = JsonDocument.Parse(line);
                var root = document.RootElement;
                if (root.ValueKind != JsonValueKind.Object) continue;
                sawEvents = true;

                var type = GetString(root, "type");
                if (root.TryGetProperty("usage", out var usageElement) && usageElement.ValueKind == JsonValueKind.Object
                    && (HasNumber(usageElement, "input_tokens") || HasNumber(usageElement, "output_tokens")))
                {
                    usageSource = line;
                }

                if (string.Equals(type, "item.completed", StringComparison.OrdinalIgnoreCase)
                    && root.TryGetProperty("item", out var item)
                    && item.ValueKind == JsonValueKind.Object)
                {
                    var itemType = GetString(item, "type");
                    if (string.Equals(itemType, "agent_message", StringComparison.OrdinalIgnoreCase)
                        || string.Equals(itemType, "assistant_message", StringComparison.OrdinalIgnoreCase)
                        || string.Equals(itemType, "message", StringComparison.OrdinalIgnoreCase))
                    {
                        var itemText = GetString(item, "text") ?? GetString(item, "content");
                        if (!hasFileContent && !string.IsNullOrWhiteSpace(itemText)) content = itemText.Trim();
                    }
                    else if (string.Equals(itemType, "error", StringComparison.OrdinalIgnoreCase))
                    {
                        lastError = GetString(item, "message") ?? GetString(item, "text");
                    }
                }
                else if (string.Equals(type, "agent_message", StringComparison.OrdinalIgnoreCase)
                    || string.Equals(type, "assistant_message", StringComparison.OrdinalIgnoreCase))
                {
                    var text = GetString(root, "text") ?? GetString(root, "content");
                    if (!hasFileContent && !string.IsNullOrWhiteSpace(text)) content = text.Trim();
                }
                else if (string.Equals(type, "error", StringComparison.OrdinalIgnoreCase)
                    || string.Equals(type, "turn.failed", StringComparison.OrdinalIgnoreCase))
                {
                    var message = root.TryGetProperty("error", out var errorElement) && errorElement.ValueKind == JsonValueKind.Object
                        ? GetString(errorElement, "message")
                        : GetString(root, "message") ?? GetString(root, "error");
                    if (!string.IsNullOrWhiteSpace(message)) lastError = message;
                }
                else if (root.TryGetProperty("result", out var resultElement) && resultElement.ValueKind == JsonValueKind.String
                    && string.IsNullOrWhiteSpace(content))
                {
                    var resultText = resultElement.GetString();
                    if (!string.IsNullOrWhiteSpace(resultText)) content = resultText!.Trim();
                }
            }
            catch (JsonException)
            {
                // Not a JSON event line; skip.
            }
        }

        ModelUsage? usage = null;
        if (usageSource is not null)
        {
            try
            {
                using var usageDocument = JsonDocument.Parse(usageSource);
                if (usageDocument.RootElement.TryGetProperty("usage", out var usageElement) && usageElement.ValueKind == JsonValueKind.Object)
                {
                    var prompt = GetInt(usageElement, "input_tokens") ?? 0;
                    var completion = GetInt(usageElement, "output_tokens") ?? 0;
                    usage = new ModelUsage
                    {
                        PromptTokens = prompt,
                        CompletionTokens = completion,
                        TotalTokens = prompt + completion,
                    };
                }
            }
            catch (JsonException)
            {
            }
        }

        if (exitCode == 0 && content.Length > 0)
        {
            return new ModelChatResult
            {
                Success = true,
                Content = content,
                Model = model,
                Usage = usage,
                FinishReason = "stop",
                StatusCode = exitCode,
                ElapsedMilliseconds = elapsedMs,
            };
        }

        string error;
        if (exitCode != 0)
        {
            error = $"本地 Codex CLI 调用失败（退出码 {exitCode}，Codex CLI）。";
        }
        else
        {
            error = "本地 Codex CLI 未返回有效结果。";
        }

        var diagnostic = !string.IsNullOrWhiteSpace(lastError) ? lastError : string.Empty;
        if (diagnostic.Length > 0)
        {
            error += " " + SanitizeDiagnostic(diagnostic);
        }
        else if (exitCode == 0 && !sawEvents && (stdout ?? string.Empty).Trim().Length > 0)
        {
            // Silence: only JSONL is parsed; plain text logs are ignored on purpose.
            error = "本地 Codex CLI 未返回有效结果。";
        }

        return new ModelChatResult
        {
            Success = false,
            Model = model,
            Usage = usage,
            StatusCode = exitCode,
            ElapsedMilliseconds = elapsedMs,
            Error = error,
        };
    }

    /// <summary>Runs one chat completion through the profile's local CLI agent.</summary>
    public static Task<ModelChatResult> ChatAsync(
        ModelProfile profile,
        IReadOnlyList<ModelChatMessage> messages,
        CancellationToken cancellationToken = default) =>
        ChatAsync(profile, messages, timeoutMilliseconds: null, cancellationToken);

    /// <summary>Overload with an explicit timeout override (clamped to 5s..600s) for tests.</summary>
    public static async Task<ModelChatResult> ChatAsync(
        ModelProfile profile,
        IReadOnlyList<ModelChatMessage> messages,
        int? timeoutMilliseconds,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(messages);
        var stopwatch = Stopwatch.StartNew();
        string? model = string.IsNullOrWhiteSpace(profile.Model) ? null : profile.Model.Trim();
        var agent = LocalCliAgents.NormalizeAgent(profile.CliAgent);
        var fallbackModel = model ?? (agent.Length > 0 ? agent : "local-cli");

        if (!string.Equals(profile.Transport?.Trim(), "local-cli", StringComparison.OrdinalIgnoreCase))
        {
            return Failure("该模型配置的 transport 不是 local-cli。", stopwatch, fallbackModel);
        }

        if (!string.Equals(profile.Kind?.Trim(), "chat", StringComparison.OrdinalIgnoreCase))
        {
            return Failure("local-cli 仅用于聊天模型。", stopwatch, fallbackModel);
        }

        if (agent is not (LocalCliAgents.Claude or LocalCliAgents.Codex))
        {
            return Failure("local-cli 配置需要 cliAgent（仅支持 claude 或 codex）。", stopwatch, fallbackModel);
        }

        if (!string.IsNullOrWhiteSpace(profile.BaseUrl))
        {
            return Failure("local-cli 配置不能包含 baseUrl。", stopwatch, fallbackModel);
        }

        if (model is not null && !IsSafeModelOverride(model))
        {
            return Failure("CLI 模型名称无效（最多 160 个字符，不含控制字符、引号或空白，且不能以 - 开头）。", stopwatch, fallbackModel);
        }

        var displayName = LocalCliAgents.DisplayNameFor(agent);

        if (messages.Count == 0)
        {
            return Failure("请求没有消息，未发送。", stopwatch, fallbackModel);
        }

        foreach (var message in messages)
        {
            if (message is null || string.IsNullOrWhiteSpace(message.Role) || message.Content is null)
            {
                return Failure("聊天消息缺少 role 或 content，未发送。", stopwatch, fallbackModel);
            }
        }

        var prompt = BuildPrompt(messages);
        if (prompt.Length > MaxPromptChars)
        {
            return Failure($"本地 CLI 提示过长（{prompt.Length:N0} 字符，上限 {MaxPromptChars:N0}），未发送。", stopwatch, fallbackModel);
        }

        var executablePath = LocalCliAgents.ResolveExecutable(agent);
        if (string.IsNullOrEmpty(executablePath))
        {
            return Failure($"未找到本机 Agent CLI（{displayName}）。请先安装并登录，或在「模型与隐私」中改用 TokenDance / BYOK。", stopwatch, fallbackModel);
        }

        var timeoutMs = ResolveTimeoutMilliseconds(timeoutMilliseconds);
        var tempDirectory = Path.Combine(ResolveWorkRoot(), "sciark-cli-" + Guid.NewGuid().ToString("N"));
        try
        {
            Directory.CreateDirectory(tempDirectory);
            var outputFile = Path.Combine(tempDirectory, CodexOutputFileName);
            var arguments = agent == LocalCliAgents.Claude
                ? BuildArgumentsClaude(profile)
                : BuildArgumentsCodex(profile, outputFile);
            var invocation = LocalCliAgents.BuildInvocation(executablePath, arguments);
            var capture = await LocalCliProcess.RunAsync(
                invocation,
                stdin: prompt,
                timeoutMs: timeoutMs,
                cancellationToken: cancellationToken,
                maxStdoutBytes: MaxOutputBytes,
                maxStderrBytes: MaxStderrBytes,
                workingDirectory: tempDirectory,
                allowStdinRedirect: true).ConfigureAwait(false);
            stopwatch.Stop();

            if (capture.Cancelled || cancellationToken.IsCancellationRequested)
            {
                return Failure("请求已取消。", stopwatch, fallbackModel);
            }

            if (capture.TimedOut)
            {
                return Failure($"本地 CLI 超时（{timeoutMs / 1000d:0.#} 秒）。请检查 Agent 是否已登录或改用 BYOK。", stopwatch, fallbackModel);
            }

            if (capture.FailedToStart)
            {
                return Failure($"无法启动本地 Agent CLI（{displayName}）；请检查安装是否完整。", stopwatch, fallbackModel);
            }

            if (capture.StdoutTruncated)
            {
                return Failure($"本地 CLI 输出超过 {MaxOutputBytes} 字节上限。", stopwatch, fallbackModel, capture.ExitCode);
            }

            if (agent == LocalCliAgents.Claude)
            {
                return ParseClaudeOutput(capture.Stdout, capture.Stderr, model, capture.ElapsedMilliseconds, capture.ExitCode);
            }

            string? lastMessage = null;
            if (File.Exists(outputFile))
            {
                var read = await ReadBoundedFileAsync(outputFile, MaxOutputBytes, cancellationToken).ConfigureAwait(false);
                if (read.TooLarge)
                {
                    return Failure($"本地 CLI 输出超过 {MaxOutputBytes} 字节上限。", stopwatch, fallbackModel, capture.ExitCode);
                }

                if (!string.IsNullOrWhiteSpace(read.Text)) lastMessage = read.Text;
            }

            var result = ParseCodexOutput(capture.Stdout, lastMessage, model, capture.ElapsedMilliseconds, capture.ExitCode);
            if (!result.Success)
            {
                var friendly = DescribeCodexFailure(capture.Stderr, result.Error);
                if (friendly != result.Error)
                {
                    return new ModelChatResult
                    {
                        Success = false,
                        Model = result.Model,
                        Usage = result.Usage,
                        StatusCode = result.StatusCode,
                        ElapsedMilliseconds = result.ElapsedMilliseconds,
                        Error = friendly,
                    };
                }
            }

            return result;
        }
        catch (OperationCanceledException)
        {
            return Failure("请求已取消。", stopwatch, fallbackModel);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return Failure("本地 CLI 调用失败：无法准备临时工作目录。", stopwatch, fallbackModel);
        }
        finally
        {
            try
            {
                if (Directory.Exists(tempDirectory)) Directory.Delete(tempDirectory, recursive: true);
            }
            catch (Exception)
            {
                // Best-effort cleanup of the temporary working directory.
            }
        }
    }

    private static string DescribeCodexFailure(string stderr, string? parserError)
    {
        var combined = (stderr ?? string.Empty) + "\n" + (parserError ?? string.Empty);
        if (combined.Contains("not logged in", StringComparison.OrdinalIgnoreCase))
        {
            return "本地 Codex CLI 未登录；请在终端运行 codex login 后重试。";
        }

        var baseError = parserError ?? "本地 Codex CLI 调用失败。";
        var diagnostic = SanitizeDiagnostic(stderr);
        if (diagnostic.Length > 0 && !baseError.Contains(diagnostic, StringComparison.Ordinal)
            && !baseError.Contains("未登录", StringComparison.Ordinal))
        {
            return baseError + " " + diagnostic;
        }

        return baseError;
    }

    private static async Task<(string Text, bool TooLarge)> ReadBoundedFileAsync(string path, int maxBytes, CancellationToken cancellationToken)
    {
        try
        {
            var info = new FileInfo(path);
            if (info.Length > maxBytes) return (string.Empty, true);
            await using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite, 16 * 1024, FileOptions.Asynchronous | FileOptions.SequentialScan);
            var buffer = new byte[(int)Math.Min(maxBytes + 1, 256 * 1024)];
            using var memory = new MemoryStream();
            while (true)
            {
                var read = await stream.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
                if (read == 0) break;
                if (memory.Length + read > maxBytes) return (string.Empty, true);
                memory.Write(buffer, 0, read);
            }

            var bytes = memory.ToArray();
            if (bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF) bytes = bytes[3..];
            return (Encoding.UTF8.GetString(bytes), false);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return (string.Empty, false);
        }
    }

    internal static bool IsSafeModelOverride(string model)
    {
        if (string.IsNullOrEmpty(model) || model.Length > MaxModelLength) return false;
        if (model[0] == '-') return false;
        foreach (var ch in model)
        {
            if (char.IsControl(ch) || char.IsWhiteSpace(ch) || ch == '"' || ch == '\'' || ch == '\\' || ch == ';' || ch == '&' || ch == '|' || ch == '<' || ch == '>' || ch == '%' || ch == '`')
            {
                return false;
            }
        }

        return true;
    }

    private static string ResolveClaudeModel(JsonElement root, string? profileModel)
    {
        if (!string.IsNullOrWhiteSpace(profileModel)) return profileModel!.Trim();
        if (root.TryGetProperty("modelUsage", out var modelUsage) && modelUsage.ValueKind == JsonValueKind.Object)
        {
            foreach (var property in modelUsage.EnumerateObject())
            {
                if (!string.IsNullOrWhiteSpace(property.Name)) return property.Name.Trim();
            }
        }

        return "claude";
    }

    private static JsonDocument? TryParseJsonDocument(string text)
    {
        if (text.Length == 0) return null;
        try
        {
            return JsonDocument.Parse(text);
        }
        catch (JsonException)
        {
        }

        // Tolerate leading non-JSON log lines: try each line from the end that starts with '{'.
        var lines = text.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries);
        for (var i = lines.Length - 1; i >= 0; i--)
        {
            var line = lines[i].Trim();
            if (line.Length == 0 || line[0] != '{') continue;
            try
            {
                return JsonDocument.Parse(line);
            }
            catch (JsonException)
            {
            }
        }

        return null;
    }

    private static string? GetString(JsonElement element, string propertyName)
    {
        if (!element.TryGetProperty(propertyName, out var value) || value.ValueKind != JsonValueKind.String) return null;
        return value.GetString();
    }

    private static int? GetInt(JsonElement element, string propertyName)
    {
        if (!element.TryGetProperty(propertyName, out var value) || value.ValueKind != JsonValueKind.Number) return null;
        if (value.TryGetInt32(out var integer)) return integer;
        if (value.TryGetDouble(out var number) && double.IsFinite(number))
        {
            return (int)Math.Clamp(Math.Round(number), 0, int.MaxValue);
        }

        return null;
    }

    private static bool HasNumber(JsonElement element, string propertyName) =>
        element.TryGetProperty(propertyName, out var value) && value.ValueKind == JsonValueKind.Number;

    private static string? FormatDiagnosticSuffix(string diagnostic)
    {
        var clean = SanitizeDiagnostic(diagnostic);
        return clean.Length == 0 ? null : " " + clean;
    }

    /// <summary>Sanitized, single-line diagnostic capped at 300 characters; never includes secrets.</summary>
    public static string SanitizeDiagnostic(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return string.Empty;
        var builder = new StringBuilder(raw.Length);
        foreach (var ch in raw)
        {
            builder.Append(char.IsControl(ch) ? ' ' : ch);
        }

        var singleLine = Regex.Replace(builder.ToString(), @"\s+", " ").Trim();
        var redacted = SecretPattern.Replace(singleLine, "[redacted]");
        return redacted.Length <= MaxDiagnosticChars ? redacted : redacted[..MaxDiagnosticChars] + "…";
    }

    private static ModelChatResult Failure(string error, Stopwatch stopwatch, string model, int? statusCode = null)
    {
        stopwatch.Stop();
        return new ModelChatResult
        {
            Success = false,
            Model = model,
            StatusCode = statusCode,
            ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            Error = error,
        };
    }

    private static ModelChatResult Failure(string error, long elapsedMs, int? statusCode, string model, ModelUsage? usage = null, string? finishReason = null) => new()
    {
        Success = false,
        Model = model,
        Usage = usage,
        FinishReason = finishReason,
        StatusCode = statusCode,
        ElapsedMilliseconds = elapsedMs,
        Error = error,
    };
}
