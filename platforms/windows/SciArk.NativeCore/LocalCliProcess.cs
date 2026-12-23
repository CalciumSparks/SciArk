using System.ComponentModel;
using System.Diagnostics;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>Bounded capture of one non-interactive CLI process invocation.</summary>
internal sealed class CliCapture
{
    public int ExitCode { get; init; }
    public bool TimedOut { get; init; }
    public bool Cancelled { get; init; }
    public bool FailedToStart { get; init; }
    public bool StdoutTruncated { get; init; }
    public bool StderrTruncated { get; init; }
    public string Stdout { get; init; } = string.Empty;
    public string Stderr { get; init; } = string.Empty;
    public long ElapsedMilliseconds { get; init; }
}

/// <summary>
/// Runs a CLI process without a shell, with redirected stdin/stdout/stderr, bounded output
/// buffers, a linked timeout and cancellation, and process-tree termination on abort.
/// </summary>
internal static class LocalCliProcess
{
    private const int WriteBufferSize = 64 * 1024;

    public static async Task<CliCapture> RunAsync(
        CliInvocation invocation,
        string? stdin,
        int timeoutMs,
        CancellationToken cancellationToken,
        int maxStdoutBytes,
        int maxStderrBytes,
        string? workingDirectory,
        bool allowStdinRedirect)
    {
        var stopwatch = Stopwatch.StartNew();
        var startInfo = new ProcessStartInfo
        {
            FileName = invocation.FileName,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = allowStdinRedirect,
            StandardOutputEncoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false),
            StandardErrorEncoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false),
            WorkingDirectory = string.IsNullOrWhiteSpace(workingDirectory) ? Path.GetTempPath() : workingDirectory,
        };
        if (invocation.RawArguments is not null)
        {
            // Verbatim command line for cmd.exe /d /s /c batch wrappers (already safely quoted).
            startInfo.Arguments = invocation.RawArguments;
        }
        else
        {
            foreach (var argument in invocation.Arguments)
            {
                startInfo.ArgumentList.Add(argument);
            }
        }

        using var process = new Process { StartInfo = startInfo };
        try
        {
            if (!process.Start())
            {
                return new CliCapture { FailedToStart = true, ElapsedMilliseconds = stopwatch.ElapsedMilliseconds };
            }
        }
        catch (Exception ex) when (ex is Win32Exception or InvalidOperationException or PlatformNotSupportedException)
        {
            return new CliCapture { FailedToStart = true, ElapsedMilliseconds = stopwatch.ElapsedMilliseconds };
        }

        using var timeoutCts = new CancellationTokenSource(timeoutMs);
        using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeoutCts.Token);

        var stdoutTask = ReadBoundedAsync(process.StandardOutput.BaseStream, maxStdoutBytes, linkedCts.Token);
        var stderrTask = ReadBoundedAsync(process.StandardError.BaseStream, maxStderrBytes, linkedCts.Token);

        Task stdinTask;
        if (allowStdinRedirect)
        {
            stdinTask = WriteStdinAsync(process, stdin, linkedCts.Token);
        }
        else
        {
            try { process.StandardInput.Close(); } catch (Exception) { }
            stdinTask = Task.CompletedTask;
        }

        var waitTask = process.WaitForExitAsync(linkedCts.Token);

        var aborted = false;
        try
        {
            await waitTask.ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            aborted = true;
        }

        if (aborted)
        {
            TryKillTree(process);
            try { await process.WaitForExitAsync(CancellationToken.None).WaitAsync(TimeSpan.FromSeconds(3)).ConfigureAwait(false); } catch (Exception) { }
        }

        // close_stdin: wait for the reader loops to drain the final output before the process is disposed.
        var drainDeadline = aborted ? TimeSpan.FromSeconds(3) : TimeSpan.FromSeconds(10);

        string stdout = string.Empty;
        string stderr = string.Empty;
        bool stdoutTruncated = false;
        bool stderrTruncated = false;
        try
        {
            var stdoutResult = await stdoutTask.WaitAsync(drainDeadline).ConfigureAwait(false);
            stdout = stdoutResult.Text;
            stdoutTruncated = stdoutResult.Truncated;
        }
        catch (Exception)
        {
            // Child closed stdout in an unexpected state; keep whatever is available as empty.
        }

        try
        {
            var stderrResult = await stderrTask.WaitAsync(drainDeadline).ConfigureAwait(false);
            stderr = stderrResult.Text;
            stderrTruncated = stderrResult.Truncated;
        }
        catch (Exception)
        {
        }

        try { await stdinTask.WaitAsync(TimeSpan.FromSeconds(1)).ConfigureAwait(false); } catch (Exception) { }

        var cancelled = aborted && cancellationToken.IsCancellationRequested;
        var timedOut = aborted && !cancelled;
        var exitCode = 0;
        if (!aborted)
        {
            try { exitCode = process.ExitCode; } catch (Exception) { exitCode = -1; }
        }

        stopwatch.Stop();
        return new CliCapture
        {
            ExitCode = exitCode,
            TimedOut = timedOut,
            Cancelled = cancelled,
            FailedToStart = false,
            Stdout = stdout,
            Stderr = stderr,
            StdoutTruncated = stdoutTruncated,
            StderrTruncated = stderrTruncated,
            ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
        };
    }

    private static async Task WriteStdinAsync(Process process, string? text, CancellationToken cancellationToken)
    {
        if (text is null)
        {
            try { process.StandardInput.Close(); } catch (Exception) { }
            return;
        }

        try
        {
            var bytes = Encoding.UTF8.GetBytes(text);
            var stream = process.StandardInput.BaseStream;
            var offset = 0;
            while (offset < bytes.Length)
            {
                var count = Math.Min(WriteBufferSize, bytes.Length - offset);
                await stream.WriteAsync(bytes.AsMemory(offset, count), cancellationToken).ConfigureAwait(false);
                offset += count;
            }

            await stream.FlushAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (Exception ex) when (ex is IOException or OperationCanceledException or ObjectDisposedException)
        {
            // Child exited or closed stdin before consuming the prompt; the exit code and output decide the outcome.
        }
        finally
        {
            try { process.StandardInput.Close(); } catch (Exception) { }
        }
    }

    private static async Task<(string Text, bool Truncated)> ReadBoundedAsync(Stream stream, int maxBytes, CancellationToken cancellationToken)
    {
        var buffer = new byte[64 * 1024];
        using var memory = new MemoryStream();
        var truncated = false;
        try
        {
            while (true)
            {
                var read = await stream.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
                if (read == 0) break;
                var remaining = maxBytes - (int)memory.Length;
                if (remaining <= 0)
                {
                    truncated = true;
                    // Keep draining so the child does not block on a full pipe until abort/kill.
                    continue;
                }

                if (read > remaining)
                {
                    memory.Write(buffer, 0, remaining);
                    truncated = true;
                }
                else
                {
                    memory.Write(buffer, 0, read);
                }
            }
        }
        catch (Exception ex) when (ex is OperationCanceledException or IOException or ObjectDisposedException)
        {
            // Aborted or pipe closed; return what was captured so far.
        }

        return (Encoding.UTF8.GetString(memory.GetBuffer(), 0, (int)memory.Length), truncated);
    }

    public static void TryKillTree(Process process)
    {
        try
        {
            if (!process.HasExited) process.Kill(entireProcessTree: true);
        }
        catch (Exception)
        {
            try
            {
                if (!process.HasExited) process.Kill();
            }
            catch (Exception)
            {
            }
        }
    }
}
