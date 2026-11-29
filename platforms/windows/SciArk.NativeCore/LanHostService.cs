using System.Globalization;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>Raised by a host backend to return a specific HTTP status and contract error text.</summary>
public sealed class LanHostException : Exception
{
    public LanHostException(HttpStatusCode status, string message, string? detail = null)
        : base(message)
    {
        Status = status;
        Detail = detail;
    }

    public HttpStatusCode Status { get; }

    public string? Detail { get; }
}

/// <summary>
/// Backend hooks for <see cref="LanHostService"/>. The WinUI layer wires these to the core
/// (<c>lan.redeemInvite</c>, <c>lan.grants</c>, <c>papers.list</c>, <c>drafts.list</c>,
/// <c>papers.annotations</c>, <c>jobs.list</c>) and to <see cref="LanSecretStore"/>; probes use fakes.
/// </summary>
public sealed class LanHostOptions
{
    /// <summary>Validates the code through <c>lan.redeemInvite</c> and returns the pair response.</summary>
    public required Func<LanPairRequest, LanPairResponse> PairHandler { get; init; }

    /// <summary>Returns the base64 grant secret, or null for an unknown grant.</summary>
    public required Func<string, string?> SecretLookup { get; init; }

    /// <summary>Returns the project id bound to a grant, or null when the grant does not exist.</summary>
    public required Func<string, string?> GrantProjectLookup { get; init; }

    /// <summary>True when the grant carries a revocation stamp.</summary>
    public required Func<string, bool> IsGrantRevoked { get; init; }

    /// <summary>Builds the read-only summary, or null when the project is unknown.</summary>
    public required Func<string, LanSummaryResponse?> SummaryBuilder { get; init; }

    /// <summary>Preferred listen port; when busy the service tries the next ten ports.</summary>
    public int Port { get; init; } = 47900;

    public int ClockSkewSeconds { get; init; } = LanSigning.ClockSkewSeconds;

    public int MaxBodyBytes { get; init; } = 4096;

    public int MaxHeaderBytes { get; init; } = 8192;

    public int MaxConnections { get; init; } = 16;

    public TimeSpan RequestTimeout { get; init; } = TimeSpan.FromSeconds(5);
}

/// <summary>
/// The M4.3 pairing/read endpoint. It speaks a deliberately small HTTP/1.1 subset (one request per
/// connection, <c>Connection: close</c>, Content-Length or chunked request bodies) over
/// <see cref="TcpListener"/> instead
/// of <c>HttpListener</c>: a wildcard <c>HttpListener</c> prefix needs an administrator URL ACL, and
/// a loopback-only prefix would not be reachable from the peers this endpoint exists for.
///
/// Routes: <c>POST /sciark-lan/v1/pair</c> and <c>GET /sciark-lan/v1/summary?projectId=</c>.
/// Everything is read-only apart from the invite redemption delegated to the core.
/// </summary>
public sealed class LanHostService : IDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        DefaultIgnoreCondition = System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull
    };

    private readonly LanHostOptions _options;
    private readonly object _gate = new();
    private TcpListener? _listener;
    private CancellationTokenSource? _cts;
    private Task? _acceptTask;
    private int _boundPort;
    private int _activeConnections;
    private int _running;

    public LanHostService(LanHostOptions options)
    {
        _options = options;
    }

    /// <summary>Actual listen port (the requested port, or the next free one after a conflict).</summary>
    public int Port => Volatile.Read(ref _boundPort);

    public bool IsRunning => Volatile.Read(ref _running) == 1;

    public string? LastError { get; private set; }

    /// <summary>Base URI using the machine's first non-loopback IPv4 address.</summary>
    public Uri? BaseUri
    {
        get
        {
            var port = Port;
            if (port == 0)
            {
                return null;
            }

            var address = FirstUnicastIPv4() ?? IPAddress.Loopback;
            return new Uri($"http://{address}:{port}/");
        }
    }

    public bool Start()
    {
        if (IsRunning)
        {
            return true;
        }

        TcpListener? listener = null;
        var port = 0;
        SocketException? lastSocketError = null;
        for (var offset = 0; offset <= 10; offset++)
        {
            try
            {
                var candidate = new TcpListener(IPAddress.Any, _options.Port + offset);
                candidate.Start(backlog: 16);
                listener = candidate;
                port = _options.Port + offset;
                break;
            }
            catch (SocketException ex)
            {
                lastSocketError = ex;
            }
        }

        if (listener is null)
        {
            LastError = $"无法监听配对端口 {_options.Port}：{lastSocketError?.Message}";
            return false;
        }

        var cts = new CancellationTokenSource();
        lock (_gate)
        {
            _listener = listener;
            _cts = cts;
            Volatile.Write(ref _boundPort, port);
            LastError = null;
            Volatile.Write(ref _running, 1);
            _acceptTask = Task.Run(() => AcceptLoopAsync(listener, cts.Token));
        }

        return true;
    }

    public void Stop()
    {
        Task? pending;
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
            }

            try
            {
                _listener?.Stop();
            }
            catch (SocketException)
            {
            }

            _listener = null;
            _cts?.Dispose();
            _cts = null;
            pending = _acceptTask;
            _acceptTask = null;
        }

        try
        {
            pending?.Wait(TimeSpan.FromSeconds(2));
        }
        catch (AggregateException)
        {
            // Shutdown is best effort; the listener is already closed.
        }
    }

    public void Dispose() => Stop();

    private async Task AcceptLoopAsync(TcpListener listener, CancellationToken token)
    {
        while (!token.IsCancellationRequested)
        {
            TcpClient client;
            try
            {
                client = await listener.AcceptTcpClientAsync(token).ConfigureAwait(false);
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

                LastError = $"接受配对连接失败：{ex.Message}";
                continue;
            }

            if (Interlocked.Increment(ref _activeConnections) > _options.MaxConnections)
            {
                Interlocked.Decrement(ref _activeConnections);
                client.Dispose();
                continue;
            }

            _ = Task.Run(async () =>
            {
                try
                {
                    await HandleClientAsync(client, token).ConfigureAwait(false);
                }
                catch (Exception)
                {
                    // A malformed peer must never take the host down.
                }
                finally
                {
                    Interlocked.Decrement(ref _activeConnections);
                }
            }, CancellationToken.None);
        }
    }

    private async Task HandleClientAsync(TcpClient client, CancellationToken token)
    {
        using (client)
        {
            client.NoDelay = true;
            using var stream = client.GetStream();
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
            timeout.CancelAfter(_options.RequestTimeout);

            var request = await ReadRequestAsync(stream, timeout.Token).ConfigureAwait(false);
            if (request is null)
            {
                await WriteErrorAsync(stream, HttpStatusCode.BadRequest, "malformed request", timeout.Token).ConfigureAwait(false);
                return;
            }

            try
            {
                await RouteAsync(stream, request, timeout.Token).ConfigureAwait(false);
            }
            catch (LanHostException ex)
            {
                await WriteErrorAsync(stream, ex.Status, ex.Message, timeout.Token).ConfigureAwait(false);
            }
            catch (Exception ex) when (ex is not OperationCanceledException)
            {
                LastError = "处理配对请求失败：" + ex.GetType().Name;
                await WriteErrorAsync(stream, HttpStatusCode.InternalServerError, "internal error", timeout.Token).ConfigureAwait(false);
            }
        }
    }

    private async Task RouteAsync(NetworkStream stream, HttpRequest request, CancellationToken token)
    {
        if (!string.Equals(request.Path, "/sciark-lan/v1/pair", StringComparison.Ordinal)
            && !string.Equals(request.Path, "/sciark-lan/v1/summary", StringComparison.Ordinal))
        {
            throw new LanHostException(HttpStatusCode.NotFound, "not found");
        }

        if (request.Path.EndsWith("/pair", StringComparison.Ordinal))
        {
            if (!string.Equals(request.Method, "POST", StringComparison.Ordinal))
            {
                throw new LanHostException(HttpStatusCode.MethodNotAllowed, "method not allowed");
            }

            await HandlePairAsync(stream, request, token).ConfigureAwait(false);
            return;
        }

        if (!string.Equals(request.Method, "GET", StringComparison.Ordinal))
        {
            throw new LanHostException(HttpStatusCode.MethodNotAllowed, "method not allowed");
        }

        await HandleSummaryAsync(stream, request, token).ConfigureAwait(false);
    }

    private async Task HandlePairAsync(NetworkStream stream, HttpRequest request, CancellationToken token)
    {
        if (request.Body.Length == 0 || request.Body.Length > _options.MaxBodyBytes)
        {
            throw new LanHostException(HttpStatusCode.BadRequest, "invalid pairing request");
        }

        LanPairRequest? pair;
        try
        {
            pair = JsonSerializer.Deserialize<LanPairRequest>(request.Body, JsonOptions);
        }
        catch (JsonException)
        {
            throw new LanHostException(HttpStatusCode.BadRequest, "invalid pairing request");
        }

        if (pair is null
            || string.IsNullOrWhiteSpace(pair.Code)
            || pair.Device is null
            || string.IsNullOrWhiteSpace(pair.Device.DeviceId)
            || string.IsNullOrWhiteSpace(pair.Device.Name))
        {
            throw new LanHostException(HttpStatusCode.BadRequest, "invalid pairing request");
        }

        var response = _options.PairHandler(pair);
        if (string.IsNullOrWhiteSpace(response.Secret) || string.IsNullOrWhiteSpace(response.GrantId))
        {
            throw new LanHostException(HttpStatusCode.InternalServerError, "pairing failed");
        }

        var json = JsonSerializer.Serialize(response, JsonOptions);
        await WriteJsonAsync(stream, HttpStatusCode.OK, json, token).ConfigureAwait(false);
    }

    private async Task HandleSummaryAsync(NetworkStream stream, HttpRequest request, CancellationToken token)
    {
        var grantId = request.Header("X-SciArk-Grant");
        var timestamp = request.Header("X-SciArk-Timestamp");
        var signature = request.Header("X-SciArk-Signature");

        if (string.IsNullOrWhiteSpace(grantId)
            || string.IsNullOrWhiteSpace(timestamp)
            || string.IsNullOrWhiteSpace(signature))
        {
            throw new LanHostException(HttpStatusCode.Unauthorized, "missing signature headers");
        }

        if (!LanSigning.IsTimestampFresh(timestamp, LanSigning.NowUnix(), _options.ClockSkewSeconds))
        {
            throw new LanHostException(HttpStatusCode.Unauthorized, "timestamp outside allowed skew");
        }

        var secret = _options.SecretLookup(grantId);
        if (string.IsNullOrWhiteSpace(secret))
        {
            throw new LanHostException(HttpStatusCode.Unauthorized, "unknown grant");
        }

        // Signed path includes the query string exactly as transmitted.
        if (!LanSigning.VerifyHex(secret, grantId, timestamp, request.Method, request.RawTarget, signature))
        {
            throw new LanHostException(HttpStatusCode.Unauthorized, "invalid signature");
        }

        var projectId = request.Query("projectId");
        if (string.IsNullOrWhiteSpace(projectId))
        {
            throw new LanHostException(HttpStatusCode.BadRequest, "projectId is required");
        }

        var grantProject = _options.GrantProjectLookup(grantId);
        if (string.IsNullOrWhiteSpace(grantProject) || !string.Equals(grantProject, projectId, StringComparison.Ordinal))
        {
            throw new LanHostException(HttpStatusCode.Forbidden, "project is not covered by this grant");
        }

        if (_options.IsGrantRevoked(grantId))
        {
            throw new LanHostException(HttpStatusCode.Unauthorized, "grant revoked");
        }

        var summary = _options.SummaryBuilder(projectId);
        if (summary is null)
        {
            throw new LanHostException(HttpStatusCode.NotFound, "project not found");
        }

        var json = JsonSerializer.Serialize(summary, JsonOptions);
        await WriteJsonAsync(stream, HttpStatusCode.OK, json, token).ConfigureAwait(false);
    }

    private static async Task WriteJsonAsync(
        NetworkStream stream,
        HttpStatusCode status,
        string json,
        CancellationToken token)
    {
        var body = Encoding.UTF8.GetBytes(json);
        var head = new StringBuilder()
            .Append("HTTP/1.1 ").Append((int)status).Append(' ').Append(ReasonPhrase(status)).Append("\r\n")
            .Append("Content-Type: application/json; charset=utf-8\r\n")
            .Append("Content-Length: ").Append(body.Length).Append("\r\n")
            .Append("Cache-Control: no-store\r\n")
            .Append("Connection: close\r\n\r\n")
            .ToString();

        await stream.WriteAsync(Encoding.ASCII.GetBytes(head), token).ConfigureAwait(false);
        await stream.WriteAsync(body, token).ConfigureAwait(false);
        await stream.FlushAsync(token).ConfigureAwait(false);
    }

    private static Task WriteErrorAsync(NetworkStream stream, HttpStatusCode status, string error, CancellationToken token)
    {
        var json = JsonSerializer.Serialize(new Dictionary<string, object?> { ["error"] = error });
        return WriteJsonAsync(stream, status, json, token);
    }

    private static string ReasonPhrase(HttpStatusCode status) => status switch
    {
        HttpStatusCode.OK => "OK",
        HttpStatusCode.BadRequest => "Bad Request",
        HttpStatusCode.Unauthorized => "Unauthorized",
        HttpStatusCode.Forbidden => "Forbidden",
        HttpStatusCode.NotFound => "Not Found",
        HttpStatusCode.MethodNotAllowed => "Method Not Allowed",
        _ => "Internal Server Error"
    };

    private static IPAddress? FirstUnicastIPv4()
    {
        try
        {
            foreach (var nic in System.Net.NetworkInformation.NetworkInterface.GetAllNetworkInterfaces())
            {
                if (nic.OperationalStatus != System.Net.NetworkInformation.OperationalStatus.Up
                    || nic.NetworkInterfaceType == System.Net.NetworkInformation.NetworkInterfaceType.Loopback)
                {
                    continue;
                }

                foreach (var unicast in nic.GetIPProperties().UnicastAddresses)
                {
                    if (unicast.Address.AddressFamily == AddressFamily.InterNetwork)
                    {
                        return unicast.Address;
                    }
                }
            }
        }
        catch (System.Net.NetworkInformation.NetworkInformationException)
        {
        }

        return null;
    }

    // ---------------------------------------------------------------------------------------------
    // Minimal HTTP/1.1 request reader.
    // ---------------------------------------------------------------------------------------------

    private sealed class HttpRequest
    {
        public string Method { get; init; } = string.Empty;
        public string Path { get; init; } = string.Empty;
        public string RawTarget { get; init; } = string.Empty;
        public string QueryString { get; init; } = string.Empty;
        public Dictionary<string, string> Headers { get; init; } = new(StringComparer.OrdinalIgnoreCase);
        public byte[] Body { get; init; } = [];

        public string? Header(string name) => Headers.TryGetValue(name, out var value) ? value : null;

        public string? Query(string name)
        {
            foreach (var pair in QueryString.Split('&', StringSplitOptions.RemoveEmptyEntries))
            {
                var separator = pair.IndexOf('=');
                var key = separator < 0 ? pair : pair[..separator];
                if (!string.Equals(Uri.UnescapeDataString(key), name, StringComparison.Ordinal))
                {
                    continue;
                }

                return separator < 0 ? string.Empty : Uri.UnescapeDataString(pair[(separator + 1)..]);
            }

            return null;
        }
    }

    private async Task<HttpRequest?> ReadRequestAsync(NetworkStream stream, CancellationToken token)
    {
        var headerBuffer = new MemoryStream();
        var chunk = new byte[1024];
        var headerEnd = -1;

        while (headerEnd < 0)
        {
            if (headerBuffer.Length > _options.MaxHeaderBytes)
            {
                return null;
            }

            var read = await stream.ReadAsync(chunk, token).ConfigureAwait(false);
            if (read <= 0)
            {
                return null;
            }

            headerBuffer.Write(chunk, 0, read);
            headerEnd = FindHeaderEnd(headerBuffer.GetBuffer(), (int)headerBuffer.Length);
        }

        var bytes = headerBuffer.GetBuffer();
        var headText = Encoding.UTF8.GetString(bytes, 0, headerEnd);
        var lines = headText.Split("\r\n");
        if (lines.Length == 0)
        {
            return null;
        }

        var requestLine = lines[0].Split(' ');
        if (requestLine.Length < 2)
        {
            return null;
        }

        var method = requestLine[0].ToUpperInvariant();
        var rawTarget = requestLine[1];
        var queryIndex = rawTarget.IndexOf('?');
        var path = queryIndex < 0 ? rawTarget : rawTarget[..queryIndex];
        var query = queryIndex < 0 ? string.Empty : rawTarget[(queryIndex + 1)..];

        var headers = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        for (var i = 1; i < lines.Length; i++)
        {
            var separator = lines[i].IndexOf(':');
            if (separator <= 0)
            {
                continue;
            }

            headers[lines[i][..separator].Trim()] = lines[i][(separator + 1)..].Trim();
        }

        var contentLength = 0;
        if (headers.TryGetValue("Content-Length", out var lengthText)
            && (!int.TryParse(lengthText, out contentLength) || contentLength < 0 || contentLength > _options.MaxBodyBytes))
        {
            return null;
        }

        var chunked = headers.TryGetValue("Transfer-Encoding", out var transferEncoding)
            && transferEncoding.Contains("chunked", StringComparison.OrdinalIgnoreCase);

        if (chunked)
        {
            var chunkedBody = await ReadChunkedBodyAsync(stream, headerBuffer, headerEnd, token).ConfigureAwait(false);
            if (chunkedBody is null)
            {
                return null;
            }

            return new HttpRequest
            {
                Method = method,
                Path = path,
                RawTarget = rawTarget,
                QueryString = query,
                Headers = headers,
                Body = chunkedBody
            };
        }

        var remaining = new byte[contentLength];
        var bodyOffset = 0;
        var alreadyRead = (int)headerBuffer.Length - (headerEnd + 4);
        if (alreadyRead > 0)
        {
            var copy = Math.Min(alreadyRead, contentLength);
            Array.Copy(bytes, headerEnd + 4, remaining, 0, copy);
            bodyOffset = copy;
        }

        while (bodyOffset < contentLength)
        {
            var read = await stream.ReadAsync(remaining.AsMemory(bodyOffset, contentLength - bodyOffset), token)
                .ConfigureAwait(false);
            if (read <= 0)
            {
                return null;
            }

            bodyOffset += read;
        }

        return new HttpRequest
        {
            Method = method,
            Path = path,
            RawTarget = rawTarget,
            QueryString = query,
            Headers = headers,
            Body = remaining
        };
    }

    /// <summary>
    /// Decodes a <c>Transfer-Encoding: chunked</c> body. .NET's <c>JsonContent</c> and several
    /// mobile HTTP stacks send chunked bodies, so the endpoint accepts them alongside Content-Length.
    /// </summary>
    private async Task<byte[]?> ReadChunkedBodyAsync(
        NetworkStream stream,
        MemoryStream headerBuffer,
        int headerEnd,
        CancellationToken token)
    {
        var raw = new MemoryStream();
        var bytes = headerBuffer.GetBuffer();
        var buffered = (int)headerBuffer.Length - (headerEnd + 4);
        if (buffered > 0)
        {
            raw.Write(bytes, headerEnd + 4, buffered);
        }

        var terminator = "\r\n0\r\n\r\n"u8.ToArray();
        var maxRaw = _options.MaxBodyBytes + 64;
        var chunk = new byte[1024];

        while (!EndsWith(raw, terminator) && !(raw.Length == 5 && StartsWith(raw, terminator.AsSpan(2))))
        {
            if (raw.Length > maxRaw)
            {
                return null;
            }

            var read = await stream.ReadAsync(chunk, token).ConfigureAwait(false);
            if (read <= 0)
            {
                return null;
            }

            raw.Write(chunk, 0, read);
        }

        var data = raw.ToArray();
        var decoded = new MemoryStream();
        var position = 0;

        while (position < data.Length)
        {
            var lineEnd = IndexOf(data, "\r\n"u8, position);
            if (lineEnd < 0)
            {
                return null;
            }

            var sizeText = Encoding.ASCII.GetString(data, position, lineEnd - position);
            var semicolon = sizeText.IndexOf(';');
            if (semicolon >= 0)
            {
                sizeText = sizeText[..semicolon];
            }

            if (!int.TryParse(sizeText.Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var size) || size < 0)
            {
                return null;
            }

            position = lineEnd + 2;
            if (size == 0)
            {
                break;
            }

            if (position + size > data.Length)
            {
                return null;
            }

            decoded.Write(data, position, size);
            position += size;

            if (position + 2 > data.Length || data[position] != (byte)'\r' || data[position + 1] != (byte)'\n')
            {
                return null;
            }

            position += 2;
        }

        if (decoded.Length > _options.MaxBodyBytes)
        {
            return null;
        }

        return decoded.ToArray();
    }

    private static bool EndsWith(MemoryStream buffer, byte[] suffix)
    {
        if (buffer.Length < suffix.Length)
        {
            return false;
        }

        var data = buffer.GetBuffer();
        var start = (int)buffer.Length - suffix.Length;
        return data.AsSpan(start, suffix.Length).SequenceEqual(suffix);
    }

    private static bool StartsWith(MemoryStream buffer, ReadOnlySpan<byte> prefix)
    {
        var data = buffer.GetBuffer();
        return buffer.Length >= prefix.Length && data.AsSpan(0, prefix.Length).SequenceEqual(prefix);
    }

    private static int IndexOf(byte[] data, ReadOnlySpan<byte> pattern, int start)
    {
        var index = data.AsSpan(start).IndexOf(pattern);
        return index < 0 ? -1 : start + index;
    }

    private static int FindHeaderEnd(byte[] buffer, int length)
    {
        for (var i = 0; i + 3 < length; i++)
        {
            if (buffer[i] == '\r' && buffer[i + 1] == '\n' && buffer[i + 2] == '\r' && buffer[i + 3] == '\n')
            {
                return i;
            }
        }

        return -1;
    }
}
