using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// Result of <c>latex.status</c> (M3.1). The core resolves Tectonic from
/// <c>SCIARK_TECTONIC</c> or the PATH and reports the cache directory it would use. When
/// <see cref="Available"/> is false, <see cref="Reason"/> explains why (for example the
/// desktop-only Android build) and the client must keep the source editor usable.
/// </summary>
public sealed class LatexStatus
{
    [JsonPropertyName("available")]
    public bool Available { get; set; }

    [JsonPropertyName("engine")]
    public string? Engine { get; set; }

    [JsonPropertyName("binary")]
    public string? Binary { get; set; }

    [JsonPropertyName("cacheDir")]
    public string? CacheDir { get; set; }

    [JsonPropertyName("reason")]
    public string? Reason { get; set; }
}

/// <summary>One parsed <c>main.tex:&lt;line&gt;:</c> error from a failed compilation.</summary>
public sealed class LatexCompileError
{
    [JsonPropertyName("line")]
    public int? Line { get; set; }

    [JsonPropertyName("message")]
    public string? Message { get; set; }

    [JsonIgnore]
    public string DisplayLine => Line is null ? Message ?? "未知错误" : $"第 {Line} 行：{Message}";
}

/// <summary>
/// Result of <c>latex.compile</c> (M3.1). A LaTeX failure is still an <c>ok:true</c> transport
/// with <see cref="Compiled"/> false, a log and parsed errors; only engine/timeout problems are
/// transport errors. <see cref="PdfBase64"/> can be several megabytes, so callers should write it
/// straight to a temporary file instead of binding it to UI state.
/// </summary>
public sealed class LatexCompileResult
{
    [JsonPropertyName("compiled")]
    public bool Compiled { get; set; }

    [JsonPropertyName("engine")]
    public string? Engine { get; set; }

    [JsonPropertyName("pdfBase64")]
    public string? PdfBase64 { get; set; }

    [JsonPropertyName("log")]
    public string? Log { get; set; }

    [JsonPropertyName("errors")]
    public List<LatexCompileError>? Errors { get; set; }

    [JsonPropertyName("durationMs")]
    public long? DurationMs { get; set; }
}
