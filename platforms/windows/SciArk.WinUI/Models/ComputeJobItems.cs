using System.ComponentModel;
using System.Runtime.CompilerServices;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>
/// One row of the M4.2 compute job list. The runner and the 2 s poller both hand a fresh
/// <see cref="ComputeJob"/> to <see cref="Update"/> so the same row instance keeps its selection
/// and scroll position while status, duration and log tail change.
/// </summary>
public sealed class ComputeJobItem : INotifyPropertyChanged
{
    private string _statusLabel = string.Empty;
    private Brush _statusForeground = ComputeLabels.ResolveBrush("MutedBrush");
    private Brush _statusBackground = ComputeLabels.ResolveBrush("PaperDeepBrush");
    private string _durationText = string.Empty;
    private string _metaLine = string.Empty;
    private string _artifactLine = string.Empty;
    private string _message = string.Empty;
    private Visibility _messageVisibility = Visibility.Collapsed;
    private string _logTail = string.Empty;
    private string _logSummary = "暂无日志";
    private bool _canCancel;

    public ComputeJobItem(ComputeJob job)
    {
        Job = job;
        Id = job.Id;
        KindLabel = JobKinds.Label(job.Kind);
        Title = string.IsNullOrWhiteSpace(job.Title) ? "未命名任务" : job.Title;
        ScriptPath = job.ScriptPath;
        Update(job);
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public string Id { get; }

    /// <summary>最新一条核心记录；界面用它读取 artifactsDir 等原始字段。</summary>
    public ComputeJob Job { get; private set; }

    public string KindLabel { get; }

    public string Title { get; }

    public string ScriptPath { get; }

    public string Status { get; private set; } = JobStatuses.Queued;

    public string StatusLabel
    {
        get => _statusLabel;
        private set => Set(ref _statusLabel, value);
    }

    public Brush StatusForeground
    {
        get => _statusForeground;
        private set => Set(ref _statusForeground, value);
    }

    public Brush StatusBackground
    {
        get => _statusBackground;
        private set => Set(ref _statusBackground, value);
    }

    /// <summary>「1.2 秒」/「2 分 30 秒」/「等待中」.</summary>
    public string DurationText
    {
        get => _durationText;
        private set => Set(ref _durationText, value);
    }

    /// <summary>「Python · 脚本 scripts/run.py · 退出码 0」.</summary>
    public string MetaLine
    {
        get => _metaLine;
        private set => Set(ref _metaLine, value);
    }

    public string ArtifactLine
    {
        get => _artifactLine;
        private set => Set(ref _artifactLine, value);
    }

    public string Message
    {
        get => _message;
        private set => Set(ref _message, value);
    }

    public Visibility MessageVisibility
    {
        get => _messageVisibility;
        private set => Set(ref _messageVisibility, value);
    }

    public string LogTail
    {
        get => _logTail;
        private set => Set(ref _logTail, value);
    }

    public string LogSummary
    {
        get => _logSummary;
        private set => Set(ref _logSummary, value);
    }

    public bool CanCancel
    {
        get => _canCancel;
        private set => Set(ref _canCancel, value);
    }

    /// <summary>Refreshes every displayed value from a fresh core record.</summary>
    public void Update(ComputeJob job)
    {
        Job = job;
        Status = job.Status;
        StatusLabel = JobStatuses.Label(job.Status);
        (StatusForeground, StatusBackground) = ComputeLabels.StatusBrushes(job.Status);

        DurationText = job.Status switch
        {
            JobStatuses.Queued => "等待中",
            JobStatuses.Running => JobTimes.FormatDuration(job.StartedAt, JobTimes.NowIso()),
            _ => Fallback(JobTimes.FormatDuration(job.StartedAt, job.FinishedAt)),
        };

        var exitCode = job.ExitCode is { } code ? $"退出码 {code}" : "无退出码";
        MetaLine = $"{KindLabel} · {job.ScriptPath} · {exitCode}";
        ArtifactLine = job.Artifacts.Count == 0
            ? "尚无产物"
            : $"{job.Artifacts.Count} 个产物 · {string.Join("、", job.Artifacts.Take(3).Select(a => a.Name))}";
        Message = job.Message;
        MessageVisibility = string.IsNullOrWhiteSpace(job.Message) ? Visibility.Collapsed : Visibility.Visible;
        LogTail = string.IsNullOrWhiteSpace(job.LogTail) ? "（任务还没有输出）" : job.LogTail;
        LogSummary = job.LogBytes == 0 ? "暂无日志" : $"日志 {JobTimes.FormatBytes(job.LogBytes)}";
        CanCancel = job.IsActive;

        static string Fallback(string text) => string.IsNullOrEmpty(text) ? "—" : text;
    }

    private void Set<T>(ref T field, T value, [CallerMemberName] string? propertyName = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value))
        {
            return;
        }

        field = value;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(propertyName));
    }
}

/// <summary>One discovered script inside the project folder, offered by the script picker.</summary>
public sealed class ComputeScriptItem
{
    public ComputeScriptItem(string relativePath)
    {
        RelativePath = relativePath;
        DisplayName = relativePath.Replace('/', '\\');
        KindLabel = JobKinds.Label(JobKinds.FromScriptPath(relativePath));
    }

    public string RelativePath { get; }

    public string DisplayName { get; }

    public string KindLabel { get; }
}

/// <summary>Chinese labels and brushes shared by the compute view.</summary>
internal static class ComputeLabels
{
    public static (Brush Foreground, Brush Background) StatusBrushes(string? status) => status switch
    {
        JobStatuses.Succeeded => (ResolveBrush("PineDeepBrush"), ResolveBrush("PineSoftBrush")),
        JobStatuses.Running => (ResolveBrush("PineBrush"), ResolveBrush("PineSoftBrush")),
        JobStatuses.Failed => (ResolveBrush("RedBrush"), ResolveBrush("RedSoftBrush")),
        JobStatuses.Interrupted => (ResolveBrush("GoldBrush"), ResolveBrush("GoldSoftBrush")),
        JobStatuses.Cancelled => (ResolveBrush("InkSoftBrush"), ResolveBrush("PaperDeepBrush")),
        _ => (ResolveBrush("MutedBrush"), ResolveBrush("PaperDeepBrush")),
    };

    public static Brush ResolveBrush(string resourceKey)
    {
        try
        {
            if (Application.Current?.Resources is { } resources
                && resources.TryGetValue(resourceKey, out var value)
                && value is Brush brush)
            {
                return brush;
            }
        }
        catch (Exception)
        {
            // Designer / test hosts have no resource dictionary; the fallback stays readable.
        }

        return new SolidColorBrush(Microsoft.UI.Colors.Gray);
    }
}
