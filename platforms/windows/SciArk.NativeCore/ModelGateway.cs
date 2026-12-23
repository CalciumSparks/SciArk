using System.Buffers;
using System.Diagnostics;
using System.Net;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>One chat message for <see cref="ModelGateway"/> (OpenAI-compatible role/content).</summary>
public sealed class ModelChatMessage
{
    public ModelChatMessage()
    {
    }

    public ModelChatMessage(string role, string content)
    {
        Role = role;
        Content = content;
    }

    [JsonPropertyName("role")]
    public string Role { get; set; } = "user";

    [JsonPropertyName("content")]
    public string Content { get; set; } = string.Empty;

    public static ModelChatMessage User(string content) => new("user", content);

    public static ModelChatMessage System(string content) => new("system", content);

    public static ModelChatMessage Assistant(string content) => new("assistant", content);
}

/// <summary>Token accounting returned by an OpenAI-compatible provider.</summary>
public sealed class ModelUsage
{
    [JsonPropertyName("prompt_tokens")]
    public int PromptTokens { get; set; }

    [JsonPropertyName("completion_tokens")]
    public int CompletionTokens { get; set; }

    [JsonPropertyName("total_tokens")]
    public int TotalTokens { get; set; }
}

/// <summary>Outcome of one gateway chat call. Failures carry a Chinese message, never the key.</summary>
public sealed class ModelChatResult
{
    public bool Success { get; init; }

    public string Content { get; init; } = string.Empty;

    /// <summary>Model reported by the provider, falling back to the configured model.</summary>
    public string Model { get; init; } = string.Empty;

    public ModelUsage? Usage { get; init; }

    public string? FinishReason { get; init; }

    public int? StatusCode { get; init; }

    public long ElapsedMilliseconds { get; init; }

    /// <summary>Chinese failure explanation; null on success.</summary>
    public string? Error { get; init; }
}

/// <summary>Outcome of one gateway embeddings call. Vectors follow the caller's input order.</summary>
public sealed class ModelEmbeddingResult
{
    public bool Success { get; init; }

    /// <summary>One float vector per input, ordered by the provider's <c>data[].index</c>.</summary>
    public float[][] Vectors { get; init; } = [];

    /// <summary>Alias matching the OpenAI embeddings terminology.</summary>
    public float[][] Embeddings => Vectors;

    public string Model { get; init; } = string.Empty;

    public ModelUsage? Usage { get; init; }

    public int? StatusCode { get; init; }

    public long ElapsedMilliseconds { get; init; }

    /// <summary>Chinese failure explanation; null on success.</summary>
    public string? Error { get; init; }
}

/// <summary>Outcome of one gateway model-list call. Ids keep provider order, trimmed and deduped.</summary>
public sealed class ModelListResult
{
    public bool Success { get; init; }

    /// <summary>Model ids in provider order, trimmed, deduped and capped at 500.</summary>
    public List<string> Models { get; init; } = [];

    public int? StatusCode { get; init; }

    public long ElapsedMilliseconds { get; init; }

    /// <summary>Chinese failure explanation; null on success.</summary>
    public string? Error { get; init; }
}

/// <summary>
/// Secure client-side model gateway for the non-secret <see cref="ModelProfile"/> records. It is
/// deliberately independent of the legacy <see cref="AiSettings"/> / <see cref="AiClient"/> path.
/// <para>
/// Policy: HTTPS is mandatory except plain HTTP for exactly localhost, 127.0.0.1 or [::1];
/// redirects are never followed (the default handler disables auto-redirect and every 3xx is
/// rejected); response bodies are read with a hard byte cap (2 MiB chat / 16 MiB embeddings /
/// 1 MiB model list);
/// per-call timeouts are linked with the caller token; keys only go into the Authorization header
/// and never into logs, result errors or exception messages. Response bodies and error bodies are
/// never echoed back.
/// </para>
/// </summary>
public sealed class ModelGateway : IDisposable
{
    public const int MaxChatResponseBytes = 2 * 1024 * 1024;
    public const int MaxEmbeddingResponseBytes = 16 * 1024 * 1024;
    public const int MaxModelListResponseBytes = 1024 * 1024;
    public const int MaxModelListEntries = 500;
    private const int MaxModelIdLength = 200;
    private const int MaxApiKeyLength = 8192;
    private const int ReadBufferSize = 64 * 1024;

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    };

    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
    private readonly HttpClient _http;

    /// <summary>Per-request timeout for chat calls; default 60 seconds.</summary>
    public TimeSpan ChatTimeout { get; init; } = TimeSpan.FromSeconds(60);

    /// <summary>Per-request timeout for embedding calls; default 120 seconds.</summary>
    public TimeSpan EmbeddingTimeout { get; init; } = TimeSpan.FromSeconds(120);

    /// <summary>Per-request timeout for model-list calls; default 20 seconds.</summary>
    public TimeSpan ModelListTimeout { get; init; } = TimeSpan.FromSeconds(20);

    public ModelGateway()
        : this(CreateDefaultHandler(), disposeHandler: true)
    {
    }

    /// <summary>Test seam: inject a fake handler. Redirect responses are still rejected by the gateway itself.</summary>
    public ModelGateway(HttpMessageHandler handler, bool disposeHandler = true)
    {
        ArgumentNullException.ThrowIfNull(handler);
        _http = new HttpClient(handler, disposeHandler) { Timeout = Timeout.InfiniteTimeSpan };
    }

    private static HttpClientHandler CreateDefaultHandler() => new()
    {
        AllowAutoRedirect = false,
        UseCookies = false,
    };

    // -----------------------------------------------------------------------------------------
    // Chat
    // -----------------------------------------------------------------------------------------

    /// <summary>
    /// Loads the profile's DPAPI key for its current origin and calls the chat endpoint with the
    /// supplied key. Profiles with transport <c>local-cli</c> are routed to the locally installed,
    /// logged-in agent CLI instead and never read a key.
    /// </summary>
    public Task<ModelChatResult> ChatAsync(
        ModelProfile profile,
        IReadOnlyList<ModelChatMessage> messages,
        double? temperature = null,
        int? maxTokens = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(messages);
        if (IsLocalCliProfile(profile))
        {
            return LocalCliRunner.ChatAsync(profile, messages, cancellationToken);
        }

        if (!TryLoadProfileKey(profile, out var apiKey, out var keyError))
        {
            var stopwatch = Stopwatch.StartNew();
            return Task.FromResult(ChatFailure(keyError!, stopwatch, null));
        }

        return ChatCoreAsync(profile, apiKey, messages, temperature, maxTokens, cancellationToken);
    }

    /// <summary>
    /// Calls <c>POST {baseUrl}/chat/completions</c> with an explicit key (never logged or returned).
    /// <c>local-cli</c> profiles ignore the supplied key and run through the local agent CLI.
    /// </summary>
    public Task<ModelChatResult> ChatAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<ModelChatMessage> messages,
        double? temperature = null,
        int? maxTokens = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(messages);
        if (IsLocalCliProfile(profile))
        {
            return LocalCliRunner.ChatAsync(profile, messages, cancellationToken);
        }

        return ChatCoreAsync(profile, apiKey, messages, temperature, maxTokens, cancellationToken);
    }

    private static bool IsLocalCliProfile(ModelProfile profile) =>
        string.Equals(profile.Transport?.Trim(), "local-cli", StringComparison.OrdinalIgnoreCase);

    private async Task<ModelChatResult> ChatCoreAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<ModelChatMessage> messages,
        double? temperature,
        int? maxTokens,
        CancellationToken cancellationToken)
    {
        var stopwatch = Stopwatch.StartNew();
        if (!TryValidateProfile(profile, "chat", "chat/completions", out var endpoint, out var validationError))
        {
            return ChatFailure(validationError!, stopwatch, null);
        }

        if (!TryValidateApiKey(apiKey, out var key, out validationError))
        {
            return ChatFailure(validationError!, stopwatch, null);
        }

        if (temperature is { } temp && (!double.IsFinite(temp) || temp is < 0 or > 2))
        {
            return ChatFailure("temperature 必须介于 0 和 2 之间。", stopwatch, null);
        }

        if (maxTokens is { } max && max is < 1 or > 32768)
        {
            return ChatFailure("maxTokens 必须介于 1 和 32768 之间。", stopwatch, null);
        }

        if (messages.Count == 0)
        {
            return ChatFailure("请求没有消息，未发送。", stopwatch, null);
        }

        var wireMessages = new List<ModelChatMessage>(messages.Count);
        foreach (var message in messages)
        {
            if (message is null || string.IsNullOrWhiteSpace(message.Role) || message.Content is null)
            {
                return ChatFailure("聊天消息缺少 role 或 content，未发送。", stopwatch, null);
            }

            wireMessages.Add(new ModelChatMessage(message.Role.Trim(), message.Content));
        }

        if (ChatTimeout <= TimeSpan.Zero) throw new ArgumentOutOfRangeException(nameof(ChatTimeout), "ChatTimeout must be positive.");
        var requestBody = new ChatRequest
        {
            Model = profile.Model.Trim(),
            Messages = wireMessages,
            Temperature = temperature,
            MaxTokens = maxTokens,
            Stream = false,
        };

        string json;
        try
        {
            json = JsonSerializer.Serialize(requestBody, JsonOptions);
        }
        catch (JsonException)
        {
            return ChatFailure("无法构造聊天请求 JSON。", stopwatch, null);
        }

        var raw = await SendAsync(endpoint, key, json, MaxChatResponseBytes, ChatTimeout, cancellationToken).ConfigureAwait(false);
        if (!raw.Success) return ChatFailure(raw.Error!, stopwatch, raw.StatusCode);

        var body = raw.Body!;
        try
        {
            ChatResponse? parsed;
            try
            {
                parsed = ParseJson<ChatResponse>(body);
            }
            catch (Exception ex) when (ex is JsonException or DecoderFallbackException)
            {
                return ChatFailure("模型服务返回了无法解析的 JSON。", stopwatch, raw.StatusCode);
            }

            var choice = parsed?.Choices?.FirstOrDefault();
            var content = choice?.Message?.Content;
            if (string.IsNullOrWhiteSpace(content))
            {
                return ChatFailure("模型服务返回缺少 choices[0].message.content。", stopwatch, raw.StatusCode);
            }

            stopwatch.Stop();
            return new ModelChatResult
            {
                Success = true,
                Content = content.Trim(),
                Model = string.IsNullOrWhiteSpace(parsed?.Model) ? profile.Model.Trim() : parsed!.Model!.Trim(),
                Usage = parsed?.Usage,
                FinishReason = choice?.FinishReason,
                StatusCode = raw.StatusCode,
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        finally
        {
            CryptographicOperations.ZeroMemory(body);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Embeddings
    // -----------------------------------------------------------------------------------------

    /// <summary>Streams one chat completion over SSE using the profile's origin-bound key.</summary>
    public Task<ModelChatResult> ChatStreamAsync(
        ModelProfile profile,
        IReadOnlyList<ModelChatMessage> messages,
        Func<string, Task> onDelta,
        double? temperature = null,
        int? maxTokens = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(messages);
        ArgumentNullException.ThrowIfNull(onDelta);
        if (IsLocalCliProfile(profile))
        {
            return ChatStreamLocalCliAsync(profile, messages, onDelta, cancellationToken);
        }

        if (!TryLoadProfileKey(profile, out var apiKey, out var keyError))
        {
            var stopwatch = Stopwatch.StartNew();
            return Task.FromResult(ChatFailure(keyError!, stopwatch, null));
        }

        return ChatStreamCoreAsync(profile, apiKey, messages, onDelta, temperature, maxTokens, cancellationToken);
    }

    /// <summary>
    /// Streams one chat completion (<c>stream:true</c>, SSE <c>data:</c> frames) with an explicit key.
    /// <c>local-cli</c> profiles ignore the supplied key and deliver the final CLI reply as one delta.
    /// </summary>
    public Task<ModelChatResult> ChatStreamAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<ModelChatMessage> messages,
        Func<string, Task> onDelta,
        double? temperature = null,
        int? maxTokens = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(messages);
        ArgumentNullException.ThrowIfNull(onDelta);
        if (IsLocalCliProfile(profile))
        {
            return ChatStreamLocalCliAsync(profile, messages, onDelta, cancellationToken);
        }

        return ChatStreamCoreAsync(profile, apiKey, messages, onDelta, temperature, maxTokens, cancellationToken);
    }

    /// <summary>
    /// Local CLI agents emit a single final reply rather than SSE frames: run once, then forward
    /// the complete content as one delta so callers sharing the streaming UI keep working.
    /// </summary>
    private static async Task<ModelChatResult> ChatStreamLocalCliAsync(
        ModelProfile profile,
        IReadOnlyList<ModelChatMessage> messages,
        Func<string, Task> onDelta,
        CancellationToken cancellationToken)
    {
        var result = await LocalCliRunner.ChatAsync(profile, messages, cancellationToken).ConfigureAwait(false);
        if (result.Success && result.Content.Length > 0)
        {
            await onDelta(result.Content).ConfigureAwait(false);
        }

        return result;
    }

    private async Task<ModelChatResult> ChatStreamCoreAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<ModelChatMessage> messages,
        Func<string, Task> onDelta,
        double? temperature,
        int? maxTokens,
        CancellationToken cancellationToken)
    {
        var stopwatch = Stopwatch.StartNew();
        if (!TryValidateProfile(profile, "chat", "chat/completions", out var endpoint, out var validationError))
        {
            return ChatFailure(validationError!, stopwatch, null);
        }

        if (!TryValidateApiKey(apiKey, out var key, out validationError))
        {
            return ChatFailure(validationError!, stopwatch, null);
        }

        if (temperature is { } temp && (!double.IsFinite(temp) || temp is < 0 or > 2))
        {
            return ChatFailure("temperature 必须介於 0 和 2 之间。", stopwatch, null);
        }

        if (maxTokens is { } max && max is < 1 or > 32768)
        {
            return ChatFailure("maxTokens 必须介於 1 和 32768 之间。", stopwatch, null);
        }

        if (messages.Count == 0)
        {
            return ChatFailure("请求没有消息，未发送。", stopwatch, null);
        }

        var wireMessages = new List<ModelChatMessage>(messages.Count);
        foreach (var message in messages)
        {
            if (message is null || string.IsNullOrWhiteSpace(message.Role) || message.Content is null)
            {
                return ChatFailure("聊天消息缺少 role 或 content，未发送。", stopwatch, null);
            }

            wireMessages.Add(new ModelChatMessage(message.Role.Trim(), message.Content));
        }

        var payload = new ChatRequest
        {
            Model = profile.Model.Trim(),
            Messages = wireMessages,
            Temperature = temperature,
            MaxTokens = maxTokens,
            Stream = true,
            StreamOptions = new StreamOptionsRequest { IncludeUsage = true },
        };

        string json;
        try
        {
            json = JsonSerializer.Serialize(payload, JsonOptions);
        }
        catch (JsonException)
        {
            return ChatFailure("无法构造聊天请求 JSON。", stopwatch, null);
        }

        using var request = new HttpRequestMessage(HttpMethod.Post, endpoint)
        {
            Content = new StringContent(json, Encoding.UTF8, "application/json"),
        };
        AddTokenDanceAttribution(request, endpoint);
        if (!request.Headers.TryAddWithoutValidation("Authorization", "Bearer " + key))
        {
            return ChatFailure("API 密钥格式无效。", stopwatch, null);
        }
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("text/event-stream"));

        using var timeoutCts = new CancellationTokenSource(ChatTimeout);
        using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeoutCts.Token);
        try
        {
            using var response = await _http
                .SendAsync(request, HttpCompletionOption.ResponseHeadersRead, linkedCts.Token)
                .ConfigureAwait(false);
            var status = (int)response.StatusCode;
            if (status is >= 300 and < 400)
            {
                var crossOrigin = ModelEndpointPolicy.IsCrossOriginRedirect(endpoint, response.Headers.Location);
                return ChatFailure(crossOrigin
                    ? $"模型服务返回跨源重定向（HTTP {status}），已拒绝，未转发密钥或内容。"
                    : $"模型服务返回重定向（HTTP {status}），为保证安全未自动跟随。", stopwatch, status);
            }

            if (!response.IsSuccessStatusCode)
            {
                return ChatFailure(DescribeHttpStatus(status, GetRecoveryAction(response)), stopwatch, status);
            }

            if (response.Content.Headers.ContentLength is > MaxChatResponseBytes)
            {
                return ChatFailure($"模型服务响应超过 {MaxChatResponseBytes} 字节上限。", stopwatch, status);
            }

            await using var stream = await response.Content.ReadAsStreamAsync(linkedCts.Token).ConfigureAwait(false);
            using var reader = new StreamReader(stream, StrictUtf8, detectEncodingFromByteOrderMarks: false, bufferSize: ReadBufferSize, leaveOpen: true);
            var content = new StringBuilder();
            string? model = null;
            string? finishReason = null;
            ModelUsage? usage = null;
            long receivedBytes = 0;
            while (true)
            {
                var line = await reader.ReadLineAsync(linkedCts.Token).ConfigureAwait(false);
                if (line is null) break;
                if (line.Length == 0) continue;
                receivedBytes += Encoding.UTF8.GetByteCount(line) + 1;
                if (receivedBytes > MaxChatResponseBytes)
                {
                    return ChatFailure($"模型服务响应超过 {MaxChatResponseBytes} 字节上限。", stopwatch, status);
                }

                if (line.StartsWith(':') || !line.StartsWith("data:", StringComparison.Ordinal)) continue;
                var data = line[5..].Trim();
                if (data.Length == 0) continue;
                if (data == "[DONE]")
                {
                    break;
                }

                StreamChunk? chunk;
                try
                {
                    chunk = JsonSerializer.Deserialize<StreamChunk>(data, JsonOptions);
                }
                catch (JsonException)
                {
                    return ChatFailure("模型服务返回了无法解析的流式 JSON。", stopwatch, status);
                }

                if (chunk is null) continue;
                if (!string.IsNullOrWhiteSpace(chunk.Model)) model = chunk.Model!.Trim();
                if (chunk.Usage is not null) usage = chunk.Usage;
                var choice = chunk.Choices?.FirstOrDefault(item => item is not null);
                if (choice is null) continue;
                if (!string.IsNullOrWhiteSpace(choice.FinishReason)) finishReason = choice.FinishReason;
                var delta = choice.Delta?.Content;
                if (string.IsNullOrEmpty(delta)) continue;
                if (content.Length + delta.Length > MaxChatResponseBytes)
                {
                    return ChatFailure($"模型服务响应超过 {MaxChatResponseBytes} 字节上限。", stopwatch, status);
                }

                content.Append(delta);
                await onDelta(delta).ConfigureAwait(false);
            }

            if (content.Length == 0)
            {
                return ChatFailure("模型服务未返回任何流式内容。", stopwatch, status);
            }

            return new ModelChatResult
            {
                Success = true,
                Content = content.ToString().Trim(),
                Model = model ?? profile.Model.Trim(),
                Usage = usage,
                FinishReason = finishReason,
                StatusCode = status,
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
            return ChatFailure("请求已取消。", stopwatch, null);
        }
        catch (OperationCanceledException)
        {
            return ChatFailure("请求超时。请检查网络或 baseUrl。", stopwatch, null);
        }
        catch (HttpRequestException ex)
        {
            return ChatFailure($"无法连接模型服务：{ex.Message}", stopwatch, null);
        }
        catch (IOException ex)
        {
            return ChatFailure($"读取模型服务响应失败：{ex.Message}", stopwatch, null);
        }
    }

    /// <summary>Loads the profile's DPAPI key for its current origin and calls the embeddings endpoint.</summary>
    public Task<ModelEmbeddingResult> EmbedAsync(
        ModelProfile profile,
        IReadOnlyList<string> inputs,
        int? dimensions = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(inputs);
        if (string.Equals(profile.Transport?.Trim(), "local-onnx", StringComparison.OrdinalIgnoreCase))
        {
            return EmbedLocalAsync(profile, inputs, dimensions, cancellationToken);
        }
        if (IsLocalCliProfile(profile))
        {
            var stopwatch = Stopwatch.StartNew();
            return Task.FromResult(EmbeddingFailure("local-cli 仅用于聊天模型。", stopwatch, null));
        }
        if (!TryLoadProfileKey(profile, out var apiKey, out var keyError))
        {
            var stopwatch = Stopwatch.StartNew();
            return Task.FromResult(EmbeddingFailure(keyError!, stopwatch, null));
        }

        return EmbedCoreAsync(profile, apiKey, inputs, dimensions, cancellationToken);
    }

    /// <summary>Calls <c>POST {baseUrl}/embeddings</c> with an explicit key (never logged or returned).</summary>
    public Task<ModelEmbeddingResult> EmbedAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<string> inputs,
        int? dimensions = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        ArgumentNullException.ThrowIfNull(inputs);
        if (string.Equals(profile.Transport?.Trim(), "local-onnx", StringComparison.OrdinalIgnoreCase))
        {
            return EmbedLocalAsync(profile, inputs, dimensions, cancellationToken);
        }
        if (IsLocalCliProfile(profile))
        {
            var stopwatch = Stopwatch.StartNew();
            return Task.FromResult(EmbeddingFailure("local-cli 仅用于聊天模型。", stopwatch, null));
        }
        return EmbedCoreAsync(profile, apiKey, inputs, dimensions, cancellationToken);
    }

    /// <summary>Routes embedding profiles with transport local-onnx to the verified local model pack runtime.</summary>
    private async Task<ModelEmbeddingResult> EmbedLocalAsync(
        ModelProfile profile,
        IReadOnlyList<string> inputs,
        int? dimensions,
        CancellationToken cancellationToken)
    {
        var stopwatch = Stopwatch.StartNew();
        if (!string.Equals(profile.Kind?.Trim(), "embedding", StringComparison.OrdinalIgnoreCase))
        {
            return EmbeddingFailure("该模型配置的 kind 不是 embedding。", stopwatch, null);
        }
        if (inputs.Count == 0) return EmbeddingFailure("embedding 输入不能为空。", stopwatch, null);
        foreach (var input in inputs)
        {
            if (string.IsNullOrWhiteSpace(input)) return EmbeddingFailure("embedding 输入不能包含空字符串。", stopwatch, null);
        }
        try
        {
            var effectiveDimensions = dimensions ?? profile.Dimensions;
            var vectors = await Task.Run(
                () => LocalModelPacks.Embed(profile.Model.Trim(), inputs, effectiveDimensions, cancellationToken),
                cancellationToken).ConfigureAwait(false);
            return new ModelEmbeddingResult
            {
                Success = true,
                Vectors = vectors,
                Model = profile.Model.Trim(),
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        catch (OperationCanceledException)
        {
            return EmbeddingFailure("请求已取消。", stopwatch, null);
        }
        catch (Exception ex) when (ex is not OutOfMemoryException)
        {
            return EmbeddingFailure("本地嵌入失败：" + ex.Message, stopwatch, null);
        }
    }

    private async Task<ModelEmbeddingResult> EmbedCoreAsync(
        ModelProfile profile,
        string apiKey,
        IReadOnlyList<string> inputs,
        int? dimensions,
        CancellationToken cancellationToken)
    {
        var stopwatch = Stopwatch.StartNew();
        if (!TryValidateProfile(profile, "embedding", "embeddings", out var endpoint, out var validationError))
        {
            return EmbeddingFailure(validationError!, stopwatch, null);
        }

        if (!TryValidateApiKey(apiKey, out var key, out validationError))
        {
            return EmbeddingFailure(validationError!, stopwatch, null);
        }

        if (inputs.Count == 0) return EmbeddingFailure("embedding 输入不能为空。", stopwatch, null);
        var texts = new List<string>(inputs.Count);
        foreach (var input in inputs)
        {
            if (string.IsNullOrWhiteSpace(input)) return EmbeddingFailure("embedding 输入不能包含空字符串。", stopwatch, null);
            texts.Add(input);
        }

        var effectiveDimensions = dimensions ?? profile.Dimensions;
        if (effectiveDimensions is { } configured && configured is < 1 or > 4096)
        {
            return EmbeddingFailure("dimensions 必须介于 1 和 4096 之间。", stopwatch, null);
        }

        if (EmbeddingTimeout <= TimeSpan.Zero) throw new ArgumentOutOfRangeException(nameof(EmbeddingTimeout), "EmbeddingTimeout must be positive.");
        var requestBody = new EmbeddingRequest
        {
            Model = profile.Model.Trim(),
            Input = texts,
            Dimensions = effectiveDimensions,
        };

        string json;
        try
        {
            json = JsonSerializer.Serialize(requestBody, JsonOptions);
        }
        catch (JsonException)
        {
            return EmbeddingFailure("无法构造 embeddings 请求 JSON。", stopwatch, null);
        }

        var raw = await SendAsync(endpoint, key, json, MaxEmbeddingResponseBytes, EmbeddingTimeout, cancellationToken).ConfigureAwait(false);
        if (!raw.Success) return EmbeddingFailure(raw.Error!, stopwatch, raw.StatusCode);

        var body = raw.Body!;
        try
        {
            EmbeddingResponse? parsed;
            try
            {
                parsed = ParseJson<EmbeddingResponse>(body);
            }
            catch (Exception ex) when (ex is JsonException or DecoderFallbackException)
            {
                return EmbeddingFailure("模型服务返回了无法解析的 JSON。", stopwatch, raw.StatusCode);
            }

            var data = parsed?.Data;
            if (data is null || data.Count != texts.Count)
            {
                return EmbeddingFailure("模型服务返回的 embeddings 数量与输入不一致。", stopwatch, raw.StatusCode);
            }

            var anyIndex = data.Any(item => item?.Index is not null);
            if (anyIndex && data.Any(item => item?.Index is null))
            {
                return EmbeddingFailure("模型服务返回的 embedding index 不完整。", stopwatch, raw.StatusCode);
            }

            // OpenAI supplies index; tolerate providers that omit it by keeping response order.
            var ordered = anyIndex ? data.OrderBy(item => item!.Index!.Value).ToList() : data.ToList();
            var vectors = new float[ordered.Count][];
            var seenIndices = new HashSet<int>();
            int? commonLength = null;
            for (var i = 0; i < ordered.Count; i++)
            {
                var item = ordered[i];
                if (item?.Embedding is null || item.Embedding.Length == 0)
                {
                    return EmbeddingFailure("模型服务返回了空的 embedding 数据。", stopwatch, raw.StatusCode);
                }

                if (anyIndex && !seenIndices.Add(item.Index!.Value))
                {
                    return EmbeddingFailure("模型服务返回了重复的 embedding index。", stopwatch, raw.StatusCode);
                }

                commonLength ??= item.Embedding.Length;
                if (item.Embedding.Length != commonLength.Value)
                {
                    return EmbeddingFailure("模型服务返回的向量维度不一致。", stopwatch, raw.StatusCode);
                }

                if (effectiveDimensions is { } expected && item.Embedding.Length != expected)
                {
                    return EmbeddingFailure($"向量维度为 {item.Embedding.Length}，与配置的 {expected} 不一致。", stopwatch, raw.StatusCode);
                }

                var vector = new float[item.Embedding.Length];
                for (var j = 0; j < vector.Length; j++)
                {
                    var rawValue = item.Embedding[j];
                    var converted = (float)rawValue;
                    if (!double.IsFinite(rawValue) || !float.IsFinite(converted))
                    {
                        return EmbeddingFailure("模型服务返回了无效的向量数值。", stopwatch, raw.StatusCode);
                    }

                    vector[j] = converted;
                }

                vectors[i] = vector;
            }

            stopwatch.Stop();
            return new ModelEmbeddingResult
            {
                Success = true,
                Vectors = vectors,
                Model = string.IsNullOrWhiteSpace(parsed?.Model) ? profile.Model.Trim() : parsed!.Model!.Trim(),
                Usage = parsed?.Usage,
                StatusCode = raw.StatusCode,
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        finally
        {
            CryptographicOperations.ZeroMemory(body);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Model list (OpenAI-compatible GET {baseUrl}/models)
    // -----------------------------------------------------------------------------------------

    /// <summary>
    /// Loads the profile's DPAPI key for its current origin and calls <c>GET {baseUrl}/models</c>.
    /// Only <c>openai</c> (TokenDance) and <c>byok</c> transports with kind chat/embedding/rerank
    /// are supported; <c>local-cli</c> and <c>local-onnx</c> fail with a Chinese explanation.
    /// </summary>
    public Task<ModelListResult> ListModelsAsync(ModelProfile profile, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        var stopwatch = Stopwatch.StartNew();
        if (!TryValidateModelListTransport(profile, out var transportError))
        {
            return Task.FromResult(ModelListFailure(transportError!, stopwatch, null));
        }

        if (!TryLoadProfileKey(profile, out var apiKey, out var keyError))
        {
            return Task.FromResult(ModelListFailure(keyError!, stopwatch, null));
        }

        return ListModelsCoreAsync(profile, apiKey, stopwatch, cancellationToken);
    }

    /// <summary>
    /// Calls <c>GET {baseUrl}/models</c> with an explicit key (never logged or returned), so the UI
    /// can test a key typed in the editor before saving it. An empty key fails with a Chinese prompt.
    /// </summary>
    public Task<ModelListResult> ListModelsAsync(
        ModelProfile profile,
        string apiKey,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(profile);
        var stopwatch = Stopwatch.StartNew();
        if (!TryValidateModelListTransport(profile, out var transportError))
        {
            return Task.FromResult(ModelListFailure(transportError!, stopwatch, null));
        }

        if (string.IsNullOrWhiteSpace(apiKey))
        {
            return Task.FromResult(ModelListFailure("请先填写 API Key。", stopwatch, null));
        }

        return ListModelsCoreAsync(profile, apiKey, stopwatch, cancellationToken);
    }

    private static bool TryValidateModelListTransport(ModelProfile profile, out string? error)
    {
        error = null;
        var transport = profile.Transport?.Trim();
        if (!string.Equals(transport, "openai", StringComparison.OrdinalIgnoreCase)
            && !string.Equals(transport, "byok", StringComparison.OrdinalIgnoreCase))
        {
            error = "该传输不支持拉取模型列表（仅 TokenDance 与 BYOK 的 OpenAI 兼容接口支持）。";
            return false;
        }

        var kind = profile.Kind?.Trim();
        if (!string.Equals(kind, "chat", StringComparison.OrdinalIgnoreCase)
            && !string.Equals(kind, "embedding", StringComparison.OrdinalIgnoreCase)
            && !string.Equals(kind, "rerank", StringComparison.OrdinalIgnoreCase))
        {
            error = "只有聊天/嵌入/重排的 OpenAI 兼容配置可以拉取模型列表。";
            return false;
        }

        return true;
    }

    private async Task<ModelListResult> ListModelsCoreAsync(
        ModelProfile profile,
        string apiKey,
        Stopwatch stopwatch,
        CancellationToken cancellationToken)
    {
        // The model field may be blank while the user is picking one, so only the endpoint,
        // transport and kind are validated here.
        if (!TryBuildModelListEndpoint(profile.BaseUrl, out var endpoint, out var endpointError))
        {
            return ModelListFailure(endpointError!, stopwatch, null);
        }

        if (!TryValidateApiKey(apiKey, out var key, out var keyValidationError))
        {
            return ModelListFailure(keyValidationError!, stopwatch, null);
        }

        if (ModelListTimeout <= TimeSpan.Zero) throw new ArgumentOutOfRangeException(nameof(ModelListTimeout), "ModelListTimeout must be positive.");

        var raw = await SendCoreAsync(
            endpoint,
            HttpMethod.Get,
            null,
            key,
            MaxModelListResponseBytes,
            ModelListTimeout,
            "模型列表请求超时。请检查网络或 baseUrl。",
            cancellationToken).ConfigureAwait(false);
        if (!raw.Success) return ModelListFailure(raw.Error!, stopwatch, raw.StatusCode);

        var body = raw.Body!;
        try
        {
            string json;
            try
            {
                json = DecodeJsonBody(body);
            }
            catch (DecoderFallbackException)
            {
                return ModelListFailure("模型服务返回了无法解析的模型列表。", stopwatch, raw.StatusCode);
            }

            if (!TryParseModelListJson(json, out var models, out var parseError))
            {
                return ModelListFailure(parseError ?? "模型服务返回了无法解析的模型列表。", stopwatch, raw.StatusCode);
            }

            stopwatch.Stop();
            return new ModelListResult
            {
                Success = true,
                Models = models,
                StatusCode = raw.StatusCode,
                ElapsedMilliseconds = stopwatch.ElapsedMilliseconds,
            };
        }
        finally
        {
            CryptographicOperations.ZeroMemory(body);
        }
    }

    /// <summary>
    /// Builds the OpenAI-compatible model-list endpoint <c>{baseUrl}/models</c> using the same
    /// HTTPS/loopback and query/fragment/userinfo policy as chat and embeddings calls.
    /// </summary>
    public static bool TryBuildModelListEndpoint(string? baseUrl, out Uri endpoint, out string? error) =>
        ModelEndpointPolicy.TryCreateEndpoint(baseUrl, "models", out endpoint, out error);

    /// <summary>
    /// Parses an OpenAI-compatible model-list JSON payload. Tolerates <c>data[]</c>, <c>models[]</c>,
    /// top-level arrays, and both <c>{ "id": "..." }</c> objects and bare strings. Ids are trimmed,
    /// blanks/control characters/ids over 200 chars are ignored, duplicates are removed
    /// case-sensitively keeping the first appearance, provider order is preserved and the list is
    /// capped at 500. A valid, empty list array succeeds with zero models; a payload without any
    /// recognised list array or with no usable id fails with a Chinese explanation.
    /// </summary>
    public static bool TryParseModelListJson(string json, out List<string> models, out string? error)
    {
        models = [];
        error = null;
        JsonDocument document;
        try
        {
            document = JsonDocument.Parse(json ?? string.Empty);
        }
        catch (JsonException)
        {
            error = "模型服务返回了无法解析的模型列表。";
            return false;
        }

        using (document)
        {
            var root = document.RootElement;
            JsonElement array;
            var hasArray = false;
            if (root.ValueKind == JsonValueKind.Array)
            {
                array = root;
                hasArray = true;
            }
            else if (root.ValueKind == JsonValueKind.Object)
            {
                if (TryGetPropertyIgnoreCase(root, "data", out var data) && data.ValueKind == JsonValueKind.Array)
                {
                    array = data;
                    hasArray = true;
                }
                else if (TryGetPropertyIgnoreCase(root, "models", out var providerModels) && providerModels.ValueKind == JsonValueKind.Array)
                {
                    array = providerModels;
                    hasArray = true;
                }
                else
                {
                    array = default;
                }
            }
            else
            {
                array = default;
            }

            if (!hasArray)
            {
                error = "模型服务返回了无法解析的模型列表。";
                return false;
            }

            var seen = new HashSet<string>(StringComparer.Ordinal);
            var entryCount = 0;
            foreach (var entry in array.EnumerateArray())
            {
                entryCount++;
                var candidate = entry.ValueKind switch
                {
                    JsonValueKind.String => entry.GetString(),
                    JsonValueKind.Object when TryGetPropertyIgnoreCase(entry, "id", out var idElement) && idElement.ValueKind == JsonValueKind.String => idElement.GetString(),
                    _ => null,
                };
                if (candidate is null) continue;
                var id = candidate.Trim();
                if (id.Length == 0 || id.Length > MaxModelIdLength || id.Any(char.IsControl)) continue;
                if (!seen.Add(id)) continue;
                models.Add(id);
                if (models.Count >= MaxModelListEntries) break;
            }

            if (models.Count == 0 && entryCount > 0)
            {
                models = [];
                error = "模型服务返回了无法解析的模型列表。";
                return false;
            }

            return true;
        }
    }

    /// <summary>
    /// Convenience wrapper around <see cref="TryParseModelListJson"/> that returns the parsed ids
    /// and throws <see cref="FormatException"/> when the payload is not a usable model list.
    /// </summary>
    public static List<string> ParseModelListJson(string json)
    {
        if (!TryParseModelListJson(json, out var models, out var error))
        {
            throw new FormatException(error ?? "模型服务返回了无法解析的模型列表。");
        }

        return models;
    }

    private static bool TryGetPropertyIgnoreCase(JsonElement element, string name, out JsonElement value)
    {
        foreach (var property in element.EnumerateObject())
        {
            if (string.Equals(property.Name, name, StringComparison.OrdinalIgnoreCase))
            {
                value = property.Value;
                return true;
            }
        }

        value = default;
        return false;
    }

    private static string DecodeJsonBody(byte[] body)
    {
        var span = body.AsSpan();
        if (span.Length >= 3 && span[0] == 0xEF && span[1] == 0xBB && span[2] == 0xBF) span = span[3..];
        return StrictUtf8.GetString(span);
    }

    // -----------------------------------------------------------------------------------------
    // Shared transport / validation
    // -----------------------------------------------------------------------------------------

    private static bool TryLoadProfileKey(ModelProfile profile, out string apiKey, out string? error)
    {
        apiKey = string.Empty;
        error = null;
        if (string.IsNullOrWhiteSpace(profile.Id))
        {
            error = "模型配置缺少 id，无法读取 API 密钥。";
            return false;
        }

        if (!ModelKeyVault.TryLoadKey(profile.Id, profile.BaseUrl, out var loaded, out var loadError))
        {
            error = loadError ?? "读取模型 API 密钥失败。";
            return false;
        }

        if (string.IsNullOrEmpty(loaded))
        {
            error = "尚未保存该模型配置的 API 密钥。";
            return false;
        }

        return TryValidateApiKey(loaded, out apiKey, out error);
    }

    private static bool TryValidateApiKey(string? apiKey, out string key, out string? error)
    {
        key = string.Empty;
        error = null;
        if (string.IsNullOrWhiteSpace(apiKey))
        {
            error = "尚未保存该模型配置的 API 密钥。";
            return false;
        }

        var trimmed = apiKey.Trim();
        if (trimmed.Length > MaxApiKeyLength || trimmed.Any(char.IsControl))
        {
            error = "API 密钥格式无效。";
            return false;
        }

        key = trimmed;
        return true;
    }

    private static bool TryValidateProfile(
        ModelProfile profile,
        string expectedKind,
        string endpointSuffix,
        out Uri endpoint,
        out string? error)
    {
        endpoint = null!;
        error = null;
        if (!string.Equals(profile.Kind?.Trim(), expectedKind, StringComparison.OrdinalIgnoreCase))
        {
            error = $"该模型配置的 kind 不是 {expectedKind}。";
            return false;
        }

        var transport = profile.Transport?.Trim();
        if (!string.Equals(transport, "openai", StringComparison.OrdinalIgnoreCase)
            && !string.Equals(transport, "byok", StringComparison.OrdinalIgnoreCase))
        {
            error = "仅支持 openai/byok 兼容传输或本地模型传输的模型配置。";
            return false;
        }

        if (string.IsNullOrWhiteSpace(profile.Model))
        {
            error = "模型配置缺少 model。";
            return false;
        }

        return ModelEndpointPolicy.TryCreateEndpoint(profile.BaseUrl, endpointSuffix, out endpoint, out error);
    }

    private Task<RawResponse> SendAsync(
        Uri endpoint,
        string apiKey,
        string json,
        int maxBytes,
        TimeSpan timeout,
        CancellationToken cancellationToken) =>
        SendCoreAsync(
            endpoint,
            HttpMethod.Post,
            new StringContent(json, Encoding.UTF8, "application/json"),
            apiKey,
            maxBytes,
            timeout,
            "请求超时。请检查网络或 baseUrl。",
            cancellationToken);

    /// <summary>
    /// Shared transport for chat, embeddings and model-list calls. Never follows redirects, never
    /// echoes response bodies, enforces the response byte cap and never puts the key into errors.
    /// </summary>
    private async Task<RawResponse> SendCoreAsync(
        Uri endpoint,
        HttpMethod method,
        HttpContent? content,
        string apiKey,
        int maxBytes,
        TimeSpan timeout,
        string timeoutMessage,
        CancellationToken cancellationToken)
    {
        using var request = new HttpRequestMessage(method, endpoint)
        {
            Content = content,
        };
        AddTokenDanceAttribution(request, endpoint);
        // TryAddWithoutValidation avoids exception messages that could echo header input; the key
        // has already been checked for control characters and is only sent to this one endpoint.
        if (!request.Headers.TryAddWithoutValidation("Authorization", "Bearer " + apiKey))
        {
            return RawResponse.Fail("API 密钥格式无效。", null);
        }
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("application/json"));

        using var timeoutCts = new CancellationTokenSource(timeout);
        using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeoutCts.Token);
        try
        {
            using var response = await _http
                .SendAsync(request, HttpCompletionOption.ResponseHeadersRead, linkedCts.Token)
                .ConfigureAwait(false);
            var status = (int)response.StatusCode;

            if (status is >= 300 and < 400)
            {
                var crossOrigin = ModelEndpointPolicy.IsCrossOriginRedirect(endpoint, response.Headers.Location);
                var message = crossOrigin
                    ? $"模型服务返回跨源重定向（HTTP {status}），已拒绝，未转发密钥或内容。"
                    : $"模型服务返回重定向（HTTP {status}），为保证安全未自动跟随。";
                return RawResponse.Fail(message, status);
            }

            if (!response.IsSuccessStatusCode)
            {
                return RawResponse.Fail(DescribeHttpStatus(status, GetRecoveryAction(response)), status);
            }

            var contentLength = response.Content.Headers.ContentLength;
            if (contentLength.HasValue && contentLength.Value > maxBytes)
            {
                return RawResponse.Fail($"模型服务响应超过 {maxBytes} 字节上限。", status);
            }

            await using var stream = await response.Content.ReadAsStreamAsync(linkedCts.Token).ConfigureAwait(false);
            return await ReadBoundedAsync(stream, maxBytes, status, linkedCts.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
            return RawResponse.Fail("请求已取消。", null);
        }
        catch (OperationCanceledException)
        {
            return RawResponse.Fail(timeoutMessage, null);
        }
        catch (HttpRequestException ex)
        {
            return RawResponse.Fail($"无法连接模型服务：{ex.Message}", null);
        }
        catch (IOException ex)
        {
            return RawResponse.Fail($"读取模型服务响应失败：{ex.Message}", null);
        }
    }

    private static async Task<RawResponse> ReadBoundedAsync(
        Stream stream,
        int maxBytes,
        int statusCode,
        CancellationToken cancellationToken)
    {
        var buffer = ArrayPool<byte>.Shared.Rent(ReadBufferSize);
        try
        {
            using var memory = new MemoryStream();
            long total = 0;
            while (true)
            {
                var read = await stream.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
                if (read == 0) break;
                total += read;
                if (total > maxBytes)
                {
                    return RawResponse.Fail($"模型服务响应超过 {maxBytes} 字节上限。", statusCode);
                }

                memory.Write(buffer, 0, read);
            }

            return RawResponse.Ok(memory.ToArray(), statusCode);
        }
        finally
        {
            CryptographicOperations.ZeroMemory(buffer);
            ArrayPool<byte>.Shared.Return(buffer);
        }
    }

    private static T? ParseJson<T>(byte[] body) where T : class
    {
        var span = body.AsSpan();
        if (span.Length >= 3 && span[0] == 0xEF && span[1] == 0xBB && span[2] == 0xBF) span = span[3..];
        var text = StrictUtf8.GetString(span);
        return JsonSerializer.Deserialize<T>(text, JsonOptions);
    }

    private static string DescribeHttpStatus(int statusCode, string? recoveryAction = null)
    {
        if (recoveryAction == "top_up_balance") return "TokenDance 账户余额不足，请在 TokenDance 充值后重试。";
        if (recoveryAction == "reauthorize_api_key") return "TokenDance 密钥已失效或额度用尽，请重新连接 TokenDance 账户。";
        if (recoveryAction == "api_key_quota") return "TokenDance 密钥的周期额度已用完，请等待额度重置或重新连接账户。";
        return statusCode switch
    {
        401 => "模型服务 API 密钥无效或未授权（HTTP 401）。",
        403 => "无权访问该模型（HTTP 403）。",
        404 => "地址或模型不存在（HTTP 404）。请检查 baseUrl 与 model。",
        408 => "模型服务请求超时（HTTP 408）。",
        413 => "发送给模型服务的内容过大（HTTP 413）。",
        429 => "请求过多（HTTP 429）。请稍后重试。",
        >= 500 and <= 599 => $"模型服务错误（HTTP {statusCode}）。请稍后重试。",
        _ => $"模型服务请求失败（HTTP {statusCode}）。",
    };
    }

    private static string? GetRecoveryAction(HttpResponseMessage response) =>
        response.Headers.TryGetValues("TokenDance-Recovery-Action", out var values)
            ? values.FirstOrDefault()?.Trim()
            : null;

    private static void AddTokenDanceAttribution(HttpRequestMessage request, Uri endpoint)
    {
        if (endpoint.IdnHost.Equals("tokendance.space", StringComparison.OrdinalIgnoreCase))
            request.Headers.TryAddWithoutValidation("X-App-URL", TokenDanceOAuth.AppUrl);
    }

    private static ModelChatResult ChatFailure(string error, Stopwatch stopwatch, int? statusCode)
    {
        stopwatch.Stop();
        return new ModelChatResult { Error = error, StatusCode = statusCode, ElapsedMilliseconds = stopwatch.ElapsedMilliseconds };
    }

    private static ModelEmbeddingResult EmbeddingFailure(string error, Stopwatch stopwatch, int? statusCode)
    {
        stopwatch.Stop();
        return new ModelEmbeddingResult { Error = error, StatusCode = statusCode, ElapsedMilliseconds = stopwatch.ElapsedMilliseconds };
    }

    private static ModelListResult ModelListFailure(string error, Stopwatch stopwatch, int? statusCode)
    {
        stopwatch.Stop();
        return new ModelListResult { Error = error, StatusCode = statusCode, ElapsedMilliseconds = stopwatch.ElapsedMilliseconds };
    }

    /// <summary>Disposes the internally-owned <see cref="HttpClient"/> (and default secure handler).</summary>
    public void Dispose() => _http.Dispose();

    private sealed class RawResponse
    {
        public bool Success { get; private init; }
        public byte[]? Body { get; private init; }
        public int? StatusCode { get; private init; }
        public string? Error { get; private init; }

        public static RawResponse Ok(byte[] body, int statusCode) =>
            new() { Success = true, Body = body, StatusCode = statusCode };

        public static RawResponse Fail(string error, int? statusCode) =>
            new() { Error = error, StatusCode = statusCode };
    }

    private sealed class ChatRequest
    {
        [JsonPropertyName("model")] public string Model { get; set; } = string.Empty;
        [JsonPropertyName("messages")] public List<ModelChatMessage> Messages { get; set; } = [];
        [JsonPropertyName("temperature")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public double? Temperature { get; set; }
        [JsonPropertyName("max_tokens")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? MaxTokens { get; set; }
        [JsonPropertyName("stream")] public bool Stream { get; set; }
        [JsonPropertyName("stream_options")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public StreamOptionsRequest? StreamOptions { get; set; }
    }

    private sealed class StreamOptionsRequest
    {
        [JsonPropertyName("include_usage")] public bool IncludeUsage { get; set; }
    }

    private sealed class ChatResponse
    {
        [JsonPropertyName("model")] public string? Model { get; set; }
        [JsonPropertyName("choices")] public List<ChatChoice?>? Choices { get; set; }
        [JsonPropertyName("usage")] public ModelUsage? Usage { get; set; }
    }

    private sealed class ChatChoice
    {
        [JsonPropertyName("message")] public ChatMessagePayload? Message { get; set; }
        [JsonPropertyName("finish_reason")] public string? FinishReason { get; set; }
    }

    private sealed class ChatMessagePayload
    {
        [JsonPropertyName("content")] public string? Content { get; set; }
    }

    private sealed class StreamChunk
    {
        [JsonPropertyName("model")] public string? Model { get; set; }
        [JsonPropertyName("choices")] public List<StreamChoice?>? Choices { get; set; }
        [JsonPropertyName("usage")] public ModelUsage? Usage { get; set; }
    }

    private sealed class StreamChoice
    {
        [JsonPropertyName("delta")] public ChatMessagePayload? Delta { get; set; }
        [JsonPropertyName("finish_reason")] public string? FinishReason { get; set; }
    }

    private sealed class EmbeddingRequest
    {
        [JsonPropertyName("model")] public string Model { get; set; } = string.Empty;
        [JsonPropertyName("input")] public List<string> Input { get; set; } = [];
        [JsonPropertyName("dimensions")] [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public int? Dimensions { get; set; }
    }

    private sealed class EmbeddingResponse
    {
        [JsonPropertyName("model")] public string? Model { get; set; }
        [JsonPropertyName("data")] public List<EmbeddingDatum?>? Data { get; set; }
        [JsonPropertyName("usage")] public ModelUsage? Usage { get; set; }
    }

    private sealed class EmbeddingDatum
    {
        [JsonPropertyName("index")] public int? Index { get; set; }
        [JsonPropertyName("embedding")] public double[]? Embedding { get; set; }
    }
}

/// <summary>
/// Shared endpoint policy for <see cref="ModelGateway"/> and <see cref="ModelKeyVault"/>. Plain
/// HTTP is allowed only for localhost, 127.0.0.1 and [::1]; an origin is the canonical
/// scheme + host + explicit port tuple so path changes keep a key while host/scheme/port changes
/// never reuse it.
/// </summary>
internal static class ModelEndpointPolicy
{
    private const int MaxBaseUrlChars = 300;

    internal static bool TryCreateEndpoint(string? baseUrl, string suffix, out Uri endpoint, out string? error)
    {
        endpoint = null!;
        if (!TryValidateBaseUri(baseUrl, out var parsed, out error)) return false;
        var candidate = baseUrl!.Trim().TrimEnd('/') + "/" + suffix.TrimStart('/');
        if (!Uri.TryCreate(candidate, UriKind.Absolute, out var created)
            || created is null
            || !IsSameOrigin(parsed, created))
        {
            endpoint = null!;
            error = "baseUrl 无法组成有效的请求地址。";
            return false;
        }

        endpoint = created;
        return true;
    }

    internal static bool TryNormalizeOrigin(string? baseUrl, out string origin, out string? error)
    {
        origin = string.Empty;
        if (!TryValidateBaseUri(baseUrl, out var uri, out error)) return false;
        origin = BuildOrigin(uri);
        return true;
    }

    internal static bool IsCrossOriginRedirect(Uri requestUri, Uri? location)
    {
        if (location is null) return false;
        if (!location.IsAbsoluteUri)
        {
            if (!Uri.TryCreate(requestUri, location, out var resolved)) return true;
            location = resolved;
        }

        return !IsSameOrigin(requestUri, location);
    }

    internal static bool IsSameOrigin(Uri left, Uri right) =>
        string.Equals(BuildOrigin(left), BuildOrigin(right), StringComparison.Ordinal);

    private static string BuildOrigin(Uri uri)
    {
        var scheme = uri.Scheme.ToLowerInvariant();
        var host = NormalizeHost(uri);
        if (host.Contains(':')) host = "[" + host + "]";
        return scheme + "://" + host + ":" + uri.Port.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }

    private static string NormalizeHost(Uri uri)
    {
        var host = uri.IdnHost.Trim();
        if (host.StartsWith('[') && host.EndsWith(']')) host = host[1..^1];
        return host.TrimEnd('.').ToLowerInvariant();
    }

    private static bool TryValidateBaseUri(string? baseUrl, out Uri uri, out string? error)
    {
        uri = null!;
        error = null;
        if (string.IsNullOrWhiteSpace(baseUrl))
        {
            error = "baseUrl 不能为空。";
            return false;
        }

        var text = baseUrl.Trim();
        if (text.Length > MaxBaseUrlChars || text.Any(char.IsWhiteSpace))
        {
            error = "baseUrl 必须是不超过 300 个字符且不含空白的 http(s) 地址。";
            return false;
        }

        if (text.Contains('?') || text.Contains('#') || text.Contains('@'))
        {
            error = "baseUrl 不能包含查询参数、片段或用户信息。";
            return false;
        }

        if (!Uri.TryCreate(text, UriKind.Absolute, out var parsed)
            || (parsed.Scheme != Uri.UriSchemeHttps && parsed.Scheme != Uri.UriSchemeHttp))
        {
            error = "baseUrl 必须是 http(s) 地址。";
            return false;
        }

        if (parsed.UserInfo.Length > 0 || parsed.Query.Length > 0 || parsed.Fragment.Length > 0)
        {
            error = "baseUrl 不能包含查询参数、片段或用户信息。";
            return false;
        }

        var host = NormalizeHost(parsed);
        if (host.Length == 0)
        {
            error = "baseUrl 缺少主机名。";
            return false;
        }

        if (parsed.Scheme == Uri.UriSchemeHttp && host is not ("localhost" or "127.0.0.1" or "::1"))
        {
            error = "baseUrl 必须使用 https://；仅 localhost、127.0.0.1 和 [::1] 允许 http://。";
            return false;
        }

        if (parsed.Port is < 1 or > 65535)
        {
            error = "baseUrl 端口无效。";
            return false;
        }

        uri = parsed;
        return true;
    }
}
