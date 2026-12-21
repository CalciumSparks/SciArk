using System.Security.Cryptography;
using System.Text;

namespace SciArk.NativeCore;

/// <summary>
/// Per-profile DPAPI (<see cref="DataProtectionScope.CurrentUser"/>) key storage for the model
/// gateway. Files live in <c>%LOCALAPPDATA%\SciArk\model-keys</c> and are addressed by a SHA-256
/// hash of (profileId, normalized scheme+host+port origin), never by raw profile or URL text.
/// The same tuple is mixed into the DPAPI entropy, so moving a profile to another host/scheme/port
/// can neither locate nor decrypt the old key. Changing only the path under the same origin keeps
/// the key. Plaintext byte buffers are cleared after use; this class never logs the key.
/// </summary>
public static class ModelKeyVault
{
    private const int MaxKeyLength = 8192;
    private const int MaxProfileIdLength = 256;

    private const string BindingPrefix = "SciArk.ModelKey.v1\n";

    /// <summary>Dedicated key folder: <c>LocalApplicationData/SciArk/model-keys</c>.</summary>
    public static string KeyDirectory
    {
        get
        {
            // Explicit test/installation override: DPAPI remains user-bound, only the location moves.
            var overrideDirectory = Environment.GetEnvironmentVariable("SCIARK_MODEL_KEY_DIR");
            if (!string.IsNullOrWhiteSpace(overrideDirectory))
            {
                return overrideDirectory.Trim();
            }
            var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            return string.IsNullOrWhiteSpace(local)
                ? string.Empty
                : Path.Combine(local, "SciArk", "model-keys");
        }
    }

    public static string DescribeStorage() => "DPAPI · CurrentUser · profileId + origin";

    /// <summary>Encrypts and stores a key for this profile on the origin of <paramref name="baseUrl"/>.</summary>
    public static bool SaveKey(string profileId, string baseUrl, string apiKey, out string? error)
    {
        error = null;
        var normalized = (apiKey ?? string.Empty).Trim();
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

        if (!TryResolvePath(profileId, baseUrl, out var path, out var entropy, out error)) return false;

        byte[]? plaintext = null;
        byte[]? ciphertext = null;
        string? tempPath = null;
        try
        {
            plaintext = Encoding.UTF8.GetBytes(normalized);
            ciphertext = ProtectedData.Protect(plaintext, entropy, DataProtectionScope.CurrentUser);
            var directory = Path.GetDirectoryName(path);
            if (!string.IsNullOrEmpty(directory)) Directory.CreateDirectory(directory);
            tempPath = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            File.WriteAllBytes(tempPath, ciphertext);
            File.Move(tempPath, path, overwrite: true);
            tempPath = null;
            return true;
        }
        catch (CryptographicException)
        {
            error = "加密模型 API 密钥失败（DPAPI CurrentUser）。";
            return false;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            // Never include the plaintext/ciphertext or key in the diagnostic.
            error = $"保存模型 API 密钥失败：{ex.Message}";
            return false;
        }
        finally
        {
            if (plaintext is not null) CryptographicOperations.ZeroMemory(plaintext);
            if (ciphertext is not null) CryptographicOperations.ZeroMemory(ciphertext);
            CryptographicOperations.ZeroMemory(entropy);
            if (tempPath is not null)
            {
                try
                {
                    if (File.Exists(tempPath)) File.Delete(tempPath);
                }
                catch
                {
                    // Best-effort cleanup of a temporary ciphertext file.
                }
            }
        }
    }

    /// <summary>Convenience overload; inspect <see cref="SaveKey(string, string, string, out string?)"/> for the error text.</summary>
    public static bool SaveKey(string profileId, string baseUrl, string apiKey) =>
        SaveKey(profileId, baseUrl, apiKey, out _);

    /// <summary>
    /// Loads and decrypts the key bound to (profileId, origin(baseUrl)). Returns true with a null
    /// <paramref name="key"/> when no key has been saved for that binding.
    /// </summary>
    public static bool TryLoadKey(string profileId, string baseUrl, out string? key, out string? error)
    {
        key = null;
        error = null;
        if (!TryResolvePath(profileId, baseUrl, out var path, out var entropy, out error)) return false;

        try
        {
            if (!File.Exists(path)) return true;
            if (!OperatingSystem.IsWindows())
            {
                error = "DPAPI 仅在 Windows 上可用，无法读取密钥。";
                return false;
            }

            var ciphertext = File.ReadAllBytes(path);
            byte[]? plaintext = null;
            try
            {
                plaintext = ProtectedData.Unprotect(ciphertext, entropy, DataProtectionScope.CurrentUser);
                var value = Encoding.UTF8.GetString(plaintext).Trim();
                if (value.Length == 0)
                {
                    error = "本机保存的模型 API 密钥为空或无法识别。";
                    return false;
                }

                if (value.Length > MaxKeyLength || value.Any(char.IsControl))
                {
                    error = "本机保存的模型 API 密钥格式无效。";
                    return false;
                }

                key = value;
                return true;
            }
            catch (CryptographicException)
            {
                error = "无法解密本机保存的模型 API 密钥（可能属于其他 Windows 用户、配置来源已变化或文件损坏）。";
                return false;
            }
            finally
            {
                if (plaintext is not null) CryptographicOperations.ZeroMemory(plaintext);
                CryptographicOperations.ZeroMemory(ciphertext);
            }
        }
        catch (IOException ex)
        {
            error = $"读取本机模型 API 密钥失败：{ex.Message}";
            return false;
        }
        catch (UnauthorizedAccessException ex)
        {
            error = $"没有权限读取本机模型 API 密钥：{ex.Message}";
            return false;
        }
        finally
        {
            CryptographicOperations.ZeroMemory(entropy);
        }
    }

    /// <summary>Returns the stored key, or null when absent/unreadable. Use the out-error overload for diagnostics.</summary>
    public static string? TryLoadKey(string profileId, string baseUrl)
    {
        TryLoadKey(profileId, baseUrl, out var key, out _);
        return key;
    }

    /// <summary>Convenience overload discarding the error text (a missing binding still returns true with null key).</summary>
    public static bool TryLoadKey(string profileId, string baseUrl, out string? key) =>
        TryLoadKey(profileId, baseUrl, out key, out _);

    /// <summary>Deletes the key bound to (profileId, origin(baseUrl)); missing files are not an error.</summary>
    public static bool ClearKey(string profileId, string baseUrl, out string? error)
    {
        error = null;
        if (!TryResolvePath(profileId, baseUrl, out var path, out var entropy, out error)) return false;
        try
        {
            if (File.Exists(path)) File.Delete(path);
            return true;
        }
        catch (IOException ex)
        {
            error = $"清除模型 API 密钥失败：{ex.Message}";
            return false;
        }
        catch (UnauthorizedAccessException ex)
        {
            error = $"没有权限清除模型 API 密钥：{ex.Message}";
            return false;
        }
        finally
        {
            CryptographicOperations.ZeroMemory(entropy);
        }
    }

    public static bool ClearKey(string profileId, string baseUrl) => ClearKey(profileId, baseUrl, out _);

    /// <summary>True when a protected key file exists for this exact profile + origin binding.</summary>
    public static bool HasKey(string profileId, string baseUrl)
    {
        if (!TryResolvePath(profileId, baseUrl, out var path, out var entropy, out _)) return false;
        CryptographicOperations.ZeroMemory(entropy);
        return File.Exists(path);
    }

    private static bool TryResolvePath(
        string profileId,
        string baseUrl,
        out string filePath,
        out byte[] entropy,
        out string? error)
    {
        filePath = string.Empty;
        entropy = [];
        error = null;
        if (string.IsNullOrWhiteSpace(profileId))
        {
            error = "profileId 不能为空。";
            return false;
        }

        var normalizedId = profileId.Trim();
        if (normalizedId.Length > MaxProfileIdLength)
        {
            error = "profileId 过长。";
            return false;
        }

        if (!ModelEndpointPolicy.TryNormalizeOrigin(baseUrl, out var origin, out error))
        {
            error ??= "baseUrl 无效。";
            return false;
        }

        var directory = KeyDirectory;
        if (string.IsNullOrWhiteSpace(directory))
        {
            error = "无法定位本机应用数据目录。";
            return false;
        }

        // Length-prefix both parts so arbitrary profile ids cannot collide with the origin.
        var bindingText = $"{BindingPrefix}{normalizedId.Length}:{normalizedId}\n{origin.Length}:{origin}";
        var binding = Encoding.UTF8.GetBytes(bindingText);
        try
        {
            var digest = SHA256.HashData(binding);
            try
            {
                filePath = Path.Combine(directory, Convert.ToHexString(digest).ToLowerInvariant() + ".bin");
            }
            finally
            {
                CryptographicOperations.ZeroMemory(digest);
            }

            entropy = SHA256.HashData(binding);
            return true;
        }
        finally
        {
            CryptographicOperations.ZeroMemory(binding);
        }
    }
}
