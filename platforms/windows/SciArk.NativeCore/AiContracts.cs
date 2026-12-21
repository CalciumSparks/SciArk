using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// ---------------------------------------------------------------------------------------------
// M4.1 AI contracts. Everything in this file is pure data: the core persists the non-secret
// settings shape, the client owns the key and the HTTP call. No type here knows a key.
// ---------------------------------------------------------------------------------------------

/// <summary>
/// The non-secret AI configuration shared through <c>settings.json</c> → <c>ai</c>
/// (<c>ai.settings</c> / <c>ai.saveSettings</c>, contract v1). The API key is never part of this
/// object; WinUI keeps it in DPAPI-protected <c>ai-key.bin</c> (see <see cref="AiKeyStore"/>).
/// </summary>
public sealed class AiSettings
{
    public const string DefaultProvider = "tokendance";
    public const string DefaultBaseUrl = TokenDanceOAuth.BaseUrl;
    public const string DefaultModel = TokenDanceOAuth.DefaultChatModel;
    public const double DefaultTemperature = 0.7;
    public const int DefaultMaxTokens = 2048;

    /// <summary>The provider values the contract accepts.</summary>
    public static readonly string[] Providers = ["tokendance", "deepseek", "openai", "custom"];

    [JsonPropertyName("provider")]
    public string Provider { get; set; } = DefaultProvider;

    /// <summary>Provider base URL; the client appends <c>/chat/completions</c>.</summary>
    [JsonPropertyName("baseUrl")]
    public string BaseUrl { get; set; } = DefaultBaseUrl;

    [JsonPropertyName("model")]
    public string Model { get; set; } = DefaultModel;

    [JsonPropertyName("temperature")]
    public double Temperature { get; set; } = DefaultTemperature;

    [JsonPropertyName("maxTokens")]
    public int MaxTokens { get; set; } = DefaultMaxTokens;

    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    public static AiSettings CreateDefault() => new();

    public AiSettings Clone() => new()
    {
        Provider = Provider,
        BaseUrl = BaseUrl,
        Model = Model,
        Temperature = Temperature,
        MaxTokens = MaxTokens,
        Enabled = Enabled,
    };

    public static bool IsKnownProvider(string? provider) =>
        !string.IsNullOrWhiteSpace(provider)
        && Providers.Any(known => string.Equals(known, provider.Trim(), StringComparison.OrdinalIgnoreCase));

    /// <summary>
    /// Trims and clamps a local copy into the contract's shapes. This mirrors the core's validation
    /// so the UI shows what will be stored, but the core still stays authoritative.
    /// </summary>
    public AiSettings Normalize() => new()
    {
        Provider = IsKnownProvider(Provider)
            ? Providers.First(known => string.Equals(known, Provider.Trim(), StringComparison.OrdinalIgnoreCase))
            : DefaultProvider,
        BaseUrl = (BaseUrl ?? string.Empty).Trim().TrimEnd('/'),
        Model = (Model ?? string.Empty).Trim(),
        Temperature = double.IsFinite(Temperature) ? Math.Clamp(Temperature, 0, 2) : DefaultTemperature,
        MaxTokens = Math.Clamp(MaxTokens, 1, 32768),
        Enabled = Enabled,
    };

    /// <summary>
    /// Pre-flight checks for a network call. The core performs the authoritative validation when
    /// saving; this only stops an obviously unusable request before any socket is opened.
    /// </summary>
    public bool TryValidateForRequest(out string? error)
    {
        error = null;
        if (!IsKnownProvider(Provider))
        {
            error = "未知的 AI 服务商。请选择 TokenDance 或兼容服务。";
            return false;
        }

        var baseUrl = (BaseUrl ?? string.Empty).Trim();
        if (baseUrl.Length is 0 or > 300
            || !Uri.TryCreate(baseUrl, UriKind.Absolute, out var uri)
            || (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps))
        {
            error = "baseUrl 必须是 http(s) 地址，且不超过 300 个字符。";
            return false;
        }

        var model = (Model ?? string.Empty).Trim();
        if (model.Length is 0 or > 120)
        {
            error = "model 不能为空，且不超过 120 个字符。";
            return false;
        }

        if (!double.IsFinite(Temperature))
        {
            error = "temperature 必须是 0 到 2 之间的数字。";
            return false;
        }

        return true;
    }
}

/// <summary>Result of <c>ai.settings</c> / <c>ai.saveSettings</c>.</summary>
public sealed class AiSettingsResult
{
    [JsonPropertyName("settings")]
    public AiSettings Settings { get; set; } = AiSettings.CreateDefault();
}

/// <summary>One chat message. The client only sends a single user message today.</summary>
public sealed class AiChatMessage
{
    public AiChatMessage()
    {
    }

    public AiChatMessage(string role, string content)
    {
        Role = role;
        Content = content;
    }

    [JsonPropertyName("role")]
    public string Role { get; set; } = "user";

    [JsonPropertyName("content")]
    public string Content { get; set; } = string.Empty;

    public static AiChatMessage User(string content) => new("user", content);
}

/// <summary>
/// OpenAI-compatible chat request body. The property order here is the order written to the wire:
/// <c>model</c>, <c>messages</c>, <c>temperature</c>, <c>max_tokens</c>, <c>stream</c>.
/// </summary>
public sealed class AiChatRequest
{
    [JsonPropertyName("model")]
    public string Model { get; set; } = string.Empty;

    [JsonPropertyName("messages")]
    public List<AiChatMessage> Messages { get; set; } = new();

    [JsonPropertyName("temperature")]
    public double Temperature { get; set; } = AiSettings.DefaultTemperature;

    [JsonPropertyName("max_tokens")]
    public int MaxTokens { get; set; } = AiSettings.DefaultMaxTokens;

    /// <summary>Always false: the UI renders the whole reply, never a token stream.</summary>
    [JsonPropertyName("stream")]
    public bool Stream { get; set; }
}

/// <summary>Token accounting returned by OpenAI-compatible providers.</summary>
public sealed class AiUsage
{
    [JsonPropertyName("prompt_tokens")]
    public int PromptTokens { get; set; }

    [JsonPropertyName("completion_tokens")]
    public int CompletionTokens { get; set; }

    [JsonPropertyName("total_tokens")]
    public int TotalTokens { get; set; }
}

public sealed class AiChatChoice
{
    [JsonPropertyName("index")]
    public int Index { get; set; }

    [JsonPropertyName("message")]
    public AiChatMessage Message { get; set; } = new();

    [JsonPropertyName("finish_reason")]
    public string? FinishReason { get; set; }
}

/// <summary>Success payload of <c>POST {baseUrl}/chat/completions</c>.</summary>
public sealed class AiChatResponse
{
    [JsonPropertyName("id")]
    public string? Id { get; set; }

    [JsonPropertyName("model")]
    public string? Model { get; set; }

    [JsonPropertyName("choices")]
    public List<AiChatChoice> Choices { get; set; } = new();

    [JsonPropertyName("usage")]
    public AiUsage? Usage { get; set; }
}
