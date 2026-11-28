// ---------------------------------------------------------------------------
// M4.2 计算任务：产物目录扫描。
//
// 进程结束后扫描 artifactsDir，把文件按「相对产物目录、'/' 分隔」的路径报告给
// core（name 1..300 字符、bytes 0..1e12、最多 200 项，按名称排序）。
// 任务日志 job.log 写在任务目录里，属于运行记录而不是产物，扫描时排除。
// ---------------------------------------------------------------------------

namespace SciArk.NativeCore;

public static class JobArtifactScanner
{
    /// <summary>
    /// 扫描 <paramref name="directory"/> 下的全部文件。目录不存在时返回空列表（任务没产出东西是正常情况）。
    /// </summary>
    public static List<JobArtifact> Scan(string? directory, string? excludeRelativePath = JobPaths.LogFileName,
        int maxItems = JobLimits.MaxArtifacts)
    {
        var artifacts = new List<JobArtifact>();
        if (string.IsNullOrWhiteSpace(directory) || !Directory.Exists(directory))
        {
            return artifacts;
        }

        if (maxItems is < 1 or > JobLimits.MaxArtifacts)
        {
            maxItems = JobLimits.MaxArtifacts;
        }

        var excluded = (excludeRelativePath ?? string.Empty).Trim().Replace('\\', '/');

        var entries = new List<(string Name, long Bytes)>();
        try
        {
            foreach (var path in Directory.EnumerateFiles(directory, "*", SearchOption.AllDirectories))
            {
                var relative = Path.GetRelativePath(directory, path).Replace('\\', '/');
                if (excluded.Length > 0 && string.Equals(relative, excluded, StringComparison.OrdinalIgnoreCase))
                {
                    continue;
                }

                if (relative.Length > JobLimits.MaxArtifactNameChars)
                {
                    continue;
                }

                long bytes;
                try
                {
                    bytes = new FileInfo(path).Length;
                }
                catch (IOException)
                {
                    continue;
                }
                catch (UnauthorizedAccessException)
                {
                    continue;
                }

                entries.Add((relative, bytes));
            }
        }
        catch (IOException)
        {
            return artifacts;
        }
        catch (UnauthorizedAccessException)
        {
            return artifacts;
        }

        foreach (var (name, bytes) in entries
                     .OrderBy(e => e.Name, StringComparer.OrdinalIgnoreCase)
                     .ThenBy(e => e.Name, StringComparer.Ordinal)
                     .Take(maxItems))
        {
            artifacts.Add(new JobArtifact(name, bytes));
        }

        return artifacts;
    }
}
