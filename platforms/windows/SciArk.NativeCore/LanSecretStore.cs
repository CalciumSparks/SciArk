using System.Security.Cryptography;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>
/// Windows DPAPI storage for the per-grant LAN secrets handed out during pairing. Each grant gets
/// its own file <c>lan-secret-&lt;grantId&gt;.bin</c>, encrypted with
/// <see cref="DataProtectionScope.CurrentUser"/>; the secret never appears in
/// <c>settings.json</c>, the SQLite database, logs or the repository.
///
/// Candidate directories mirror <see cref="AiKeyStore"/>: <c>%LOCALAPPDATA%\SciArk\lan</c>, the
/// configured data directory plus <c>\lan</c>, then <c>%TEMP%\SciArk\lan</c>. Loading scans the
/// candidates in order; saving writes the first writable one.
/// </summary>
public static class LanSecretStore
{
    public const string FilePrefix = "lan-secret-";
    public const string FileSuffix = ".bin";
    public const int MaxSecretLength = 512;

    /// <summary>Additional entropy binding the ciphertext to this application, not just the user.</summary>
    private static readonly byte[] Entropy = Encoding.UTF8.GetBytes("SciArk.LAN.Secret.v1");

    public static string DescribeStorage() => "DPAPI · CurrentUser · lan-secret-<grantId>.bin";

    /// <summary>
    /// Grant ids come from the core (UUIDs) and are used in a file name, so they are restricted to
    /// letters, digits, dash and underscore before any path is built.
    /// </summary>
    public static bool IsValidGrantId(string? grantId)
    {
        if (string.IsNullOrWhiteSpace(grantId) || grantId.Length is < 8 or > 64)
        {
            return false;
        }

        foreach (var ch in grantId)
        {
            if (!char.IsAsciiLetterOrDigit(ch) && ch is not ('-' or '_'))
            {
                return false;
            }
        }

        return true;
    }

    public static string FileNameFor(string grantId) => FilePrefix + grantId + FileSuffix;

    /// <summary>Candidate directories in preference order.</summary>
    public static IReadOnlyList<string> CandidateDirectories()
    {
        var candidates = new List<string>();

        void Add(string? directory)
        {
            if (string.IsNullOrWhiteSpace(directory))
            {
                return;
            }

            string path;
            try
            {
                path = Path.Combine(directory, "lan");
            }
            catch (ArgumentException)
            {
                return;
            }

            foreach (var existing in candidates)
            {
                if (string.Equals(existing, path, StringComparison.OrdinalIgnoreCase))
                {
                    return;
                }
            }

            candidates.Add(path);
        }

        Add(CampusSessionStore.SessionDirectory);

        try
        {
            Add(DataDirectoryPreference.DescribeCurrentTarget().DataDir);
        }
        catch
        {
            // A missing preference file is not an error: the primary location is still tried first.
        }

        Add(Path.Combine(Path.GetTempPath(), "SciArk"));
        return candidates;
    }

    /// <summary>Primary path: <c>%LOCALAPPDATA%\SciArk\lan\lan-secret-&lt;grantId&gt;.bin</c>.</summary>
    public static string FilePathFor(string grantId) =>
        Path.Combine(CandidateDirectories()[0], FileNameFor(grantId));

    /// <summary>True when a protected secret file exists in any candidate directory.</summary>
    public static bool HasSecret(string grantId) => FindExistingFile(grantId) is not null;

    public static string? FindExistingFile(string grantId)
    {
        if (!IsValidGrantId(grantId))
        {
            return null;
        }

        try
        {
            foreach (var directory in CandidateDirectories())
            {
                var candidate = Path.Combine(directory, FileNameFor(grantId));
                if (File.Exists(candidate))
                {
                    return candidate;
                }
            }
        }
        catch (Exception)
        {
            // Probing must never throw; an unreadable store reads as "no secret".
        }

        return null;
    }

    /// <summary>Grant ids that already have a protected secret on this machine (diagnostics only).</summary>
    public static IReadOnlyList<string> ListStoredGrantIds()
    {
        var ids = new List<string>();
        try
        {
            foreach (var directory in CandidateDirectories())
            {
                if (!Directory.Exists(directory))
                {
                    continue;
                }

                foreach (var file in Directory.EnumerateFiles(directory, FilePrefix + "*" + FileSuffix))
                {
                    var name = Path.GetFileName(file);
                    if (name.Length <= FilePrefix.Length + FileSuffix.Length)
                    {
                        continue;
                    }

                    var id = name[FilePrefix.Length..^FileSuffix.Length];
                    if (IsValidGrantId(id) && !ids.Contains(id, StringComparer.Ordinal))
                    {
                        ids.Add(id);
                    }
                }
            }
        }
        catch (Exception)
        {
            // Diagnostics only.
        }

        return ids;
    }

    /// <summary>
    /// Encrypts and stores the base64 secret for one grant. When <paramref name="filePath"/> is
    /// omitted the first writable candidate directory wins.
    /// </summary>
    public static bool TrySave(string grantId, string secret, out string? error, string? filePath = null)
    {
        error = null;

        if (!IsValidGrantId(grantId))
        {
            error = "授权编号格式无效，密钥未保存。";
            return false;
        }

        var normalized = (secret ?? string.Empty).Trim();
        if (!LanSecrets.IsWellFormed(normalized))
        {
            error = "LAN 密钥必须是 base64 编码的 16..128 字节随机值，未保存。";
            return false;
        }

        if (normalized.Length > MaxSecretLength || normalized.Any(char.IsControl))
        {
            error = "LAN 密钥格式无效（过长或包含控制字符），未保存。";
            return false;
        }

        if (!OperatingSystem.IsWindows())
        {
            error = "DPAPI 仅在 Windows 上可用，LAN 密钥未保存。";
            return false;
        }

        byte[] plaintext = Encoding.UTF8.GetBytes(normalized);
        byte[] ciphertext;
        try
        {
            ciphertext = ProtectedData.Protect(plaintext, Entropy, DataProtectionScope.CurrentUser);
        }
        catch (CryptographicException ex)
        {
            error = $"加密 LAN 密钥失败：{ex.Message}";
            return false;
        }
        finally
        {
            CryptographicOperations.ZeroMemory(plaintext);
        }

        if (!string.IsNullOrWhiteSpace(filePath))
        {
            return TryWriteProtected(ciphertext, filePath, out error);
        }

        var attempted = new List<string>();
        foreach (var directory in CandidateDirectories())
        {
            var candidate = Path.Combine(directory, FileNameFor(grantId));
            if (TryWriteProtected(ciphertext, candidate, out _))
            {
                RemoveOtherCopies(grantId, candidate);
                return true;
            }

            attempted.Add(candidate);
        }

        error = "保存 LAN 密钥失败：无法写入任何候选位置（" + string.Join("；", attempted) + "）。";
        return false;
    }

    /// <summary>
    /// Loads and decrypts the secret for one grant. Returns true with a null secret when no file
    /// exists, so callers can distinguish "not paired" from a decryption failure.
    /// </summary>
    public static bool TryLoad(string grantId, out string? secret, out string? error, string? filePath = null)
    {
        secret = null;
        error = null;

        if (!IsValidGrantId(grantId))
        {
            error = "授权编号格式无效，无法读取密钥。";
            return false;
        }

        var path = string.IsNullOrWhiteSpace(filePath) ? FindExistingFile(grantId) : filePath;
        if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
        {
            return true;
        }

        if (!OperatingSystem.IsWindows())
        {
            error = "DPAPI 仅在 Windows 上可用，无法读取 LAN 密钥。";
            return false;
        }

        try
        {
            var ciphertext = File.ReadAllBytes(path);
            var plaintext = ProtectedData.Unprotect(ciphertext, Entropy, DataProtectionScope.CurrentUser);
            try
            {
                secret = Encoding.UTF8.GetString(plaintext);
            }
            finally
            {
                CryptographicOperations.ZeroMemory(plaintext);
            }

            if (!LanSecrets.IsWellFormed(secret))
            {
                secret = null;
                error = "本机保存的 LAN 密钥为空或无法识别。";
                return false;
            }

            return true;
        }
        catch (CryptographicException)
        {
            error = "无法解密本机保存的 LAN 密钥（可能由其他 Windows 用户保存或文件已损坏）。";
            return false;
        }
        catch (IOException ex)
        {
            error = $"读取本机 LAN 密钥失败：{ex.Message}";
            return false;
        }
        catch (UnauthorizedAccessException ex)
        {
            error = $"没有权限读取本机 LAN 密钥：{ex.Message}";
            return false;
        }
    }

    /// <summary>Deletes one grant's secret from every candidate directory (used by revoke and tests).</summary>
    public static bool TryDelete(string grantId, out string? error)
    {
        error = null;
        if (!IsValidGrantId(grantId))
        {
            error = "授权编号格式无效。";
            return false;
        }

        var failures = new List<string>();
        foreach (var directory in CandidateDirectories())
        {
            var candidate = Path.Combine(directory, FileNameFor(grantId));
            try
            {
                if (File.Exists(candidate))
                {
                    File.Delete(candidate);
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                failures.Add($"{candidate}：{ex.Message}");
            }
        }

        if (failures.Count > 0)
        {
            error = "删除 LAN 密钥未完全成功（" + string.Join("；", failures) + "）。";
            return false;
        }

        return true;
    }

    /// <summary>Deletes one explicit file (used by probes and tests).</summary>
    public static bool TryDeleteFile(string path, out string? error)
    {
        error = null;
        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }

            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            error = ex.Message;
            return false;
        }
    }

    private static bool TryWriteProtected(byte[] ciphertext, string path, out string? error)
    {
        error = null;
        var tempPath = path + ".tmp";
        try
        {
            var directory = Path.GetDirectoryName(path);
            if (!string.IsNullOrWhiteSpace(directory))
            {
                Directory.CreateDirectory(directory);
            }

            File.WriteAllBytes(tempPath, ciphertext);
            File.Move(tempPath, path, overwrite: true);
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            error = ex.Message;
            try
            {
                if (File.Exists(tempPath))
                {
                    File.Delete(tempPath);
                }
            }
            catch
            {
                // Best effort cleanup of the temporary ciphertext file.
            }

            return false;
        }
    }

    private static void RemoveOtherCopies(string grantId, string keepPath)
    {
        foreach (var directory in CandidateDirectories())
        {
            var candidate = Path.Combine(directory, FileNameFor(grantId));
            if (string.Equals(candidate, keepPath, StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }

            try
            {
                if (File.Exists(candidate))
                {
                    File.Delete(candidate);
                }
            }
            catch
            {
                // A stale copy still decrypts with the same user; leaving it is harmless.
            }
        }
    }
}
