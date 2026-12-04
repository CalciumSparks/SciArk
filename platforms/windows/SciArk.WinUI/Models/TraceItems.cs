using System.Globalization;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>One connector row in the read-only registry list.</summary>
public sealed class ConnectorItem
{
    public ConnectorItem(ConnectorSpecRecord spec)
    {
        Id = spec.Id;
        Name = string.IsNullOrWhiteSpace(spec.Name) ? spec.Id : spec.Name;
        ModeText = ModeLabel(spec.Mode);
        LineText = spec.Lines.Count == 0 ? "通用" : string.Join(" · ", spec.Lines.Select(line => line.ToUpperInvariant()));
        FlagsText = (spec.RequiresConfirmation, spec.RequiresAccount) switch
        {
            (true, true) => "需确认 · 需账号",
            (true, false) => "需确认",
            (false, true) => "需账号",
            _ => "无需确认",
        };
        Boundary = spec.Boundary;
    }

    public string Id { get; }

    public string Name { get; }

    public string ModeText { get; }

    public string LineText { get; }

    public string FlagsText { get; }

    public string Boundary { get; }

    public string SummaryText => $"{LineText} · {ModeText} · {FlagsText}";

    private static string ModeLabel(string mode) => mode switch
    {
        "read_only" => "只读",
        "external_open" => "外部打开",
        "external_manual" => "手动外部",
        "user_confirmed" => "用户确认",
        "user_confirmed_upload" => "确认后上传",
        "local" => "本地工具",
        _ => mode,
    };
}

/// <summary>One audit timeline row.</summary>
public sealed class TimelineRowItem
{
    public TimelineRowItem(TimelineEntryRecord entry)
    {
        Title = string.IsNullOrWhiteSpace(entry.Title) ? entry.RefId : entry.Title;
        TypeText = entry.EntryType == "run" ? "运行" : "连接器";
        AtText = FormatTime(entry.At);
        StatusText = entry.Status switch
        {
            "ok" => "成功",
            "failed" => "失败",
            "skipped" => "跳过",
            "running" => "进行中",
            "succeeded" => "已完成",
            "cancelled" => "已取消",
            _ => entry.Status,
        };
        MetaText = $"{TypeText} · {AtText} · {entry.RefId[..Math.Min(8, entry.RefId.Length)]}";
    }

    public string Title { get; }

    public string TypeText { get; }

    public string AtText { get; }

    public string StatusText { get; }

    public string MetaText { get; }

    public string StatusLineText => $"{MetaText} · {StatusText}";

    private static string FormatTime(string value)
    {
        if (DateTimeOffset.TryParse(value, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out var parsed))
        {
            return parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.InvariantCulture);
        }

        return value;
    }
}
