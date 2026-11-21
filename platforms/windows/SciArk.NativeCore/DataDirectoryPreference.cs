using System.Text;

namespace SciArk.NativeCore;

/// <summary>
/// Remembers the writable data directory chosen in the storage-recovery screen and translates it
/// into the environment variables the core reads on every call (<c>SCIARK_DATA_DIR</c> /
/// <c>SCIARK_DB_PATH</c>). The preference itself lives under
/// <c>%LOCALAPPDATA%\SciArk\native-data-dir.txt</c>; the core never reads that file.
/// </summary>
public static class DataDirectoryPreference
{
    public const string DataDirectoryVariable = "SCIARK_DATA_DIR";
    public const string DatabasePathVariable = "SCIARK_DB_PATH";
    public const string UserDataVariable = "SCIARK_USER_DATA";
    public const string DatabaseFileName = "sciark.db";

    private const string PreferenceFileName = "native-data-dir.txt";

    /// <summary><c>%LOCALAPPDATA%\SciArk</c>, shared with the app's crash log.</summary>
    public static string PreferenceDirectory => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SciArk");

    /// <summary><c>%LOCALAPPDATA%\SciArk\native-data-dir.txt</c>.</summary>
    public static string PreferenceFilePath => Path.Combine(PreferenceDirectory, PreferenceFileName);

    public static bool HasSavedPreference
    {
        get
        {
            try
            {
                return File.Exists(PreferenceFilePath);
            }
            catch
            {
                return false;
            }
        }
    }

    /// <summary>Reads the persisted directory, or null when nothing (valid) was saved.</summary>
    public static string? LoadSaved()
    {
        try
        {
            if (!File.Exists(PreferenceFilePath))
            {
                return null;
            }

            var text = File.ReadAllText(PreferenceFilePath, Encoding.UTF8).Trim();
            return string.IsNullOrWhiteSpace(text) ? null : Normalize(text);
        }
        catch
        {
            return null;
        }
    }

    /// <summary>Persists a directory. Returns false with a Chinese reason when the file cannot be written.</summary>
    public static bool TrySave(string directory, out string? error)
    {
        try
        {
            var full = Normalize(directory);
            Directory.CreateDirectory(PreferenceDirectory);
            File.WriteAllText(PreferenceFilePath, full, new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
            error = null;
            return true;
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    public static bool TryClear(out string? error)
    {
        try
        {
            if (File.Exists(PreferenceFilePath))
            {
                File.Delete(PreferenceFilePath);
            }

            error = null;
            return true;
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    /// <summary>
    /// Applies a remembered directory to the process environment. Called once at startup, before
    /// the first core call. An explicitly chosen directory wins over externally set variables; the
    /// core resolves paths on every invocation, so no restart is needed after a change.
    /// </summary>
    public static void ApplySaved()
    {
        var saved = LoadSaved();
        if (saved is not null)
        {
            Apply(saved);
        }
    }

    /// <summary>
    /// Points the core at <paramref name="directory"/> (which receives <c>sciark.db</c>). Passing
    /// null/blank clears the app-managed override and falls back to the core's default
    /// (<c>%APPDATA%\SciArk</c>).
    /// </summary>
    public static void Apply(string? directory)
    {
        if (string.IsNullOrWhiteSpace(directory))
        {
            Environment.SetEnvironmentVariable(DataDirectoryVariable, null);
        }
        else
        {
            Environment.SetEnvironmentVariable(DataDirectoryVariable, Normalize(directory));
        }

        // A data directory is a directory-level choice; a stale per-database override must not win.
        Environment.SetEnvironmentVariable(DatabasePathVariable, null);
    }

    /// <summary>Clears both app-managed overrides (used by "恢复默认目录").</summary>
    public static void ResetEnvironment()
    {
        Environment.SetEnvironmentVariable(DataDirectoryVariable, null);
        Environment.SetEnvironmentVariable(DatabasePathVariable, null);
        Environment.SetEnvironmentVariable(UserDataVariable, null);
    }

    /// <summary>
    /// The data directory and database file the core would use right now, derived from the same
    /// precedence as the core (<c>SCIARK_DB_PATH</c> &gt; <c>SCIARK_DATA_DIR</c>/<c>SCIARK_USER_DATA</c>
    /// &gt; <c>%APPDATA%\SciArk</c>). Used when an older core omits <c>error.data</c>.
    /// </summary>
    public static (string DataDir, string DbPath) DescribeCurrentTarget()
    {
        var dbOverride = Environment.GetEnvironmentVariable(DatabasePathVariable);
        if (!string.IsNullOrWhiteSpace(dbOverride))
        {
            var fullDb = Normalize(dbOverride);
            return (Path.GetDirectoryName(fullDb) ?? fullDb, fullDb);
        }

        var dataDir = Environment.GetEnvironmentVariable(DataDirectoryVariable);
        if (string.IsNullOrWhiteSpace(dataDir))
        {
            dataDir = Environment.GetEnvironmentVariable(UserDataVariable);
        }

        if (string.IsNullOrWhiteSpace(dataDir))
        {
            dataDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                "SciArk");
        }

        dataDir = Normalize(dataDir);
        return (dataDir, Path.Combine(dataDir, DatabaseFileName));
    }

    /// <summary>
    /// Verifies that the process can create the directory and write a small probe file in it.
    /// Returns false with a Chinese message suitable for an inline error.
    /// </summary>
    public static bool TryValidateWritable(string directory, out string? error)
    {
        if (string.IsNullOrWhiteSpace(directory))
        {
            error = "没有选择目录。";
            return false;
        }

        string full;
        try
        {
            full = Normalize(directory);
        }
        catch (Exception ex)
        {
            error = $"路径不合法：{ex.Message}";
            return false;
        }

        try
        {
            if (File.Exists(full))
            {
                error = "该路径是一个文件，不是目录。";
                return false;
            }

            Directory.CreateDirectory(full);
            var probe = Path.Combine(full, $".sciark-write-probe-{Guid.NewGuid():N}.tmp");
            File.WriteAllText(probe, "sciark");
            File.Delete(probe);
            error = null;
            return true;
        }
        catch (UnauthorizedAccessException)
        {
            error = "没有写入权限（可能被系统安全策略、OneDrive 或受控文件夹访问拦截）。";
            return false;
        }
        catch (IOException ex)
        {
            error = $"目录不可写：{ex.Message}";
            return false;
        }
        catch (Exception ex)
        {
            error = $"无法写入该目录：{ex.Message}";
            return false;
        }
    }

    private static string Normalize(string path) => Path.GetFullPath(path.Trim());
}
