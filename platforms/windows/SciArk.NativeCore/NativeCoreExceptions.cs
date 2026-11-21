using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>A JSON-level error returned by the core (the transport itself succeeded).</summary>
public sealed class NativeCoreException : Exception
{
    private StorageErrorInfo? _storage;

    public NativeCoreException(string code, string message, string? method = null, JsonElement? data = null)
        : base(message)
    {
        Code = string.IsNullOrWhiteSpace(code) ? "unknown" : code;
        Method = method;
        ErrorData = data;
    }

    /// <summary>Stable machine code from the envelope, for example <c>not_found</c>.</summary>
    public string Code { get; }

    /// <summary>The core method that produced the error, when known.</summary>
    public string? Method { get; }

    /// <summary>
    /// Raw <c>error.data</c> payload, when the core sent one (M2 <c>storage_error</c>). Null for
    /// errors that keep the plain <c>{code,message}</c> shape.
    /// </summary>
    public JsonElement? ErrorData { get; }

    public bool IsStorageError => string.Equals(Code, "storage_error", StringComparison.Ordinal);

    /// <summary>
    /// Parsed structured storage details. Null when this is not a storage error or the core is an
    /// M1 build; use <see cref="DataDirectoryPreference.DescribeCurrentTarget"/> as a fallback.
    /// </summary>
    public StorageErrorInfo? StorageInfo => _storage ??= StorageErrorInfo.TryParse(ErrorData, Message);
}

/// <summary>The native library could not be loaded at all; the UI must degrade gracefully.</summary>
public sealed class NativeCoreUnavailableException : Exception
{
    public NativeCoreUnavailableException(string message, IReadOnlyList<string> searchPaths, Exception? inner = null)
        : base(message, inner)
    {
        SearchPaths = searchPaths;
    }

    /// <summary>Absolute paths that were probed for <c>sciark_core.dll</c>.</summary>
    public IReadOnlyList<string> SearchPaths { get; }
}

/// <summary>The core returned a non-zero transport status (bad request or panic).</summary>
public sealed class NativeCoreInvocationException : Exception
{
    public NativeCoreInvocationException(int status, string message, string? rawResponse, Exception? inner = null)
        : base(message, inner)
    {
        Status = status;
        RawResponse = rawResponse;
    }

    public int Status { get; }
    public string? RawResponse { get; }
}
