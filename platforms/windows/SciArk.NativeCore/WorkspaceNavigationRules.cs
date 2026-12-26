namespace SciArk.NativeCore;

/// <summary>A focused sub-view inside one of the six ResearchDeskPage stations.</summary>
public sealed record WorkspaceSubTab(
    string Id,
    string Label,
    string Description
);

/// <summary>One entry displayed in the Ctrl+K global command palette.</summary>
public sealed record CommandPaletteItem(
    string Id,
    string Title,
    string Subtitle,
    string Category,
    string Shortcut,
    string ActionKind,
    string Target,
    string? SubTab = null,
    string Keywords = ""
);

/// <summary>
/// Pure, offline navigation taxonomy for Meridian 2.0: sub-tabs per station plus the Ctrl+K
/// command palette catalog and deterministic filtering. Shared with the NativeCore Probe.
/// </summary>
public static class WorkspaceNavigationRules
{
    public const string AllSubTabId = "all";

    private static readonly IReadOnlyDictionary<string, IReadOnlyList<WorkspaceSubTab>> SubTabMap =
        new Dictionary<string, IReadOnlyList<WorkspaceSubTab>>(StringComparer.Ordinal)
        {
            ["desk"] =
            [
                new("overview", "概览与任务", "研究路线、一句话任务入口、关键读数与下一步"),
                new("profile", "课题档案与目录", "编辑研究问题、阶段与本机项目文件夹"),
                new("plan", "计划与复习", "里程碑待办、ICS 导出、SRS 复习卡与离线示范课题"),
            ],
            ["discover"] =
            [
                new("search", "聚合检索", "免费学术来源聚合与 AI 智能检索"),
                new("campus", "校园数据库", "选择学校、WebVPN/CARSI 登录与校园检索"),
                new("library", "课题文献库", "已收入当前课题的文献记录与全文状态"),
                new("screening", "筛选与 PRISMA", "两轮纳入/排除决定、PRISMA 统计与 SVG/CSV 导出"),
            ],
            ["read"] =
            [
                new("search", "段落检索与摘录", "检索摘要/全文段落并摘为证据卡"),
                new("evidence", "证据卡", "查看、校验与管理已摘录的原文证据"),
                new("archive", "资料与笔记", "本地材料导入、快照对比与关联笔记"),
                new("glossary", "术语与精讲", "项目术语表与逐句精讲历史"),
            ],
            ["synthesize"] =
            [
                new("claims", "矩阵与断言", "证据矩阵、断言连接确认与拒绝"),
                new("conflicts", "冲突与图谱", "多源方向冲突与确定性断言图"),
                new("recompute", "确定性重算", "本地核对算式、百分比、样本量与引用键"),
                new("map", "研究地图", "生成、保存并对比研究地图快照"),
            ],
            ["write"] =
            [
                new("compose", "章节写作与建议", "结构化章节编辑与 AI 建议收件箱"),
                new("quality", "诊断与蓝图", "写作诊断、长文蓝图与章节审计"),
                new("bilingual", "双语与引文", "段落译文对照与参考文献线索核查"),
                new("history", "断言与修订", "文稿断言连接与不可变修订时间线"),
                new("publish", "排版与导出", "10 项 LaTeX 语法检查、5 种引文格式与多格式导出"),
            ],
            ["review"] =
            [
                new("findings", "复核发现", "确定性复核发现与人工处置"),
                new("integrity", "统计与完整性", "统计一致性重算与完整性清单"),
                new("figures", "图表与预检", "图表溯源、配色对比度与 PDF 预检"),
                new("reports", "历史报告", "导出并回看复核报告（JSON/HTML/Markdown）"),
                new("deliverables", "交付物与运维", "6 类交付物包、隐私扫描、数据库备份与只读分享"),
            ],
        };

    public static IReadOnlyList<string> Stations { get; } =
        ["desk", "discover", "read", "synthesize", "write", "review"];

    public static IReadOnlyList<WorkspaceSubTab> SubTabsFor(string station)
    {
        if (string.IsNullOrWhiteSpace(station))
        {
            return [];
        }
        return SubTabMap.TryGetValue(station.Trim(), out var tabs) ? tabs : [];
    }

    public static string DefaultSubTabFor(string station)
    {
        var tabs = SubTabsFor(station);
        return tabs.Count > 0 ? tabs[0].Id : AllSubTabId;
    }

    public static bool IsValidSubTab(string station, string subTabId)
    {
        if (string.IsNullOrWhiteSpace(subTabId))
        {
            return false;
        }
        if (string.Equals(subTabId, AllSubTabId, StringComparison.Ordinal))
        {
            return true;
        }
        return SubTabsFor(station).Any(tab => string.Equals(tab.Id, subTabId, StringComparison.Ordinal));
    }

    public static string StationLabel(string station) => station switch
    {
        "desk" => "01 案头",
        "discover" => "02 发现",
        "read" => "03 研读",
        "synthesize" => "04 综合",
        "write" => "05 成稿",
        "review" => "06 复核",
        _ => "案头",
    };

    public static string StationEyebrow(string station) => station switch
    {
        "desk" => "案头 · 定题与进度",
        "discover" => "发现 · 检索与收入",
        "read" => "研读 · 段落与证据",
        "synthesize" => "综合 · 论证与裁决",
        "write" => "成稿 · 写作与修订",
        "review" => "复核 · 提交前核查",
        _ => "案头 · 定题与进度",
    };
}

/// <summary>Catalog and deterministic search filter for the Ctrl+K global command palette.</summary>
public static class CommandPaletteRules
{
    public static IReadOnlyList<CommandPaletteItem> Catalog { get; } = BuildCatalog();

    private static List<CommandPaletteItem> BuildCatalog()
    {
        var items = new List<CommandPaletteItem>
        {
            // Six research route stations
            new("nav.desk", "前往 01 案头", "定题、任务入口、研究路线与进度", "研究站点", "Ctrl+1", "navigate", "desk", "overview", "desk home overview 案头 首页 概览 任务 进度"),
            new("nav.discover", "前往 02 发现", "多来源聚合检索与收入课题", "研究站点", "Ctrl+2", "navigate", "discover", "search", "discover search literature 发现 检索 搜索 文献 论文"),
            new("nav.read", "前往 03 研读", "原文段落检索、证据卡与资料库", "研究站点", "Ctrl+3", "navigate", "read", "search", "read evidence passage 研读 证据 原文 摘录 笔记"),
            new("nav.synthesize", "前往 04 综合", "证据矩阵、冲突、重算与研究地图", "研究站点", "Ctrl+4", "navigate", "synthesize", "claims", "synthesize matrix claim conflict 综合 矩阵 断言 冲突 重算 地图"),
            new("nav.write", "前往 05 成稿", "章节写作、AI 建议收件箱与修订", "研究站点", "Ctrl+5", "navigate", "write", "compose", "write draft editor 成稿 写作 草稿 建议 修订"),
            new("nav.review", "前往 06 复核", "提交前确定性核查、统计与报告", "研究站点", "Ctrl+6", "navigate", "review", "findings", "review audit check 复核 核查 审稿 统计 完整性"),

            // Focused sub-views for rapid jumping
            new("sub.desk.profile", "案头 · 课题档案与目录", "编辑研究问题、阶段与项目文件夹", "子视图", "", "navigate", "desk", "profile", "profile folder workspace dir 档案 目录 文件夹 阶段"),
            new("sub.discover.campus", "发现 · 校园数据库", "选择学校、WebVPN/CARSI 登录与校园检索", "子视图", "", "navigate", "discover", "campus", "campus webvpn carsi cnki 校园 数据库 登录 知网"),
            new("sub.discover.library", "发现 · 课题文献库", "查看当前课题已收入的所有文献", "子视图", "", "navigate", "discover", "library", "library papers 文献库 已收入 列表"),
            new("sub.read.evidence", "研读 · 证据卡", "管理、重验与查看已摘录证据", "子视图", "", "navigate", "read", "evidence", "evidence card stale 证据卡 校验 过期"),
            new("sub.read.archive", "研读 · 资料与笔记", "导入 PDF/DOCX/RIS、快照与笔记", "子视图", "", "navigate", "read", "archive", "archive material notes pdf docx ris 资料 材料 笔记 导入"),
            new("sub.read.glossary", "研读 · 术语与精讲", "项目术语表与逐句精讲历史", "子视图", "", "navigate", "read", "glossary", "glossary explain 术语 精讲 历史"),
            new("sub.synthesize.conflicts", "综合 · 冲突与图谱", "检查多源方向冲突与断言图摘要", "子视图", "", "navigate", "synthesize", "conflicts", "conflict graph 冲突 图谱 矛盾"),
            new("sub.synthesize.recompute", "综合 · 确定性重算", "核对算式、百分比、样本量与引用键", "子视图", "", "navigate", "synthesize", "recompute", "recompute math percent sample 重算 算式 百分比"),
            new("sub.synthesize.map", "综合 · 研究地图", "生成、保存与对比研究地图快照", "子视图", "", "navigate", "synthesize", "map", "map snapshot diff 研究地图 快照"),
            new("sub.write.quality", "成稿 · 诊断与蓝图", "写作诊断、长文蓝图与章节审计", "子视图", "", "navigate", "write", "quality", "diagnostics longform blueprint 诊断 长文 蓝图 审计"),
            new("sub.write.bilingual", "成稿 · 双语与引文", "段落译文对照与 Crossref/arXiv 线索核查", "子视图", "", "navigate", "write", "bilingual", "bilingual translation reference 双语 译文 参考文献 线索"),
            new("sub.write.history", "成稿 · 断言与修订", "查看当前文稿断言连接与修订时间线", "子视图", "", "navigate", "write", "history", "history revision revert 修订 时间线 恢复 断言"),
            new("sub.review.integrity", "复核 · 统计与完整性", "统计一致性检查与完整性清单", "子视图", "", "navigate", "review", "integrity", "integrity statcheck grim 统计 完整性"),
            new("sub.review.figures", "复核 · 图表与预检", "图表溯源、配色对比度与 PDF 预检", "子视图", "", "navigate", "review", "figures", "figure preflight pdf color 图表 配色 预检"),
            new("sub.review.reports", "复核 · 历史报告", "导出 JSON/HTML/Markdown 并回看历史", "子视图", "", "navigate", "review", "reports", "report export html markdown 报告 导出 历史"),
            new("sub.desk.plan", "案头 · 计划与复习", "里程碑待办、ICS 导出、SRS 复习卡与示范课题", "子视图", "", "navigate", "desk", "plan", "plan calendar ics srs practice demo 计划 日历 复习 示范"),
            new("sub.discover.screening", "发现 · 筛选与 PRISMA", "两轮文献筛选、PRISMA 统计与 SVG/CSV", "子视图", "", "navigate", "discover", "screening", "screening prisma include exclude 筛选 纳入 排除"),
            new("sub.write.publish", "成稿 · 排版与导出", "LaTeX 10 项检查、引文样式与多格式导出", "子视图", "", "navigate", "write", "publish", "latex lint export docx style 排版 导出 引文 格式"),
            new("sub.review.deliverables", "复核 · 交付物与运维", "交付物包、隐私扫描、数据库健康备份与只读分享", "子视图", "", "navigate", "review", "deliverables", "deliverable privacy backup health share 交付物 隐私 备份 健康 分享"),

            // Tools & interactive onboarding
            new("tool.models", "模型与隐私", "配置 TokenDance / BYOK / 本地 CLI / ONNX 与预算", "工具", "Ctrl+Shift+M", "action", "models", null, "models privacy byok cli tokendance key budget 模型 隐私 密钥 预算"),
            new("tool.copilot", "切换证据 Copilot", "展开或收起右侧证据问答与逐句精讲面板", "工具", "Ctrl+Shift+C", "action", "copilot", null, "copilot ai ask explain 问答 精讲 助手"),
            new("tool.onboarding", "切换新手引导条", "显示或隐藏跨站伴随引导条（Coach Bar）", "引导", "F1", "action", "onboarding", null, "onboarding guide help 新手 引导 帮助 教程"),
            new("tool.tour", "打开 4 页概念速览", "交互式了解六站航线、[P#] 证据与本地隐私", "引导", "", "action", "tour", null, "tour concept walkthrough 概念 速览 向导 教程"),
            new("tool.refresh", "刷新当前站点", "重新从本机核心读取当前站点数据", "工具", "Ctrl+Shift+R", "action", "refresh", null, "refresh reload 刷新 重载"),
            new("tool.tools", "工具与活动", "计算任务、Git、长文与旧版诊断工具", "工具", "", "action", "tools", null, "tools jobs git activity 工具 活动 计算"),
            new("tool.home", "返回项目库", "回到启动页切换或新建课题", "工具", "", "action", "home", null, "launch home project library 启动页 项目库 返回"),
        };
        return items;
    }

    public static IReadOnlyList<CommandPaletteItem> Filter(string? query, int maxResults = 14)
    {
        if (maxResults <= 0)
        {
            return [];
        }

        var trimmed = (query ?? string.Empty).Trim();
        if (trimmed.Length == 0)
        {
            return Catalog.Take(maxResults).ToList();
        }

        var tokens = trimmed.Split([' ', '\t'], StringSplitOptions.RemoveEmptyEntries);
        var scored = new List<(CommandPaletteItem Item, int Score)>();

        foreach (var item in Catalog)
        {
            var title = item.Title.ToLowerInvariant();
            var subtitle = item.Subtitle.ToLowerInvariant();
            var keywords = item.Keywords.ToLowerInvariant();
            var category = item.Category.ToLowerInvariant();
            var haystack = $"{title} {subtitle} {keywords} {category} {item.Shortcut.ToLowerInvariant()}";

            var allMatch = true;
            var score = 0;
            foreach (var rawToken in tokens)
            {
                var token = rawToken.ToLowerInvariant();
                if (!haystack.Contains(token, StringComparison.Ordinal))
                {
                    allMatch = false;
                    break;
                }

                if (title.Contains(token, StringComparison.Ordinal))
                {
                    score += title.StartsWith(token, StringComparison.Ordinal) ? 40 : 25;
                }
                else if (keywords.Contains(token, StringComparison.Ordinal))
                {
                    score += 18;
                }
                else if (subtitle.Contains(token, StringComparison.Ordinal))
                {
                    score += 10;
                }
                else
                {
                    score += 5;
                }
            }

            if (allMatch)
            {
                if (item.Category == "研究站点")
                {
                    score += 4;
                }
                scored.Add((item, score));
            }
        }

        return scored
            .OrderByDescending(entry => entry.Score)
            .ThenBy(entry => entry.Item.Id, StringComparer.Ordinal)
            .Take(maxResults)
            .Select(entry => entry.Item)
            .ToList();
    }
}
