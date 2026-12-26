using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;

namespace SciArk.WinUI.Views;

/// <summary>
/// Phase 16 (0.40.0) V2 Hub UI wiring: exposes Plan/SRS/Sandbox, Screening/PRISMA,
/// LaTeX Lint/References/Export, and Deliverables/Privacy/DB Health/Backup/Local Shares
/// directly inside Meridian 2.0 station sub-tabs.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private string ActiveProjectId => _project?.Id ?? string.Empty;

    private string InvokeV2Json(string method, Dictionary<string, object?>? args = null)
    {
        var element = App.Core.Invoke<JsonElement>(method, args ?? new Dictionary<string, object?>());
        return JsonSerializer.Serialize(element, new JsonSerializerOptions { WriteIndented = true });
    }

    private void OnSeedSandboxDemoClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var res = App.Core.Invoke<JsonElement>("sandbox.seedDemo", new Dictionary<string, object?>());
            var title = res.TryGetProperty("title", out var t) ? t.GetString() : "示范课题";
            var pid = res.TryGetProperty("projectId", out var p) ? p.GetString() : string.Empty;
            DeskPlanStatusText.Text = $"已创建离线示范课题：{title}（ID: {pid}）。返回项目库即可打开体验。";
        }
        catch (Exception ex)
        {
            DeskPlanStatusText.Text = $"创建示范课题失败：{ex.Message}";
        }
    }

    private void OnLoadPlanAndPracticeClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var plan = App.Core.Invoke<JsonElement>("plan.list", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            var practice = App.Core.Invoke<JsonElement>("practice.stats", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            var planCount = plan.TryGetProperty("items", out var items) && items.ValueKind == JsonValueKind.Array ? items.GetArrayLength() : 0;
            var totalCards = practice.TryGetProperty("total", out var tot) ? tot.GetInt32() : 0;
            var dueCards = practice.TryGetProperty("due", out var due) ? due.GetInt32() : 0;
            DeskPlanStatusText.Text = $"计划条目：{planCount} 条 · 复习卡：{totalCards} 张（到期 {dueCards} 张）。";
            DeskPlanOutputText.Text = JsonSerializer.Serialize(new { plan, practice }, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            DeskPlanStatusText.Text = $"读取失败：{ex.Message}";
        }
    }

    private void OnAddQuickPlanClick(object sender, RoutedEventArgs e)
    {
        var title = DeskPlanTitleBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(ActiveProjectId) || string.IsNullOrWhiteSpace(title))
        {
            DeskPlanStatusText.Text = "请先输入计划标题。";
            return;
        }
        try
        {
            App.Core.Invoke<JsonElement>("plan.create", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["kind"] = "task",
                ["title"] = title,
            });
            DeskPlanTitleBox.Text = string.Empty;
            OnLoadPlanAndPracticeClick(sender, e);
        }
        catch (Exception ex)
        {
            DeskPlanStatusText.Text = $"新增计划失败：{ex.Message}";
        }
    }

    private void OnGeneratePracticeDeckClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var res = App.Core.Invoke<JsonElement>("practice.deck.generate", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            var created = res.TryGetProperty("created", out var c) ? c.GetInt32() : 0;
            DeskPlanStatusText.Text = $"已从术语表、证据卡与断言新生成 {created} 张复习卡。";
            OnLoadPlanAndPracticeClick(sender, e);
        }
        catch (Exception ex)
        {
            DeskPlanStatusText.Text = $"生成复习卡失败：{ex.Message}";
        }
    }

    private void OnExportPlanIcsClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var res = App.Core.Invoke<JsonElement>("plan.exportIcs", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            DeskPlanOutputText.Text = res.TryGetProperty("ics", out var ics) ? ics.GetString() ?? string.Empty : string.Empty;
            DeskPlanStatusText.Text = "已生成本地 RFC 5545 ICS 日历文本（不联网）。";
        }
        catch (Exception ex)
        {
            DeskPlanStatusText.Text = $"导出 ICS 失败：{ex.Message}";
        }
    }

    private void OnLoadPrismaClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var prisma = App.Core.Invoke<JsonElement>("screening.prisma", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            DiscoverScreeningStatusText.Text = "PRISMA 统计已刷新（无脚本转义 SVG 与 CSV 可直接导出）。";
            DiscoverScreeningOutputText.Text = JsonSerializer.Serialize(prisma, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            DiscoverScreeningStatusText.Text = $"PRISMA 读取失败：{ex.Message}";
        }
    }

    private void OnAddScreeningIncludeClick(object sender, RoutedEventArgs e)
    {
        var key = DiscoverScreenKeyBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(ActiveProjectId) || string.IsNullOrWhiteSpace(key))
        {
            DiscoverScreeningStatusText.Text = "请输入文献键（例如 DOI 或标题）。";
            return;
        }
        try
        {
            App.Core.Invoke<JsonElement>("screening.set", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["paperKey"] = key,
                ["stage"] = "title_abstract",
                ["decision"] = "include",
                ["title"] = key,
            });
            DiscoverScreenKeyBox.Text = string.Empty;
            OnLoadPrismaClick(sender, e);
        }
        catch (Exception ex)
        {
            DiscoverScreeningStatusText.Text = $"保存筛选决定失败：{ex.Message}";
        }
    }

    private void OnRunLatexLintClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var source = WriteLatexSourceBox.Text ?? string.Empty;
            var res = App.Core.Invoke<JsonElement>("latex.lint", new Dictionary<string, object?> { ["source"] = source });
            var count = res.TryGetProperty("findings", out var f) && f.ValueKind == JsonValueKind.Array ? f.GetArrayLength() : 0;
            WritePublishStatusText.Text = $"LaTeX 确定性检查完成：共检查 10 项规则，发现 {count} 条提示。";
            WritePublishOutputText.Text = JsonSerializer.Serialize(res, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            WritePublishStatusText.Text = $"LaTeX 检查失败：{ex.Message}";
        }
    }

    private void OnRenderReferencesClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var style = (WriteRefStyleCombo.SelectedItem as ComboBoxItem)?.Tag?.ToString() ?? "gb-t-7714";
            var res = App.Core.Invoke<JsonElement>("reference.render", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["style"] = style,
            });
            WritePublishStatusText.Text = $"已按 {style} 渲染课题参考文献列表。";
            WritePublishOutputText.Text = res.TryGetProperty("output", out var o) ? o.GetString() ?? string.Empty : string.Empty;
        }
        catch (Exception ex)
        {
            WritePublishStatusText.Text = $"参考文献渲染失败：{ex.Message}";
        }
    }

    private void OnBuildDeliverableClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var kind = (ReviewDeliverableCombo.SelectedItem as ComboBoxItem)?.Tag?.ToString() ?? "submission-pack";
            var res = App.Core.Invoke<JsonElement>("deliverable.build", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["kind"] = kind,
            });
            ReviewDeliverableStatusText.Text = $"已生成「{kind}」结构化预览（含 AI 参与与数据真实性待确认清单）。";
            ReviewDeliverableOutputText.Text = JsonSerializer.Serialize(res, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"构建交付物预览失败：{ex.Message}";
        }
    }

    private void OnRunPrivacyAuditClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var audit = App.Core.Invoke<JsonElement>("privacy.audit", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            var health = App.Core.Invoke<JsonElement>("db.health", new Dictionary<string, object?>());
            ReviewDeliverableStatusText.Text = "隐私审计与数据库健康检查已完成（核心不读取或输出任何密钥）。";
            ReviewDeliverableOutputText.Text = JsonSerializer.Serialize(new { audit, health }, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"检查失败：{ex.Message}";
        }
    }

    private void OnRunDbBackupClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var res = InvokeV2Json("db.backup", new Dictionary<string, object?> { ["label"] = "ui" });
            ReviewDeliverableStatusText.Text = "已通过 VACUUM INTO 创建本地数据库备份并计算 SHA-256。";
            ReviewDeliverableOutputText.Text = res;
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"备份失败：{ex.Message}";
        }
    }

    private void OnCreateLocalShareClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var res = InvokeV2Json("share.create", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["scope"] = "evidence",
                ["expiresInHours"] = 24,
            });
            ReviewDeliverableStatusText.Text = "已生成 24 小时有效的纯本地只读分享令牌（仅存哈希，不上传云端）。";
            ReviewDeliverableOutputText.Text = res;
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"生成本地分享令牌失败：{ex.Message}";
        }
    }
}
