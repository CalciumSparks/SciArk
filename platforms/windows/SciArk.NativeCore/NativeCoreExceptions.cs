namespace SciArk.NativeCore;

/// <summary>A JSON-level error returned by the core (the transport itself succeeded).</summary>
public sealed class NativeCoreException : Exception
{
    public NativeCoreException(string code, string message, string? method = null)
        : base(message)
    {
        Code = string.IsNullOrWhiteSpace(code) ? "unknown" : code;
        Method = method;
    }

    /// <summary>Stable machine code from the envelope, for example <c>not_found</c>.</summary>
    public string Code { get; }

    /// <summary>The core method that produced the error, when known.</summary>
    public string? Method { get; }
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
