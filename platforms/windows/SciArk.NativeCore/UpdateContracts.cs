// ---------------------------------------------------------------------------
// M5.1 发布清单与更新检查（契约仍是 1，见 protocol/native-core-v1.md 的
// "M5 additions"）。core 只读取清单并比较版本：不下载、不安装、不启动安装器。
// 这里只描述线上形状和展示用的派生值；版本比较与校验都不在客户端重复实现。
// ---------------------------------------------------------------------------

using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary><c>app.updateSettings</c> / <c>app.saveUpdateSettings</c> 的返回信封。</summary>
public sealed class UpdateSettingsResult
{
    [JsonPropertyName("settings")]
    public UpdateSettings? Settings { get; set; }
}

/// <summary>
/// settings.json → update 的非机密形状。空 <see cref="ManifestUrl"/> 表示未配置更新源；
/// 地址可以是 http(s) URL，也可以是本机绝对路径，上限 500 个字符。
/// </summary>
public sealed class UpdateSettings
{
    /// <summary>契约上限（protocol/native-core-v1.md → M5 additions）。</summary>
    public const int MaxManifestUrlLength = 500;

    [JsonPropertyName("manifestUrl")]
    public string? ManifestUrl { get; set; }

    /// <summary>去掉首尾空白后的地址；空字符串表示"未配置"，保存时按这个值发送。</summary>
    [JsonIgnore]
    public string NormalizedManifestUrl => (ManifestUrl ?? string.Empty).Trim();

    public static UpdateSettings CreateDefault() => new() { ManifestUrl = string.Empty };

    public UpdateSettings Clone() => new() { ManifestUrl = ManifestUrl };
}

/// <summary>清单里的一个平台构建（<c>assets.&lt;platform&gt;</c>）；清单可以不带该平台。</summary>
public sealed class UpdateAsset
{
    [JsonPropertyName("file")]
    public string? File { get; set; }

    [JsonPropertyName("bytes")]
    public long? Bytes { get; set; }

    [JsonPropertyName("sha256")]
    public string? Sha256 { get; set; }

    /// <summary>人读的文件大小；未知时是破折号。</summary>
    [JsonIgnore]
    public string SizeLabel => FormatBytes(Bytes);

    public static string FormatBytes(long? bytes)
    {
        if (bytes is not { } value || value < 0)
        {
            return "—";
        }

        if (value < 1024)
        {
            return $"{value} B";
        }

        if (value < 1024L * 1024)
        {
            return $"{value / 1024.0:0.0} KB";
        }

        if (value < 1024L * 1024 * 1024)
        {
            return $"{value / (1024.0 * 1024):0.0} MB";
        }

        return $"{value / (1024.0 * 1024 * 1024):0.00} GB";
    }
}

/// <summary>
/// <c>app.checkUpdate</c> 的结果。<see cref="Available"/> 是 core 的裁决
/// （<c>latest &gt; current</c>，后缀只用于打平），客户端只负责展示，不自行比较版本。
/// </summary>
public sealed class UpdateCheckResult
{
    [JsonPropertyName("current")]
    public string? Current { get; set; }

    [JsonPropertyName("latest")]
    public string? Latest { get; set; }

    [JsonPropertyName("available")]
    public bool Available { get; set; }

    [JsonPropertyName("channel")]
    public string? Channel { get; set; }

    [JsonPropertyName("notes")]
    public string? Notes { get; set; }

    [JsonPropertyName("asset")]
    public UpdateAsset? Asset { get; set; }

    [JsonPropertyName("checkedAt")]
    public string? CheckedAt { get; set; }

    /// <summary>结果面板的第一行：有新版本或已是最新，当前与清单版本都在。</summary>
    [JsonIgnore]
    public string VersionLine => Available
        ? $"有新版本：当前 {DisplayVersion(Current)} → 清单 {DisplayVersion(Latest)}"
        : $"已是最新：当前 {DisplayVersion(Current)} · 清单 {DisplayVersion(Latest)}";

    private static string DisplayVersion(string? version) =>
        string.IsNullOrWhiteSpace(version) ? "未知" : version.Trim();
}

/// <summary>更新契约的离线解析与探针共用的序列化选项（camelCase，大小写不敏感）。</summary>
public static class UpdateJson
{
    public static readonly JsonSerializerOptions Options = new()
    {
        PropertyNameCaseInsensitive = true,
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
    };
}
