// ---------------------------------------------------------------------------
// 0.24.0 客户端更新：下载并校验 GitHub Release / 清单给出的 zip 更新包。
//
// 原生核心只读取发布清单并比较版本；下载、大小与 SHA-256 校验全部在客户端完成。
// 更新包先写入 <target>.part，校验通过后才原子改名为目标文件；任何失败都会删除
// 临时文件并抛出带中文原因的 UpdateDownloadException。
// ---------------------------------------------------------------------------

using System.Net;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>下载地址、文件名、仓库短名与路径的纯规则；离线可测，不发起网络请求。</summary>
public static class UpdateDownloadRules
{
    /// <summary>未配置 githubRepo 时 UI 提供的默认仓库。</summary>
    public const string DefaultGithubRepo = "CalciumSparks/SciArk";

    public const int MaxGithubRepoLength = 100;
    public const int MaxAssetFileNameLength = 200;

    /// <summary>
    /// 校验 GitHub 仓库短名（<c>owner/repo</c>）。空字符串允许（表示未配置）；
    /// 返回中文错误说明，合法时返回 null。规则与 core 的 <c>validate_github_repo</c> 一致。
    /// </summary>
    public static string? ValidateGithubRepo(string? raw)
    {
        var repo = (raw ?? string.Empty).Trim();
        if (repo.Length == 0)
        {
            return null;
        }

        if (repo.Length > MaxGithubRepoLength)
        {
            return $"GitHub 仓库需为 owner/repo 形式，最长 {MaxGithubRepoLength} 个字符。";
        }

        var parts = repo.Split('/');
        if (parts.Length != 2 || !IsSafeRepoSegment(parts[0]) || !IsSafeRepoSegment(parts[1]))
        {
            return "GitHub 仓库需为 owner/repo 形式（仅字母、数字与 - _ .，且不能以点开头或结尾）。";
        }

        return null;
    }

    private static bool IsSafeRepoSegment(string part) =>
        part.Length > 0
        && part != "."
        && part != ".."
        && !part.StartsWith('.')
        && !part.EndsWith('.')
        && part.All(ch => char.IsAsciiLetterOrDigit(ch) || ch is '-' or '_' or '.');

    /// <summary>
    /// 允许下载更新包的地址：https（含主机名，不允许 userinfo），或仅指向本机回环的 http
    /// （<c>localhost</c> / <c>127.0.0.1</c> / <c>[::1]</c>，用于离线测试）。
    /// </summary>
    public static bool IsAllowedDownloadUrl(string? url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            return false;
        }

        if (!Uri.TryCreate(url.Trim(), UriKind.Absolute, out var uri))
        {
            return false;
        }

        if (!string.IsNullOrEmpty(uri.UserInfo) || string.IsNullOrEmpty(uri.Host))
        {
            return false;
        }

        if (uri.Scheme.Equals(Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        return uri.Scheme.Equals(Uri.UriSchemeHttp, StringComparison.OrdinalIgnoreCase)
               && IsLoopbackHost(uri);
    }

    private static bool IsLoopbackHost(Uri uri)
    {
        if (uri.Host.Equals("localhost", StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        var host = uri.Host;
        if (host.StartsWith('[') && host.EndsWith(']'))
        {
            host = host[1..^1];
        }

        return IPAddress.TryParse(host, out var address) && IPAddress.IsLoopback(address);
    }

    /// <summary>
    /// 校验清单里的资产文件名：1..200 个字符，不含 <c>/</c>、<c>\</c>、<c>:</c> 或控制字符；
    /// windows 平台要求以 <c>.zip</c> 结尾（不区分大小写）。合法返回 null，否则返回中文原因。
    /// </summary>
    public static string? ValidateAssetFileName(string? fileName, string? platform = "windows")
    {
        var name = (fileName ?? string.Empty).Trim();
        if (name.Length == 0)
        {
            return "更新包文件名不能为空。";
        }

        if (name.Length > MaxAssetFileNameLength)
        {
            return $"更新包文件名最长 {MaxAssetFileNameLength} 个字符。";
        }

        if (name is "." or "..")
        {
            return "更新包文件名无效。";
        }

        foreach (var ch in name)
        {
            if (ch is '/' or '\\' or ':' || char.IsControl(ch))
            {
                return "更新包文件名不能包含路径分隔符、冒号或控制字符。";
            }
        }

        var isWindows = string.Equals(
            string.IsNullOrWhiteSpace(platform) ? "windows" : platform.Trim(),
            "windows",
            StringComparison.OrdinalIgnoreCase);
        if (isWindows && !name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
        {
            return "Windows 更新包必须是 .zip 文件。";
        }

        return null;
    }

    /// <summary>规范化 SHA-256（64 个十六进制字符，小写）；非法时返回 null。</summary>
    public static string? NormalizeSha256(string? raw)
    {
        var value = (raw ?? string.Empty).Trim();
        if (value.Length != 64)
        {
            return null;
        }

        foreach (var ch in value)
        {
            if (!char.IsAsciiHexDigit(ch))
            {
                return null;
            }
        }

        return value.ToLowerInvariant();
    }

    /// <summary>
    /// 把版本号转成单个安全的目录名：仅保留 ASCII 字母、数字、<c>.</c>、<c>-</c>、<c>_</c>，
    /// 其余字符替换为 <c>_</c>，去掉首尾的点并截断到 64 个字符；结果为空时使用 <c>unknown</c>。
    /// 正常的 SemVer（如 <c>0.24.0</c>）原样返回。
    /// </summary>
    public static string SafeVersionDirectory(string? version)
    {
        var trimmed = (version ?? string.Empty).Trim();
        var builder = new StringBuilder(trimmed.Length);
        foreach (var ch in trimmed)
        {
            if (builder.Length >= 64)
            {
                break;
            }

            if (ch is >= '0' and <= '9' or >= 'A' and <= 'Z' or >= 'a' and <= 'z' or '.' or '-' or '_')
            {
                builder.Append(ch);
            }
            else
            {
                builder.Append('_');
            }
        }

        var result = builder.ToString().Trim('.');
        return result.Length == 0 ? "unknown" : result;
    }

    /// <summary>
    /// <paramref name="candidate"/> 是否就是 <paramref name="root"/> 或位于其下（已解析
    /// <c>..</c> 与相对路径，按目录边界比较，避免 <c>app</c> 与 <c>app-evil</c> 误判）。
    /// 路径无法解析时返回 false。
    /// </summary>
    public static bool IsInside(string root, string candidate)
    {
        if (string.IsNullOrWhiteSpace(root) || string.IsNullOrWhiteSpace(candidate))
        {
            return false;
        }

        string fullRoot;
        string fullCandidate;
        try
        {
            fullRoot = Path.TrimEndingDirectorySeparator(Path.GetFullPath(root));
            fullCandidate = Path.TrimEndingDirectorySeparator(Path.GetFullPath(candidate));
        }
        catch (Exception)
        {
            return false;
        }

        if (fullRoot.Length == 0 || fullCandidate.Length == 0)
        {
            return false;
        }

        var comparison = OperatingSystem.IsWindows()
            ? StringComparison.OrdinalIgnoreCase
            : StringComparison.Ordinal;
        if (string.Equals(fullRoot, fullCandidate, comparison))
        {
            return true;
        }

        var prefix = fullRoot.EndsWith(Path.DirectorySeparatorChar)
            ? fullRoot
            : fullRoot + Path.DirectorySeparatorChar;
        return fullCandidate.StartsWith(prefix, comparison);
    }
}

/// <summary>下载进度快照。<see cref="Stage"/> 为 <c>downloading</c> / <c>verifying</c> / <c>verified</c>。</summary>
public sealed class UpdateDownloadProgress
{
    public long DownloadedBytes { get; set; }

    public long TotalBytes { get; set; }

    public string Stage { get; set; } = string.Empty;
}

/// <summary>校验通过并落到目标路径的更新包。</summary>
public sealed class UpdateDownloadResult
{
    public string Path { get; set; } = string.Empty;

    public string Sha256 { get; set; } = string.Empty;

    public long Bytes { get; set; }

    public string Version { get; set; } = string.Empty;

    public string FileName { get; set; } = string.Empty;
}

/// <summary>下载、校验或解压更新包失败；消息始终是可直接展示的中文原因。</summary>
public sealed class UpdateDownloadException : Exception
{
    public UpdateDownloadException(string message)
        : base(message)
    {
    }

    public UpdateDownloadException(string message, Exception innerException)
        : base(message, innerException)
    {
    }
}

/// <summary>
/// 流式下载并校验更新包：大小与 SHA-256 任一不符都会丢弃下载文件，只有全部匹配才写入
/// 目标路径。重定向由 <see cref="SocketsHttpHandler"/> 处理（GitHub Release 会跳转到
/// objects.githubusercontent.com），但最终地址仍必须通过 <see cref="UpdateDownloadRules.IsAllowedDownloadUrl"/>。
/// </summary>
public static class UpdateDownloader
{
    public const long MaxAssetBytes = 1_000_000_000;
    public const string UserAgent = "SciArkUpdater/1";

    private const int BufferSize = 81920;
    private const long ProgressStepBytes = 256 * 1024;
    private const string VerificationFailureMessage =
        "更新包校验失败：大小或 SHA-256 与发布清单不一致，已丢弃下载文件。";

    private static readonly TimeSpan OverallTimeout = TimeSpan.FromMinutes(10);
    private static readonly TimeSpan ConnectTimeout = TimeSpan.FromSeconds(20);

    /// <summary>
    /// 目标文件是否已存在且大小与 SHA-256 都与清单一致；调用方据此跳过重复下载。
    /// 任何读取失败都按"未验证"处理。
    /// </summary>
    public static bool IsVerifiedFile(string? path, long expectedBytes, string expectedSha256)
    {
        if (string.IsNullOrWhiteSpace(path) || expectedBytes is < 1 or > MaxAssetBytes)
        {
            return false;
        }

        var normalized = UpdateDownloadRules.NormalizeSha256(expectedSha256);
        if (normalized is null)
        {
            return false;
        }

        try
        {
            var info = new FileInfo(path);
            if (!info.Exists || info.Length != expectedBytes)
            {
                return false;
            }

            using var stream = new FileStream(
                info.FullName,
                FileMode.Open,
                FileAccess.Read,
                FileShare.Read,
                BufferSize,
                FileOptions.SequentialScan);
            var actual = Convert.ToHexStringLower(SHA256.HashData(stream));
            return string.Equals(actual, normalized, StringComparison.Ordinal);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return false;
        }
    }

    /// <summary>
    /// 下载 <paramref name="url"/> 到 <paramref name="targetPath"/> 并校验大小与 SHA-256。
    /// 写入先落在 <c>&lt;target&gt;.part</c>，成功后原子改名；失败时删除临时文件并抛出
    /// <see cref="UpdateDownloadException"/>。测试可通过 <paramref name="handler"/> 注入传输。
    /// </summary>
    public static async Task<UpdateDownloadResult> DownloadAndVerifyAsync(
        string url,
        long expectedBytes,
        string expectedSha256,
        string targetPath,
        IProgress<UpdateDownloadProgress>? progress = null,
        CancellationToken cancellationToken = default,
        HttpMessageHandler? handler = null,
        string? version = null)
    {
        if (!UpdateDownloadRules.IsAllowedDownloadUrl(url))
        {
            throw new UpdateDownloadException("更新包下载地址无效：只允许 HTTPS（或本机回环测试地址）。");
        }

        if (expectedBytes is < 1 or > MaxAssetBytes)
        {
            throw new UpdateDownloadException(
                $"发布清单中的更新包大小无效（允许 1 至 {MaxAssetBytes} 字节）。");
        }

        var normalizedSha = UpdateDownloadRules.NormalizeSha256(expectedSha256);
        if (normalizedSha is null)
        {
            throw new UpdateDownloadException("发布清单中的 SHA-256 无效：需要 64 个十六进制字符。");
        }

        // GitHub Release 的清单 URL（.../manifest.json）只能检查，不能当更新包下载。
        if (Uri.TryCreate(url.Trim(), UriKind.Absolute, out var parsedUrl)
            && string.Equals(Path.GetFileName(parsedUrl.AbsolutePath), "manifest.json", StringComparison.OrdinalIgnoreCase))
        {
            throw new UpdateDownloadException("下载地址指向发布清单而不是更新包，已拒绝。");
        }

        if (string.IsNullOrWhiteSpace(targetPath))
        {
            throw new UpdateDownloadException("更新包保存路径不能为空。");
        }

        var fileName = Path.GetFileName(targetPath.Trim());
        if (UpdateDownloadRules.ValidateAssetFileName(fileName, "windows") is { } fileNameError)
        {
            throw new UpdateDownloadException($"更新包保存路径无效：{fileNameError}");
        }

        string fullTarget;
        try
        {
            fullTarget = Path.GetFullPath(targetPath);
        }
        catch (Exception ex)
        {
            throw new UpdateDownloadException($"更新包保存路径无效：{ex.Message}", ex);
        }

        var targetName = Path.GetFileName(fullTarget);
        if (string.IsNullOrWhiteSpace(targetName) || targetName is "." or "..")
        {
            throw new UpdateDownloadException("更新包保存路径缺少有效的文件名。");
        }

        if (Directory.Exists(fullTarget))
        {
            throw new UpdateDownloadException("更新包保存路径指向一个目录，而不是文件。");
        }

        var parentDirectory = Path.GetDirectoryName(fullTarget);
        if (string.IsNullOrWhiteSpace(parentDirectory))
        {
            throw new UpdateDownloadException("更新包保存路径缺少上级目录。");
        }

        var partPath = fullTarget + ".part";

        try
        {
            Directory.CreateDirectory(parentDirectory);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new UpdateDownloadException($"无法创建更新包目录：{ex.Message}", ex);
        }

        var uri = new Uri(url.Trim(), UriKind.Absolute);
        var ownsHandler = handler is null;
        HttpMessageHandler effectiveHandler = handler ?? new SocketsHttpHandler
        {
            AllowAutoRedirect = true,
            MaxAutomaticRedirections = 5,
            ConnectTimeout = ConnectTimeout,
            UseCookies = false,
            Credentials = null,
            AutomaticDecompression = DecompressionMethods.None,
        };

        using var http = new HttpClient(effectiveHandler, disposeHandler: ownsHandler)
        {
            Timeout = Timeout.InfiniteTimeSpan,
        };

        using var timeoutCts = new CancellationTokenSource(OverallTimeout);
        using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, timeoutCts.Token);

        var completed = false;
        try
        {
            using var request = new HttpRequestMessage(HttpMethod.Get, uri);
            request.Headers.UserAgent.ParseAdd(UserAgent);

            progress?.Report(new UpdateDownloadProgress
            {
                Stage = "downloading",
                DownloadedBytes = 0,
                TotalBytes = expectedBytes,
            });

            HttpResponseMessage response;
            try
            {
                response = await http
                    .SendAsync(request, HttpCompletionOption.ResponseHeadersRead, linkedCts.Token)
                    .ConfigureAwait(false);
            }
            catch (OperationCanceledException ex) when (cancellationToken.IsCancellationRequested)
            {
                throw new UpdateDownloadException("下载已取消。", ex);
            }
            catch (OperationCanceledException ex)
            {
                throw new UpdateDownloadException("下载超时：10 分钟内未完成更新包下载。", ex);
            }
            catch (HttpRequestException ex)
            {
                throw new UpdateDownloadException($"下载更新包失败：无法连接服务器（{ex.Message}）。", ex);
            }

            using (response)
            {
                var finalUri = response.RequestMessage?.RequestUri ?? uri;
                if (!UpdateDownloadRules.IsAllowedDownloadUrl(finalUri.AbsoluteUri))
                {
                    throw new UpdateDownloadException("更新包下载被重定向到不允许的地址，已拒绝。");
                }

                if (!response.IsSuccessStatusCode)
                {
                    throw new UpdateDownloadException(
                        $"下载更新包失败：服务器返回 HTTP {(int)response.StatusCode}。");
                }

                var contentLength = response.Content.Headers.ContentLength;
                if (contentLength is { } declared && declared != expectedBytes)
                {
                    throw new UpdateDownloadException(VerificationFailureMessage);
                }

                using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
                long received = 0;
                long lastReported = 0;

                try
                {
                    await using var input = await response.Content
                        .ReadAsStreamAsync(linkedCts.Token)
                        .ConfigureAwait(false);
                    await using var output = new FileStream(
                        partPath,
                        FileMode.Create,
                        FileAccess.Write,
                        FileShare.None,
                        BufferSize,
                        FileOptions.Asynchronous | FileOptions.SequentialScan);

                    var buffer = new byte[BufferSize];
                    while (true)
                    {
                        int read;
                        try
                        {
                            read = await input.ReadAsync(buffer.AsMemory(0, BufferSize), linkedCts.Token)
                                .ConfigureAwait(false);
                        }
                        catch (OperationCanceledException ex) when (cancellationToken.IsCancellationRequested)
                        {
                            throw new UpdateDownloadException("下载已取消。", ex);
                        }
                        catch (OperationCanceledException ex)
                        {
                            throw new UpdateDownloadException("下载超时：10 分钟内未完成更新包下载。", ex);
                        }
                        catch (HttpRequestException ex)
                        {
                            throw new UpdateDownloadException($"下载更新包失败：连接中断（{ex.Message}）。", ex);
                        }
                        catch (IOException ex)
                        {
                            throw new UpdateDownloadException($"下载更新包失败：读取响应时出错（{ex.Message}）。", ex);
                        }

                        if (read == 0)
                        {
                            break;
                        }

                        received += read;
                        if (received > expectedBytes)
                        {
                            throw new UpdateDownloadException(VerificationFailureMessage);
                        }

                        hash.AppendData(buffer, 0, read);
                        await output.WriteAsync(buffer.AsMemory(0, read), linkedCts.Token).ConfigureAwait(false);

                        if (received - lastReported >= ProgressStepBytes)
                        {
                            lastReported = received;
                            progress?.Report(new UpdateDownloadProgress
                            {
                                Stage = "downloading",
                                DownloadedBytes = received,
                                TotalBytes = expectedBytes,
                            });
                        }
                    }

                    await output.FlushAsync(linkedCts.Token).ConfigureAwait(false);
                }
                catch (IOException ex)
                {
                    throw new UpdateDownloadException($"无法写入更新包临时文件：{ex.Message}", ex);
                }

                if (received != expectedBytes)
                {
                    throw new UpdateDownloadException(VerificationFailureMessage);
                }

                progress?.Report(new UpdateDownloadProgress
                {
                    Stage = "verifying",
                    DownloadedBytes = received,
                    TotalBytes = expectedBytes,
                });

                var actualSha = Convert.ToHexStringLower(hash.GetHashAndReset());
                if (!string.Equals(actualSha, normalizedSha, StringComparison.Ordinal))
                {
                    throw new UpdateDownloadException(VerificationFailureMessage);
                }

                try
                {
                    File.Move(partPath, fullTarget, overwrite: true);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    throw new UpdateDownloadException($"无法保存已校验的更新包：{ex.Message}", ex);
                }

                completed = true;
                progress?.Report(new UpdateDownloadProgress
                {
                    Stage = "verified",
                    DownloadedBytes = received,
                    TotalBytes = expectedBytes,
                });

                return new UpdateDownloadResult
                {
                    Path = fullTarget,
                    Sha256 = normalizedSha,
                    Bytes = received,
                    Version = (version ?? string.Empty).Trim(),
                    FileName = targetName,
                };
            }
        }
        finally
        {
            if (!completed)
            {
                TryDelete(partPath);
            }
        }
    }

    private static void TryDelete(string path)
    {
        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch (Exception)
        {
            // 清理临时文件是尽力而为；下载失败的原因已经由异常携带。
        }
    }
}
