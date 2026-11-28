// ---------------------------------------------------------------------------
// M4.2 计算任务（compute jobs）客户端入口：jobs.create / list / get / update /
// clear / reconcileInterrupted。方法名区分大小写，与 core 的 dispatch 一一对应。
//
// 桌面端不是简单的 CRUD 转发：真正启动进程、采集日志、扫描产物的是
// ComputeJobRunner，它通过 IComputeJobGateway 调用这里的方法。
// ---------------------------------------------------------------------------

using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

public sealed partial class NativeCoreClient : IComputeJobGateway
{
    /// <summary>
    /// 登记一条任务（<c>jobs.create</c>）。core 会做完整校验并以 <c>queued</c> 状态落库，
    /// 桌面端随后把任务推进到 <c>running</c> 并启动进程。
    /// </summary>
    public ComputeJob CreateJob(string projectId, CreateJobRequest request)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentNullException.ThrowIfNull(request);

        if (!request.TryValidate(out var validationError))
        {
            throw new ArgumentException(validationError, nameof(request));
        }

        var result = Invoke<JobResult>("jobs.create", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["job"] = request.ToWire(),
        });

        return result.Job ?? throw new NativeCoreInvocationException(0, "核心方法 jobs.create 的返回结果缺少 job 字段。", string.Empty);
    }

    /// <summary>
    /// 最新优先列出项目的任务（<c>jobs.list</c>），默认 50 条、上限 200 条。
    /// </summary>
    public IReadOnlyList<ComputeJob> ListJobs(string projectId, int limit = JobLimits.DefaultListLimit)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        if (limit is < 1 or > JobLimits.MaxListLimit)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), limit, $"limit 需要在 1–{JobLimits.MaxListLimit} 之间。");
        }

        var result = Invoke<JobListResult>("jobs.list", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        });

        return result.Jobs;
    }

    /// <summary>读取单条任务（<c>jobs.get</c>）；未知 id 时 core 返回 <c>core_not_found</c>。</summary>
    public ComputeJob GetJob(string projectId, string jobId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(jobId);

        var result = Invoke<JobResult>("jobs.get", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["jobId"] = jobId,
        });

        return result.Job ?? throw new NativeCoreInvocationException(0, "核心方法 jobs.get 的返回结果缺少 job 字段。", string.Empty);
    }

    /// <summary>
    /// 更新任务（<c>jobs.update</c>）：状态机由 core 校验，<c>logChunk</c> 会追加到日志尾部，
    /// <c>logBytes</c> 按 UTF-8 字节累计。返回更新后的完整记录。
    /// </summary>
    public ComputeJob UpdateJob(string projectId, string jobId, JobPatch patch)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(jobId);
        ArgumentNullException.ThrowIfNull(patch);

        if (!patch.TryValidate(out var validationError))
        {
            throw new ArgumentException(validationError, nameof(patch));
        }

        var wire = patch.ToWire();
        if (wire.Count == 0)
        {
            throw new ArgumentException("patch 至少需要包含一个字段。", nameof(patch));
        }

        var result = Invoke<JobResult>("jobs.update", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["jobId"] = jobId,
            ["patch"] = wire,
        });

        return result.Job ?? throw new NativeCoreInvocationException(0, "核心方法 jobs.update 的返回结果缺少 job 字段。", string.Empty);
    }

    /// <summary>
    /// 删除任务（<c>jobs.clear</c>）。不给 <paramref name="jobIds"/> 时只清掉终态任务，
    /// 返回实际删除的行数。
    /// </summary>
    public int ClearJobs(string projectId, IReadOnlyList<string>? jobIds = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);

        var parameters = new Dictionary<string, object?> { ["projectId"] = projectId };
        if (jobIds is not null)
        {
            parameters["jobIds"] = jobIds.Where(id => !string.IsNullOrWhiteSpace(id)).ToList();
        }

        return Invoke<JobClearResult>("jobs.clear", parameters).Removed;
    }

    /// <summary>
    /// 启动时的收尾（<c>jobs.reconcileInterrupted</c>）：把上次退出时仍处于 queued/running
    /// 的任务标记为 interrupted，返回处理条数。
    /// </summary>
    public int ReconcileInterruptedJobs(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);

        return Invoke<JobReconcileResult>("jobs.reconcileInterrupted", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
        }).Interrupted;
    }

    /// <summary>UI 调用用的非阻塞包装（原生调用本身是同步的，这里只是挪到线程池）。</summary>
    public Task<IReadOnlyList<ComputeJob>> ListJobsAsync(string projectId, int limit = JobLimits.DefaultListLimit,
        CancellationToken cancellationToken = default) =>
        Task.Run(() => ListJobs(projectId, limit), cancellationToken);

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<int> ReconcileInterruptedJobsAsync(string projectId, CancellationToken cancellationToken = default) =>
        Task.Run(() => ReconcileInterruptedJobs(projectId), cancellationToken);

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<ComputeJob> CreateJobAsync(string projectId, CreateJobRequest request,
        CancellationToken cancellationToken = default) =>
        Task.Run(() => CreateJob(projectId, request), cancellationToken);
}

/// <summary>jobs.get / jobs.list 的原始返回（仅用于测试里直接核对 JSON）。</summary>
internal sealed class RawJobEnvelope
{
    [JsonPropertyName("job")]
    public ComputeJob? Job { get; set; }

    [JsonPropertyName("jobs")]
    public List<ComputeJob>? Jobs { get; set; }
}
