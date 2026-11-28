// ---------------------------------------------------------------------------
// M4.2 计算任务：桌面端执行器。
//
// 协议只要求 core 存任务与日志；真正「跑脚本」的是客户端。本类负责：
//   1. jobs.create 登记任务（queued）；
//   2. 同一项目串行（每个 projectId 一把信号量），把任务推进到 running；
//   3. 启动子进程，stdout/stderr 同时写入任务目录的 job.log 与内存缓冲；
//   4. 按 ≤4 Hz 的节奏把日志用 jobs.update.logChunk 追加给 core；
//   5. 到 timeoutSeconds 先 Kill(entireProcessTree) 再标记 failed；
//   6. 进程结束后扫描产物目录，写回 artifacts / exitCode / finishedAt。
//
// 依赖 IComputeJobGateway，而不是直接依赖 NativeCoreClient，Probe 可以用 fake
// 网关验证「真实进程 + 真实日志 + 真实产物」这条链路。
// ---------------------------------------------------------------------------

using System.Collections.Concurrent;
using System.ComponentModel;
using System.Diagnostics;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>一次任务执行所需的全部输入（脚本路径已解析成项目内绝对路径）。</summary>
public sealed class JobStartPlan
{
    public required ProjectSummary Project { get; init; }

    /// <summary>项目文件夹绝对路径。</summary>
    public required string ProjectDirectory { get; init; }

    /// <summary>脚本绝对路径（必须在项目文件夹内）。</summary>
    public required string ScriptFullPath { get; init; }

    public required CreateJobRequest Request { get; init; }

    /// <summary>python / r 任务的解释器；shell 任务为 null。</summary>
    public JobRuntimeInfo? Runtime { get; init; }

    /// <summary>启动命令的可读形式，写进日志头部。</summary>
    public string DescribeCommand()
    {
        var parts = new List<string>();
        if (Runtime is not null)
        {
            parts.Add(Runtime.ExecutablePath);
            parts.AddRange(Runtime.PrefixArguments);
        }
        else
        {
            var (fileName, prefix) = ComputeJobRunner.ResolveShellCommand(ScriptFullPath);
            parts.Add(fileName);
            parts.AddRange(prefix);
        }

        parts.Add(ScriptFullPath);
        parts.AddRange(Request.Args);

        return string.Join(' ', parts.Select(QuoteIfNeeded));
    }

    private static string QuoteIfNeeded(string value) =>
        value.Contains(' ') ? $"\"{value}\"" : value;
}

/// <summary>执行中的任务句柄。</summary>
internal sealed class RunningJobState(string jobId, int timeoutSeconds)
{
    public string JobId { get; } = jobId;

    public int TimeoutSeconds { get; } = timeoutSeconds;

    public volatile bool CancelRequested;

    public void RequestCancel() => CancelRequested = true;
}

/// <summary>任务执行器；WinUI 与 Probe 共用。</summary>
public sealed class ComputeJobRunner : IDisposable
{
    /// <summary>日志刷新间隔，250 ms ≈ 4 Hz。</summary>
    public const int LogFlushIntervalMs = 250;

    /// <summary>等待子进程退出的轮询间隔。</summary>
    private const int WaitSliceMs = 100;

    private readonly IComputeJobGateway _gateway;
    private readonly ConcurrentDictionary<string, SemaphoreSlim> _projectGates = new(StringComparer.Ordinal);
    private readonly ConcurrentDictionary<string, RunningJobState> _running = new(StringComparer.Ordinal);
    private readonly ConcurrentDictionary<string, Process> _processes = new(StringComparer.Ordinal);
    private int _disposed;

    public ComputeJobRunner(IComputeJobGateway gateway)
    {
        ArgumentNullException.ThrowIfNull(gateway);
        _gateway = gateway;
    }

    /// <summary>任务有任何变化（状态、日志、产物）时触发；可能在后台线程上回调。</summary>
    public event EventHandler<ComputeJob>? JobUpdated;

    /// <summary>把请求解析成执行计划；失败时给出中文说明（不抛异常）。</summary>
    public static bool TryCreatePlan(ProjectSummary project, string dataDir, CreateJobRequest request,
        JobRuntimesSettings? settings, out JobStartPlan plan, out string? error)
    {
        ArgumentNullException.ThrowIfNull(project);
        plan = null!;

        if (string.IsNullOrWhiteSpace(dataDir))
        {
            error = "数据目录为空，无法定位项目文件夹。";
            return false;
        }

        var normalized = request.Clone();
        normalized.Normalize();
        if (!normalized.TryValidate(out error))
        {
            return false;
        }

        var projectDirectory = JobPaths.ResolveProjectDirectory(project, dataDir);
        if (!Directory.Exists(projectDirectory))
        {
            error = $"项目文件夹不存在：{projectDirectory}";
            return false;
        }

        if (!JobPaths.TryResolveScript(projectDirectory, normalized.ScriptPath, out var scriptFullPath, out error))
        {
            return false;
        }

        // 产物目录提前校验一次（jobId 尚未分配，用占位名做包含性检查）。
        if (!JobPaths.TryResolveArtifactsDirectory(projectDirectory, normalized.ArtifactsDir, "pending", out _, out error))
        {
            return false;
        }

        JobRuntimeInfo? runtime = null;
        if (normalized.Kind is JobKinds.Python or JobKinds.R)
        {
            runtime = JobRuntimeDetector.DetectForKind(normalized.Kind, settings);
            if (runtime is not { Available: true })
            {
                error = runtime?.Hint ?? "没有可用的运行时。";
                return false;
            }
        }
        else if (normalized.Kind == JobKinds.Shell)
        {
            var (fileName, _) = ResolveShellCommand(scriptFullPath);
            if (fileName.Length == 0)
            {
                error = "无法为此脚本选择 Shell。请使用 .ps1、.bat、.cmd 或 .sh 脚本。";
                return false;
            }
        }
        else
        {
            error = "任务类型必须是 python、r 或 shell。";
            return false;
        }

        plan = new JobStartPlan
        {
            Project = project,
            ProjectDirectory = projectDirectory,
            ScriptFullPath = scriptFullPath,
            Request = normalized,
            Runtime = runtime,
        };

        error = null;
        return true;
    }

    /// <summary>该任务是否正在执行。</summary>
    public bool IsRunning(string jobId) => _running.ContainsKey(jobId);

    /// <summary>请求取消：排队中的任务直接标记取消，运行中的任务会杀掉整个进程树。</summary>
    public bool Cancel(string jobId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(jobId);

        if (!_running.TryGetValue(jobId, out var state))
        {
            return false;
        }

        state.RequestCancel();

        if (_processes.TryGetValue(jobId, out var process))
        {
            TryKillTree(process);
        }

        return true;
    }

    /// <summary>
    /// 执行计划：先登记任务，再等同一项目的前一个任务结束，最后同步跑完子进程。
    /// 返回任务的终态记录。
    /// </summary>
    public async Task<ComputeJob> RunAsync(JobStartPlan plan, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(plan);
        ObjectDisposedException.ThrowIf(Volatile.Read(ref _disposed) != 0, this);

        var job = _gateway.CreateJob(plan.Project.Id, plan.Request);
        Raise(job);

        var state = new RunningJobState(job.Id, plan.Request.TimeoutSeconds);
        _running[job.Id] = state;

        var gate = _projectGates.GetOrAdd(plan.Project.Id, _ => new SemaphoreSlim(1, 1));
        try
        {
            try
            {
                await gate.WaitAsync(cancellationToken).ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                var cancelled = MarkCancelled(plan, job.Id, "任务在排队时被取消。");
                Raise(cancelled);
                throw;
            }

            if (state.CancelRequested)
            {
                var cancelled = MarkCancelled(plan, job.Id, "用户取消了排队的任务。");
                Raise(cancelled);
                return cancelled;
            }

            return await Task.Run(() => Execute(plan, state), cancellationToken).ConfigureAwait(false);
        }
        finally
        {
            _running.TryRemove(job.Id, out _);
            _processes.TryRemove(job.Id, out _);
            gate.Release();
        }
    }

    /// <summary>把上次退出时仍在排队的任务标记为 interrupted。</summary>
    public int ReconcileInterrupted(string projectId) => _gateway.ReconcileInterruptedJobs(projectId);

    /// <summary>shell 任务使用哪个程序启动：返回 (文件名, 前置参数)。</summary>
    public static (string FileName, string[] Prefix) ResolveShellCommand(string scriptFullPath)
    {
        var extension = Path.GetExtension(scriptFullPath).ToLowerInvariant();
        return extension switch
        {
            ".ps1" => ("powershell.exe", ["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]),
            ".bat" or ".cmd" => ("cmd.exe", ["/d", "/c"]),
            ".sh" => ("sh.exe", []),
            _ => ("cmd.exe", ["/d", "/c"]),
        };
    }

    private ComputeJob Execute(JobStartPlan plan, RunningJobState state)
    {
        var projectId = plan.Project.Id;
        var jobId = state.JobId;
        var startedAt = JobTimes.NowIso();
        var stopwatch = Stopwatch.StartNew();

        if (!JobPaths.TryResolveArtifactsDirectory(plan.ProjectDirectory, plan.Request.ArtifactsDir, jobId,
                out var artifactsDirectory, out var pathError))
        {
            return FinishFailed(projectId, jobId, startedAt, "cannot start", pathError ?? "产物目录无效。");
        }

        var runDirectory = JobPaths.RunDirectory(plan.ProjectDirectory, jobId);
        Directory.CreateDirectory(runDirectory);
        Directory.CreateDirectory(artifactsDirectory);

        var logPath = Path.Combine(runDirectory, JobPaths.LogFileName);
        using var logWriter = new StreamWriter(new FileStream(logPath, FileMode.Create, FileAccess.Write, FileShare.Read),
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false)) { AutoFlush = true };

        var batcher = new JobLogBatcher(TimeSpan.FromMilliseconds(LogFlushIntervalMs));
        var logLock = new object();
        var logReportingBroken = false;

        void WriteLine(string line)
        {
            lock (logLock)
            {
                logWriter.WriteLine(line);
                batcher.AppendLine(line);
            }
        }

        void FlushLogs(DateTimeOffset now, bool force)
        {
            if (logReportingBroken)
            {
                return;
            }

            try
            {
                while (true)
                {
                    string? chunk;
                    lock (logLock)
                    {
                        chunk = force ? batcher.TakeForced(now) : batcher.Take(now);
                    }

                    if (chunk is null)
                    {
                        return;
                    }

                    var updated = _gateway.UpdateJob(projectId, jobId, new JobPatch().WithLogChunk(chunk));
                    Raise(updated);
                    if (!force)
                    {
                        return;
                    }
                }
            }
            catch (NativeCoreException)
            {
                // 内核拒绝日志片段（例如版本太旧）时不再反复重试，本地日志仍然完整。
                logReportingBroken = true;
            }
        }

        WriteLine($"[{startedAt}] 任务 {jobId} 开始");
        WriteLine($"工作目录: {runDirectory}");
        WriteLine($"脚本: {plan.ScriptFullPath}");
        WriteLine($"命令: {plan.DescribeCommand()}");
        if (plan.Runtime is { } runtime)
        {
            WriteLine($"运行时: {runtime.Version} ({runtime.ExecutablePath})");
        }
        WriteLine($"超时: {plan.Request.TimeoutSeconds} 秒");
        WriteLine(new string('-', 60));

        var runningPatch = new JobPatch()
            .WithStatus(JobStatuses.Running)
            .WithStartedAt(startedAt)
            .WithMessage(string.Empty);
        var header = DrainForced(batcher, logLock);
        if (header is not null)
        {
            runningPatch.WithLogChunk(header);
        }

        ComputeJob job;
        try
        {
            job = _gateway.UpdateJob(projectId, jobId, runningPatch);
        }
        catch (NativeCoreException ex)
        {
            WriteLine($"无法把任务标记为运行中：{ex.Message}");
            return FinishFailed(projectId, jobId, startedAt, "cannot start", "无法更新任务状态：" + ex.Message);
        }

        Raise(job);

        var startInfo = BuildStartInfo(plan, runDirectory);
        Process process;
        try
        {
            process = new Process { StartInfo = startInfo, EnableRaisingEvents = false };
            process.OutputDataReceived += (_, e) =>
            {
                if (e.Data is not null)
                {
                    WriteLine(e.Data);
                }
            };
            process.ErrorDataReceived += (_, e) =>
            {
                if (e.Data is not null)
                {
                    WriteLine(e.Data);
                }
            };

            if (!process.Start())
            {
                return FinishFailed(projectId, jobId, startedAt, "cannot start", "无法启动脚本进程。");
            }
        }
        catch (Win32Exception ex)
        {
            WriteLine($"启动失败：{ex.Message}");
            FlushLogs(DateTimeOffset.UtcNow, force: true);
            return FinishFailed(projectId, jobId, startedAt, "-1", $"无法启动 {startInfo.FileName}：{ex.Message}");
        }
        catch (InvalidOperationException ex)
        {
            WriteLine($"启动失败：{ex.Message}");
            FlushLogs(DateTimeOffset.UtcNow, force: true);
            return FinishFailed(projectId, jobId, startedAt, "-1", $"无法启动脚本：{ex.Message}");
        }

        _processes[jobId] = process;
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();

        var timeout = TimeSpan.FromSeconds(Math.Clamp(plan.Request.TimeoutSeconds, JobLimits.MinTimeoutSeconds, JobLimits.MaxTimeoutSeconds));
        var timedOut = false;
        var cancelled = false;

        while (true)
        {
            if (process.WaitForExit(WaitSliceMs))
            {
                break;
            }

            FlushLogs(DateTimeOffset.UtcNow, force: false);

            if (state.CancelRequested && !cancelled)
            {
                cancelled = true;
                TryKillTree(process);
                break;
            }

            if (!timedOut && stopwatch.Elapsed >= timeout)
            {
                timedOut = true;
                TryKillTree(process);
                break;
            }
        }

        // Cancel() 可能在执行线程观察到 CancelRequested 之前就杀掉了进程：
        // 进程先退出时 while 会直接 break，这里补一次判定，避免取消被记成失败。
        if (!timedOut && state.CancelRequested)
        {
            cancelled = true;
        }

        if (cancelled || timedOut)
        {
            // 杀掉进程树后等它真正退出，避免日志回调还在写。
            try
            {
                process.WaitForExit(5_000);
            }
            catch (InvalidOperationException)
            {
                // 已退出。
            }
        }
        else
        {
            process.WaitForExit();
        }

        // 异步输出回调全部结束后再收尾。
        process.CancelOutputRead();
        process.CancelErrorRead();
        var exitCode = -1;
        try
        {
            exitCode = process.ExitCode;
        }
        catch (InvalidOperationException)
        {
            // 进程没能启动。
        }

        stopwatch.Stop();
        var finishedAt = JobTimes.NowIso();

        WriteLine(new string('-', 60));
        WriteLine($"[{finishedAt}] 进程结束，退出码 {exitCode}，耗时 {stopwatch.Elapsed.TotalSeconds:0.0} 秒");
        if (cancelled)
        {
            WriteLine("任务被用户取消，已终止进程树。");
        }
        else if (timedOut)
        {
            WriteLine($"任务超过 {plan.Request.TimeoutSeconds} 秒未结束，已终止进程树。");
        }

        FlushLogs(DateTimeOffset.UtcNow, force: true);

        var artifacts = JobArtifactScanner.Scan(artifactsDirectory);
        foreach (var artifact in artifacts)
        {
            WriteLine($"产物: {artifact.Name} ({artifact.Bytes} 字节)");
        }

        FlushLogs(DateTimeOffset.UtcNow, force: true);

        string status;
        string message;
        if (cancelled)
        {
            status = JobStatuses.Cancelled;
            message = "用户取消了任务。";
            exitCode = -1;
        }
        else if (timedOut)
        {
            status = JobStatuses.Failed;
            message = $"任务超过 {plan.Request.TimeoutSeconds} 秒未结束，已终止进程树。";
            exitCode = -1;
        }
        else if (exitCode == 0)
        {
            status = JobStatuses.Succeeded;
            message = "脚本执行完成。";
        }
        else
        {
            status = JobStatuses.Failed;
            message = $"脚本以退出码 {exitCode} 结束。";
        }

        var patch = new JobPatch()
            .WithStatus(status)
            .WithExitCode(exitCode)
            .WithMessage(message)
            .WithFinishedAt(finishedAt)
            .WithArtifacts(artifacts);

        try
        {
            var finished = _gateway.UpdateJob(projectId, jobId, patch);
            Raise(finished);
            return finished;
        }
        catch (NativeCoreException ex)
        {
            WriteLine($"无法写回任务结果：{ex.Message}");
            var stale = _gateway.GetJob(projectId, jobId);
            Raise(stale);
            return stale;
        }
    }

    private static string? DrainForced(JobLogBatcher batcher, object logLock)
    {
        lock (logLock)
        {
            return batcher.TakeForced(DateTimeOffset.UtcNow);
        }
    }

    private ComputeJob FinishFailed(string projectId, string jobId, string startedAt, string exitCodeText, string message)
    {
        _ = startedAt;
        _ = exitCodeText;

        try
        {
            var patch = new JobPatch()
                .WithStatus(JobStatuses.Failed)
                .WithExitCode(-1)
                .WithMessage(message)
                .WithFinishedAt(JobTimes.NowIso());
            var updated = _gateway.UpdateJob(projectId, jobId, patch);
            Raise(updated);
            return updated;
        }
        catch (NativeCoreException)
        {
            var stale = _gateway.GetJob(projectId, jobId);
            Raise(stale);
            return stale;
        }
    }

    private ComputeJob MarkCancelled(JobStartPlan plan, string jobId, string message)
    {
        var patch = new JobPatch()
            .WithStatus(JobStatuses.Cancelled)
            .WithExitCode(-1)
            .WithMessage(message)
            .WithFinishedAt(JobTimes.NowIso());
        return _gateway.UpdateJob(plan.Project.Id, jobId, patch);
    }

    private static ProcessStartInfo BuildStartInfo(JobStartPlan plan, string runDirectory)
    {
        var request = plan.Request;
        string fileName;
        var arguments = new List<string>();

        if (request.Kind == JobKinds.Shell)
        {
            var (shellFile, prefix) = ResolveShellCommand(plan.ScriptFullPath);
            fileName = shellFile;
            arguments.AddRange(prefix);
            arguments.Add(plan.ScriptFullPath);
        }
        else
        {
            fileName = plan.Runtime!.ExecutablePath;
            arguments.AddRange(plan.Runtime.PrefixArguments);
            arguments.Add(plan.ScriptFullPath);
        }

        arguments.AddRange(request.Args);

        var startInfo = new ProcessStartInfo(fileName)
        {
            WorkingDirectory = runDirectory,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = false,
            UseShellExecute = false,
            CreateNoWindow = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8,
        };

        foreach (var argument in arguments)
        {
            startInfo.ArgumentList.Add(argument);
        }

        if (request.Kind is JobKinds.Python or JobKinds.R)
        {
            startInfo.Environment["PYTHONIOENCODING"] = "utf-8";
            startInfo.Environment["PYTHONUTF8"] = "1";
            startInfo.Environment["PYTHONUNBUFFERED"] = "1";
        }

        return startInfo;
    }

    private static void TryKillTree(Process process)
    {
        try
        {
            if (!process.HasExited)
            {
                process.Kill(entireProcessTree: true);
            }
        }
        catch (Exception ex) when (ex is InvalidOperationException or Win32Exception or NotSupportedException)
        {
            // 进程已经退出，或没有权限（子进程可能已被系统清理）。
        }
    }

    private void Raise(ComputeJob job)
    {
        var handler = JobUpdated;
        if (handler is null)
        {
            return;
        }

        try
        {
            handler(this, job);
        }
        catch (Exception)
        {
            // 订阅方（界面）异常不能影响任务执行。
        }
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref _disposed, 1) != 0)
        {
            return;
        }

        foreach (var process in _processes.Values)
        {
            TryKillTree(process);
        }

        _processes.Clear();
        _running.Clear();

        foreach (var gate in _projectGates.Values)
        {
            gate.Dispose();
        }

        _projectGates.Clear();
    }
}
