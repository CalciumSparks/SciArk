using System.Globalization;
using System.Net;
using System.Net.Http.Json;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>A pairing or signed-read failure with a message fit for the UI.</summary>
public sealed class LanClientException : Exception
{
    public LanClientException(string message, HttpStatusCode? status = null, string? remoteError = null, Exception? inner = null)
        : base(message, inner)
    {
        Status = status;
        RemoteError = remoteError;
    }

    public HttpStatusCode? Status { get; }

    /// <summary>The host's machine-readable error text, when it returned one.</summary>
    public string? RemoteError { get; }
}

/// <summary>
/// Guest half of M4.3: posts the pairing code to a discovered host and performs HMAC-signed
/// read-only summary fetches. Secrets are passed in and out as base64 strings; persistence belongs
/// to <see cref="LanSecretStore"/> and the caller, never to this client or its logs.
/// </summary>
public sealed class LanGuestClient : IDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        DefaultIgnoreCondition = System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull
    };

    private readonly HttpClient _http;
    private readonly bool _ownsHttp;

    public LanGuestClient(HttpClient? http = null)
    {
        if (http is null)
        {
            _http = new HttpClient { Timeout = TimeSpan.FromSeconds(8) };
            _ownsHttp = true;
        }
        else
        {
            _http = http;
        }
    }

    public TimeSpan Timeout
    {
        get => _http.Timeout;
        set => _http.Timeout = value;
    }

    /// <summary>
    /// Redeems an invite on <paramref name="host"/>:<paramref name="port"/>. Returns the grant plus the
    /// secret the host generated; the caller saves the secret through <see cref="LanSecretStore"/>.
    /// </summary>
    public async Task<LanPairResponse> PairAsync(
        string host,
        int port,
        string code,
        LanPairDevice localDevice,
        LanPeerAccount? account = null,
        CancellationToken token = default)
    {
        if (string.IsNullOrWhiteSpace(host))
        {
            throw new LanClientException("配对地址为空。");
        }

        if (port is <= 0 or > 65535)
        {
            throw new LanClientException("配对端口无效。");
        }

        var normalized = LanCodes.Normalize(code);
        if (!LanCodes.IsWellFormed(normalized))
        {
            throw new LanClientException("配对码应为 8 位字母或数字（不含 I、O、0、1）。");
        }

        var uri = PairUri(host, port);
        var request = new LanPairRequest
        {
            Code = normalized,
            Device = localDevice,
            Account = account
        };

        HttpResponseMessage response;
        try
        {
            response = await _http.PostAsJsonAsync(uri, request, JsonOptions, token).ConfigureAwait(false);
        }
        catch (HttpRequestException ex)
        {
            throw new LanClientException($"无法连接 {host}:{port}：{ex.Message}", null, null, ex);
        }
        catch (TaskCanceledException ex) when (!token.IsCancellationRequested)
        {
            throw new LanClientException($"连接 {host}:{port} 超时。", null, null, ex);
        }

        using (response)
        {
            if (!response.IsSuccessStatusCode)
            {
                var remote = await ReadErrorAsync(response, token).ConfigureAwait(false);
                throw new LanClientException(MapPairError(remote, response.StatusCode), response.StatusCode, remote);
            }

            LanPairResponse? pair;
            try
            {
                pair = await response.Content.ReadFromJsonAsync<LanPairResponse>(JsonOptions, token).ConfigureAwait(false);
            }
            catch (JsonException ex)
            {
                throw new LanClientException("主机返回的配对结果无法解析。", response.StatusCode, null, ex);
            }

            if (pair is null
                || string.IsNullOrWhiteSpace(pair.GrantId)
                || string.IsNullOrWhiteSpace(pair.ProjectId)
                || string.IsNullOrWhiteSpace(pair.Secret))
            {
                throw new LanClientException("主机返回的配对结果不完整。", response.StatusCode);
            }

            if (!LanSecrets.IsWellFormed(pair.Secret))
            {
                throw new LanClientException("主机返回的配对密钥无效。", response.StatusCode);
            }

            return pair;
        }
    }

    /// <summary>Signed read of the host summary. The signature covers method, path and query.</summary>
    public async Task<LanSummaryResponse> FetchSummaryAsync(
        string host,
        int port,
        string grantId,
        string secretBase64,
        string projectId,
        CancellationToken token = default)
    {
        if (string.IsNullOrWhiteSpace(host) || port is <= 0 or > 65535)
        {
            throw new LanClientException("主机地址无效。");
        }

        if (string.IsNullOrWhiteSpace(grantId) || string.IsNullOrWhiteSpace(projectId))
        {
            throw new LanClientException("缺少授权或项目编号。");
        }

        if (!LanSecrets.IsWellFormed(secretBase64))
        {
            throw new LanClientException("本机未保存该设备的配对密钥。");
        }

        var timestamp = LanSigning.NowUnix().ToString(CultureInfo.InvariantCulture);
        var target = "/sciark-lan/v1/summary?projectId=" + Uri.EscapeDataString(projectId);
        var signature = LanSigning.ComputeHex(secretBase64, grantId, timestamp, "GET", target);

        using var request = new HttpRequestMessage(HttpMethod.Get, $"http://{host}:{port}{target}");
        request.Headers.TryAddWithoutValidation("X-SciArk-Grant", grantId);
        request.Headers.TryAddWithoutValidation("X-SciArk-Timestamp", timestamp);
        request.Headers.TryAddWithoutValidation("X-SciArk-Signature", signature);

        HttpResponseMessage response;
        try
        {
            response = await _http.SendAsync(request, token).ConfigureAwait(false);
        }
        catch (HttpRequestException ex)
        {
            throw new LanClientException($"无法连接 {host}:{port}：{ex.Message}", null, null, ex);
        }
        catch (TaskCanceledException ex) when (!token.IsCancellationRequested)
        {
            throw new LanClientException($"读取主机摘要超时：{host}:{port}", null, null, ex);
        }

        using (response)
        {
            if (!response.IsSuccessStatusCode)
            {
                var remote = await ReadErrorAsync(response, token).ConfigureAwait(false);
                throw new LanClientException(MapSummaryError(remote, response.StatusCode), response.StatusCode, remote);
            }

            try
            {
                var summary = await response.Content
                    .ReadFromJsonAsync<LanSummaryResponse>(JsonOptions, token)
                    .ConfigureAwait(false);
                if (summary is null)
                {
                    throw new LanClientException("主机返回的摘要为空。", response.StatusCode);
                }

                return summary;
            }
            catch (JsonException ex)
            {
                throw new LanClientException("主机返回的摘要无法解析。", response.StatusCode, null, ex);
            }
        }
    }

    public void Dispose()
    {
        if (_ownsHttp)
        {
            _http.Dispose();
        }
    }

    private static Uri PairUri(string host, int port)
    {
        var trimmed = host.Trim();
        if (trimmed.Contains("://", StringComparison.Ordinal))
        {
            var parsed = new Uri(trimmed);
            return new Uri($"http://{parsed.Host}:{port}/sciark-lan/v1/pair");
        }

        return new Uri($"http://{trimmed}:{port}/sciark-lan/v1/pair");
    }

    private static async Task<string?> ReadErrorAsync(HttpResponseMessage response, CancellationToken token)
    {
        try
        {
            var text = await response.Content.ReadAsStringAsync(token).ConfigureAwait(false);
            if (string.IsNullOrWhiteSpace(text))
            {
                return null;
            }

            using var document = JsonDocument.Parse(text);
            if (document.RootElement.ValueKind == JsonValueKind.Object
                && document.RootElement.TryGetProperty("error", out var error)
                && error.ValueKind == JsonValueKind.String)
            {
                return error.GetString();
            }

            return null;
        }
        catch (Exception ex) when (ex is JsonException or HttpRequestException or TaskCanceledException)
        {
            return null;
        }
    }

    private static string MapPairError(string? remote, HttpStatusCode status) => remote switch
    {
        "invite code does not match" => "配对码不正确，请核对后重试。",
        "invite code expired" => "配对码已过期，请让主机重新生成。",
        "invite code already used" => "该配对码已被使用，请让主机重新生成。",
        "invalid pairing request" => "配对请求格式不正确。",
        "not found" => "主机未开启配对入口。",
        _ when status == HttpStatusCode.NotFound => "主机未开启配对入口。",
        _ => $"配对失败（HTTP {(int)status}）。"
    };

    private static string MapSummaryError(string? remote, HttpStatusCode status) => remote switch
    {
        "missing signature headers" => "摘要请求缺少签名头。",
        "timestamp outside allowed skew" => "本机时钟与主机相差过大（允许 ±300 秒）。",
        "unknown grant" => "主机不认识该授权，可能已在主机端撤销。",
        "invalid signature" => "签名校验失败，配对密钥可能已失效。",
        "project is not covered by this grant" => "该授权不包含此项目。",
        "grant revoked" => "该授权已被主机撤销。",
        "project not found" => "主机上找不到该项目。",
        _ when status == HttpStatusCode.Unauthorized => "主机拒绝了读取请求。",
        _ => $"读取主机摘要失败（HTTP {(int)status}）。"
    };
}
