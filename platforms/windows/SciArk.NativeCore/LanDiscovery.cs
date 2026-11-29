using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>One peer seen through UDP discovery, plus when it was last heard from.</summary>
public sealed class LanPeerSnapshot
{
    public string DeviceId { get; init; } = string.Empty;
    public string Name { get; init; } = string.Empty;
    public string? Account { get; init; }
    public string Address { get; init; } = string.Empty;
    public int PairPort { get; init; }
    public int ProjectCount { get; init; }
    public string Version { get; init; } = string.Empty;
    public DateTimeOffset LastSeenUtc { get; init; }

    public string Label => string.IsNullOrWhiteSpace(Name) ? DeviceId : Name;
}

/// <summary>
/// Tracks discovered peers without opening a socket so the TTL rules are testable: beacons from the
/// local device are ignored, and a peer with no beacon for 15 s stops being listed.
/// </summary>
public sealed class LanPeerTracker
{
    private readonly object _gate = new();
    private readonly Dictionary<string, LanPeerSnapshot> _peers = new(StringComparer.Ordinal);

    /// <summary>Records one beacon. Returns false for the local device or an invalid packet.</summary>
    public bool Observe(LanBeacon beacon, IPEndPoint endpoint, DateTimeOffset now, string ownDeviceId, TimeSpan ttl)
    {
        if (!string.Equals(beacon.Proto, LanBeaconCodec.Protocol, StringComparison.Ordinal))
        {
            return false;
        }

        if (string.Equals(beacon.DeviceId, ownDeviceId, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }

        if ((now - ttl) > DateTimeOffset.UtcNow)
        {
            // A clock in the past is not a reason to forget peers; normalise to "now".
            now = DateTimeOffset.UtcNow;
        }

        var snapshot = new LanPeerSnapshot
        {
            DeviceId = beacon.DeviceId,
            Name = beacon.Name.Trim(),
            Account = string.IsNullOrWhiteSpace(beacon.Account) ? null : beacon.Account.Trim(),
            Address = endpoint.ToString(),
            PairPort = beacon.PairPort,
            ProjectCount = beacon.ProjectCount,
            Version = beacon.Version,
            LastSeenUtc = now
        };

        lock (_gate)
        {
            _peers[beacon.DeviceId] = snapshot;
        }

        return true;
    }

    /// <summary>Removes peers whose last beacon is older than <paramref name="ttl"/>.</summary>
    public IReadOnlyList<LanPeerSnapshot> Expire(DateTimeOffset now, TimeSpan ttl)
    {
        List<LanPeerSnapshot> removed = [];
        lock (_gate)
        {
            foreach (var pair in _peers.ToArray())
            {
                if (now - pair.Value.LastSeenUtc > ttl)
                {
                    _peers.Remove(pair.Key);
                    removed.Add(pair.Value);
                }
            }
        }

        return removed;
    }

    /// <summary>Live peers, newest beacon first.</summary>
    public IReadOnlyList<LanPeerSnapshot> Snapshot(DateTimeOffset now, TimeSpan ttl)
    {
        lock (_gate)
        {
            return _peers.Values
                .Where(peer => now - peer.LastSeenUtc <= ttl)
                .OrderByDescending(peer => peer.LastSeenUtc)
                .ToArray();
        }
    }

    public int Count
    {
        get
        {
            lock (_gate)
            {
                return _peers.Count;
            }
        }
    }
}

/// <summary>Configuration for <see cref="LanDiscoveryService"/>.</summary>
public sealed class LanDiscoveryOptions
{
    public required string DeviceId { get; init; }
    public required Func<string> NameProvider { get; init; }
    public Func<string?>? AccountProvider { get; init; }
    public required Func<int> PairPortProvider { get; init; }
    public Func<int>? ProjectCountProvider { get; init; }
    public string Version { get; init; } = "0.1.0";
    public int Port { get; init; } = LanBeaconCodec.DiscoveryPort;
    public TimeSpan BroadcastInterval { get; init; } = TimeSpan.FromSeconds(3);
    public TimeSpan PeerTtl { get; init; } = TimeSpan.FromSeconds(15);
}

/// <summary>
/// M4.3 discovery: broadcasts a <see cref="LanBeacon"/> to the limited broadcast address and every
/// IPv4 subnet broadcast every 3 s on UDP 47899, and listens for peers. Peers unseen for 15 s are
/// dropped; the local device id is always ignored. Nothing is written to disk.
/// </summary>
public sealed class LanDiscoveryService : IDisposable
{
    private readonly LanDiscoveryOptions _options;
    private readonly LanPeerTracker _tracker = new();
    private readonly object _gate = new();
    private CancellationTokenSource? _cts;
    private UdpClient? _listener;
    private Task? _receiveTask;
    private Task? _broadcastTask;
    private Task? _expiryTask;
    private int _running;

    public LanDiscoveryService(LanDiscoveryOptions options)
    {
        _options = options;
    }

    public bool IsRunning => Volatile.Read(ref _running) == 1;

    /// <summary>Last socket/serialization error; cleared on a clean start.</summary>
    public string? LastError { get; private set; }

    public int Port => _options.Port;

    /// <summary>Raised on the receive/expiry background threads; UI callers must marshal.</summary>
    public event EventHandler? PeersChanged;

    public LanPeerTracker Tracker => _tracker;

    public IReadOnlyList<LanPeerSnapshot> SnapshotPeers() =>
        _tracker.Snapshot(DateTimeOffset.UtcNow, _options.PeerTtl);

    public bool Start()
    {
        if (IsRunning)
        {
            return true;
        }

        try
        {
            var listener = new UdpClient(AddressFamily.InterNetwork);
            listener.Client.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.ReuseAddress, true);
            listener.Client.Bind(new IPEndPoint(IPAddress.Any, _options.Port));
            listener.EnableBroadcast = true;

            var cts = new CancellationTokenSource();
            lock (_gate)
            {
                _listener = listener;
                _cts = cts;
                LastError = null;
                Volatile.Write(ref _running, 1);
                _receiveTask = Task.Run(() => ReceiveLoopAsync(listener, cts.Token));
                _broadcastTask = Task.Run(() => BroadcastLoopAsync(cts.Token));
                _expiryTask = Task.Run(() => ExpiryLoopAsync(cts.Token));
            }

            return true;
        }
        catch (Exception ex) when (ex is SocketException or ObjectDisposedException or PlatformNotSupportedException)
        {
            LastError = $"无法监听 UDP {_options.Port}：{ex.Message}";
            return false;
        }
    }

    public void Stop()
    {
        Task[] pending;
        lock (_gate)
        {
            if (Volatile.Read(ref _running) == 0)
            {
                return;
            }

            Volatile.Write(ref _running, 0);
            try
            {
                _cts?.Cancel();
            }
            catch (ObjectDisposedException)
            {
                // Already shut down.
            }

            _listener?.Dispose();
            _listener = null;
            _cts?.Dispose();
            _cts = null;
            pending = new[] { _receiveTask, _broadcastTask, _expiryTask }
                .Where(task => task is not null)
                .Cast<Task>()
                .ToArray();
            _receiveTask = _broadcastTask = _expiryTask = null;
        }

        try
        {
            Task.WaitAll(pending, TimeSpan.FromSeconds(2));
        }
        catch (AggregateException)
        {
            // Shutdown is best effort; sockets are already closed.
        }
    }

    public void Dispose() => Stop();

    private async Task ReceiveLoopAsync(UdpClient listener, CancellationToken token)
    {
        while (!token.IsCancellationRequested)
        {
            UdpReceiveResult result;
            try
            {
                result = await listener.ReceiveAsync(token).ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                return;
            }
            catch (ObjectDisposedException)
            {
                return;
            }
            catch (SocketException ex)
            {
                if (token.IsCancellationRequested)
                {
                    return;
                }

                LastError = $"接收发现信标失败：{ex.Message}";
                await Task.Delay(250, token).ConfigureAwait(false);
                continue;
            }

            var text = Encoding.UTF8.GetString(result.Buffer);
            if (!LanBeaconCodec.TryParse(text, out var beacon, out _) || beacon is null)
            {
                continue;
            }

            if (_tracker.Observe(beacon, result.RemoteEndPoint, DateTimeOffset.UtcNow, _options.DeviceId, _options.PeerTtl))
            {
                PeersChanged?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    private async Task BroadcastLoopAsync(CancellationToken token)
    {
        try
        {
            using var timer = new PeriodicTimer(_options.BroadcastInterval);
            while (await timer.WaitForNextTickAsync(token).ConfigureAwait(false))
            {
                SendBeacon();
            }
        }
        catch (OperationCanceledException)
        {
        }
    }

    private async Task ExpiryLoopAsync(CancellationToken token)
    {
        try
        {
            using var timer = new PeriodicTimer(TimeSpan.FromSeconds(1));
            while (await timer.WaitForNextTickAsync(token).ConfigureAwait(false))
            {
                var removed = _tracker.Expire(DateTimeOffset.UtcNow, _options.PeerTtl);
                if (removed.Count > 0)
                {
                    PeersChanged?.Invoke(this, EventArgs.Empty);
                }
            }
        }
        catch (OperationCanceledException)
        {
        }
    }

    /// <summary>Builds and sends one beacon; failures are recorded in <see cref="LastError"/>.</summary>
    public bool SendBeacon()
    {
        var beacon = new LanBeacon
        {
            DeviceId = _options.DeviceId,
            Name = _options.NameProvider(),
            Account = NormalizeAccount(_options.AccountProvider?.Invoke()),
            Version = _options.Version,
            PairPort = _options.PairPortProvider(),
            ProjectCount = Math.Max(0, _options.ProjectCountProvider?.Invoke() ?? 0)
        };

        if (!LanBeaconCodec.TrySerialize(beacon, out var json, out var error) || json is null)
        {
            LastError = error;
            return false;
        }

        var payload = Encoding.UTF8.GetBytes(json);
        var sent = false;
        try
        {
            using var sender = new UdpClient(AddressFamily.InterNetwork) { EnableBroadcast = true };
            sender.Client.Bind(new IPEndPoint(IPAddress.Any, 0));
            foreach (var address in BroadcastAddresses())
            {
                try
                {
                    sender.Send(payload, payload.Length, new IPEndPoint(address, _options.Port));
                    sent = true;
                }
                catch (SocketException ex)
                {
                    LastError = $"发送到 {address} 失败：{ex.Message}";
                }
            }
        }
        catch (SocketException ex)
        {
            LastError = $"无法发送发现信标：{ex.Message}";
            return false;
        }

        return sent;
    }

    private static string? NormalizeAccount(string? account)
    {
        var trimmed = (account ?? string.Empty).Trim();
        return trimmed.Length == 0 || !trimmed.Contains('@') ? null : trimmed;
    }

    /// <summary>Limited broadcast plus the calculated broadcast address of every IPv4 interface.</summary>
    public static IReadOnlyList<IPAddress> BroadcastAddresses()
    {
        var addresses = new List<IPAddress> { IPAddress.Broadcast };

        void Add(IPAddress address)
        {
            if (!addresses.Contains(address))
            {
                addresses.Add(address);
            }
        }

        try
        {
            foreach (var nic in NetworkInterface.GetAllNetworkInterfaces())
            {
                if (nic.OperationalStatus != OperationalStatus.Up
                    || nic.NetworkInterfaceType == NetworkInterfaceType.Loopback)
                {
                    continue;
                }

                foreach (var unicast in nic.GetIPProperties().UnicastAddresses)
                {
                    if (unicast.Address.AddressFamily != AddressFamily.InterNetwork
                        || unicast.IPv4Mask is null)
                    {
                        continue;
                    }

                    var addressBytes = unicast.Address.GetAddressBytes();
                    var maskBytes = unicast.IPv4Mask.GetAddressBytes();
                    if (addressBytes.Length != 4 || maskBytes.Length != 4)
                    {
                        continue;
                    }

                    var broadcast = new byte[4];
                    for (var i = 0; i < 4; i++)
                    {
                        broadcast[i] = (byte)(addressBytes[i] | (maskBytes[i] ^ 0xFF));
                    }

                    Add(new IPAddress(broadcast));
                }
            }
        }
        catch (NetworkInformationException)
        {
            // Interface enumeration is best effort; the limited broadcast still goes out.
        }

        return addresses;
    }
}
