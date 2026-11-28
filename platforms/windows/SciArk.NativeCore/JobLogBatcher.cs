// ---------------------------------------------------------------------------
// M4.2 计算任务：日志批量上报。
//
// core 要求客户端把子进程输出通过 jobs.update.logChunk 追加，单次 ≤60000 字符。
// 本类把 stdout/stderr 行攒起来，按 250 ms（≈4 Hz）的节奏整块取走：
//   - 小片段不会每行都打一次 RPC；
//   - 超大片段（超过单次上限）立刻切块，避免延迟上报；
//   - 待发缓冲有上限，脚本狂刷输出时只保留最近内容，不会把客户端撑爆。
// ---------------------------------------------------------------------------

using System.Text;

namespace SciArk.NativeCore;

public sealed class JobLogBatcher
{
    /// <summary>单次上报的字符上限（契约值）。</summary>
    public const int MaxChunkChars = JobLimits.MaxLogChunkChars;

    /// <summary>默认刷新间隔：250 ms ≈ 每秒 4 次，正好满足「≤4 Hz」。</summary>
    public static readonly TimeSpan DefaultFlushInterval = TimeSpan.FromMilliseconds(250);

    /// <summary>待发缓冲超过该长度时丢弃较早内容，避免无上限增长。</summary>
    public const int MaxPendingChars = 400_000;

    private const string OverflowMarker = "[输出过多，已丢弃较早的日志片段]\n";

    private readonly StringBuilder _pending = new();
    private readonly TimeSpan _flushInterval;
    private DateTimeOffset _lastFlushAt = DateTimeOffset.MinValue;
    private bool _overflowNoted;

    public JobLogBatcher(TimeSpan? flushInterval = null)
    {
        _flushInterval = flushInterval ?? DefaultFlushInterval;
        // 从构造时刻起算，保证第一次 Take 也遵守 250 ms 节奏（≈4 Hz 上限）。
        _lastFlushAt = DateTimeOffset.UtcNow;
    }

    /// <summary>尚未取走的字符数。</summary>
    public int PendingChars => _pending.Length;

    public bool HasPending => _pending.Length > 0;

    /// <summary>累计收到的字符数（含被丢弃的）。</summary>
    public long TotalChars { get; private set; }

    /// <summary>最近一次取走的时刻。</summary>
    public DateTimeOffset LastFlushAt => _lastFlushAt;

    /// <summary>追加一行进程输出（自动补换行）。</summary>
    public void AppendLine(string? line)
    {
        Append(line is null ? string.Empty : line + "\n");
    }

    /// <summary>追加原始文本。</summary>
    public void Append(string? text)
    {
        if (string.IsNullOrEmpty(text))
        {
            return;
        }

        TotalChars += text.Length;
        _pending.Append(text);
        TrimIfNeeded();
    }

    /// <summary>
    /// 按节奏取出一块日志；没有到刷新时间且未超过单次上限时返回 null。
    /// </summary>
    public string? Take(DateTimeOffset now)
    {
        if (_pending.Length == 0)
        {
            return null;
        }

        var elapsed = now - _lastFlushAt;
        if (_pending.Length < MaxChunkChars && elapsed < _flushInterval)
        {
            return null;
        }

        return TakeChunk(now);
    }

    /// <summary>进程结束 / 取消时强制取空缓冲（仍按单次上限切块，调用方循环取）。</summary>
    public string? TakeForced(DateTimeOffset now)
    {
        if (_pending.Length == 0)
        {
            return null;
        }

        return TakeChunk(now);
    }

    private string TakeChunk(DateTimeOffset now)
    {
        var length = Math.Min(_pending.Length, MaxChunkChars);
        var chunk = _pending.ToString(0, length);
        _pending.Remove(0, length);
        _lastFlushAt = now;

        if (_pending.Length == 0)
        {
            _overflowNoted = false;
        }

        return chunk;
    }

    private void TrimIfNeeded()
    {
        if (_pending.Length <= MaxPendingChars)
        {
            return;
        }

        if (!_overflowNoted)
        {
            _pending.Remove(0, _pending.Length - MaxPendingChars);
            _pending.Insert(0, OverflowMarker);
            _overflowNoted = true;
            return;
        }

        _pending.Remove(0, _pending.Length - MaxPendingChars);
    }
}
