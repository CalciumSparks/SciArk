using System.ComponentModel;
using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;

namespace SciArk.WinUI.Models;

/// <summary>A discovered LAN peer as one row of the 「附近设备」 list.</summary>
public sealed class LanPeerItem
{
    public LanPeerItem(LanPeerSnapshot snapshot, DateTimeOffset now, TimeSpan ttl)
    {
        Snapshot = snapshot;
        DeviceId = snapshot.DeviceId;
        Name = string.IsNullOrWhiteSpace(snapshot.Name) ? "未命名设备" : snapshot.Name;
        AccountText = string.IsNullOrWhiteSpace(snapshot.Account) ? "未设置账号" : snapshot.Account;
        AddressText = $"{snapshot.Address}:{snapshot.PairPort}";
        Port = snapshot.PairPort;
        ProjectCountText = $"本机共享 {snapshot.ProjectCount} 个项目";
        Online = snapshot.LastSeenUtc >= now - ttl;
        StatusText = Online ? "在线" : "离线";
        var (foreground, background) = Online
            ? LanLabels.StatusBrushes(true)
            : LanLabels.StatusBrushes(false);
        StatusForeground = foreground;
        StatusBackground = background;
        LastSeenText = LanLabels.RelativeTime(snapshot.LastSeenUtc, now);
        VersionText = string.IsNullOrWhiteSpace(snapshot.Version) ? "版本未知" : $"SciArk {snapshot.Version}";
    }

    public LanPeerSnapshot Snapshot { get; }

    public string DeviceId { get; }

    public string Name { get; }

    public string AccountText { get; }

    public string AddressText { get; }

    public int Port { get; }

    public string ProjectCountText { get; }

    public bool Online { get; }

    public string StatusText { get; }

    public Brush StatusForeground { get; }

    public Brush StatusBackground { get; }

    public string LastSeenText { get; }

    public string VersionText { get; }
}

/// <summary>One paired device (a <c>lan_grants</c> row) with its role badge and action availability.</summary>
public sealed class LanGrantItem
{
    public LanGrantItem(LanGrant grant, DateTimeOffset now, string? ownDeviceId = null)
    {
        Grant = grant;
        GrantId = grant.GrantId;
        ProjectTitle = string.IsNullOrWhiteSpace(grant.ProjectTitle) ? "未命名项目" : grant.ProjectTitle;
        DeviceName = string.IsNullOrWhiteSpace(grant.DeviceName) ? "未命名设备" : grant.DeviceName;
        AccountText = string.IsNullOrWhiteSpace(grant.AccountEmail) ? "未提供账号" : grant.AccountEmail;
        RoleLabel = LanRoles.Label(grant.Role);
        IsOwnerRole = string.Equals(grant.Role, LanRoles.Owner, StringComparison.Ordinal);
        StatusText = grant.IsRevoked ? "已撤销" : "有效";
        var (foreground, background) = grant.IsRevoked
            ? LanLabels.StatusBrushes(false)
            : LanLabels.StatusBrushes(true);
        StatusForeground = foreground;
        StatusBackground = background;
        CanRevoke = !grant.IsRevoked;
        CanTransfer = !grant.IsRevoked && !IsOwnerRole;
        CanOpenSummary = !grant.IsRevoked
                         && !IsOwnerRole
                         && (ownDeviceId is null || string.Equals(grant.DeviceId, ownDeviceId, StringComparison.Ordinal));
        CreatedText = LanLabels.TimeText(grant.CreatedAt);
        LastSeenText = string.IsNullOrWhiteSpace(grant.LastSeenAt) ? "尚未读取过摘要" : $"最近读取 {LanLabels.TimeText(grant.LastSeenAt)}";
        DeviceIdShort = LanLabels.ShortId(grant.DeviceId);
    }

    public LanGrant Grant { get; }

    public string GrantId { get; }

    public string ProjectTitle { get; }

    public string DeviceName { get; }

    public string AccountText { get; }

    public string RoleLabel { get; }

    public bool IsOwnerRole { get; }

    public string StatusText { get; }

    public Brush StatusForeground { get; }

    public Brush StatusBackground { get; }

    public bool CanRevoke { get; }

    public bool CanTransfer { get; }

    /// <summary>True only for the local participant grant — the row that can fetch a host summary.</summary>
    public bool CanOpenSummary { get; }

    public string CreatedText { get; }

    public string LastSeenText { get; }

    public string DeviceIdShort { get; }

    /// <summary>「参与成员 · 设备 a1b2c3d4」.</summary>
    public string MetaText =>
        $"{RoleLabel} · {DeviceName} · {DeviceIdShort} · 配对于 {CreatedText}";
}

/// <summary>An audit row (<c>lan.audit</c>) rendered in the collaboration log.</summary>
public sealed class LanAuditItem
{
    public LanAuditItem(LanAuditEvent item)
    {
        Event = item.Event;
        EventLabel = LanEvents.Label(item.Event);
        Detail = string.IsNullOrWhiteSpace(item.Detail) ? LanEvents.Label(item.Event) : item.Detail;
        AtText = LanLabels.TimeText(item.At);
        DeviceText = string.IsNullOrWhiteSpace(item.DeviceId) ? "本机" : LanLabels.ShortId(item.DeviceId);
    }

    public string Event { get; }

    public string EventLabel { get; }

    public string Detail { get; }

    public string AtText { get; }

    public string DeviceText { get; }

    /// <summary>「11-29 19:41 · 主机 · invite.created」.</summary>
    public string MetaText => $"{AtText} · {DeviceText} · {Event}";
}

/// <summary>The invite code this device is currently showing; the countdown ticks in the UI timer.</summary>
public sealed class LanInviteItem
{
    public LanInviteItem(LanInvite invite, LanInviteBoard.Entry entry, DateTimeOffset now)
    {
        InviteId = invite.InviteId;
        Code = LanCodes.Format(invite.Code);
        ProjectId = invite.ProjectId;
        ProjectTitle = entry.ProjectTitle;
        ExpiresAt = entry.ExpiresAt;
        ExpiresText = LanLabels.TimeText(entry.ExpiresAt.ToString("O"));
        CountdownText = LanInviteBoard.CountdownText(entry.ExpiresAt, now);
        Expired = entry.ExpiresAt <= now;
    }

    public string InviteId { get; }

    public string Code { get; }

    public string ProjectId { get; }

    public string ProjectTitle { get; }

    public DateTimeOffset ExpiresAt { get; }

    public string ExpiresText { get; }

    public string CountdownText { get; }

    public bool Expired { get; }
}

/// <summary>A read-only summary received from a host, flattened for the card.</summary>
public sealed class LanSummaryItem : INotifyPropertyChanged
{
    private string _countsLine = string.Empty;
    private string _draftsLine = string.Empty;

    public LanSummaryItem(LanSummaryResponse response, string sourceLabel)
    {
        ProjectTitle = string.IsNullOrWhiteSpace(response.Project.Title) ? "未命名项目" : response.Project.Title;
        SourceLabel = sourceLabel;
        UpdatedText = LanLabels.TimeText(response.Project.UpdatedAt);
        ProjectId = response.Project.Id;
        CountsLine =
            $"文献 {response.Counts.Papers} · 稿件 {response.Counts.Drafts} · 批注 {response.Counts.Annotations} · 任务 {response.Counts.Jobs}";
        var drafts = response.RecentDrafts ?? [];
        DraftsLine = drafts.Count == 0
            ? "暂无稿件"
            : "最近稿件：" + string.Join(" · ", drafts.Select(draft =>
                string.IsNullOrWhiteSpace(draft.Title) ? "未命名" : draft.Title.Trim()));
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    public string ProjectId { get; }

    public string ProjectTitle { get; }

    public string SourceLabel { get; }

    public string UpdatedText { get; }

    public string CountsLine
    {
        get => _countsLine;
        private set
        {
            _countsLine = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(CountsLine)));
        }
    }

    public string DraftsLine
    {
        get => _draftsLine;
        private set
        {
            _draftsLine = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(DraftsLine)));
        }
    }

    public void Update(LanSummaryResponse response)
    {
        CountsLine =
            $"文献 {response.Counts.Papers} · 稿件 {response.Counts.Drafts} · 批注 {response.Counts.Annotations} · 任务 {response.Counts.Jobs}";
        var drafts = response.RecentDrafts ?? [];
        DraftsLine = drafts.Count == 0
            ? "暂无稿件"
            : "最近稿件：" + string.Join(" · ", drafts.Select(draft =>
                string.IsNullOrWhiteSpace(draft.Title) ? "未命名" : draft.Title.Trim()));
    }
}

/// <summary>Chinese labels, time formatting and brushes shared by the LAN view.</summary>
internal static class LanLabels
{
    public static (Brush Foreground, Brush Background) StatusBrushes(bool healthy) => healthy
        ? (ResolveBrush("PineDeepBrush"), ResolveBrush("PineSoftBrush"))
        : (ResolveBrush("MutedBrush"), ResolveBrush("PaperDeepBrush"));

    public static (Brush Foreground, Brush Background) RoleBrushes(string? role) =>
        string.Equals(role, LanRoles.Owner, StringComparison.Ordinal)
            ? (ResolveBrush("GoldBrush"), ResolveBrush("GoldSoftBrush"))
            : (ResolveBrush("PineDeepBrush"), ResolveBrush("PineSoftBrush"));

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

    public static string TimeText(string? iso)
    {
        if (string.IsNullOrWhiteSpace(iso))
        {
            return "—";
        }

        return DateTimeOffset.TryParse(
            iso,
            CultureInfo.InvariantCulture,
            DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal,
            out var parsed)
            ? parsed.ToLocalTime().ToString("MM-dd HH:mm", CultureInfo.CurrentCulture)
            : iso;
    }

    public static string RelativeTime(DateTimeOffset at, DateTimeOffset now)
    {
        var delta = now - at;
        if (delta < TimeSpan.FromSeconds(5))
        {
            return "刚刚";
        }

        if (delta < TimeSpan.FromMinutes(1))
        {
            return $"{(int)delta.TotalSeconds} 秒前";
        }

        return delta < TimeSpan.FromHours(1)
            ? $"{(int)delta.TotalMinutes} 分钟前"
            : TimeText(at.ToString("O"));
    }

    public static string ShortId(string? id)
    {
        if (string.IsNullOrWhiteSpace(id))
        {
            return "—";
        }

        return id.Length <= 8 ? id : id[..8];
    }
}
