// ---------------------------------------------------------------------------
// M4.2 计算任务：项目目录解析与路径守卫。
//
// core 只保存 scriptPath / artifactsDir 的原始字符串（协议要求 verbatim），
// 真正的绝对路径由桌面端解析：脚本必须落在项目文件夹内，产物目录同样
// 不能逃逸出项目目录，避免任务写到仓库之外。
// ---------------------------------------------------------------------------

namespace SciArk.NativeCore;

public static class JobPaths
{
    /// <summary>任务工作目录的固定子目录名：<c>&lt;项目&gt;/jobs/&lt;jobId&gt;/</c>。</summary>
    public const string JobsFolderName = "jobs";

    /// <summary>每个任务目录里固定写出的日志文件名；扫描产物时排除。</summary>
    public const string LogFileName = "job.log";

    /// <summary>
    /// 解析项目文件夹，规则与 core 的 <c>project_directory</c> 一致：
    /// file_path 是已存在的目录 → 它；是已存在的文件 → 它所在的目录；
    /// 否则落到 <c>&lt;dataDir&gt;/projects/&lt;projectId&gt;</c>。
    /// </summary>
    public static string ResolveProjectDirectory(ProjectSummary project, string dataDir)
    {
        ArgumentNullException.ThrowIfNull(project);
        ArgumentException.ThrowIfNullOrWhiteSpace(dataDir);

        var dataRoot = Normalize(dataDir);

        if (!string.IsNullOrWhiteSpace(project.FilePath))
        {
            var filePath = project.FilePath.Trim();
            if (Directory.Exists(filePath))
            {
                return Normalize(filePath);
            }

            if (File.Exists(filePath))
            {
                var parent = Path.GetDirectoryName(filePath);
                if (!string.IsNullOrEmpty(parent))
                {
                    return Normalize(parent);
                }
            }
        }

        return Path.Combine(dataRoot, "projects", project.Id);
    }

    /// <summary>
    /// 把 <paramref name="scriptPath"/> 解析成项目内的绝对路径。
    /// 绝对路径必须在项目目录内；相对路径按项目目录展开；文件必须存在。
    /// </summary>
    public static bool TryResolveScript(string projectDirectory, string scriptPath, out string scriptFullPath, out string? error)
    {
        scriptFullPath = string.Empty;

        if (string.IsNullOrWhiteSpace(projectDirectory))
        {
            error = "项目目录为空，无法定位脚本。";
            return false;
        }

        if (string.IsNullOrWhiteSpace(scriptPath))
        {
            error = "请选择任务脚本。";
            return false;
        }

        var root = Normalize(projectDirectory);
        var candidate = Path.IsPathRooted(scriptPath)
            ? Normalize(scriptPath)
            : Normalize(Path.Combine(root, scriptPath));

        if (!IsInside(root, candidate))
        {
            error = "脚本必须位于项目文件夹内。";
            return false;
        }

        if (!File.Exists(candidate))
        {
            error = $"脚本不存在：{candidate}";
            return false;
        }

        scriptFullPath = candidate;
        error = null;
        return true;
    }

    /// <summary>任务工作目录：<c>&lt;项目&gt;/jobs/&lt;jobId&gt;</c>。</summary>
    public static string RunDirectory(string projectDirectory, string jobId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectDirectory);
        ArgumentException.ThrowIfNullOrWhiteSpace(jobId);

        var safeId = jobId.Trim();
        if (safeId.IndexOfAny(['/', '\\', ':']) >= 0 || safeId is "." or "..")
        {
            throw new ArgumentException("任务 id 不能包含路径分隔符。", nameof(jobId));
        }

        return Path.Combine(Normalize(projectDirectory), JobsFolderName, safeId);
    }

    /// <summary>协议的默认产物目录（项目相对路径，'/' 分隔）：<c>jobs/&lt;jobId&gt;</c>。</summary>
    public static string DefaultArtifactsRelativePath(string jobId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(jobId);
        return $"{JobsFolderName}/{jobId.Trim()}";
    }

    /// <summary>
    /// 解析产物目录：空值 → 任务目录；相对路径按项目目录展开；绝对路径必须在项目目录内。
    /// 不要求目录已存在（进程结束后可能才被创建）。
    /// </summary>
    public static bool TryResolveArtifactsDirectory(string projectDirectory, string? artifactsDir, string jobId,
        out string artifactsFullPath, out string? error)
    {
        artifactsFullPath = string.Empty;

        if (string.IsNullOrWhiteSpace(projectDirectory))
        {
            error = "项目目录为空，无法定位产物。";
            return false;
        }

        var root = Normalize(projectDirectory);
        string candidate;
        if (string.IsNullOrWhiteSpace(artifactsDir))
        {
            candidate = Path.Combine(root, JobsFolderName, jobId.Trim());
        }
        else if (Path.IsPathRooted(artifactsDir))
        {
            candidate = Normalize(artifactsDir);
        }
        else
        {
            candidate = Normalize(Path.Combine(root, artifactsDir));
        }

        if (!IsInside(root, candidate))
        {
            error = "产物目录必须位于项目文件夹内。";
            return false;
        }

        artifactsFullPath = candidate;
        error = null;
        return true;
    }

    /// <summary>判断 <paramref name="candidate"/> 是否位于 <paramref name="root"/> 之内（含 root 本身）。</summary>
    public static bool IsInside(string root, string candidate)
    {
        if (string.IsNullOrWhiteSpace(root) || string.IsNullOrWhiteSpace(candidate))
        {
            return false;
        }

        var normalizedRoot = Path.TrimEndingDirectorySeparator(Normalize(root));
        var normalizedCandidate = Path.TrimEndingDirectorySeparator(Normalize(candidate));

        if (string.Equals(normalizedRoot, normalizedCandidate, StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        var prefix = normalizedRoot + Path.DirectorySeparatorChar;
        return normalizedCandidate.StartsWith(prefix, StringComparison.OrdinalIgnoreCase)
               || normalizedCandidate.StartsWith(normalizedRoot + Path.AltDirectorySeparatorChar, StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>把绝对路径转成项目相对路径（'/' 分隔），用于界面展示。</summary>
    public static string ToProjectRelative(string projectDirectory, string fullPath)
    {
        if (string.IsNullOrWhiteSpace(projectDirectory) || string.IsNullOrWhiteSpace(fullPath))
        {
            return fullPath ?? string.Empty;
        }

        var root = Normalize(projectDirectory);
        if (!IsInside(root, fullPath))
        {
            return Normalize(fullPath);
        }

        var relative = Path.GetRelativePath(root, Normalize(fullPath));
        return relative.Replace('\\', '/');
    }

    private static string Normalize(string path) => Path.GetFullPath(path.Trim());
}
