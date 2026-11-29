using System.Collections.ObjectModel;
using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 08 「协作台 Studio」: LAN identity, discovery, invite codes, pairing, paired devices, the
/// read-only host summary and the audit log. All protocol work lives in
/// <see cref="LanSession"/> / <see cref="LanDiscoveryService"/> / <see cref="LanHostService"/>.
/// </summary>
public sealed partial class LanView : UserControl
{
    private readonly ObservableCollection<LanPeerItem> _peers = [];
    private readonly ObservableCollection<LanGrantItem> _grants = [];
    private readonly ObservableCollection<LanAuditItem> _audit = [];
    private readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromSeconds(1) };

    private LanSession? _session;
    private ProjectSummary? _project;
    private LanInvite? _lastInvite;
    private LanInviteBoard.Entry? _lastInviteEntry;
    private LanPeerItem? _selectedPeer;
    private bool _busy;
    private bool _identityBound;
    private int _ticks;

    public LanView()
    {
        InitializeComponent();
        PeersList.ItemsSource = _peers;
        GrantsList.ItemsSource = _grants;
        AuditList.ItemsSource = _audit;
        _timer.Tick += OnTimerTick;
        Loaded += (_, _) => _timer.Start();
        Unloaded += (_, _) => _timer.Stop();
    }

    /// <summary>Opens the panel for a project; the LAN session itself is process-wide.</summary>
    public async Task OpenProjectAsync(ProjectSummary project, string? dataDir)
    {
        ArgumentNullException.ThrowIfNull(project);
        _project = project;
        InviteProjectText.Text = $"当前项目：{project.Title}";

        if (_session is null)
        {
            _session = new LanSession(App.Core, () => _project);
            _session.PeersChanged += (_, _) => DispatcherQueue.TryEnqueue(() => RefreshPeers());
            _session.StateChanged += (_, _) => DispatcherQueue.TryEnqueue(RefreshState);
            await Task.Run(_session.Start);
        }

        RefreshState();
        if (!_identityBound && _session.Device is not null)
        {
            BindIdentity();
            _identityBound = true;
        }

        await RefreshAllAsync();
    }

    /// <summary>Surfaces a load failure at the top of the panel (used by the workspace shell).</summary>
    public void ShowPanelError(string message) => ShowStatus(message, true);

    // -------------------------------------------------------------------------------------
    // State & loading
    // -------------------------------------------------------------------------------------

    private void RefreshState()
    {
        if (_session is null)
        {
            LanStatusText.Text = "局域网协作尚未初始化。";
            return;
        }

        LanStatusText.Text = _session.StatusText;
        StorageText.Text = $"配对密钥存储：{LanSecretStore.DescribeStorage()}";
        if (_session.Device is { } device)
        {
            DeviceIdText.Text = $"设备 ID {device.DeviceId}";
        }

        AccountStateText.Text = _session.Account is { } account
            ? $"账号：{account.DisplayName} <{account.Email}> · 更新于 {LanLabels.TimeText(account.UpdatedAt)}"
            : "尚未设置账号信息（发现信标只带设备名）。";
    }

    private void BindIdentity()
    {
        if (_session?.Device is { } device)
        {
            DeviceNameBox.Text = device.Name;
        }

        if (_session?.Account is { } account)
        {
            EmailBox.Text = account.Email;
            DisplayNameBox.Text = account.DisplayName;
        }
    }

    private async Task RefreshAllAsync()
    {
        RefreshPeers();
        await RefreshGrantsAsync();
        await RefreshAuditAsync();
    }

    private async Task RefreshGrantsAsync()
    {
        if (_session is null || !_session.IsReady)
        {
            return;
        }

        try
        {
            var items = await Task.Run(() => _session.ListGrants());
            var now = DateTimeOffset.UtcNow;
            var ownDeviceId = _session.Device?.DeviceId;
            _grants.Clear();
            foreach (var grant in items)
            {
                _grants.Add(new LanGrantItem(grant, now, ownDeviceId));
            }

            GrantsEmptyText.Visibility = _grants.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("读取配对记录失败", ex), true);
        }
    }

    private async Task RefreshAuditAsync()
    {
        if (_session is null || !_session.IsReady)
        {
            return;
        }

        try
        {
            var items = await Task.Run(() => _session.Audit(null, 50));
            _audit.Clear();
            foreach (var item in items)
            {
                _audit.Add(new LanAuditItem(item));
            }

            AuditEmptyText.Visibility = _audit.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("读取审计日志失败", ex), true);
        }
    }

    private void RefreshPeers()
    {
        if (_session is null)
        {
            return;
        }

        var now = DateTimeOffset.UtcNow;
        var snapshots = _session.SnapshotPeers();
        _peers.Clear();
        foreach (var snapshot in snapshots)
        {
            _peers.Add(new LanPeerItem(snapshot, now, TimeSpan.FromSeconds(15)));
        }

        PeersEmptyText.Visibility = _peers.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void OnTimerTick(object? sender, object e)
    {
        _ticks++;
        UpdateInviteCountdown();
        if (_ticks % 3 == 0)
        {
            RefreshPeers();
        }
    }

    private void UpdateInviteCountdown()
    {
        if (_lastInvite is null || _lastInviteEntry is null)
        {
            return;
        }

        var now = DateTimeOffset.UtcNow;
        var expired = _lastInviteEntry.ExpiresAt <= now;
        InviteCountdownText.Text = expired
            ? "已过期 · 请重新生成配对码"
            : $"剩余 {LanInviteBoard.CountdownText(_lastInviteEntry.ExpiresAt, now)}";
        InviteCodeText.Opacity = expired ? 0.45 : 1.0;
    }

    // -------------------------------------------------------------------------------------
    // Identity
    // -------------------------------------------------------------------------------------

    private async void OnSaveDeviceClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _session is null)
        {
            return;
        }

        _busy = true;
        try
        {
            var name = DeviceNameBox.Text.Trim();
            if (name.Length is < 1 or > 60)
            {
                ShowStatus("设备名称需要 1–60 个字符。", true);
                return;
            }

            var device = await Task.Run(() => _session.SaveIdentity(name));
            DeviceNameBox.Text = device.Name;
            RefreshState();
            ShowStatus($"已保存设备名称：{device.Name}", false);
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("保存设备名称失败", ex), true);
        }
        finally
        {
            _busy = false;
        }
    }

    private async void OnSaveAccountClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _session is null)
        {
            return;
        }

        _busy = true;
        try
        {
            var email = EmailBox.Text.Trim();
            if (!LanBeaconCodec.IsValidAccountEmail(email))
            {
                ShowStatus("邮箱格式不正确，例如 name@example.com（也可以留空后点「清除账号信息」）。", true);
                return;
            }

            var account = await Task.Run(() => _session.SaveAccount(email, DisplayNameBox.Text.Trim()));
            RefreshState();
            ShowStatus($"已保存账号：{account.Email}", false);
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("保存账号失败", ex), true);
        }
        finally
        {
            _busy = false;
        }
    }

    private async void OnClearAccountClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _session is null)
        {
            return;
        }

        _busy = true;
        try
        {
            await Task.Run(_session.ClearAccount);
            EmailBox.Text = string.Empty;
            DisplayNameBox.Text = string.Empty;
            RefreshState();
            ShowStatus("已清除本机账号信息。", false);
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("清除账号失败", ex), true);
        }
        finally
        {
            _busy = false;
        }
    }

    // -------------------------------------------------------------------------------------
    // Discovery / pairing
    // -------------------------------------------------------------------------------------

    private void OnRefreshPeersClick(object sender, RoutedEventArgs e)
    {
        RefreshPeers();
        ShowStatus(_peers.Count == 0 ? "重新扫描完成，暂未发现其他设备。" : $"发现 {_peers.Count} 台设备。", false);
    }

    /// <summary>
    /// Manual pairing path for networks where broadcast discovery is blocked or cross-subnet:
    /// the operator types the host address, port and the code shown on the host.
    /// </summary>
    private void OnManualJoinClick(object sender, RoutedEventArgs e)
    {
        _selectedPeer = null;
        JoinTargetText.Text = _session is { HostPort: > 0 }
            ? $"手动配对 · 本机配对入口端口 {_session.HostPort}"
            : "手动配对";
        PeerHostBox.Text = string.Empty;
        PeerPortBox.Text = _session is { HostPort: > 0 }
            ? _session.HostPort.ToString(CultureInfo.InvariantCulture)
            : string.Empty;
        PairCodeBox.Text = string.Empty;
        JoinPanel.Visibility = Visibility.Visible;
        PeerHostBox.Focus(FocusState.Programmatic);
    }

    private void OnJoinPeerClick(object sender, RoutedEventArgs e)    {
        if ((sender as FrameworkElement)?.DataContext is not LanPeerItem peer)
        {
            return;
        }

        _selectedPeer = peer;
        JoinTargetText.Text = $"与「{peer.Name}」配对 · {peer.AddressText}";
        PeerHostBox.Text = peer.Snapshot.Address;
        PeerPortBox.Text = peer.Port.ToString(CultureInfo.InvariantCulture);
        PairCodeBox.Text = string.Empty;
        JoinPanel.Visibility = Visibility.Visible;
        PairCodeBox.Focus(FocusState.Programmatic);
    }

    private void OnCancelJoinClick(object sender, RoutedEventArgs e)
    {
        JoinPanel.Visibility = Visibility.Collapsed;
        _selectedPeer = null;
    }

    private async void OnPairClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _session is null)
        {
            return;
        }

        // The host displays the code as "ABCD-EFGH"; operators type it back with the dash, so the
        // box value is normalized before it is validated and handed to the client.
        var code = LanCodes.Normalize(PairCodeBox.Text);
        if (!LanCodes.IsWellFormed(code))
        {
            ShowStatus("配对码应为 8 位字母或数字（不含 I、O、0、1）。", true);
            return;
        }

        var host = PeerHostBox.Text.Trim();
        if (!int.TryParse(PeerPortBox.Text.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out var port))
        {
            port = _selectedPeer?.Port ?? 0;
        }

        if (string.IsNullOrWhiteSpace(host) || port is <= 0 or > 65535)
        {
            ShowStatus("请填写主机地址与端口，或从「附近设备」里选择。", true);
            return;
        }

        _busy = true;
        try
        {
            var result = await _session.RedeemAsync(host, port, code);
            JoinPanel.Visibility = Visibility.Collapsed;
            _selectedPeer = null;
            ShowStatus($"已与「{result.Response.HostDevice?.Name ?? host}」配对，可查看「{result.Response.ProjectTitle}」的只读摘要。", false);
            await RefreshGrantsAsync();
            await RefreshAuditAsync();
        }
        catch (LanClientException ex)
        {
            ShowStatus(ex.Message, true);
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("配对失败", ex), true);
        }
        finally
        {
            _busy = false;
        }
    }

    // -------------------------------------------------------------------------------------
    // Invites
    // -------------------------------------------------------------------------------------

    private async void OnCreateInviteClick(object sender, RoutedEventArgs e)
    {
        if (_busy || _session is null)
        {
            return;
        }

        if (_project is null)
        {
            ShowStatus("请先打开一个项目，再生成配对码。", true);
            return;
        }

        var ttl = ReadTtl();
        _busy = true;
        try
        {
            var invite = await Task.Run(() => _session.CreateInvite(_project.Id, _project.Title, ttl));
            _lastInvite = invite;
            _lastInviteEntry = _session.ActiveInvites(DateTimeOffset.UtcNow)
                .Where(pair => pair.Code == LanCodes.Normalize(invite.Code))
                .Select(pair => pair.Entry)
                .FirstOrDefault();

            InviteCodeText.Text = LanCodes.Format(invite.Code);
            InviteMetaText.Text = $"项目：{_project.Title} · 有效期 {ttl} 分钟 · 邀请 {LanLabels.ShortId(invite.InviteId)}";
            InvitePanel.Visibility = Visibility.Visible;
            InviteHintText.Visibility = Visibility.Visible;
            InviteHintText.Text = "配对码只在本页显示这一次；关闭面板后需要重新生成。对方在「附近设备」里选择本机并输入该码即可建立只读授权。";
            UpdateInviteCountdown();
            await RefreshAuditAsync();
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("生成配对码失败", ex), true);
        }
        finally
        {
            _busy = false;
        }
    }

    private int ReadTtl()
    {
        if (TtlBox.SelectedItem is ComboBoxItem { Tag: string tag }
            && int.TryParse(tag, NumberStyles.Integer, CultureInfo.InvariantCulture, out var ttl))
        {
            return ttl;
        }

        return 10;
    }

    // -------------------------------------------------------------------------------------
    // Grants
    // -------------------------------------------------------------------------------------

    private async void OnRefreshGrantsClick(object sender, RoutedEventArgs e)
    {
        await RefreshGrantsAsync();
        ShowStatus("配对记录已刷新。", false);
    }

    private async void OnRefreshAuditClick(object sender, RoutedEventArgs e)
    {
        await RefreshAuditAsync();
        ShowStatus("审计日志已刷新。", false);
    }

    private async void OnViewSummaryClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is not LanGrantItem item || _session is null)
        {
            return;
        }

        try
        {
            var summary = await _session.FetchSummaryAsync(item.Grant);
            var model = new LanSummaryItem(summary, item.DeviceName);
            SummaryTitleText.Text = model.ProjectTitle;
            SummarySourceText.Text = $"来自 {model.SourceLabel} · 项目更新于 {model.UpdatedText} · 只读";
            SummaryCountsText.Text = model.CountsLine;
            SummaryDraftsText.Text = model.DraftsLine;
            SummaryPanel.Visibility = Visibility.Visible;
            ShowStatus("已读取只读摘要。", false);
            await RefreshAuditAsync();
        }
        catch (LanClientException ex)
        {
            ShowStatus(ex.Message, true);
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("读取摘要失败", ex), true);
        }
    }

    private void OnCloseSummaryClick(object sender, RoutedEventArgs e)
    {
        SummaryPanel.Visibility = Visibility.Collapsed;
    }

    private async void OnTransferClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is not LanGrantItem item || _session is null || _project is null)
        {
            return;
        }

        var confirmed = await ConfirmAsync(
            "转移所有权",
            $"把「{_project.Title}」的所有权转移给「{item.DeviceName}」？本机会降为参与者，仅保留只读摘要。");
        if (!confirmed)
        {
            return;
        }

        try
        {
            var result = await Task.Run(() => _session.TransferOwnership(_project.Id, item.GrantId));
            ShowStatus($"所有权已转移给 {item.DeviceName}（原所有者记录 {LanLabels.ShortId(result.PreviousOwnerGrantId)}）。", false);
            await RefreshGrantsAsync();
            await RefreshAuditAsync();
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("转移所有权失败", ex), true);
        }
    }

    private async void OnRevokeClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is not LanGrantItem item || _session is null)
        {
            return;
        }

        var confirmed = await ConfirmAsync(
            "撤销配对",
            $"撤销「{item.DeviceName}」对该项目的只读授权？本机保存的配对密钥会同时删除。");
        if (!confirmed)
        {
            return;
        }

        try
        {
            await Task.Run(() => _session.RevokeGrant(item.Grant.ProjectId, item.GrantId));
            ShowStatus($"已撤销「{item.DeviceName}」的授权。", false);
            await RefreshGrantsAsync();
            await RefreshAuditAsync();
        }
        catch (Exception ex) when (IsExpectedCoreFailure(ex))
        {
            ShowStatus(DescribeFailure("撤销授权失败", ex), true);
        }
    }

    private async Task<bool> ConfirmAsync(string title, string message)
    {
        var dialog = new ContentDialog
        {
            Title = title,
            Content = new TextBlock { Text = message, TextWrapping = TextWrapping.Wrap },
            PrimaryButtonText = "确定",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
            XamlRoot = XamlRoot
        };
        return await dialog.ShowAsync() == ContentDialogResult.Primary;
    }

    // -------------------------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------------------------

    private static bool IsExpectedCoreFailure(Exception ex) =>
        ex is NativeCoreException or LanClientException or InvalidOperationException or System.Text.Json.JsonException or System.IO.IOException;

    private static string DescribeFailure(string prefix, Exception ex) =>
        ex is NativeCoreException native && NativeCoreClient.IsOlderCore(native)
            ? $"{prefix}：当前内核尚未实现 lan.*（需要 0.14.0+）。"
            : $"{prefix}：{ex.Message}";

    private void ShowStatus(string message, bool isError)
    {
        LanFormStatusText.Text = message;
        LanFormStatusText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
        LanFormStatusText.Foreground = isError
            ? LanLabels.ResolveBrush("RedBrush")
            : LanLabels.ResolveBrush("MutedBrush");
    }
}
