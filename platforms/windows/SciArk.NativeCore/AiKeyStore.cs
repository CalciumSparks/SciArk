using System.Security.Cryptography;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>
/// Windows DPAPI storage for the AI API key. The key is encrypted with
/// <see cref="DataProtectionScope.CurrentUser"/> and written to <c>ai-key.bin</c>; it never appears
/// in <c>settings.json</c>, logs, screenshots or the repository.
///
/// Candidate locations mirror the campus session file: <c>%LOCALAPPDATA%\SciArk</c>, the configured
/// data directory, then <c>%TEMP%\SciArk</c>. Loading uses the first existing file; saving writes
/// the first writable location (and removes stale copies); clearing deletes every candidate.
/// </summary>
public static class AiKeyStore
{
    private const string KeyFileName = "ai-key.bin";
    private const int MaxKeyLength = 8192;

    /// <summary>Additional entropy so the ciphertext is bound to this application, not just the user.</summary>
    private static readonly byte[] Entropy = Encoding.UTF8.GetBytes("SciArk.AI.Key.v1");

    /// <summary>Primary location: <c>%LOCALAPPDATA%\SciArk\ai-key.bin</c>.</summary>
    public static string KeyFilePath => Path.Combine(CampusSessionStore.SessionDirectory, KeyFileName);

    public static string DescribeStorage() => "DPAPI · CurrentUser";

    /// <summary>
    /// Candidate files in preference order. This deliberately mirrors
    /// <see cref="CampusSessionStore.SessionFileCandidates"/> without changing that type's behavior.
    /// </summary>
    public static IReadOnlyList<string> KeyFileCandidates()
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
                path = Path.Combine(directory, KeyFileName);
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

    /// <summary>True when a protected key file exists in any candidate location.</summary>
    public static bool HasKey => FindExistingFile() is not null;

    /// <summary>The first candidate file that exists, or null.</summary>
    public static string? FindExistingFile()
    {
        try
        {
            foreach (var candidate in KeyFileCandidates())
            {
                if (File.Exists(candidate))
                {
                    return candidate;
                }
            }
        }
        catch (Exception)
        {
            // Probing must never throw; the UI treats an unreadable store as "no key".
        }

        return null;
    }

    /// <summary>
    /// Encrypts and saves <paramref name="key"/>. When <paramref name="filePath"/> is omitted the
    /// first writable candidate wins and stale copies in the other candidates are removed.
    /// </summary>
    public static bool TrySave(string key, out string? error, string? filePath = null)
    {
        error = null;
        var normalized = (key ?? string.Empty).Trim();
        if (normalized.Length == 0)
        {
            error = "API 密钥为空，未保存。";
            return false;
        }

        if (normalized.Length > MaxKeyLength || normalized.Any(char.IsControl))
        {
            error = "API 密钥格式无效（过长或包含控制字符），未保存。";
            return false;
        }

        if (!OperatingSystem.IsWindows())
        {
            error = "DPAPI 仅在 Windows 上可用，密钥未保存。";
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
            // Do not include the key (or ciphertext) in the message.
            error = $"加密 API 密钥失败：{ex.Message}";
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
        foreach (var candidate in KeyFileCandidates())
        {
            if (TryWriteProtected(ciphertext, candidate, out _))
            {
                RemoveOtherCopies(candidate);
                return true;
            }

            attempted.Add(candidate);
        }

        error = "保存 API 密钥失败：无法写入任何候选位置（" + string.Join("；", attempted) + "）。";
        return false;
    }

    /// <summary>
    /// Loads and decrypts the first existing key file. Returns true with a null
    /// <paramref name="key"/> when no key has been saved.
    /// </summary>
    public static bool TryLoad(out string? key, out string? error, string? filePath = null)
    {
        key = null;
        error = null;

        var path = string.IsNullOrWhiteSpace(filePath) ? FindExistingFile() : filePath;
        if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
        {
            return true;
        }

        if (!OperatingSystem.IsWindows())
        {
            error = "DPAPI 仅在 Windows 上可用，无法读取密钥。";
            return false;
        }

        try
        {
            var ciphertext = File.ReadAllBytes(path);
            var plaintext = ProtectedData.Unprotect(ciphertext, Entropy, DataProtectionScope.CurrentUser);
            try
            {
                key = Encoding.UTF8.GetString(plaintext);
            }
            finally
            {
                CryptographicOperations.ZeroMemory(plaintext);
            }

            if (string.IsNullOrWhiteSpace(key))
            {
                key = null;
                error = "本机保存的 API 密钥为空或无法识别。";
                return false;
            }

            return true;
        }
        catch (CryptographicException)
        {
            error = "无法解密本机保存的 API 密钥（可能由其他 Windows 用户保存或文件已损坏）。";
            return false;
        }
        catch (IOException ex)
        {
            error = $"读取本机 API 密钥失败：{ex.Message}";
            return false;
        }
        catch (UnauthorizedAccessException ex)
        {
            error = $"没有权限读取本机 API 密钥：{ex.Message}";
            return false;
        }
    }

    /// <summary>Deletes every candidate key file. Best effort, but reports failures.</summary>
    public static bool TryClear(out string? error)
    {
        error = null;
        var failures = new List<string>();
        foreach (var candidate in KeyFileCandidates())
        {
            if (File.Exists(candidate) && !TryDeleteFile(candidate, out var deleteError))
            {
                failures.Add($"{candidate}：{deleteError}");
            }
        }

        if (failures.Count > 0)
        {
            error = "清除 API 密钥未完全成功（" + string.Join("；", failures) + "）。";
            return false;
        }

        return true;
    }

    /// <summary>Deletes one explicit key file (used by tests and probes).</summary>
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
        catch (IOException ex)
        {
            error = ex.Message;
            return false;
        }
        catch (UnauthorizedAccessException ex)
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

    private static void RemoveOtherCopies(string keepPath)
    {
        foreach (var candidate in KeyFileCandidates())
        {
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
                // A stale copy would still decrypt with the same user; leaving it is harmless.
            }
        }
    }
}
