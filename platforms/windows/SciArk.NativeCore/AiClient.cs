using System.Diagnostics;
using System.Net;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>Outcome of one chat completion call. Failures carry a Chinese message, never the key.</summary>
public sealed class AiChatResult
{
    public bool Success { get; init; }

    public string Content { get; init; } = string.Empty;

    /// <summary>Model reported by the provider, falling back to the configured model.</summary>
    public string Model { get; init; } = string.Empty;

    public AiUsage? Usage { get; init; }

    public long ElapsedMilliseconds { get; init; }

    public int? StatusCode { get; init; }

    /// <summary>Chinese failure explanation; null on success.</summary>
    public string? Error { get; init; }

    public string ElapsedLabel => $"{ElapsedMilliseconds} ms";
}

/// <summary>
/// Minimal OpenAI-compatible chat client (<c>POST {baseUrl}/chat/completions</c>). The key is passed
/// per call and only used for the <c>Authorization</c> header; it is never logged, stored or included
/// in an error message. The core stays network-free and key-free.
/// </summary>
public sealed class AiClient : IDisposable
{
    public static readonly TimeSpan DefaultTimeout = TimeSpan.FromSeconds(60);

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
    };

    private readonly HttpClient _http;
    private readonly bool _ownsClient;

    public AiClient()
        : this(new HttpClient { Timeout = Timeout.InfiniteTimeSpan }, ownsClient: true)
    {
    }

    /// <summary>Test seam: a fake handler keeps probe checks off the network.</summary>
    public AiClient(HttpMessageHandler handler)
        : this(new HttpClient(handler, disposeHandler: true) { Timeout = Timeout.InfiniteTimeSpan }, ownsClient: true)
    {
    }

    public AiClient(HttpClient httpClient, bool ownsClient = false)
    {
        _http = httpClient ?? throw new ArgumentNullException(nameof(httpClient));
        _ownsClient = ownsClient;
    }

    /// <summary>The exact URL a call will use (also shown by the settings card).</summary>
    public static string EndpointFor(AiSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);
        return (settings.BaseUrl ?? string.Empty).Trim().TrimEnd('/') + "/chat/completions";
    }

    /// <summary>Maps an HTTP failure to the contract's Chinese wording.</summary>
    public static string DescribeHttpStatus(int statusCode) => statusCode switch
    {
        401 => "密钥无效或未授权（HTTP 401）。请检查 API 密钥。",
        403 => "无权访问该模型（HTTP 403）。请确认密钥可以访问该模型。",
        404 => "地址或模型不存在（HTTP 404）。请检查 baseUrl 与 model。",
        429 => "请求过多（HTTP 429）。请稍后重试。",
        >= 500 and <= 599 => $"服务端错误（HTTP {statusCode}）。请稍后重试。",
        _ => $"请求失败（HTTP {statusCode}）。",
    };

    /// <summary>One-shot connection test used by the settings card.</summary>
    public Task<AiChatResult> TestAsync(
        AiSettings settings,
        string apiKey,
        CancellationToken cancellationToken = default) =>
        ChatAsync(
            settings,
            apiKey,
            [AiChatMessage.User("请用一句中文回复：连接正常。")],
            cancellationToken);

    public async Task<AiChatResult> ChatAsync(
        AiSettings settings,
        string apiKey,
        IReadOnlyList<AiChatMessage> messages,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(settings);
        ArgumentNullException.ThrowIfNull(messages);

        var normalized = settings.Normalize();
        var stopwatch = Stopwatch.StartNew();

        if (!normalized.TryValidateForRequest(out var validationError))
        {
            return Failure(validationError!, stopwatch, null);
        }

        if (string.IsNullOrWhiteSpace(apiKey))
        {
            return Failure("尚未保存 API 密钥。请先输入密钥并保存。", stopwatch, null);
        }

        if (messages.Count == 0)
        {
            return Failure("请求没有消息，未发送。", stopwatch, null);
        }

        var payload = new AiChatRequest
        {
            Model = normalized.Model,
            Messages = messages.ToList(),
            Temperature = normalized.Temperature,
            MaxTokens = normalized.MaxTokens,
            Stream = false,
        };

        string body;
        try
        {
            body = JsonSerializer.Serialize(payload, JsonOptions);
        }
        catch (JsonException ex)
        {
            return Failure($"无法构造请求 JSON：{ex.Message}", stopwatch, null);
        }

        using var request = new HttpRequestMessage(HttpMethod.Post, EndpointFor(normalized))
        {
            Content = new StringContent(body, Encoding.UTF8, "application/json"),
        };
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", apiKey.Trim());
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("application/json"));
        if (Uri.TryCreate(normalized.BaseUrl, UriKind.Absolute, out var aiEndpoint)
            && aiEndpoint.IdnHost.Equals("tokendance.space", StringComparison.OrdinalIgnoreCase))
        {
            request.Headers.TryAddWithoutValidation("X-App-URL", TokenDanceOAuth.AppUrl);
        }

        using var timeoutCts = new CancellationTokenSource(DefaultTimeout);
        using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeoutCts.Token);

        try
        {
            using var response = await _http.SendAsync(request, HttpCompletionOption.ResponseContentRead, linkedCts.Token);
            var responseText = await response.Content.ReadAsStringAsync(linkedCts.Token);
            stopwatch.Stop();

            if (!response.IsSuccessStatusCode)
            {
                var recoveryAction = response.Headers.TryGetValues("TokenDance-Recovery-Action", out var values)
                    ? values.FirstOrDefault()?.Trim()
                    : null;
                return new AiChatResult
                {
                    Success = false,
                    Model = normalized.Model,
                    StatusCode = (int)response.StatusCode,
                    ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
                    Error = recoveryAction switch
                    {
                        "top_up_balance" => "TokenDance 账户余额不足，请在 TokenDance 充值后重试。",
                        "reauthorize_api_key" => "TokenDance 密钥已失效或额度用尽，请重新连接 TokenDance 账户。",
                        "api_key_quota" => "TokenDance 密钥的周期额度已用完，请等待额度重置或重新连接账户。",
                        _ => DescribeHttpStatus((int)response.StatusCode),
                    },
                };
            }

            AiChatResponse? parsed;
            try
            {
                parsed = JsonSerializer.Deserialize<AiChatResponse>(responseText, JsonOptions);
            }
            catch (JsonException ex)
            {
                return new AiChatResult
                {
                    Success = false,
                    Model = normalized.Model,
                    StatusCode = (int)response.StatusCode,
                    ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
                    Error = $"无法解析服务端返回的 JSON：{ex.Message}",
                };
            }

            var content = parsed?.Choices.FirstOrDefault()?.Message.Content;
            if (string.IsNullOrWhiteSpace(content))
            {
                return new AiChatResult
                {
                    Success = false,
                    Model = normalized.Model,
                    StatusCode = (int)response.StatusCode,
                    ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
                    Error = "服务端返回缺少 choices[0].message.content。",
                };
            }

            return new AiChatResult
            {
                Success = true,
                Content = content.Trim(),
                Model = string.IsNullOrWhiteSpace(parsed?.Model) ? normalized.Model : parsed!.Model!,
                Usage = parsed?.Usage,
                StatusCode = (int)response.StatusCode,
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
            return Failure("请求已取消。", stopwatch, null);
        }
        catch (OperationCanceledException)
        {
            return Failure("请求超时（60 秒）。请检查网络或 baseUrl。", stopwatch, null);
        }
        catch (HttpRequestException ex)
        {
            return Failure($"无法连接 {EndpointFor(normalized)}：{ex.Message}", stopwatch, null);
        }
    }

    public void Dispose()
    {
        if (_ownsClient)
        {
            _http.Dispose();
        }
    }

    private static AiChatResult Failure(string error, Stopwatch stopwatch, HttpStatusCode? statusCode)
    {
        stopwatch.Stop();
        return new AiChatResult
        {
            Success = false,
            Error = error,
            StatusCode = statusCode is null ? null : (int)statusCode.Value,
            ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
        };
    }
}
