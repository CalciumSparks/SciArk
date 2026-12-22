// ---------------------------------------------------------------------------
// M5.1 更新源与更新检查：app.updateSettings / app.saveUpdateSettings /
// app.checkUpdate。方法名区分大小写，与 core 的 dispatch 一一对应。
//
// 客户端不做版本比较：available 由 core 依 SemVer 判断后下发；这里只负责
// 参数整形（trim、上限、省略空字段）和结果透传。0.24.0 起支持 GitHub Release
// 来源（githubRepo / source / refresh）与自动更新开关（autoCheck / autoUpdate）。
// 部署中的旧内核会以 unknown_method 拒绝这三个方法，调用方用
// NativeCoreClient.IsOlderCore 转成提示。
// ---------------------------------------------------------------------------

namespace SciArk.NativeCore;

public sealed partial class NativeCoreClient
{
    /// <summary>
    /// 读取已保存的更新设置（<c>app.updateSettings</c>）。返回 core 存储的形状，
    /// 未配置时 manifestUrl / githubRepo 是空字符串，autoCheck / autoUpdate 默认 true。
    /// </summary>
    public UpdateSettings GetUpdateSettings()
    {
        var result = Invoke<UpdateSettingsResult>("app.updateSettings");
        return result.Settings?.Clone() ?? UpdateSettings.CreateDefault();
    }

    /// <summary>
    /// 保存更新设置（<c>app.saveUpdateSettings</c>）。<paramref name="manifestUrl"/>
    /// 允许为空——空表示清除自定义清单；首尾空白由客户端先去掉，长度上限 500 由契约规定。
    /// 其余字段为 null 时不发送（core 保留原值），因此旧的 1 参数调用行为不变。
    /// </summary>
    public UpdateSettings SaveUpdateSettings(
        string? manifestUrl,
        string? githubRepo = null,
        bool? autoCheck = null,
        bool? autoUpdate = null)
    {
        var normalized = (manifestUrl ?? string.Empty).Trim();
        if (normalized.Length > UpdateSettings.MaxManifestUrlLength)
        {
            throw new ArgumentException(
                $"更新源地址最长 {UpdateSettings.MaxManifestUrlLength} 个字符。",
                nameof(manifestUrl));
        }

        var parameters = new Dictionary<string, object?>
        {
            ["manifestUrl"] = normalized,
        };

        var normalizedRepo = (githubRepo ?? string.Empty).Trim();
        if (githubRepo is not null)
        {
            parameters["githubRepo"] = normalizedRepo;
        }

        if (autoCheck is { } autoCheckValue)
        {
            parameters["autoCheck"] = autoCheckValue;
        }

        if (autoUpdate is { } autoUpdateValue)
        {
            parameters["autoUpdate"] = autoUpdateValue;
        }

        return SaveUpdateSettingsCore(parameters);
    }

    /// <summary>
    /// 保存更新设置的可选字段形状：值为 null 的字段不发送，由 core 保留当前值。
    /// </summary>
    public UpdateSettings SaveUpdateSettings(UpdateSettingsRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);

        var parameters = new Dictionary<string, object?>();

        if (request.ManifestUrl is not null)
        {
            var normalized = request.ManifestUrl.Trim();
            if (normalized.Length > UpdateSettings.MaxManifestUrlLength)
            {
                throw new ArgumentException(
                    $"更新源地址最长 {UpdateSettings.MaxManifestUrlLength} 个字符。",
                    nameof(request));
            }

            parameters["manifestUrl"] = normalized;
        }

        if (request.GithubRepo is not null)
        {
            parameters["githubRepo"] = request.GithubRepo.Trim();
        }

        if (request.AutoCheck is { } autoCheck)
        {
            parameters["autoCheck"] = autoCheck;
        }

        if (request.AutoUpdate is { } autoUpdate)
        {
            parameters["autoUpdate"] = autoUpdate;
        }

        return SaveUpdateSettingsCore(parameters);
    }

    private UpdateSettings SaveUpdateSettingsCore(IReadOnlyDictionary<string, object?> parameters)
    {
        var result = Invoke<UpdateSettingsResult>("app.saveUpdateSettings", parameters);

        return result.Settings?.Clone()
               ?? throw new NativeCoreInvocationException(0, "核心方法 app.saveUpdateSettings 的返回结果缺少 settings 字段。", string.Empty);
    }

    /// <summary>
    /// 更新检查（<c>app.checkUpdate</c>）：读取发布清单、比较版本并回报当前/最新版本与
    /// 对应平台的产物。<paramref name="manifestUrl"/> 为空时用已保存的值；<paramref name="source"/>
    /// 是 <c>auto</c>（默认）、<c>manifest</c> 或 <c>github</c>；<paramref name="githubRepo"/>
    /// 覆盖已保存的 GitHub 仓库短名。未配置任何来源时 core 返回 <c>invalid_params</c>。
    /// <paramref name="platform"/> 为空表示不带平台过滤，此时 <see cref="UpdateCheckResult.Asset"/>
    /// 为 null。可选字段为空时不发送。
    /// </summary>
    public UpdateCheckResult CheckUpdate(
        string? manifestUrl = null,
        string? platform = "windows",
        string? source = null,
        bool? refresh = null,
        string? githubRepo = null)
    {
        var parameters = new Dictionary<string, object?>();

        var normalizedUrl = (manifestUrl ?? string.Empty).Trim();
        if (normalizedUrl.Length > UpdateSettings.MaxManifestUrlLength)
        {
            throw new ArgumentException(
                $"更新源地址最长 {UpdateSettings.MaxManifestUrlLength} 个字符。",
                nameof(manifestUrl));
        }

        if (normalizedUrl.Length > 0)
        {
            parameters["manifestUrl"] = normalizedUrl;
        }

        var normalizedPlatform = (platform ?? string.Empty).Trim();
        if (normalizedPlatform.Length > 0)
        {
            parameters["platform"] = normalizedPlatform;
        }

        var normalizedSource = (source ?? string.Empty).Trim();
        if (normalizedSource.Length > 0)
        {
            parameters["source"] = normalizedSource;
        }

        if (refresh is { } refreshValue)
        {
            parameters["refresh"] = refreshValue;
        }

        var normalizedRepo = (githubRepo ?? string.Empty).Trim();
        if (normalizedRepo.Length > 0)
        {
            parameters["githubRepo"] = normalizedRepo;
        }

        return Invoke<UpdateCheckResult>("app.checkUpdate", parameters);
    }

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<UpdateSettings> GetUpdateSettingsAsync(CancellationToken cancellationToken = default) =>
        Task.Run(GetUpdateSettings, cancellationToken);

    /// <summary>UI 调用用的非阻塞包装；只修改 manifestUrl，其余字段保持 core 中的值。</summary>
    public Task<UpdateSettings> SaveUpdateSettingsAsync(string? manifestUrl, CancellationToken cancellationToken = default) =>
        Task.Run(() => SaveUpdateSettings(manifestUrl), cancellationToken);

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<UpdateSettings> SaveUpdateSettingsAsync(UpdateSettingsRequest request, CancellationToken cancellationToken = default) =>
        Task.Run(() => SaveUpdateSettings(request), cancellationToken);

    /// <summary>UI 调用用的非阻塞包装；检查期间可能等待 10 秒的网络超时。</summary>
    public Task<UpdateCheckResult> CheckUpdateAsync(string? manifestUrl = null, string? platform = "windows",
        CancellationToken cancellationToken = default) =>
        Task.Run(() => CheckUpdate(manifestUrl, platform), cancellationToken);

    /// <summary>
    /// UI 调用用的非阻塞包装，支持 source / refresh / githubRepo 覆盖。前五个参数都必填，
    /// 以免与上面的 2 参数重载在省略参数时产生重载歧义。
    /// </summary>
    public Task<UpdateCheckResult> CheckUpdateAsync(
        string? manifestUrl,
        string? platform,
        string? source,
        bool? refresh,
        string? githubRepo,
        CancellationToken cancellationToken = default) =>
        Task.Run(() => CheckUpdate(manifestUrl, platform, source, refresh, githubRepo), cancellationToken);
}
