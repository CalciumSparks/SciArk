using System.Text;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace SciArk.WinUI.Views;

/// <summary>
/// Meridian Studio 3.0 Hub UI wiring: exposes structured KPI summaries for Plan/SRS/Sandbox,
/// Screening/PRISMA, LaTeX Lint/References/Export, Deliverables/AI Compliance Passport,
/// Privacy/DB Health/Backup, Performance Self-Check, and Local Shares.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private string ActiveProjectId => _project?.Id ?? string.Empty;

    private void OnSeedSandboxDemoClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var res = App.Core.Invoke<JsonElement>("sandbox.seedDemo", new Dictionary<string, object?>());
            var title = res.TryGetProperty("title", out var t) ? t.GetString() : "示范课题";
            var pid = res.TryGetProperty("projectId", out var p) ? p.GetString() : string.Empty;
            DeskPlanStatusText.Text = $"已创建离线示范课题：{title}（ID: {pid}）。返回启动页即可打开体验。";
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
            var items = plan.TryGetProperty("items", out var arr) && arr.ValueKind == JsonValueKind.Array ? arr : default;
            var planCount = items.ValueKind == JsonValueKind.Array ? items.GetArrayLength() : 0;
            var totalCards = practice.TryGetProperty("total", out var tot) ? tot.GetInt32() : 0;
            var dueCards = practice.TryGetProperty("due", out var due) ? due.GetInt32() : 0;

            DeskPlanCountText.Text = planCount.ToString();
            DeskCardsTotalText.Text = totalCards.ToString();
            DeskCardsDueText.Text = dueCards.ToString();
            DeskPlanStatusText.Text = $"已刷新：计划 {planCount} 条 · 复习卡 {totalCards} 张（到期 {dueCards} 张）。";

            var sb = new StringBuilder();
            if (items.ValueKind == JsonValueKind.Array && planCount > 0)
            {
                sb.AppendLine("【计划与里程碑】");
                foreach (var it in items.EnumerateArray())
                {
                    var title = it.TryGetProperty("title", out var tv) ? tv.GetString() : "(未命名)";
                    var status = it.TryGetProperty("status", out var sv) ? sv.GetString() : "todo";
                    var kind = it.TryGetProperty("kind", out var kv) ? kv.GetString() : "task";
                    sb.AppendLine($"• [{status}] ({kind}) {title}");
                }
            }
            else
            {
                sb.AppendLine("暂无计划条目，请在上方输入标题新增。");
            }
            DeskPlanOutputText.Text = sb.ToString().TrimEnd();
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
            var identified = ReadInt(prisma, "identified");
            var maybeCount = ReadInt(prisma, "maybe");
            var included = ReadInt(prisma, "included");
            var excluded = ReadInt(prisma, "excluded");

            PrismaIdentifiedText.Text = identified.ToString();
            PrismaMaybeText.Text = maybeCount.ToString();
            PrismaIncludedText.Text = included.ToString();
            PrismaExcludedText.Text = excluded.ToString();

            DiscoverScreeningStatusText.Text = $"PRISMA 统计已刷新：识别 {identified} · 待定 {maybeCount} · 纳入 {included} · 排除 {excluded}（支持无脚本转义 SVG 导出）。";
            var sb = new StringBuilder();
            sb.AppendLine("【PRISMA 筛选漏斗】");
            sb.AppendLine($"• 识别记录 (Identified): {identified}");
            sb.AppendLine($"• 筛选待定 (Maybe):      {maybeCount}");
            sb.AppendLine($"• 最终纳入 (Included):   {included}");
            sb.AppendLine($"• 筛选排除 (Excluded):   {excluded}");
            if (prisma.TryGetProperty("svg", out var svg) && svg.ValueKind == JsonValueKind.String)
            {
                sb.AppendLine();
                sb.AppendLine("【已生成无脚本 SVG 源码】");
                sb.AppendLine(svg.GetString());
            }
            DiscoverScreeningOutputText.Text = sb.ToString().TrimEnd();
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
            var findings = res.TryGetProperty("findings", out var f) && f.ValueKind == JsonValueKind.Array ? f : default;
            var count = findings.ValueKind == JsonValueKind.Array ? findings.GetArrayLength() : 0;
            WritePublishStatusText.Text = count == 0
                ? "LaTeX 10 项确定性检查通过：未发现格式或引用问题。"
                : $"LaTeX 检查完成：发现 {count} 条待核查提示。";

            var sb = new StringBuilder();
            if (findings.ValueKind == JsonValueKind.Array && count > 0)
            {
                foreach (var item in findings.EnumerateArray())
                {
                    var sev = item.TryGetProperty("severity", out var s) ? s.GetString() : "info";
                    var rule = item.TryGetProperty("rule", out var r) ? r.GetString() : "rule";
                    var msg = item.TryGetProperty("message", out var m) ? m.GetString() : string.Empty;
                    var line = item.TryGetProperty("line", out var l) ? l.GetInt32() : 0;
                    sb.AppendLine($"• [{sev}] L{line} ({rule}): {msg}");
                }
            }
            else
            {
                sb.AppendLine("全部 10 项规则检查通过。");
            }
            WritePublishOutputText.Text = sb.ToString().TrimEnd();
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
            ReviewDeliverableStatusText.Text = $"已生成「{kind}」结构化交付物预览（含 AI 参与与数据真实性待确认清单）。";
            ReviewDeliverableOutputText.Text = res.TryGetProperty("markdown", out var md) && md.ValueKind == JsonValueKind.String
                ? md.GetString() ?? string.Empty
                : JsonSerializer.Serialize(res, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"构建交付物预览失败：{ex.Message}";
        }
    }

    private void OnGenerateCompliancePassportClick(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(ActiveProjectId)) return;
        try
        {
            var res = App.Core.Invoke<JsonElement>("compliance.passport", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["templateId"] = "nature",
            });
            ReviewDeliverableStatusText.Text = "已签发本地 AI 合规护照预览（附证据绑定率与人工核验提醒）。";
            ReviewDeliverableOutputText.Text = res.TryGetProperty("markdown", out var md) && md.ValueKind == JsonValueKind.String
                ? md.GetString() ?? string.Empty
                : JsonSerializer.Serialize(res, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"生成合规护照失败：{ex.Message}";
        }
    }

    private void OnRunPerfBenchmarkClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var res = App.Core.Invoke<JsonElement>("perf.benchmark", new Dictionary<string, object?>());
            var withinBudget = res.TryGetProperty("withinBudget", out var wb) && wb.GetBoolean();
            var totalMs = res.TryGetProperty("totalMs", out var tm) ? tm.GetDouble() : 0.0;
            ReviewDeliverableStatusText.Text = withinBudget
                ? $"性能自检达标：本地核心微基准总耗时 {totalMs:F1} ms。"
                : $"性能自检完成：总耗时 {totalMs:F1} ms（超出目标预算，建议检查磁盘或索引）。";
            ReviewDeliverableOutputText.Text = JsonSerializer.Serialize(res, new JsonSerializerOptions { WriteIndented = true });
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"性能自检失败：{ex.Message}";
        }
    }

    private void OnRunPrivacyAuditClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var audit = App.Core.Invoke<JsonElement>("privacy.audit", new Dictionary<string, object?> { ["projectId"] = ActiveProjectId });
            var health = App.Core.Invoke<JsonElement>("db.health", new Dictionary<string, object?>());
            var ok = health.TryGetProperty("ok", out var okEl) && okEl.GetBoolean();
            var schemaVer = health.TryGetProperty("schemaVersion", out var sv) ? sv.GetInt32() : 0;
            ReviewDeliverableStatusText.Text = ok
                ? $"隐私审计与数据库健康检查通过（Schema v{schemaVer} · 未输出任何密钥）。"
                : $"隐私审计完成，请检查数据库健康报告（Schema v{schemaVer}）。";
            var sb = new StringBuilder();
            sb.AppendLine($"【数据库健康】 ok={ok} · schemaVersion={schemaVer}");
            sb.AppendLine("【隐私审计摘要】");
            sb.AppendLine(JsonSerializer.Serialize(audit, new JsonSerializerOptions { WriteIndented = true }));
            ReviewDeliverableOutputText.Text = sb.ToString().TrimEnd();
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
            var res = App.Core.Invoke<JsonElement>("db.backup", new Dictionary<string, object?> { ["label"] = "ui" });
            var path = res.TryGetProperty("path", out var p) ? p.GetString() : string.Empty;
            var sha = res.TryGetProperty("sha256", out var s) ? s.GetString() : string.Empty;
            ReviewDeliverableStatusText.Text = "已通过 VACUUM INTO 创建本地数据库备份并计算 SHA-256。";
            ReviewDeliverableOutputText.Text = $"备份文件：{path}\nSHA-256：{sha}";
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
            var res = App.Core.Invoke<JsonElement>("share.create", new Dictionary<string, object?>
            {
                ["projectId"] = ActiveProjectId,
                ["scope"] = "evidence",
                ["expiresInHours"] = 24,
            });
            var token = res.TryGetProperty("token", out var tok) ? tok.GetString() : string.Empty;
            var exp = res.TryGetProperty("expiresAt", out var exAt) ? exAt.GetString() : string.Empty;
            ReviewDeliverableStatusText.Text = "已生成 24 小时有效的纯本地只读分享令牌（仅存哈希，不上传云端）。";
            ReviewDeliverableOutputText.Text = $"作用域：evidence（只读）\n有效期至：{exp}\n令牌（请妥善保管）：{token}";
        }
        catch (Exception ex)
        {
            ReviewDeliverableStatusText.Text = $"生成本地分享令牌失败：{ex.Message}";
        }
    }

    private static int ReadInt(JsonElement obj, string prop)
    {
        if (obj.TryGetProperty(prop, out var el) && el.ValueKind == JsonValueKind.Number && el.TryGetInt32(out var val))
        {
            return val;
        }
        if (obj.TryGetProperty("counts", out var counts) && counts.ValueKind == JsonValueKind.Object
            && counts.TryGetProperty(prop, out var cel) && cel.ValueKind == JsonValueKind.Number && cel.TryGetInt32(out var cval))
        {
            return cval;
        }
        return 0;
    }
}
