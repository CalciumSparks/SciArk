namespace SciArk.NativeCore;

public enum NativeCoreState
{
    /// <summary>No probe has run yet.</summary>
    Unknown = 0,

    /// <summary><c>sciark_core.dll</c> loaded and answered <c>core.version</c>.</summary>
    Ready = 1,

    /// <summary>The library is absent or could not be loaded; show setup instructions.</summary>
    MissingLibrary = 2,

    /// <summary>The library loaded but probe failed for another reason.</summary>
    Failed = 3
}

/// <summary>Snapshot of the native core probe, safe to bind directly from the UI.</summary>
public sealed class NativeCoreStatus
{
    private NativeCoreStatus(
        NativeCoreState state,
        CoreVersionInfo? version,
        string? message,
        IReadOnlyList<string> searchPaths,
        string? libraryPath)
    {
        State = state;
        Version = version;
        Message = message;
        SearchPaths = searchPaths;
        LibraryPath = libraryPath;
    }

    public NativeCoreState State { get; }

    public CoreVersionInfo? Version { get; }

    /// <summary>Human readable reason when the core is not ready.</summary>
    public string? Message { get; }

    /// <summary>Absolute paths probed for <c>sciark_core.dll</c>, in resolution order.</summary>
    public IReadOnlyList<string> SearchPaths { get; }

    public string? LibraryPath { get; }

    public bool IsReady => State == NativeCoreState.Ready;

    public string ShortLabel => State switch
    {
        NativeCoreState.Ready => $"NativeCore {Version?.Version ?? "?"} · contract {Version?.Contract.ToString() ?? "?"}",
        NativeCoreState.MissingLibrary => "NativeCore 未安装",
        NativeCoreState.Failed => "NativeCore 异常",
        _ => "NativeCore 未检测"
    };

    public static NativeCoreStatus Ready(CoreVersionInfo version, string? libraryPath, IReadOnlyList<string> searchPaths) =>
        new(NativeCoreState.Ready, version, null, searchPaths, libraryPath);

    public static NativeCoreStatus Missing(string message, IReadOnlyList<string> searchPaths, string? libraryPath) =>
        new(NativeCoreState.MissingLibrary, null, message, searchPaths, libraryPath);

    public static NativeCoreStatus Failed(string message, IReadOnlyList<string> searchPaths, string? libraryPath) =>
        new(NativeCoreState.Failed, null, message, searchPaths, libraryPath);

    public static NativeCoreStatus Unknown(IReadOnlyList<string> searchPaths) =>
        new(NativeCoreState.Unknown, null, null, searchPaths, null);
}
