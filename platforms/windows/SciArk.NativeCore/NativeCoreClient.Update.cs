// ---------------------------------------------------------------------------
// M5.1 更新源与只读更新检查：app.updateSettings / app.saveUpdateSettings /
// app.checkUpdate。方法名区分大小写，与 core 的 dispatch 一一对应。
//
// 客户端不做版本比较：available 由 core 依 SemVer 判断后下发；这里只负责
// 参数整形（trim、上限、省略空平台）和结果透传。部署中的 0.14.0 内核会以
// unknown_method 拒绝这三个方法，调用方用 NativeCoreClient.IsOlderCore 转成提示。
// ---------------------------------------------------------------------------

namespace SciArk.NativeCore;

public sealed partial class NativeCoreClient
{
    /// <summary>
    /// 读取已保存的更新源（<c>app.updateSettings</c>，core 0.15.0）。返回 core 存储的形状，
    /// 未配置时是空字符串而不是 null。
    /// </summary>
    public UpdateSettings GetUpdateSettings()
    {
        var result = Invoke<UpdateSettingsResult>("app.updateSettings");
        return result.Settings?.Clone() ?? UpdateSettings.CreateDefault();
    }

    /// <summary>
    /// 保存更新源（<c>app.saveUpdateSettings</c>，core 0.15.0）。<paramref name="manifestUrl"/>
    /// 允许为空——空表示清除更新源；首尾空白由客户端先去掉，长度上限 500 由契约规定。
    /// </summary>
    public UpdateSettings SaveUpdateSettings(string? manifestUrl)
    {
        var normalized = (manifestUrl ?? string.Empty).Trim();
        if (normalized.Length > UpdateSettings.MaxManifestUrlLength)
        {
            throw new ArgumentException(
                $"更新源地址最长 {UpdateSettings.MaxManifestUrlLength} 个字符。",
                nameof(manifestUrl));
        }

        var result = Invoke<UpdateSettingsResult>("app.saveUpdateSettings", new Dictionary<string, object?>
        {
            ["manifestUrl"] = normalized,
        });

        return result.Settings?.Clone()
               ?? throw new NativeCoreInvocationException(0, "核心方法 app.saveUpdateSettings 的返回结果缺少 settings 字段。", string.Empty);
    }

    /// <summary>
    /// 只读更新检查（<c>app.checkUpdate</c>，core 0.15.0）：读取发布清单、比较版本并回报
    /// 当前/最新版本与对应平台的产物。<paramref name="manifestUrl"/> 为空时用已保存的值；
    /// 未配置任何来源时 core 返回 <c>invalid_params</c>。<paramref name="platform"/> 为空表示
    /// 不带平台过滤，此时 <see cref="UpdateCheckResult.Asset"/> 为 null。
    /// </summary>
    public UpdateCheckResult CheckUpdate(string? manifestUrl = null, string? platform = "windows")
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

        return Invoke<UpdateCheckResult>("app.checkUpdate", parameters);
    }

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<UpdateSettings> GetUpdateSettingsAsync(CancellationToken cancellationToken = default) =>
        Task.Run(GetUpdateSettings, cancellationToken);

    /// <summary>UI 调用用的非阻塞包装。</summary>
    public Task<UpdateSettings> SaveUpdateSettingsAsync(string? manifestUrl, CancellationToken cancellationToken = default) =>
        Task.Run(() => SaveUpdateSettings(manifestUrl), cancellationToken);

    /// <summary>UI 调用用的非阻塞包装；检查期间可能等待 10 秒的网络超时。</summary>
    public Task<UpdateCheckResult> CheckUpdateAsync(string? manifestUrl = null, string? platform = "windows",
        CancellationToken cancellationToken = default) =>
        Task.Run(() => CheckUpdate(manifestUrl, platform), cancellationToken);
}
