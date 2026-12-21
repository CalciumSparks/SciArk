using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>TokenDance OAuth authorization-code + S256 PKCE for Windows desktop clients.</summary>
public static class TokenDanceOAuth
{
    public const string BaseUrl = "https://tokendance.space/gateway/v1";
    public const string AppUrl = "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2";
    public const string KeyName = "SciArk";
    public const string DefaultChatModel = "deepseek-flash-latest";
    private static readonly Uri ExchangeUri = new("https://tokendance.space/portal/api/v1/auth/keys");

    /// <summary>
    /// Builds the authorization URL with the loopback callback, S256 PKCE challenge and the
    /// application attribution parameters. Public for protocol tests.
    /// </summary>
    public static Uri BuildAuthorizeUri(
        string callbackUrl,
        string codeChallenge,
        string keyName = KeyName,
        string appUrl = AppUrl)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(callbackUrl);
        ArgumentException.ThrowIfNullOrWhiteSpace(codeChallenge);
        var query = new Dictionary<string, string>
        {
            ["callback_url"] = callbackUrl,
            ["code_challenge"] = codeChallenge,
            ["code_challenge_method"] = "S256",
            ["key_name"] = keyName,
            ["app_url"] = appUrl,
        };
        return new Uri("https://tokendance.space/auth?" + string.Join("&", query.Select(pair =>
            Uri.EscapeDataString(pair.Key) + "=" + Uri.EscapeDataString(pair.Value))));
    }

    /// <summary>Opens the system browser, receives a loopback redirect, and exchanges it with PKCE.</summary>
    public static async Task<string> AuthorizeAsync(
        string keyName = KeyName,
        string appUrl = AppUrl,
        CancellationToken cancellationToken = default)
    {
        var verifierBytes = RandomNumberGenerator.GetBytes(32);
        var verifier = Base64Url(verifierBytes);
        CryptographicOperations.ZeroMemory(verifierBytes);
        var challenge = Base64Url(SHA256.HashData(Encoding.ASCII.GetBytes(verifier)));

        using var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start(1);
        var port = ((IPEndPoint)listener.LocalEndpoint).Port;
        var callback = $"http://127.0.0.1:{port}/callback";
        var authorizeUrl = BuildAuthorizeUri(callback, challenge, keyName, appUrl).AbsoluteUri;

        Process.Start(new ProcessStartInfo(authorizeUrl) { UseShellExecute = true });
        using var timeout = new CancellationTokenSource(TimeSpan.FromMinutes(5));
        using var linked = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeout.Token);
        try
        {
            using var client = await listener.AcceptTcpClientAsync(linked.Token).ConfigureAwait(false);
            client.NoDelay = true;
            var target = await ReadCallbackTargetAsync(client, linked.Token).ConfigureAwait(false);
            var result = ParseCallback(target, callback);
            await WriteCallbackResponseAsync(client, result.Error is null, linked.Token).ConfigureAwait(false);
            if (result.Error is not null) throw new InvalidOperationException("TokenDance 授权未完成：" + result.Error);
            if (string.IsNullOrWhiteSpace(result.Code)) throw new InvalidOperationException("TokenDance 回调缺少授权码，请重新连接。");
            return await ExchangeCodeAsync(result.Code, verifier, cancellationToken).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (timeout.IsCancellationRequested && !cancellationToken.IsCancellationRequested)
        {
            throw new TimeoutException("等待 TokenDance 浏览器授权超时，请重新连接。");
        }
        finally
        {
            listener.Stop();
        }
    }

    /// <summary>Exchanges a one-time code using its S256 PKCE verifier. Public for protocol tests.</summary>
    public static async Task<string> ExchangeCodeAsync(
        string code,
        string verifier,
        CancellationToken cancellationToken = default,
        HttpMessageHandler? handler = null)
    {
        if (string.IsNullOrWhiteSpace(code) || code.Length > 2048 || code.Any(char.IsControl))
            throw new ArgumentException("TokenDance 授权码格式无效。", nameof(code));
        if (verifier.Length is < 43 or > 128 || verifier.Any(ch =>
                !(char.IsAsciiLetterOrDigit(ch) || ch is '-' or '.' or '_' or '~')))
            throw new ArgumentException("TokenDance PKCE verifier 格式无效。", nameof(verifier));

        using var http = handler is null
            ? new HttpClient(new HttpClientHandler { AllowAutoRedirect = false, UseCookies = false })
            : new HttpClient(handler, disposeHandler: false);
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(30));
        using var linked = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeout.Token);
        using var request = new HttpRequestMessage(HttpMethod.Post, ExchangeUri)
        {
            Content = new StringContent(JsonSerializer.Serialize(new
            {
                code,
                code_verifier = verifier,
                code_challenge_method = "S256",
            }), Encoding.UTF8, "application/json"),
        };
        using var response = await http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, linked.Token).ConfigureAwait(false);
        if (!response.IsSuccessStatusCode)
            throw new InvalidOperationException($"TokenDance 密钥交换失败（HTTP {(int)response.StatusCode}），请重新授权。");
        if (response.Content.Headers.ContentLength is > 64 * 1024)
            throw new InvalidOperationException("TokenDance 密钥交换响应过大，已拒绝读取。");
        var body = await response.Content.ReadAsByteArrayAsync(linked.Token).ConfigureAwait(false);
        if (body.Length > 64 * 1024)
        {
            CryptographicOperations.ZeroMemory(body);
            throw new InvalidOperationException("TokenDance 密钥交换响应过大，已拒绝读取。");
        }
        try
        {
            using var json = JsonDocument.Parse(body);
            var key = json.RootElement.TryGetProperty("key", out var element) ? element.GetString() : null;
            if (string.IsNullOrWhiteSpace(key) || key.Length > 8192 || key.Any(char.IsControl))
                throw new InvalidOperationException("TokenDance 密钥交换响应缺少有效 key，请重新授权。");
            return key;
        }
        catch (JsonException ex)
        {
            throw new InvalidOperationException("TokenDance 密钥交换响应不是有效 JSON。", ex);
        }
        finally
        {
            CryptographicOperations.ZeroMemory(body);
        }
    }

    private static async Task<string> ReadCallbackTargetAsync(TcpClient client, CancellationToken cancellationToken)
    {
        var stream = client.GetStream();
        var buffer = new byte[4096];
        using var received = new MemoryStream();
        while (received.Length < 16 * 1024)
        {
            var count = await stream.ReadAsync(buffer, cancellationToken).ConfigureAwait(false);
            if (count == 0) break;
            received.Write(buffer, 0, count);
            var text = Encoding.ASCII.GetString(received.GetBuffer(), 0, checked((int)received.Length));
            var lineEnd = text.IndexOf("\r\n", StringComparison.Ordinal);
            if (lineEnd >= 0)
            {
                var firstLine = text[..lineEnd].Split(' ', StringSplitOptions.RemoveEmptyEntries);
                if (firstLine.Length == 3 && firstLine[0] == "GET") return firstLine[1];
                break;
            }
        }
        throw new InvalidOperationException("TokenDance 回调请求格式无效，请重新授权。");
    }

    private static (string? Code, string? Error) ParseCallback(string target, string callback)
    {
        if (!Uri.TryCreate(new Uri(callback), target, out var uri) || uri.AbsolutePath != "/callback")
            return (null, "回调路径无效");
        string? code = null;
        string? error = null;
        foreach (var part in uri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries))
        {
            var pair = part.Split('=', 2);
            var name = Uri.UnescapeDataString(pair[0].Replace('+', ' '));
            var value = pair.Length == 2 ? Uri.UnescapeDataString(pair[1].Replace('+', ' ')) : string.Empty;
            if (name == "code") code = value;
            if (name == "error") error = value == "access_denied" ? "用户拒绝授权" : "授权服务器返回错误";
        }
        return (code, error);
    }

    private static async Task WriteCallbackResponseAsync(TcpClient client, bool success, CancellationToken cancellationToken)
    {
        var message = success ? "SciArk 已收到授权，可以关闭此页面并返回应用。" : "授权未完成，请返回 SciArk 重试。";
        var body = Encoding.UTF8.GetBytes("<!doctype html><meta charset=utf-8><title>SciArk</title><p>" + message + "</p>");
        var header = Encoding.ASCII.GetBytes($"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
        var stream = client.GetStream();
        await stream.WriteAsync(header, cancellationToken).ConfigureAwait(false);
        await stream.WriteAsync(body, cancellationToken).ConfigureAwait(false);
        await stream.FlushAsync(cancellationToken).ConfigureAwait(false);
    }

    private static string Base64Url(byte[] value) => Convert.ToBase64String(value)
        .TrimEnd('=').Replace('+', '-').Replace('/', '_');
}
