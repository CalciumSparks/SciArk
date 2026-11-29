using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// One running LAN collaboration session: identity, invite board, host endpoint, discovery and the
/// guest client, wired to the core. The WinUI view and the probe both drive this class, so the
/// pairing and signed-read paths are exercised by the same code that ships in the app.
///
/// Call <see cref="Start"/> once; the host endpoint binds first (its port is what the beacon
/// advertises), then discovery. A missing <c>lan.*</c> implementation in the core leaves
/// <see cref="IsReady"/> false with a readable <see cref="StatusText"/> instead of throwing.
/// </summary>
public sealed class LanSession : IDisposable
{
    private readonly NativeCoreClient _core;
    private readonly LanInviteBoard _board = new();
    private readonly ConcurrentDictionary<string, (string Host, int Port)> _endpoints = new(StringComparer.Ordinal);
    private readonly Func<ProjectSummary?> _activeProject;
    private readonly string _appVersion;
    private LanHostService? _host;
    private LanDiscoveryService? _discovery;
    private LanGuestClient? _guest;
    private bool _started;
    private bool _ready;

    public LanSession(NativeCoreClient core, Func<ProjectSummary?> activeProject, string appVersion = "0.1.0")
    {
        _core = core ?? throw new ArgumentNullException(nameof(core));
        _activeProject = activeProject ?? throw new ArgumentNullException(nameof(activeProject));
        _appVersion = appVersion;
        Backend = new LanHostBackend(core, _board, activeProject);
    }

    public LanHostBackend Backend { get; }

    public LanInviteBoard Board => _board;

    public LanDevice? Device { get; private set; }

    public LanAccount? Account { get; private set; }

    public bool IsReady => _ready;

    public int HostPort => _host?.Port ?? 0;

    public bool HostRunning => _host?.IsRunning == true;

    public bool DiscoveryRunning => _discovery?.IsRunning == true;

    /// <summary>Single-line state for the panel header ("配对入口 47900 · 发现服务运行中").</summary>
    public string StatusText
    {
        get
        {
            if (!_ready)
            {
                return string.IsNullOrWhiteSpace(LastError) ? "正在读取本机标识…" : LastError!;
            }

            var host = HostRunning ? $"配对入口 {HostPort}" : "配对入口未启动";
            var discovery = DiscoveryRunning ? "发现服务运行中" : "发现服务未启动";
            return $"{host} · {discovery}";
        }
    }

    public string? LastError { get; private set; }

    public event EventHandler? PeersChanged;

    public event EventHandler? StateChanged;

    // ---------------------------------------------------------------------------------------------
    // Lifecycle
    // ---------------------------------------------------------------------------------------------

    public void Start()
    {
        if (_started)
        {
            return;
        }

        _started = true;
        try
        {
            var identity = _core.LanIdentity();
            Device = identity.Device;
            Account = identity.Account;
            _ready = true;
        }
        catch (NativeCoreException ex)
        {
            LastError = NativeCoreClient.IsOlderCore(ex)
                ? "当前内核尚未实现 lan.*（需要 0.14.0+），局域网协作暂不可用。"
                : $"读取本机标识失败：{ex.Message}";
            StateChanged?.Invoke(this, EventArgs.Empty);
            return;
        }

        try
        {
            _host = new LanHostService(Backend.BuildOptions());
            if (!_host.Start())
            {
                LastError = _host.LastError ?? "配对入口未能启动。";
                _host = null;
            }
        }
        catch (Exception ex) when (ex is SocketException or IOException or InvalidOperationException)
        {
            LastError = $"配对入口未能启动：{ex.Message}";
            _host = null;
        }

        try
        {
            var options = new LanDiscoveryOptions
            {
                DeviceId = Device.DeviceId,
                NameProvider = () => Device?.Name ?? string.Empty,
                AccountProvider = () => Account?.Email,
                PairPortProvider = () => _host?.Port ?? 0,
                ProjectCountProvider = CountProjects,
                Version = _appVersion
            };
            _discovery = new LanDiscoveryService(options);
            _discovery.PeersChanged += (_, _) => PeersChanged?.Invoke(this, EventArgs.Empty);
            if (!_discovery.Start())
            {
                LastError = _discovery.LastError ?? "发现服务未能启动。";
            }
        }
        catch (Exception ex) when (ex is SocketException or IOException or InvalidOperationException)
        {
            LastError = $"发现服务未能启动：{ex.Message}";
            _discovery = null;
        }

        _guest = new LanGuestClient();
        StateChanged?.Invoke(this, EventArgs.Empty);
    }

    public void Dispose()
    {
        _discovery?.Dispose();
        _discovery = null;
        _host?.Dispose();
        _host = null;
        _guest?.Dispose();
        _guest = null;
        _started = false;
        _ready = false;
    }

    // ---------------------------------------------------------------------------------------------
    // Identity
    // ---------------------------------------------------------------------------------------------

    public LanIdentityResult ReloadIdentity()
    {
        var identity = _core.LanIdentity();
        Device = identity.Device;
        Account = identity.Account;
        StateChanged?.Invoke(this, EventArgs.Empty);
        return identity;
    }

    public LanDevice SaveIdentity(string name)
    {
        var device = _core.LanSaveIdentity(name).Device;
        Device = device;
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
        return device;
    }

    public LanAccount SaveAccount(string email, string? displayName)
    {
        var account = _core.LanSaveAccount(email, displayName ?? string.Empty).Account
                      ?? throw new NativeCoreInvocationException(0, "lan.saveAccount 未返回账号信息。", null, null);
        Account = account;
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
        return account;
    }

    public void ClearAccount()
    {
        _core.LanClearAccount();
        Account = null;
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
    }

    // ---------------------------------------------------------------------------------------------
    // Discovery / invites
    // ---------------------------------------------------------------------------------------------

    public IReadOnlyList<LanPeerSnapshot> SnapshotPeers() => _discovery?.SnapshotPeers() ?? [];

    public IReadOnlyList<(string Code, LanInviteBoard.Entry Entry)> ActiveInvites(DateTimeOffset now) =>
        _board.Snapshot();

    public LanInvite CreateInvite(string projectId, string projectTitle, int ttlMinutes)
    {
        var invite = _core.LanCreateInvite(projectId, ttlMinutes).Invite;
        if (string.IsNullOrWhiteSpace(invite.InviteId) || string.IsNullOrWhiteSpace(invite.Code))
        {
            throw new NativeCoreInvocationException(0, "lan.createInvite 未返回配对码。", null, null);
        }

        _board.Track(invite, projectTitle);
        Beacon();
        return invite;
    }

    /// <summary>Projects this device advertises and counts in the beacon (best effort).</summary>
    private int CountProjects()
    {
        try
        {
            return _core.ListProjects().Count;
        }
        catch (NativeCoreException)
        {
            return 0;
        }
        catch (JsonException)
        {
            return 0;
        }
    }

    private void Beacon()
    {
        try
        {
            _discovery?.SendBeacon();
        }
        catch (SocketException)
        {
            // Discovery is optional; the host endpoint still works without it.
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Join / grants
    // ---------------------------------------------------------------------------------------------

    public sealed record JoinResult(LanPairResponse Response, LanGrant ImportedGrant);

    /// <summary>
    /// Guest side: validates the code with the host, imports the grant locally, and stores the
    /// DPAPI-protected secret. The secret never reaches the core.
    /// </summary>
    public async Task<JoinResult> RedeemAsync(string host, int port, string code, CancellationToken token = default)
    {
        if (!_ready)
        {
            throw new InvalidOperationException(LastError ?? "局域网协作尚未就绪。");
        }

        _guest ??= new LanGuestClient();
        var pairDevice = new LanPairDevice { DeviceId = Device!.DeviceId, Name = Device.Name };
        var peerAccount = Account is null ? null : new LanPeerAccount { Email = Account.Email, DisplayName = Account.DisplayName };
        var response = await _guest.PairAsync(host, port, code, pairDevice, peerAccount, token).ConfigureAwait(false);
        if (string.IsNullOrWhiteSpace(response.GrantId) || string.IsNullOrWhiteSpace(response.Secret))
        {
            throw new LanClientException("主机返回的配对结果缺少授权信息。", null, null, null);
        }

        var payload = new LanGrantPayload
        {
            GrantId = response.GrantId,
            ProjectId = response.ProjectId,
            Role = response.Role,
            HostDeviceId = response.HostDevice?.DeviceId ?? string.Empty,
            HostName = response.HostDevice?.Name ?? string.Empty,
            PeerEmail = Account?.Email
        };

        var imported = _core.LanImportGrant(response.ProjectId, response.ProjectTitle, payload).Grant;
        if (!LanSecretStore.TrySave(response.GrantId, response.Secret, out var saveError))
        {
            throw new LanClientException($"配对成功，但本机密钥保存失败：{saveError}", null, null, null);
        }

        _endpoints[response.GrantId] = (host, port);
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
        return new JoinResult(response, imported);
    }

    /// <summary>
    /// Guest side: fetches the read-only summary with an HMAC-signed GET. The host address comes
    /// from the join that created the grant, or from a currently discovered peer with the same name
    /// (after an app restart the grant row is the only persisted reference).
    /// </summary>
    public async Task<LanSummaryResponse> FetchSummaryAsync(LanGrant grant, CancellationToken token = default)
    {
        if (grant is null)
        {
            throw new ArgumentNullException(nameof(grant));
        }

        if (!TryResolveEndpoint(grant, out var host, out var port))
        {
            throw new LanClientException("没有找到该设备的局域网地址，请确认对方在线后重试。", null, null, null);
        }

        if (!LanSecretStore.TryLoad(grant.GrantId, out var secret, out var loadError) || string.IsNullOrWhiteSpace(secret))
        {
            throw new LanClientException(
                string.IsNullOrWhiteSpace(loadError) ? "本机没有保存这条授权的密钥。" : $"读取本机密钥失败：{loadError}",
                null,
                null,
                null);
        }

        _guest ??= new LanGuestClient();
        return await _guest.FetchSummaryAsync(host, port, grant.GrantId, secret, grant.ProjectId, token)
            .ConfigureAwait(false);
    }

    public bool TryResolveEndpoint(LanGrant grant, out string host, out int port)
    {
        host = string.Empty;
        port = 0;
        if (_endpoints.TryGetValue(grant.GrantId, out var known))
        {
            host = known.Host;
            port = known.Port;
            return true;
        }

        var peer = SnapshotPeers().FirstOrDefault(candidate =>
            !string.IsNullOrWhiteSpace(grant.DeviceName)
            && string.Equals(candidate.Name, grant.DeviceName, StringComparison.Ordinal));
        if (peer is null || peer.PairPort <= 0 || string.IsNullOrWhiteSpace(peer.Address))
        {
            return false;
        }

        host = peer.Address;
        port = peer.PairPort;
        return true;
    }

    public IReadOnlyList<LanGrant> ListGrants(string? projectId = null)
    {
        var grants = _core.LanGrants(projectId);
        Backend.RefreshGrantCache();
        return grants;
    }

    public LanGrant RevokeGrant(string projectId, string grantId)
    {
        var grant = _core.LanRevokeGrant(projectId, grantId).Grant;
        LanSecretStore.TryDelete(grantId, out _);
        _endpoints.TryRemove(grantId, out _);
        Backend.RefreshGrantCache();
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
        return grant;
    }

    public LanTransferResult TransferOwnership(string projectId, string toGrantId)
    {
        if (Device is null)
        {
            throw new InvalidOperationException(LastError ?? "本机标识尚未就绪。");
        }

        var result = _core.LanTransferOwnership(projectId, toGrantId, Device.DeviceId);
        Backend.RefreshGrantCache();
        Beacon();
        StateChanged?.Invoke(this, EventArgs.Empty);
        return result;
    }

    public IReadOnlyList<LanAuditEvent> Audit(string? projectId = null, int? limit = null) =>
        _core.LanAudit(projectId, limit);
}
