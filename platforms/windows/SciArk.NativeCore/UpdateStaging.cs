// ---------------------------------------------------------------------------
// 0.24.0 更新暂存与解压：把校验过的更新包解到
//   %LOCALAPPDATA%\SciArk\updates\<version>\app
// 并写 update-ready.json 记录来源与入口 exe；应用随后启动新 exe 并退出当前进程。
// 解压严格限制在目标目录内（拒绝 ../ 与绝对路径条目），并检查发布包必需文件。
// ---------------------------------------------------------------------------

using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary><c>update-ready.json</c> 的内容：解压完成后的版本、zip 校验值与入口。</summary>
public sealed class UpdateReadyInfo
{
    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("zipSha256")]
    public string ZipSha256 { get; set; } = string.Empty;

    [JsonPropertyName("extractedAt")]
    public string ExtractedAt { get; set; } = string.Empty;

    [JsonPropertyName("appDir")]
    public string AppDir { get; set; } = string.Empty;

    [JsonPropertyName("exePath")]
    public string ExePath { get; set; } = string.Empty;
}

/// <summary><c>update-applied.json</c> 的内容：上次已安装的版本与时间。</summary>
public sealed class UpdateAppliedMarker
{
    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("appliedAt")]
    public string AppliedAt { get; set; } = string.Empty;
}

/// <summary>
/// 更新包暂存目录与安全解压。暂存根目录默认 <c>%LOCALAPPDATA%\SciArk\updates</c>，
/// 可用环境变量 <see cref="UpdateDirectoryVariable"/>（<c>SCIARK_UPDATE_DIR</c>）覆盖（测试用）。
/// </summary>
public static class UpdateStaging
{
    public const string UpdateDirectoryVariable = "SCIARK_UPDATE_DIR";
    public const string ReadyFileName = "update-ready.json";
    public const string AppliedFileName = "update-applied.json";
    public const string AppFolderName = "app";
    public const string ExecutableFileName = "SciArk.WinUI.exe";

    /// <summary>打包脚本产出的 zip 根目录必须具备的文件（见 scripts/package-native.ps1）。</summary>
    public static readonly string[] RequiredFiles =
    [
        ExecutableFileName,
        "SciArk.WinUI.pri",
        "sciark_core.dll",
        "SciArk.WinUI.deps.json",
        "SciArk.WinUI.runtimeconfig.json",
    ];

    /// <summary>暂存根目录：环境变量优先，否则 <c>%LOCALAPPDATA%\SciArk\updates</c>。</summary>
    public static string Root
    {
        get
        {
            var overridePath = Environment.GetEnvironmentVariable(UpdateDirectoryVariable);
            if (!string.IsNullOrWhiteSpace(overridePath))
            {
                return Path.GetFullPath(overridePath.Trim());
            }

            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "SciArk",
                "updates");
        }
    }

    /// <summary>更新包应保存到的路径：<c>&lt;Root&gt;/&lt;version&gt;/&lt;fileName&gt;</c>。</summary>
    public static string TargetPath(string version, string fileName)
    {
        if (UpdateDownloadRules.ValidateAssetFileName(fileName, "windows") is { } error)
        {
            throw new UpdateDownloadException(error);
        }

        var versionDirectory = UpdateDownloadRules.SafeVersionDirectory(version);
        return Path.Combine(Root, versionDirectory, fileName.Trim());
    }

    /// <summary>解压后版本的 app 目录：<c>&lt;root&gt;/&lt;version&gt;/app</c>。</summary>
    public static string AppDirectory(string version, string? destinationRoot = null)
    {
        var root = string.IsNullOrWhiteSpace(destinationRoot) ? Root : Path.GetFullPath(destinationRoot);
        return Path.Combine(root, UpdateDownloadRules.SafeVersionDirectory(version), AppFolderName);
    }

    /// <summary>
    /// 启发式判断当前进程是否正运行在"zip 解压出来的目录"里：<paramref name="baseDirectory"/>
    /// 位于暂存根目录（<see cref="Root"/>，或其下任意版本目录）之下时返回 true。此时无法原地
    /// 替换运行中的程序文件，因此更新总是解压到暂存目录后另起新进程。若显式设置了
    /// <c>SCIARK_APP_DIR</c>，以该目录作为基准判断。
    /// </summary>
    public static bool IsRunningFromZipExtraction(string? baseDirectory = null, string? updatesRoot = null)
    {
        var explicitAppDir = Environment.GetEnvironmentVariable("SCIARK_APP_DIR");
        var dir = !string.IsNullOrWhiteSpace(baseDirectory)
            ? baseDirectory
            : !string.IsNullOrWhiteSpace(explicitAppDir)
                ? explicitAppDir
                : AppContext.BaseDirectory;
        var root = string.IsNullOrWhiteSpace(updatesRoot) ? Root : updatesRoot;
        if (string.IsNullOrWhiteSpace(dir))
        {
            return false;
        }

        if (!UpdateDownloadRules.IsInside(root, dir))
        {
            return false;
        }

        return !string.Equals(
            Path.TrimEndingDirectorySeparator(Path.GetFullPath(dir)),
            Path.TrimEndingDirectorySeparator(Path.GetFullPath(root)),
            StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>
    /// 解压已校验的更新 zip 到 <c>&lt;root&gt;/&lt;version&gt;/app</c>（清空旧内容），校验必需文件
    /// 并写入 <c>update-ready.json</c>。条目若逃逸目标目录或缺少必需文件，抛出
    /// <see cref="UpdateDownloadException"/> 中文说明。
    /// </summary>
    public static UpdateReadyInfo ExtractVerifiedZip(
        string zipPath,
        string version,
        string? destinationRoot = null,
        string? expectedSha256 = null)
    {
        if (string.IsNullOrWhiteSpace(zipPath) || !File.Exists(zipPath))
        {
            throw new UpdateDownloadException("找不到已下载的更新包，请先重新下载。");
        }

        var normalizedVersion = (version ?? string.Empty).Trim();
        if (normalizedVersion.Length == 0)
        {
            throw new UpdateDownloadException("缺少要安装的版本号。");
        }

        var root = string.IsNullOrWhiteSpace(destinationRoot) ? Root : Path.GetFullPath(destinationRoot);
        var versionDirectory = Path.Combine(root, UpdateDownloadRules.SafeVersionDirectory(normalizedVersion));
        var appDirectory = Path.Combine(versionDirectory, AppFolderName);

        if (!UpdateDownloadRules.IsInside(root, appDirectory))
        {
            throw new UpdateDownloadException("更新解压目录不在暂存根目录内，已拒绝。");
        }

        var zipSha = string.Empty;
        try
        {
            zipSha = Convert.ToHexStringLower(SHA256.HashData(File.ReadAllBytes(zipPath)));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new UpdateDownloadException($"无法读取更新包：{ex.Message}", ex);
        }

        var expected = UpdateDownloadRules.NormalizeSha256(expectedSha256);
        if (expected is not null && !string.Equals(zipSha, expected, StringComparison.Ordinal))
        {
            throw new UpdateDownloadException(
                "更新包校验失败：大小或 SHA-256 与发布清单不一致，已丢弃下载文件。");
        }

        try
        {
            if (Directory.Exists(appDirectory))
            {
                Directory.Delete(appDirectory, recursive: true);
            }

            Directory.CreateDirectory(appDirectory);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new UpdateDownloadException($"无法创建更新解压目录：{ex.Message}", ex);
        }

        try
        {
            using var archive = ZipFile.OpenRead(zipPath);
            foreach (var entry in archive.Entries)
            {
                var normalizedName = entry.FullName.Replace('\\', '/');
                if (normalizedName.EndsWith('/'))
                {
                    // 目录条目：去掉尾部斜杠后校验，再按需创建。
                    normalizedName = normalizedName.TrimEnd('/');
                    if (normalizedName.Length > 0)
                    {
                        ValidateZipEntryPath(appDirectory, normalizedName);
                        Directory.CreateDirectory(ResolveEntryPath(appDirectory, normalizedName));
                    }

                    continue;
                }

                if (normalizedName.Length == 0)
                {
                    continue;
                }

                ValidateZipEntryPath(appDirectory, normalizedName);
                var entryPath = ResolveEntryPath(appDirectory, normalizedName);
                if (!UpdateDownloadRules.IsInside(appDirectory, entryPath))
                {
                    throw new UpdateDownloadException("更新包包含不安全的路径，已拒绝解压。");
                }

                var parent = Path.GetDirectoryName(entryPath);
                if (!string.IsNullOrWhiteSpace(parent))
                {
                    Directory.CreateDirectory(parent);
                }

                entry.ExtractToFile(entryPath, overwrite: true);
            }
        }
        catch (UpdateDownloadException)
        {
            TryDeleteDirectory(appDirectory);
            throw;
        }
        catch (InvalidDataException ex)
        {
            TryDeleteDirectory(appDirectory);
            throw new UpdateDownloadException($"更新包不是有效的 zip 文件：{ex.Message}", ex);
        }
        catch (IOException ex)
        {
            TryDeleteDirectory(appDirectory);
            throw new UpdateDownloadException($"解压更新包失败：{ex.Message}", ex);
        }
        catch (UnauthorizedAccessException ex)
        {
            TryDeleteDirectory(appDirectory);
            throw new UpdateDownloadException($"解压更新包失败：没有写入权限（{ex.Message}）。", ex);
        }

        foreach (var required in RequiredFiles)
        {
            var requiredPath = Path.Combine(appDirectory, required);
            if (!File.Exists(requiredPath))
            {
                TryDeleteDirectory(appDirectory);
                throw new UpdateDownloadException($"更新包缺少必需文件 {required}，已放弃安装。");
            }
        }

        var exePath = Path.Combine(appDirectory, ExecutableFileName);
        var info = new UpdateReadyInfo
        {
            Version = normalizedVersion,
            ZipSha256 = expected ?? zipSha,
            ExtractedAt = DateTimeOffset.UtcNow.ToString("O"),
            AppDir = appDirectory,
            ExePath = exePath,
        };

        try
        {
            File.WriteAllText(
                Path.Combine(versionDirectory, ReadyFileName),
                JsonSerializer.Serialize(info, UpdateJson.IndentedOptions));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new UpdateDownloadException($"无法写入更新就绪记录：{ex.Message}", ex);
        }

        return info;
    }

    /// <summary>读取 <c>&lt;version&gt;/update-ready.json</c>；不存在或损坏时返回 null。</summary>
    public static UpdateReadyInfo? ReadReadyInfo(string version, string? destinationRoot = null)
    {
        var root = string.IsNullOrWhiteSpace(destinationRoot) ? Root : Path.GetFullPath(destinationRoot);
        var path = Path.Combine(
            root,
            UpdateDownloadRules.SafeVersionDirectory(version),
            ReadyFileName);
        var info = ReadJson<UpdateReadyInfo>(path);
        if (info is null)
        {
            return null;
        }

        if (!UpdateDownloadRules.IsInside(root, info.AppDir ?? string.Empty)
            || !string.Equals(
                Path.GetFileName(info.ExePath ?? string.Empty),
                ExecutableFileName,
                StringComparison.OrdinalIgnoreCase)
            || !File.Exists(info.ExePath))
        {
            return null;
        }

        return info;
    }

    /// <summary>写入已安装标记（<c>&lt;Root&gt;/update-applied.json</c>）。</summary>
    public static bool TryWriteAppliedMarker(string version, DateTimeOffset appliedAt, out string? error)
    {
        try
        {
            Directory.CreateDirectory(Root);
            var marker = new UpdateAppliedMarker
            {
                Version = (version ?? string.Empty).Trim(),
                AppliedAt = appliedAt.ToString("O"),
            };
            File.WriteAllText(
                Path.Combine(Root, AppliedFileName),
                JsonSerializer.Serialize(marker, UpdateJson.IndentedOptions));
            error = null;
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            error = ex.Message;
            return false;
        }
    }

    /// <summary>读取已安装标记；不存在或损坏时返回 null。</summary>
    public static UpdateAppliedMarker? ReadAppliedMarker()
    {
        return ReadJson<UpdateAppliedMarker>(Path.Combine(Root, AppliedFileName));
    }

    private static void ValidateZipEntryPath(string appDirectory, string normalizedName)
    {
        if (Path.IsPathRooted(normalizedName)
            || normalizedName.StartsWith('/')
            || normalizedName.Contains(':'))
        {
            throw new UpdateDownloadException("更新包包含不安全的绝对路径，已拒绝解压。");
        }

        var segments = normalizedName.Split('/');
        foreach (var segment in segments)
        {
            if (segment.Length == 0 || segment is "." or "..")
            {
                throw new UpdateDownloadException("更新包包含不安全的路径，已拒绝解压。");
            }
        }

        var resolved = Path.GetFullPath(Path.Combine(appDirectory, normalizedName.Replace('/', Path.DirectorySeparatorChar)));
        if (!UpdateDownloadRules.IsInside(appDirectory, resolved))
        {
            throw new UpdateDownloadException("更新包包含不安全的路径，已拒绝解压。");
        }
    }

    private static string ResolveEntryPath(string appDirectory, string normalizedName) =>
        Path.GetFullPath(Path.Combine(appDirectory, normalizedName.Replace('/', Path.DirectorySeparatorChar)));

    private static T? ReadJson<T>(string path)
        where T : class
    {
        try
        {
            if (!File.Exists(path))
            {
                return null;
            }

            return JsonSerializer.Deserialize<T>(File.ReadAllText(path), UpdateJson.Options);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return null;
        }
    }

    private static void TryDeleteDirectory(string path)
    {
        try
        {
            if (Directory.Exists(path))
            {
                Directory.Delete(path, recursive: true);
            }
        }
        catch (Exception)
        {
            // 清理是尽力而为；失败原因已经由抛出给调用方的异常携带。
        }
    }
}
