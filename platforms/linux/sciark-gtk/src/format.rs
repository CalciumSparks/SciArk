//! 界面文案与展示格式：阶段、研究类型、模块目录、时间。
//!
//! 这里只做“展示映射”，不做业务判断：取值集合与 `protocol/native-core-v1.md`
//! 保持一致，未知值原样降级展示。

use crate::backend::STAGES;

/// 阶段徽标信息。
#[derive(Debug, Clone, Copy)]
pub struct StageInfo {
    pub code: &'static str,
    pub label: &'static str,
    pub css: &'static str,
}

/// 按契约顺序列出阶段。
pub const STAGE_INFO: [StageInfo; 6] = [
    StageInfo { code: "question", label: "选题", css: "stage-question" },
    StageInfo { code: "literature", label: "文献", css: "stage-literature" },
    StageInfo { code: "design", label: "方案", css: "stage-design" },
    StageInfo { code: "data", label: "数据", css: "stage-data" },
    StageInfo { code: "writing", label: "成稿", css: "stage-writing" },
    StageInfo { code: "done", label: "完成", css: "stage-done" },
];

pub fn stage(code: &str) -> StageInfo {
    STAGE_INFO
        .iter()
        .copied()
        .find(|info| info.code == code)
        .unwrap_or(StageInfo { code: "unknown", label: "未知阶段", css: "stage-done" })
}

/// 校验阶段值是否属于契约集合（创建表单与后续工作流共用）。
#[allow(dead_code)]
pub fn is_stage(code: &str) -> bool {
    STAGES.contains(&code)
}

/// 研究类型的中文名，顺序与 `RESEARCH_TYPES` 对齐。
pub const RESEARCH_TYPE_LABELS: [(&str, &str); 5] = [
    ("empirical", "实证研究"),
    ("review", "文献综述"),
    ("theoretical", "理论研究"),
    ("secondary", "二手数据"),
    ("case", "案例研究"),
];

pub fn research_type(code: &str) -> &'static str {
    RESEARCH_TYPE_LABELS
        .iter()
        .find(|(value, _)| *value == code)
        .map(|(_, label)| *label)
        .unwrap_or("未标注")
}

/// 创建表单下拉框的标签列表（顺序与 `RESEARCH_TYPE_LABELS` 一致）。
pub fn research_type_labels() -> Vec<String> {
    RESEARCH_TYPE_LABELS.iter().map(|(_, label)| (*label).to_string()).collect()
}

/// 创建表单阶段下拉框的标签列表（顺序与 `STAGE_INFO` 一致）。
pub fn stage_labels() -> Vec<String> {
    STAGE_INFO.iter().map(|info| info.label.to_string()).collect()
}

/// 工作区侧栏模块。
#[derive(Debug, Clone, Copy)]
pub struct ModuleInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub name_en: &'static str,
    pub desc: &'static str,
    pub milestone: &'static str,
    pub live: bool,
}

/// 与 legacy desktop 版侧栏一致的模块目录；M1 研究工作台、M2 文献雷达、M7 全文获取、M8 结构化分析、
/// M9 写作诊断、M10 版本控制已接入。
pub const MODULES: [ModuleInfo; 18] = [
    ModuleInfo { code: "00", name: "研究工作台", name_en: "Workbench", desc: "课题概况、今日待办与最近动作", milestone: "M1", live: true },
    ModuleInfo { code: "01", name: "研究航图", name_en: "Route map", desc: "从选题到成稿的路线、里程碑与卡点", milestone: "M2", live: false },
    ModuleInfo { code: "02", name: "文献雷达", name_en: "Literature radar", desc: "检索 Crossref / OpenAlex，筛选并收入课题", milestone: "M2", live: true },
    ModuleInfo { code: "03", name: "方案设计", name_en: "Design", desc: "研究假设、方法路线与检验计划", milestone: "M2", live: false },
    ModuleInfo { code: "04", name: "数据工作台", name_en: "Data bench", desc: "原始数据、清洗记录与变量表", milestone: "M3", live: false },
    ModuleInfo { code: "05", name: "图表工坊", name_en: "Figure studio", desc: "结果图表、配色与版式导出", milestone: "M3", live: false },
    ModuleInfo { code: "06", name: "写作舱", name_en: "Writing cabin", desc: "章节草稿、引用流与投稿检查", milestone: "M3", live: true },
    ModuleInfo { code: "07", name: "知识库", name_en: "Library", desc: "术语、方法卡片与证据沉淀", milestone: "M3", live: false },
    ModuleInfo { code: "08", name: "协作台", name_en: "Collaboration", desc: "评论、评审与消息流", milestone: "M4", live: false },
    ModuleInfo { code: "09", name: "研究代理", name_en: "Research agent", desc: "文献代理与写作代理任务队列", milestone: "M4", live: false },
    ModuleInfo { code: "10", name: "计算任务", name_en: "Compute jobs", desc: "Python / R 脚本、日志与产物", milestone: "M4", live: true },
    ModuleInfo { code: "11", name: "分子工作台", name_en: "Molecule bench", desc: "结构、性质与实验记录（领域扩展）", milestone: "M5", live: false },
    ModuleInfo { code: "12", name: "协作网络", name_en: "LAN collaboration", desc: "局域网发现、邀请码配对与只读课题摘要", milestone: "M4", live: true },
    ModuleInfo { code: "13", name: "连接器与轨迹", name_en: "Connectors & traces", desc: "内核内置的外部工具连接器，以及本课题的运行与操作时间线", milestone: "M6", live: true },
    ModuleInfo { code: "14", name: "全文获取", name_en: "Full text", desc: "开放获取抓取、PDF 校验、文本提取与尝试记录", milestone: "M7", live: true },
    ModuleInfo { code: "15", name: "写作诊断", name_en: "Writing check", desc: "段落规则诊断、建议账本与 AI/人工溯源", milestone: "M9", live: true },
    ModuleInfo { code: "16", name: "结构化分析", name_en: "Structured analysis", desc: "规则引擎生成研究设计、方向、证据等级与主题覆盖", milestone: "M8", live: true },
    ModuleInfo { code: "17", name: "版本控制", name_en: "Versions & history", desc: "课题本地 Git：提交草稿快照、查看差异、恢复到旧版本", milestone: "M10", live: true },
];

pub fn module(code: &str) -> ModuleInfo {
    MODULES
        .iter()
        .copied()
        .find(|info| info.code == code)
        .unwrap_or(MODULES[0])
}

/// Unix 秒的简短中文相对时间；无法解析时返回原始文本。
pub fn updated_label(iso: &str) -> String {
    let Some(timestamp) = parse_iso8601(iso) else {
        let trimmed = iso.trim();
        return if trimmed.is_empty() { "更新时间未知".into() } else { trimmed.to_string() };
    };
    let now = unix_now();
    let diff = now.saturating_sub(timestamp);
    let relative = humanize(diff);
    match date_part(iso) {
        Some(date) => format!("{relative} · {date}"),
        None => relative,
    }
}

/// 绝对日期（`YYYY-MM-DD`），解析失败返回 None。
pub fn date_part(iso: &str) -> Option<String> {
    let trimmed = iso.trim();
    if trimmed.len() >= 10 && trimmed.as_bytes()[4] == b'-' {
        Some(trimmed[..10].to_string())
    } else {
        None
    }
}

/// 只保留 `YYYY-MM-DD HH:MM`，用于详情面板。
pub fn timestamp_label(iso: &str) -> String {
    let trimmed = iso.trim();
    if trimmed.len() >= 16 {
        format!("{} {}", &trimmed[..10], &trimmed[11..16])
    } else if trimmed.is_empty() {
        "—".into()
    } else {
        trimmed.to_string()
    }
}

fn humanize(seconds: i64) -> String {
    match seconds {
        s if s < 60 => "刚刚".into(),
        s if s < 3_600 => format!("{} 分钟前", s / 60),
        s if s < 86_400 => format!("{} 小时前", s / 3_600),
        s if s < 30 * 86_400 => format!("{} 天前", s / 86_400),
        s if s < 365 * 86_400 => format!("{} 个月前", s / (30 * 86_400)),
        s => format!("{} 年前", s / (365 * 86_400)),
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

/// 解析契约中的 ISO-8601 时间戳（支持 `Z` 与 `±HH:MM` 偏移）。
pub fn parse_iso8601(input: &str) -> Option<i64> {
    let text = input.trim();
    let bytes = text.as_bytes();
    if bytes.len() < 19 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' || bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    let month: i64 = text.get(5..7)?.parse().ok()?;
    let day: i64 = text.get(8..10)?.parse().ok()?;
    let hour: i64 = text.get(11..13)?.parse().ok()?;
    let minute: i64 = text.get(14..16)?.parse().ok()?;
    let second: i64 = text.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    let mut timestamp = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;

    // 处理时区偏移：`+08:00` 表示本地时间比 UTC 快 8 小时。
    let rest = &text[19..];
    let offset_part = rest.strip_prefix('.').map(|fraction| {
        let digits = fraction.chars().take_while(char::is_ascii_digit).count();
        &fraction[digits..]
    });
    let zone = offset_part.unwrap_or(rest);
    if let Some(zone) = zone.strip_prefix('+').or_else(|| zone.strip_prefix('-')) {
        let negative = text[19..].contains('-');
        let mut pieces = zone.split(':');
        let hours: i64 = pieces.next()?.parse().ok()?;
        let minutes: i64 = pieces.next().and_then(|value| value.parse().ok()).unwrap_or(0);
        let offset = hours * 3_600 + minutes * 60;
        timestamp += if negative { offset } else { -offset };
    } else if !zone.is_empty() && zone != "Z" && zone != "z" {
        return None;
    }

    Some(timestamp)
}

/// Howard Hinnant 的 days_from_civil 算法。
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_and_type_mappings_cover_contract() {
        assert_eq!(stage("literature").label, "文献");
        assert_eq!(stage("unknown").label, "未知阶段");
        assert_eq!(research_type("case"), "案例研究");
        assert_eq!(research_type("nope"), "未标注");
        for (code, _) in RESEARCH_TYPE_LABELS {
            assert!(crate::backend::RESEARCH_TYPES.contains(&code));
        }
        for info in STAGE_INFO {
            assert!(is_stage(info.code));
        }
    }

    #[test]
    fn modules_keep_legacy_desktop_order_and_codes() {
        let codes: Vec<_> = MODULES.iter().map(|m| m.code).collect();
        assert_eq!(codes, ["00", "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16", "17"]);
        assert!(module("00").live);
        assert!(module("06").live, "M3 写作舱已接入 native core");
        assert_eq!(module("06").name, "写作舱");
        assert_eq!(module("10").name, "计算任务");
        assert!(module("10").live, "M4.2 计算任务已接入 native core");
        assert_eq!(module("11").name, "分子工作台");
        assert!(module("12").live, "M4.3 协作网络已接入 native core");
        assert_eq!(module("12").name, "协作网络");
        assert_eq!(module("14").name, "全文获取");
        assert_eq!(module("14").name_en, "Full text");
        assert_eq!(module("14").milestone, "M7");
        assert!(module("14").live, "M7 全文获取已接入 native core");
        assert_eq!(module("15").name, "写作诊断");
        assert_eq!(module("15").name_en, "Writing check");
        assert_eq!(module("15").milestone, "M9");
        assert!(module("15").live, "M9 写作诊断已接入 native core");
        assert_eq!(module("16").name, "结构化分析");
        assert_eq!(module("16").name_en, "Structured analysis");
        assert_eq!(module("16").milestone, "M8");
        assert!(module("16").live, "M8 结构化分析已接入 native core");
        assert_eq!(module("17").name, "版本控制");
        assert_eq!(module("17").name_en, "Versions & history");
        assert_eq!(module("17").milestone, "M10");
        assert!(module("17").live, "M10 版本控制已接入 native core");
    }

    #[test]
    fn parses_contract_timestamps() {
        assert_eq!(parse_iso8601("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso8601("2023-11-14T22:13:20Z"), Some(1_700_000_000));
        assert_eq!(parse_iso8601("2023-11-14T22:13:20.123Z"), Some(1_700_000_000));
        assert_eq!(parse_iso8601("2023-11-15T06:13:20+08:00"), Some(1_700_000_000));
        assert_eq!(parse_iso8601(""), None);
        assert_eq!(parse_iso8601("昨天"), None);
    }

    #[test]
    fn relative_label_has_date_suffix() {
        let now = unix_now();
        let just_now = super::super::backend::fixture::iso8601_from_unix(now);
        assert!(updated_label(&just_now).starts_with("刚刚"));
        assert!(updated_label("").contains("未知"));
    }
}
