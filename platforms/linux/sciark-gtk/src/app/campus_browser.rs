//! M2.3.2 应用内校园登录窗口（WebKitGTK 6.0 / GTK 4）。
//!
//! 这里用 `webkit6`（WebKitGTK 6.0）在客户端内部打开校园入口，完成学校登录、
//! 页面结构探测与题录提取。共享桥 `platforms/shared/campus-page.js` 由
//! `include_str!` 逐字内嵌，和 WinUI / Android 使用同一份脚本。
//!
//! 三条硬约束（与 Windows 的 M2.3.3 对齐）：
//! 1. 页面级白名单：只有 `literature.campusSources` 的入口域名和所选学校的域名
//!    （含 WebVPN 派生入口）允许加载；越界地址在 `decide_policy` 阶段拒绝，
//!    并在提示条里显示完整 URL 与原因。
//! 2. 登录状态只是本机记录：`<data dir>/campus-session.json` 只存
//!    `state` / `origin` / `sourceId` / `lastCheckedAt` 四个字段，8 小时窗口，
//!    不保存密码、Cookie 或令牌。
//! 3. 提取与规则都走 core：题录经 `papers.import`（source=`campus`），
//!    规则经 `campus.proposePageSchema` / `campus.savePageSchema`。
//!
//! 纯逻辑（白名单、会话、导航解析、桥返回解析）都在本文件前半部分，可以在没有
//! 显示服务的环境里单测；只有 [`open`] 及其辅助函数需要 GTK / WebKit 运行时。

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webkit6::prelude::*;

use super::campus::campus_entry_url;
use super::AppState;
use crate::backend::{
    CampusPageProposal, CampusPageSchema, CampusSchoolSelection, CampusSource, CoreError,
    LiteratureRecord, ProjectSummary,
};

/// 共享桥脚本（与 WinUI / Android 逐字一致）。
pub const BRIDGE_SCRIPT: &str = include_str!("../../../../shared/campus-page.js");
/// 共享桥自报的版本号；注入后必须一致，否则页面脚本不可用。
pub const BRIDGE_VERSION: &str = "sciark-campus-page@1";
/// 本机会话记录的文件名（位于 core 的数据目录）。
pub const SESSION_FILE: &str = "campus-session.json";
/// 登录确认的有效窗口：8 小时（与 WinUI `CampusSessionPolicy` 一致）。
pub const SESSION_LIFETIME_SECS: i64 = 8 * 60 * 60;
/// 允许 5 分钟的时钟偏移（时间在未来时按过期处理）。
pub const CLOCK_SKEW_SECS: i64 = 5 * 60;
/// 一次最多导入多少条题录（与共享桥的 `MAX_RECORDS` 一致）。
pub const EXTRACT_LIMIT: usize = 50;
/// `sourceId` 允许的最大字符数。
pub const SOURCE_ID_LIMIT: usize = 120;

// ---------------------------------------------------------------------------
// 本机会话记录
// ---------------------------------------------------------------------------

/// 本机会话的四种状态；字符串形式与 core / WinUI 的记录文件一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampusSessionState {
    SignedOut,
    SignedIn,
    Expired,
    Blocked,
}

impl CampusSessionState {
    /// 写入 JSON 的字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedOut => "signedOut",
            Self::SignedIn => "signedIn",
            Self::Expired => "expired",
            Self::Blocked => "blocked",
        }
    }

    /// 界面上的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::SignedOut => "未登录",
            Self::SignedIn => "已登录",
            Self::Expired => "已过期",
            Self::Blocked => "被拦截",
        }
    }

    /// 解析记录文件里的字符串；未知值返回 `None`。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "signedOut" => Some(Self::SignedOut),
            "signedIn" => Some(Self::SignedIn),
            "expired" => Some(Self::Expired),
            "blocked" => Some(Self::Blocked),
            _ => None,
        }
    }
}

/// `campus-session.json` 的严格四字段形状（camelCase 与 WinUI 一致）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSessionRecord {
    pub state: String,
    pub origin: String,
    #[serde(default)]
    pub source_id: String,
    pub last_checked_at: String,
}

/// 读取结果：`record` 总是可用（失败时回退为未登录），`warning` 说明为什么回退。
#[derive(Clone, Debug)]
pub struct SessionLoad {
    pub record: CampusSessionRecord,
    pub warning: Option<String>,
}

/// 会话记录路径：`<data dir>/campus-session.json`。
pub fn session_path(data_dir: &str) -> PathBuf {
    Path::new(data_dir).join(SESSION_FILE)
}

/// 未登录的空记录。
pub fn signed_out_record() -> CampusSessionRecord {
    CampusSessionRecord {
        state: CampusSessionState::SignedOut.as_str().to_string(),
        origin: String::new(),
        source_id: String::new(),
        last_checked_at: String::new(),
    }
}

/// 读取本机会话记录；缺失文件视为未登录，坏记录 fail-closed 并给出中文原因。
pub fn load_session(path: &Path) -> SessionLoad {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return SessionLoad {
                record: signed_out_record(),
                warning: None,
            }
        }
        Err(error) => {
            return SessionLoad {
                record: signed_out_record(),
                warning: Some(format!(
                    "无法读取本机校园登录记录 {}：{error}；已按未登录处理。",
                    path.display()
                )),
            }
        }
    };

    match parse_session_record(&raw) {
        Ok(record) => SessionLoad {
            record,
            warning: None,
        },
        Err(reason) => SessionLoad {
            record: signed_out_record(),
            warning: Some(format!(
                "本机校园登录记录不可用（{reason}）；已按未登录处理，可以重新登录确认。"
            )),
        },
    }
}

/// 解析并校验一份记录 JSON。
pub fn parse_session_record(raw: &str) -> Result<CampusSessionRecord, String> {
    let record: CampusSessionRecord =
        serde_json::from_str(raw).map_err(|error| format!("内容不是有效的 JSON：{error}"))?;
    normalize_session_record(record)
}

/// 规范化记录：未知状态、非 http(s) 来源、坏时间戳都拒绝（fail-closed）。
pub fn normalize_session_record(
    mut record: CampusSessionRecord,
) -> Result<CampusSessionRecord, String> {
    let state = CampusSessionState::parse(&record.state)
        .ok_or_else(|| format!("未知的登录状态「{}」", record.state.trim()))?;

    record.state = state.as_str().to_string();
    record.source_id = normalize_source_id(&record.source_id).unwrap_or_default();

    if state == CampusSessionState::SignedOut {
        record.origin = String::new();
        record.last_checked_at = String::new();
        return Ok(record);
    }

    let origin = record.origin.trim();
    record.origin = if origin.is_empty() {
        if state == CampusSessionState::Blocked {
            String::new()
        } else {
            return Err("缺少来源地址".to_string());
        }
    } else {
        normalize_origin(origin)
            .ok_or_else(|| format!("来源地址「{origin}」不是 http/https 的绝对地址"))?
    };

    let stamp = record.last_checked_at.trim();
    let epoch =
        parse_iso8601_utc(stamp).ok_or_else(|| format!("时间戳「{stamp}」不是 ISO-8601 UTC 时间"))?;
    record.last_checked_at = format_iso8601_utc(epoch);

    Ok(record)
}

/// 写入会话记录；返回实际落盘的规范化记录。
pub fn save_session(
    path: &Path,
    record: &CampusSessionRecord,
) -> Result<CampusSessionRecord, String> {
    let record = normalize_session_record(record.clone())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("无法创建目录 {}：{error}", parent.display()))?;
    }
    let text =
        serde_json::to_string_pretty(&record).map_err(|error| format!("无法序列化登录记录：{error}"))?;
    std::fs::write(path, format!("{text}\n"))
        .map_err(|error| format!("无法写入 {}：{error}", path.display()))?;
    Ok(record)
}

/// 删除会话记录；文件本来不存在时返回 `Ok(false)`。
pub fn clear_session(path: &Path) -> Result<bool, String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("无法删除 {}：{error}", path.display())),
    }
}

fn normalize_source_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned: String = trimmed.chars().filter(|character| !character.is_control()).collect();
    if cleaned.is_empty() {
        return None;
    }
    Some(cleaned.chars().take(SOURCE_ID_LIMIT).collect())
}

// ---------------------------------------------------------------------------
// 时间：ISO-8601 UTC 往返（不引入 chrono，避免多一个依赖）
// ---------------------------------------------------------------------------

/// 当前 Unix 时间（秒）。
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// 把 Unix 秒格式化成 `YYYY-MM-DDTHH:MM:SSZ`。
pub fn format_iso8601_utc(epoch: i64) -> String {
    let (year, month, day, hour, minute, second) = civil_from_unix(epoch);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// 解析 ISO-8601 时间戳（支持 `T`/空格分隔、小数秒、`Z` 与 `±HH:MM`）。
pub fn parse_iso8601_utc(raw: &str) -> Option<i64> {
    let text = raw.trim();
    if text.len() < 16 {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    if text.as_bytes().get(4) != Some(&b'-') {
        return None;
    }
    let month: u32 = text.get(5..7)?.parse().ok()?;
    if text.as_bytes().get(7) != Some(&b'-') {
        return None;
    }
    let day: u32 = text.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let rest = text.get(10..)?;
    let rest = rest
        .strip_prefix('T')
        .or_else(|| rest.strip_prefix(' '))
        .or_else(|| rest.strip_prefix('t'))?;

    if rest.as_bytes().get(2) != Some(&b':') {
        return None;
    }
    let hour: u32 = rest.get(0..2)?.parse().ok()?;
    let minute: u32 = rest.get(3..5)?.parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }

    let mut cursor = 5;
    let mut second = 0u32;
    if rest.as_bytes().get(cursor) == Some(&b':') {
        second = rest.get(cursor + 1..cursor + 3)?.parse().ok()?;
        if second > 60 {
            return None;
        }
        cursor += 3;
        if rest.as_bytes().get(cursor) == Some(&b'.') {
            cursor += 1;
            let start = cursor;
            while matches!(rest.as_bytes().get(cursor), Some(b'0'..=b'9')) {
                cursor += 1;
            }
            if cursor == start {
                return None;
            }
        }
    }

    let zone = &rest[cursor..];
    let offset_seconds = if zone.is_empty() || zone.eq_ignore_ascii_case("Z") {
        0
    } else if zone.starts_with('+') || zone.starts_with('-') {
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let body = &zone[1..];
        let (offset_hour, offset_minute) = if let Some((hours, minutes)) = body.split_once(':') {
            (
                hours.parse::<i64>().ok()?,
                minutes.parse::<i64>().ok()?,
            )
        } else if body.len() == 4 {
            (
                body.get(0..2)?.parse::<i64>().ok()?,
                body.get(2..4)?.parse::<i64>().ok()?,
            )
        } else if body.len() == 2 {
            (body.parse::<i64>().ok()?, 0)
        } else {
            return None;
        };
        if offset_hour > 23 || offset_minute > 59 {
            return None;
        }
        sign * (offset_hour * 3600 + offset_minute * 60)
    } else {
        return None;
    };

    let days = days_from_civil(year, month, day);
    // 拒绝 2 月 30 日这类会被算法归一化的日期。
    if civil_from_days(days) != (year, month, day) {
        return None;
    }
    Some(days * 86_400 + hour as i64 * 3_600 + minute as i64 * 60 + second as i64 - offset_seconds)
}

/// 界面展示用：本地时间；失败时退回 UTC 文本。
pub fn display_time(stamp: &str) -> String {
    if let Some(epoch) = parse_iso8601_utc(stamp) {
        if let Ok(datetime) = glib::DateTime::from_unix_utc(epoch) {
            if let Ok(local) = datetime.to_local() {
                if let Ok(text) = local.format("%Y-%m-%d %H:%M") {
                    return text.to_string();
                }
            }
        }
        return format!("{} UTC", format_iso8601_utc(epoch).replace('T', " ").trim_end_matches('Z'));
    }
    stamp.trim().to_string()
}

fn civil_from_unix(epoch: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = epoch.div_euclid(86_400);
    let seconds = epoch.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    (
        year,
        month,
        day,
        (seconds / 3_600) as u32,
        ((seconds % 3_600) / 60) as u32,
        (seconds % 60) as u32,
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (year + i64::from(month <= 2), month as u32, day as u32)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 } as i64;
    let day_of_year = (153 * month_prime + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

// ---------------------------------------------------------------------------
// 会话策略（8 小时窗口）
// ---------------------------------------------------------------------------

/// 按 8 小时窗口评估记录状态；坏记录按未登录处理。
pub fn evaluate_session(record: Option<&CampusSessionRecord>, now: i64) -> CampusSessionState {
    let Some(record) = record else {
        return CampusSessionState::SignedOut;
    };
    let Some(state) = CampusSessionState::parse(&record.state) else {
        return CampusSessionState::SignedOut;
    };
    match state {
        CampusSessionState::SignedOut => CampusSessionState::SignedOut,
        CampusSessionState::Blocked => CampusSessionState::Blocked,
        CampusSessionState::Expired => CampusSessionState::Expired,
        CampusSessionState::SignedIn => {
            let Some(checked_at) = parse_iso8601_utc(&record.last_checked_at) else {
                return CampusSessionState::Expired;
            };
            if checked_at - now > CLOCK_SKEW_SECS {
                return CampusSessionState::Expired;
            }
            if now - checked_at > SESSION_LIFETIME_SECS {
                return CampusSessionState::Expired;
            }
            CampusSessionState::SignedIn
        }
    }
}

/// 一行中文说明（与 WinUI `CampusSessionPolicy.Describe` 对齐）。
pub fn describe_session(
    record: Option<&CampusSessionRecord>,
    state: CampusSessionState,
    _now: i64,
) -> String {
    let Some(record) = record else {
        return "本机没有校园登录记录：请在应用内完成学校登录后点「我已登录」确认。".to_string();
    };
    let origin = if record.origin.trim().is_empty() {
        "（未知来源）".to_string()
    } else {
        record.origin.trim().to_string()
    };
    let when = display_time(&record.last_checked_at);
    match state {
        CampusSessionState::SignedOut => {
            "本机记录状态是未登录；请在应用内完成学校登录后点「我已登录」确认。".to_string()
        }
        CampusSessionState::SignedIn => format!(
            "用户于 {when} 在 {origin} 确认。这是本机记录，SciArk 不验证学校服务端的会话是否仍有效。"
        ),
        CampusSessionState::Expired => format!(
            "上次确认是 {when}（{origin}），已超过 8 小时窗口；请重新登录确认。"
        ),
        CampusSessionState::Blocked => format!(
            "上次尝试确认时页面被拦截（{when}，{origin}）：仍是登录墙或包含验证码，因此不能视为已登录。"
        ),
    }
}

// ---------------------------------------------------------------------------
// URL 解析与白名单
// ---------------------------------------------------------------------------

/// 绝对 http(s) 地址的解析结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

impl ParsedUrl {
    /// `scheme://host[:port]`（默认端口省略，host 小写、去掉尾部点）。
    pub fn origin(&self) -> String {
        match self.port {
            Some(port) => format!("{}://{}:{}", self.scheme, self.host, port),
            None => format!("{}://{}", self.scheme, self.host),
        }
    }
}

/// URL 解析失败的原因（中文原因见 [`UrlProblem::reason`]）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlProblem {
    Empty,
    NotAbsolute,
    UnsupportedScheme(String),
    NoHost,
    BadHost,
}

impl UrlProblem {
    /// 与 WinUI 白名单一致的中文原因。
    pub fn reason(&self) -> String {
        match self {
            Self::Empty => "地址为空".to_string(),
            Self::NotAbsolute => "不是有效的绝对地址".to_string(),
            Self::UnsupportedScheme(scheme) => {
                format!("只允许 http/https 地址（当前是 {scheme}）")
            }
            Self::NoHost => "地址没有主机名".to_string(),
            Self::BadHost => "地址的主机名无效".to_string(),
        }
    }
}

/// 解析绝对 http(s) URL；`{q}` 占位符会先被去掉。
pub fn parse_url(raw: &str) -> Result<ParsedUrl, UrlProblem> {
    let text = raw.trim().replace("{q}", "");
    let text = text.trim();
    if text.is_empty() {
        return Err(UrlProblem::Empty);
    }
    let Some((scheme_raw, rest)) = text.split_once("://") else {
        return Err(UrlProblem::NotAbsolute);
    };
    let mut scheme_chars = scheme_raw.chars();
    let Some(first) = scheme_chars.next() else {
        return Err(UrlProblem::NotAbsolute);
    };
    if !first.is_ascii_alphabetic()
        || !scheme_chars.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
    {
        return Err(UrlProblem::NotAbsolute);
    }
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(UrlProblem::UnsupportedScheme(scheme));
    }

    let authority_end = rest
        .find(|character| matches!(character, '/' | '?' | '#'))
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, tail)| tail)
        .unwrap_or(authority);
    if host_port.is_empty() {
        return Err(UrlProblem::NoHost);
    }

    let (host_raw, port_raw) = if let Some(stripped) = host_port.strip_prefix('[') {
        let Some(end) = stripped.find(']') else {
            return Err(UrlProblem::BadHost);
        };
        let host = &stripped[..end];
        let tail = &stripped[end + 1..];
        (host, tail)
    } else if host_port.matches(':').count() == 1 {
        let (host, tail) = host_port.split_once(':').unwrap_or((host_port, ""));
        (host, tail)
    } else if host_port.contains(':') {
        return Err(UrlProblem::BadHost);
    } else {
        (host_port, "")
    };

    let port = if port_raw.is_empty() {
        None
    } else {
        let digits = port_raw.strip_prefix(':').unwrap_or(port_raw);
        if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
            return Err(UrlProblem::BadHost);
        }
        let Ok(value) = digits.parse::<u32>() else {
            return Err(UrlProblem::BadHost);
        };
        if value == 0 || value > 65_535 {
            return Err(UrlProblem::BadHost);
        }
        let value = value as u16;
        if (scheme == "http" && value == 80) || (scheme == "https" && value == 443) {
            None
        } else {
            Some(value)
        }
    };

    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err(UrlProblem::NoHost);
    }
    if host.contains(':') {
        if !host
            .chars()
            .all(|character| character.is_ascii_hexdigit() || matches!(character, ':' | '.'))
        {
            return Err(UrlProblem::BadHost);
        }
    } else if !host.split('.').all(|label| {
        !label.is_empty()
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    }) {
        return Err(UrlProblem::BadHost);
    }

    Ok(ParsedUrl {
        scheme,
        host,
        port,
    })
}

/// 规范化来源地址为 `scheme://host[:port]`。
pub fn normalize_origin(raw: &str) -> Option<String> {
    parse_url(raw).ok().map(|parsed| parsed.origin())
}

/// 找出 `scheme:` 前缀（只做词法解析，用于给出“当前是 file/javascript”这类原因）。
pub fn scheme_of(raw: &str) -> Option<&str> {
    let index = raw.find(':')?;
    let scheme = &raw[..index];
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic()
        || !chars.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
    {
        return None;
    }
    Some(scheme)
}

/// 规范化地址输入：没有 scheme 时补 `https://`。
pub fn normalize_address_input(raw: &str) -> Result<String, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("地址为空".to_string());
    }
    if text.chars().any(char::is_whitespace) {
        return Err("地址不能包含空白字符".to_string());
    }
    if let Some(scheme) = scheme_of(text) {
        let lower = scheme.to_ascii_lowercase();
        if lower != "http" && lower != "https" {
            return Err(format!("只允许 http/https 地址（当前是 {lower}）"));
        }
        parse_url(text).map(|_| text.to_string()).map_err(|problem| problem.reason())
    } else {
        if !text.contains('.') {
            return Err("不是有效的绝对地址".to_string());
        }
        let candidate = format!("https://{text}");
        parse_url(&candidate)
            .map(|_| candidate.clone())
            .map_err(|problem| problem.reason())
    }
}

/// 白名单校验结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllowVerdict {
    pub allowed: bool,
    pub origin: String,
    pub reason: String,
}

impl AllowVerdict {
    fn allow(origin: String) -> Self {
        Self {
            allowed: true,
            origin,
            reason: String::new(),
        }
    }

    fn block(origin: &str, reason: &str) -> Self {
        Self {
            allowed: false,
            origin: origin.to_string(),
            reason: reason.to_string(),
        }
    }
}

/// 校园白名单：精确 origin + 学校根域（子域全部允许）。
#[derive(Clone, Debug, Default)]
pub struct CampusOriginAllowlist {
    origins: Vec<String>,
    domains: Vec<String>,
}

impl CampusOriginAllowlist {
    /// 空白名单（未加载到任何校园源时使用）。
    pub fn empty() -> Self {
        Self::default()
    }

    /// 从校园源清单和选校结果构造白名单（语义与 WinUI `CampusOriginAllowlist.Build` 一致）。
    pub fn build(sources: &[CampusSource], selection: Option<&CampusSchoolSelection>) -> Self {
        let mut allowlist = Self::default();
        for source in sources {
            if let Some(url) = source.search_url.as_deref() {
                allowlist.add_url(url);
            }
        }
        if let Some(selection) = selection {
            for value in selection.templates.values() {
                allowlist.add_url(value);
            }
            for value in selection.entries.values() {
                allowlist.add_url(value);
            }
            if !selection.vpn_host.trim().is_empty() {
                allowlist.add_host_or_url(&selection.vpn_host);
            }
            for root in &selection.roots {
                allowlist.add_root_domain(root);
            }
        }
        allowlist
    }

    /// 白名单条目总数（来源域名 + 学校域名）。
    pub fn count(&self) -> usize {
        self.origins.len() + self.domains.len()
    }

    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    pub fn domains(&self) -> &[String] {
        &self.domains
    }

    /// 检查地址是否在白名单内；允许时 `reason` 为空。
    pub fn check(&self, raw: &str) -> AllowVerdict {
        let text = raw.trim();
        if text.is_empty() {
            return AllowVerdict::block("", "地址为空");
        }
        let parsed = match parse_url(text) {
            Ok(parsed) => parsed,
            Err(problem) => return AllowVerdict::block("", &problem.reason()),
        };
        let origin = parsed.origin();
        if self.origins.iter().any(|known| known == &origin) {
            return AllowVerdict::allow(origin);
        }
        if self
            .domains
            .iter()
            .any(|domain| parsed.host == *domain || parsed.host.ends_with(&format!(".{domain}")))
        {
            return AllowVerdict::allow(origin);
        }
        AllowVerdict::block(&origin, &format!("来源 {origin} 不在校园白名单内"))
    }

    /// 一行白名单说明（界面底部展示）。
    pub fn describe(&self) -> String {
        if self.count() == 0 {
            return "白名单为空：没有校园来源或已选学校入口，无法确认登录。".to_string();
        }
        let mut names: Vec<&str> = Vec::new();
        names.extend(self.origins.iter().map(String::as_str));
        names.extend(self.domains.iter().map(String::as_str));
        let head: Vec<&str> = names.iter().take(6).copied().collect();
        let suffix = if names.len() > 6 { " 等" } else { "" };
        format!(
            "{} 个来源域名 + {} 个学校域名（{}{}）",
            self.origins.len(),
            self.domains.len(),
            head.join("、"),
            suffix
        )
    }

    fn add_url(&mut self, raw: &str) {
        let text = raw.trim().replace("{q}", "");
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let candidate = if scheme_of(text).is_some() {
            text.to_string()
        } else {
            format!("https://{text}")
        };
        if let Ok(parsed) = parse_url(&candidate) {
            let origin = parsed.origin();
            if !self.origins.contains(&origin) {
                self.origins.push(origin);
            }
        }
    }

    fn add_host_or_url(&mut self, raw: &str) {
        let text = raw.trim().replace("{q}", "");
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if scheme_of(text).is_some() {
            self.add_url(text);
        } else {
            self.add_url(&format!("https://{text}"));
        }
    }

    fn add_root_domain(&mut self, raw: &str) {
        let text = raw.trim().replace("{q}", "");
        if text.is_empty() {
            return;
        }
        let host = if text.contains("://") {
            match parse_url(&text) {
                Ok(parsed) => parsed.host,
                Err(_) => return,
            }
        } else {
            text.trim_matches('/').to_ascii_lowercase()
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if host.is_empty() || host.contains('/') || host.contains(':') || host.contains('@') {
            return;
        }
        if !host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
                })
        }) {
            return;
        }
        if !self.domains.contains(&host) {
            self.domains.push(host);
        }
    }
}

// ---------------------------------------------------------------------------
// 登录门（与 WinUI `CampusLoginGate` 对齐）
// ---------------------------------------------------------------------------

/// 登录门判定结果类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampusGateKind {
    Allowed,
    NotLoaded,
    SchemeRejected,
    NotAllowlisted,
    ProbeUnavailable,
    LoginWall,
    Captcha,
}

impl CampusGateKind {
    /// 这些结果都表示“不能视为已登录”。
    pub fn blocked(self) -> bool {
        matches!(
            self,
            Self::SchemeRejected | Self::NotAllowlisted | Self::LoginWall | Self::Captcha
        )
    }
}

/// 一次登录确认的判定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampusGateResult {
    pub kind: CampusGateKind,
    pub message: String,
    pub origin: String,
}

impl CampusGateResult {
    pub fn allowed(&self) -> bool {
        self.kind == CampusGateKind::Allowed
    }

    pub fn blocked(&self) -> bool {
        self.kind.blocked()
    }
}

/// `sciarkCampus.probe()` 的必要字段。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CampusProbe {
    pub url: String,
    pub title: String,
    pub login_wall: bool,
    pub captcha: bool,
    pub forms: usize,
    pub candidates: usize,
}

/// 从页面脚本返回的 JSON 里读 probe。
pub fn parse_probe(value: &Value) -> Option<CampusProbe> {
    let object = value.as_object()?;
    Some(CampusProbe {
        url: object
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        title: object
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        login_wall: object
            .get("loginWall")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        captcha: object
            .get("captcha")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        forms: object
            .get("forms")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0),
        candidates: object
            .get("candidates")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0),
    })
}

/// `sciarkCampus.extract(limit)` 的结果。
#[derive(Clone, Debug, Default)]
pub struct CampusExtract {
    pub url: String,
    pub title: String,
    pub extraction: String,
    pub records: Vec<LiteratureRecord>,
    pub warning: String,
}

impl CampusExtract {
    /// 状态行里显示的页面名：优先标题，其次 URL。
    fn page_label(&self) -> String {
        let title = self.title.trim();
        if !title.is_empty() {
            return title.to_string();
        }
        let url = self.url.trim();
        if url.is_empty() {
            "未命名页面".to_string()
        } else {
            url.to_string()
        }
    }
}

/// 从页面脚本返回的 JSON 里读题录，并统一成 `papers.import` 的形状。
pub fn parse_extract(value: &Value) -> Result<CampusExtract, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "页面脚本没有返回 JSON 对象。".to_string())?;
    let items: Vec<Value> = object
        .get("records")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut records = Vec::new();
    for item in items.iter().take(EXTRACT_LIMIT) {
        if let Some(record) = record_from_value(item) {
            records.push(record);
        }
    }
    Ok(CampusExtract {
        url: object
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        title: object
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        extraction: object
            .get("extraction")
            .and_then(Value::as_str)
            .unwrap_or("none")
            .to_string(),
        records,
        warning: object
            .get("warning")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
    })
}

fn record_from_value(value: &Value) -> Option<LiteratureRecord> {
    let object = value.as_object()?;
    let title = object
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let mut authors: Vec<String> = Vec::new();
    match object.get("authors") {
        Some(Value::Array(items)) => {
            for item in items {
                if let Some(author) = item.as_str() {
                    let author = author.trim().to_string();
                    if !author.is_empty() && !authors.contains(&author) {
                        authors.push(author);
                    }
                }
            }
        }
        Some(Value::String(author)) => {
            let author = author.trim().to_string();
            if !author.is_empty() {
                authors.push(author);
            }
        }
        _ => {}
    }
    let year = object
        .get("year")
        .and_then(Value::as_i64)
        .map(|year| year as i32)
        .filter(|year| *year > 0);
    Some(LiteratureRecord {
        title,
        authors,
        year,
        venue: optional_text(object.get("venue")).unwrap_or_default(),
        doi: optional_text(object.get("doi")),
        abstract_text: object
            .get("abstract")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
        url: optional_text(object.get("url")),
        source: "campus".to_string(),
    })
}

fn optional_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// 登录门判定（顺序与文案与 WinUI 一致）。
pub fn evaluate_login_gate(
    page_url: Option<&str>,
    allowlist: &CampusOriginAllowlist,
    probe: Option<&CampusProbe>,
) -> CampusGateResult {
    let result = |kind: CampusGateKind, message: String, origin: String| CampusGateResult {
        kind,
        message,
        origin,
    };
    let url = page_url.map(str::trim).unwrap_or_default();

    if url.is_empty() || url.eq_ignore_ascii_case("about:blank") {
        return result(
            CampusGateKind::NotLoaded,
            "页面尚未加载完成，请等校园页面显示后再确认。".to_string(),
            String::new(),
        );
    }

    let Some(scheme) = scheme_of(url) else {
        return result(
            CampusGateKind::SchemeRejected,
            "当前地址不是有效的绝对地址，无法确认登录。".to_string(),
            String::new(),
        );
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return result(
            CampusGateKind::SchemeRejected,
            format!("当前地址使用 {scheme} 协议；校园登录只确认 http/https 页面。"),
            String::new(),
        );
    }
    if parse_url(url).is_err() {
        return result(
            CampusGateKind::SchemeRejected,
            "当前地址不是有效的绝对地址，无法确认登录。".to_string(),
            String::new(),
        );
    }

    let verdict = allowlist.check(url);
    if !verdict.allowed {
        let shown_origin = if verdict.origin.is_empty() {
            "（未知来源）".to_string()
        } else {
            verdict.origin.clone()
        };
        return result(
            CampusGateKind::NotAllowlisted,
            format!(
                "当前页面来源 {shown_origin} 不在校园白名单内（{}）。白名单只包含校园来源域名和所选学校的入口域名，请回到校园入口再确认登录。",
                verdict.reason
            ),
            verdict.origin,
        );
    }

    let Some(probe) = probe else {
        return result(
            CampusGateKind::ProbeUnavailable,
            "无法读取当前页面结构（可能被内容安全策略限制），因此无法确认它不是登录墙或验证码页。请等页面加载完成后重试。".to_string(),
            verdict.origin,
        );
    };
    if probe.captcha {
        return result(
            CampusGateKind::Captcha,
            "当前页包含验证码或人机验证，不能确认为已登录；请完成验证并进入检索结果页后再确认。".to_string(),
            verdict.origin,
        );
    }
    if probe.login_wall {
        return result(
            CampusGateKind::LoginWall,
            "当前页仍像学校登录页（登录墙），不能确认为已登录；请先完成学校登录并打开检索结果页。".to_string(),
            verdict.origin,
        );
    }
    result(
        CampusGateKind::Allowed,
        "已记录本地登录状态（只保存在这台电脑，不含密码、Cookie 或令牌）。".to_string(),
        verdict.origin,
    )
}

/// 白名单拦截时的提示条文案（含完整 URL 与原因）。
pub fn blocked_message(url: Option<&str>, reason: &str) -> String {
    let shown = url
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .unwrap_or("（未知地址）");
    let reason_text = if reason.trim().is_empty() {
        "该地址不在校园白名单内。".to_string()
    } else {
        format!("已拦截：{}。", reason.trim())
    };
    format!(
        "{shown}\n{reason_text} 白名单只包含 literature.campusSources 的来源域名和所选学校的入口域名；如学校登录需要其他域名，请改用「系统浏览器」。"
    )
}

/// 某个校园源的入口地址（优先选校派生入口，去掉 `{q}` 占位及其 query 段）。
pub fn entry_url_for(
    source: &CampusSource,
    selection: Option<&CampusSchoolSelection>,
) -> Option<String> {
    let raw = selection
        .and_then(|selection| selection.template(&source.id))
        .map(str::to_string)
        .or_else(|| source.search_url.clone())?;
    let cleaned = campus_entry_url(&raw);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(normalize_address_input(trimmed).unwrap_or_else(|_| trimmed.to_string()))
}

/// 默认入口：优先 Web of Science，其次第一个有 URL 的源。
pub fn preferred_entry(
    sources: &[CampusSource],
    selection: Option<&CampusSchoolSelection>,
) -> Option<String> {
    if let Some(source) = sources.iter().find(|source| source.id == "campus-db-1") {
        if let Some(url) = entry_url_for(source, selection) {
            return Some(url);
        }
    }
    sources
        .iter()
        .find_map(|source| entry_url_for(source, selection))
}

/// 「退出并清除」的结果文案；第二个返回值表示是否全部清除成功。
pub fn logout_report(
    record: Result<bool, String>,
    data: Option<Result<(), String>>,
    profile: Result<(), String>,
) -> (String, bool) {
    let mut parts: Vec<String> = Vec::new();
    let mut complete = true;
    match record {
        Ok(true) => parts.push("本机登录记录已清除。".to_string()),
        Ok(false) => parts.push("本机登录记录：没有记录需要清除。".to_string()),
        Err(error) => {
            complete = false;
            parts.push(format!("本机登录记录清除失败：{error}"));
        }
    }
    match data {
        Some(Ok(())) => parts.push("WebKit 网站数据（Cookie、LocalStorage、缓存）已清除。".to_string()),
        Some(Err(error)) => {
            complete = false;
            parts.push(format!("WebKit 网站数据清除失败：{error}"));
        }
        None => {
            complete = false;
            parts.push("未能获得 WebsiteDataManager，WebKit 网站数据未清除。".to_string());
        }
    }
    match profile {
        Ok(()) => parts.push("校园配置目录已删除。".to_string()),
        Err(error) => {
            complete = false;
            parts.push(format!("校园配置目录未能删除：{error}"));
        }
    }
    if complete {
        parts.push("请重新点击「在应用内登录」完成登录确认。".to_string());
    }
    (parts.join("\n"), complete)
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

/// 打开应用内校园登录窗口。
///
/// `project` 为空时仍可浏览与探测页面，但「提取文献」会提示未关联项目。
/// `source_id` 用于把探针生成的规则补上来源；`start_url` 覆盖默认入口。
pub fn open(
    state: &Rc<AppState>,
    project: Option<&ProjectSummary>,
    source_id: Option<&str>,
    start_url: Option<&str>,
    anchor: &impl IsA<gtk::Widget>,
) -> gtk::ApplicationWindow {
    prepare_webkit_environment();

    let sources = state.client.campus_sources().unwrap_or_default();
    let selection = state.client.selected_campus_school().ok().flatten();
    let allowlist = Rc::new(if sources.is_empty() {
        CampusOriginAllowlist::empty()
    } else {
        CampusOriginAllowlist::build(&sources, selection.as_ref())
    });

    let entry = start_url
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_string)
        .or_else(|| {
            source_id
                .and_then(|id| sources.iter().find(|source| source.id == id))
                .and_then(|source| entry_url_for(source, selection.as_ref()))
        })
        .or_else(|| preferred_entry(&sources, selection.as_ref()));

    let opened_source_id = source_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .or_else(|| {
            entry.as_deref().and_then(|entry| {
                sources
                    .iter()
                    .find(|source| {
                        entry_url_for(source, selection.as_ref()).as_deref() == Some(entry)
                    })
                    .map(|source| source.id.clone())
            })
        });

    let project_id = project
        .map(|project| project.id.trim().to_string())
        .filter(|id| !id.is_empty());
    let selection_name = selection
        .as_ref()
        .map(|selection| selection.name.trim().to_string())
        .unwrap_or_default();

    let session_path = session_path(&state.data_dir);
    let data_dir = state.data_dir.clone();

    let window = gtk::ApplicationWindow::builder()
        .title("校园登录 · M2.3.2")
        .default_width(1120)
        .default_height(860)
        .build();
    if let Some(root) = anchor.root() {
        if let Some(parent) = root.downcast_ref::<gtk::Window>() {
            window.set_transient_for(Some(parent));
            if window.application().is_none() {
                window.set_application(parent.application().as_ref());
            }
        }
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.set_child(Some(&root));

    // ---- 导航工具栏 ----
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    toolbar.set_margin_top(10);
    toolbar.set_margin_bottom(6);
    toolbar.set_margin_start(12);
    toolbar.set_margin_end(12);
    root.append(&toolbar);

    let back = nav_button("go-previous-symbolic", "后退", "campus-back");
    let forward = nav_button("go-next-symbolic", "前进", "campus-forward");
    let reload = nav_button("view-refresh-symbolic", "重新加载当前页面", "campus-reload");
    let stop = nav_button("process-stop-symbolic", "停止加载", "campus-stop");
    stop.set_sensitive(false);
    let address = gtk::Entry::new();
    address.set_widget_name("campus-address");
    address.set_hexpand(true);
    address.set_placeholder_text(Some("输入校园检索入口，例如 https://www.webofscience.com/wos/woscc/basic-search"));
    address.set_text(entry.as_deref().unwrap_or(""));
    let open_address = gtk::Button::with_label("打开");
    open_address.set_widget_name("campus-open-address");
    toolbar.append(&back);
    toolbar.append(&forward);
    toolbar.append(&reload);
    toolbar.append(&stop);
    toolbar.append(&address);
    toolbar.append(&open_address);

    // ---- 动作栏 ----
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_margin_start(12);
    actions.set_margin_end(12);
    actions.set_margin_bottom(8);
    root.append(&actions);
    let sign_in = gtk::Button::with_label("我已登录");
    sign_in.set_widget_name("campus-mark-signed-in");
    sign_in.set_tooltip_text(Some("读取当前页结构并记录本机登录状态（不含密码、Cookie 或令牌）"));
    sign_in.add_css_class("suggested-action");
    let extract = gtk::Button::with_label("提取文献");
    extract.set_widget_name("campus-extract");
    extract.set_tooltip_text(Some("从当前检索结果页提取题录并导入当前课题"));
    let analyze = gtk::Button::with_label("分析页面结构");
    analyze.set_widget_name("campus-analyze");
    analyze.set_tooltip_text(Some("探测当前页并生成启发式提取规则"));
    let logout = gtk::Button::with_label("退出并清除");
    logout.set_widget_name("campus-logout");
    logout.add_css_class("destructive-action");
    let external = gtk::Button::with_label("系统浏览器");
    external.set_widget_name("campus-external");
    external.set_tooltip_text(Some("在系统浏览器里打开当前地址（白名单之外的域名回退方案）"));
    actions.append(&sign_in);
    actions.append(&extract);
    actions.append(&analyze);
    actions.append(&external);
    actions.append(&logout);

    // ---- 提示条 ----
    let banner = gtk::Label::new(None);
    banner.set_widget_name("campus-banner");
    banner.set_wrap(true);
    banner.set_xalign(0.0);
    banner.set_selectable(true);
    banner.set_margin_start(12);
    banner.set_margin_end(12);
    banner.set_margin_bottom(6);
    banner.set_visible(false);
    root.append(&banner);

    // ---- WebView ----
    let profile_root = Path::new(&data_dir).join("campus-webview");
    let data_path = profile_root.join("data");
    let cache_path = profile_root.join("cache");
    let _ = std::fs::create_dir_all(&data_path);
    let _ = std::fs::create_dir_all(&cache_path);
    let data_text = data_path.to_string_lossy().to_string();
    let cache_text = cache_path.to_string_lossy().to_string();
    let network = webkit6::NetworkSession::new(Some(&data_text), Some(&cache_text));

    // 注意：同时给 WebView 设置 NetworkSession 与 UserContentManager 会让
    // WebKitGTK 2.52 取消首个导航（实测 load_failed=Operation was cancelled）。
    // 桥脚本改由 load_changed::Finished 里的 ensure_bridge() 注入（幂等，与 WinUI
    // 的 EnsureBridgeAsync 一致），这样持久会话（Cookie/缓存）也不受影响。
    let webview = webkit6::WebView::builder().network_session(&network).build();
    webview.set_widget_name("campus-webview");
    webview.set_vexpand(true);
    webview.set_hexpand(true);
    root.append(&webview);

    // ---- 状态与白名单 ----
    let status = gtk::Label::new(Some("正在准备校园页面……"));
    status.set_widget_name("campus-status");
    status.set_wrap(true);
    status.set_xalign(0.0);
    status.set_selectable(true);
    status.set_margin_start(12);
    status.set_margin_end(12);
    status.set_margin_top(6);
    root.append(&status);

    let session_label = gtk::Label::new(Some(&session_text(&session_path)));
    session_label.set_widget_name("campus-session");
    session_label.set_wrap(true);
    session_label.set_xalign(0.0);
    session_label.set_selectable(true);
    session_label.set_margin_start(12);
    session_label.set_margin_end(12);
    session_label.set_margin_top(4);
    root.append(&session_label);

    let whitelist_label = gtk::Label::new(Some(&format!(
        "白名单：{}。页面脚本只读 DOM，不读取密码、Cookie 或令牌；登录状态只保存在本机。",
        allowlist.describe()
    )));
    whitelist_label.set_wrap(true);
    whitelist_label.set_xalign(0.0);
    whitelist_label.set_margin_start(12);
    whitelist_label.set_margin_end(12);
    whitelist_label.set_margin_top(4);
    whitelist_label.set_margin_bottom(10);
    whitelist_label.add_css_class("dim-label");
    let whitelist_tooltip = if allowlist.count() == 0 {
        "白名单为空：没有校园来源或已选学校入口，无法确认登录。".to_string()
    } else {
        format!(
            "来源域名：{}\n学校域名：{}",
            if allowlist.origins().is_empty() {
                "（无）".to_string()
            } else {
                allowlist.origins().join("、")
            },
            if allowlist.domains().is_empty() {
                "（无）".to_string()
            } else {
                allowlist.domains().join("、")
            }
        )
    };
    whitelist_label.set_tooltip_text(Some(&whitelist_tooltip));
    root.append(&whitelist_label);

    // ---- 导航按钮 ----
    {
        let webview = webview.clone();
        back.connect_clicked(move |_| webview.go_back());
    }
    {
        let webview = webview.clone();
        forward.connect_clicked(move |_| webview.go_forward());
    }
    {
        let webview = webview.clone();
        reload.connect_clicked(move |_| webview.reload());
    }
    {
        let webview = webview.clone();
        stop.connect_clicked(move |_| webview.stop_loading());
    }
    {
        let webview = webview.clone();
        let allowlist = allowlist.clone();
        let address = address.clone();
        let address_for_navigate = address.clone();
        let status = status.clone();
        let banner = banner.clone();
        let navigate = Rc::new(move || {
            navigate_to(
                &webview,
                &allowlist,
                &address_for_navigate,
                &status,
                &banner,
            );
        });
        let navigate_for_button = navigate.clone();

        open_address.connect_clicked(move |_| navigate());
        address.connect_activate(move |_| navigate_for_button());
    }
    {
        let webview = webview.clone();
        let address = address.clone();
        external.connect_clicked(move |_| {
            let url = webview
                .uri()
                .map(|uri| uri.to_string())
                .filter(|uri| {
                    !uri.trim().is_empty() && !uri.eq_ignore_ascii_case("about:blank")
                })
                .unwrap_or_else(|| address.text().to_string());
            open_in_system_browser(&url);
        });
    }

    // ---- 加载事件 ----
    {
        let address = address.clone();
        let back = back.clone();
        let forward = forward.clone();
        let reload = reload.clone();
        let stop = stop.clone();
        let status = status.clone();
        let banner = banner.clone();
        let allowlist = allowlist.clone();
        webview.connect_load_changed(move |view, event| match event {
            webkit6::LoadEvent::Started => {
                let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
                set_status(&status, &format!("正在加载 {uri}"), false);
                banner.set_visible(false);
                sync_navigation(&back, &forward, &reload, &stop, view);
            }
            webkit6::LoadEvent::Finished => {
                ensure_bridge(view, &status, &banner);
                sync_navigation(&back, &forward, &reload, &stop, view);
                let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
                if address.text() != uri {
                    address.set_text(&uri);
                }
                let verdict = allowlist.check(&uri);
                if verdict.allowed {
                    set_status(&status, &format!("已加载 {}", verdict.origin), false);
                } else {
                    show_banner(
                        &banner,
                        &blocked_message(Some(&uri), &verdict.reason),
                        true,
                    );
                }
            }
            _ => {
                sync_navigation(&back, &forward, &reload, &stop, view);
            }
        });
    }
    {
        let banner = banner.clone();
        let status = status.clone();
        webview.connect_load_failed(move |_view, _event, failing_uri, error| {
            show_banner(
                &banner,
                &format!(
                    "加载失败：{failing_uri}\n{error}。请检查校园网络，或改用「系统浏览器」。"
                ),
                true,
            );
            set_status(&status, "页面加载失败。", true);
            false
        });
    }
    {
        let allowlist = allowlist.clone();
        let banner = banner.clone();
        let status = status.clone();
        let webview_for_policy = webview.clone();
        webview.connect_decide_policy(move |_view, decision, decision_type| {
            match decision_type {
                webkit6::PolicyDecisionType::NavigationAction
                | webkit6::PolicyDecisionType::NewWindowAction => {
                    let Some(navigation) =
                        decision.downcast_ref::<webkit6::NavigationPolicyDecision>()
                    else {
                        return false;
                    };
                    let Some(action) = navigation.navigation_action() else {
                        return false;
                    };
                    let uri = action
                        .request()
                        .and_then(|request| request.uri())
                        .map(|uri| uri.to_string())
                        .unwrap_or_default();
                    if uri.trim().is_empty() || uri.eq_ignore_ascii_case("about:blank") {
                        return false;
                    }
                    let verdict = allowlist.check(&uri);
                    if verdict.allowed {
                        if matches!(
                            decision_type,
                            webkit6::PolicyDecisionType::NewWindowAction
                        ) {
                            // 新窗口请求在同一个 WebView 里打开，保持白名单约束。
                            webview_for_policy.load_uri(&uri);
                            decision.ignore();
                            return true;
                        }
                        return false;
                    }
                    show_banner(&banner, &blocked_message(Some(&uri), &verdict.reason), true);
                    set_status(&status, "已拦截导航：目标地址不在校园白名单内。", true);
                    decision.ignore();
                    true
                }
                webkit6::PolicyDecisionType::Response => {
                    let Some(response) =
                        decision.downcast_ref::<webkit6::ResponsePolicyDecision>()
                    else {
                        return false;
                    };
                    if !response.is_main_frame_main_resource() {
                        return false;
                    }
                    let uri = response
                        .request()
                        .and_then(|request| request.uri())
                        .map(|uri| uri.to_string())
                        .unwrap_or_default();
                    let verdict = allowlist.check(&uri);
                    if verdict.allowed {
                        return false;
                    }
                    show_banner(&banner, &blocked_message(Some(&uri), &verdict.reason), true);
                    set_status(&status, "已拦截页面：目标地址不在校园白名单内。", true);
                    decision.ignore();
                    true
                }
                _ => false,
            }
        });
    }

    // ---- 我已登录 ----
    {
        let webview = webview.clone();
        let allowlist = allowlist.clone();
        let session_path = session_path.clone();
        let session_label = session_label.clone();
        let status = status.clone();
        let banner = banner.clone();
        let source = opened_source_id.clone();
        sign_in.connect_clicked(move |_| {
            mark_signed_in(
                &webview,
                &allowlist,
                source.as_deref(),
                &session_path,
                &session_label,
                &status,
                &banner,
            );
        });
    }

    // ---- 提取文献 ----
    {
        let state = state.clone();
        let webview = webview.clone();
        let project_id = project_id.clone();
        let status = status.clone();
        let banner = banner.clone();
        extract.connect_clicked(move |_| {
            extract_and_import(&state, &webview, project_id.as_deref(), &status, &banner);
        });
    }

    // ---- 分析页面结构 ----
    {
        let state = state.clone();
        let webview = webview.clone();
        let parent = window.clone();
        let selection_name = selection_name.clone();
        let source = opened_source_id.clone();
        let status = status.clone();
        let banner = banner.clone();
        analyze.connect_clicked(move |_| {
            analyze_page(
                &state,
                &webview,
                parent.upcast_ref::<gtk::Window>(),
                &selection_name,
                source.as_deref(),
                &status,
                &banner,
            );
        });
    }

    // ---- 退出并清除 ----
    {
        let state = state.clone();
        let parent = window.clone();
        let network = network.clone();
        let webview = webview.clone();
        let session_path = session_path.clone();
        let session_label = session_label.clone();
        let status = status.clone();
        let banner = banner.clone();
        logout.connect_clicked(move |_| {
            open_logout_window(
                &state,
                parent.upcast_ref::<gtk::Window>(),
                &network,
                &webview,
                &session_path,
                &session_label,
                &status,
                &banner,
            );
        });
    }

    if let Some(entry) = entry.as_deref() {
        let verdict = allowlist.check(entry);
        if verdict.allowed {
            webview.load_uri(entry);
        } else {
            show_banner(&banner, &blocked_message(Some(entry), &verdict.reason), true);
        }
    } else {
        show_banner(
            &banner,
            "没有可用的校园入口：请先在「校园认证源」里选择学校，或直接输入检索入口地址。",
            false,
        );
    }

    window.present();
    window
}

fn nav_button(icon_name: &str, tooltip: &str, widget_name: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon_name);
    button.set_widget_name(widget_name);
    button.set_tooltip_text(Some(tooltip));
    button
}

fn sync_navigation(
    back: &gtk::Button,
    forward: &gtk::Button,
    reload: &gtk::Button,
    stop: &gtk::Button,
    webview: &webkit6::WebView,
) {
    back.set_sensitive(webview.can_go_back());
    forward.set_sensitive(webview.can_go_forward());
    let loading = webview.is_loading();
    reload.set_sensitive(!loading);
    stop.set_sensitive(loading);
}

fn set_status(label: &gtk::Label, text: &str, is_error: bool) {
    label.set_text(text);
    if is_error {
        label.add_css_class("library-status-error");
    } else {
        label.remove_css_class("library-status-error");
    }
}

fn show_banner(banner: &gtk::Label, text: &str, is_error: bool) {
    if text.trim().is_empty() {
        banner.set_visible(false);
        return;
    }
    banner.set_text(text);
    if is_error {
        banner.add_css_class("library-status-error");
    } else {
        banner.remove_css_class("library-status-error");
    }
    banner.set_visible(true);
}

fn navigate_to(
    webview: &webkit6::WebView,
    allowlist: &CampusOriginAllowlist,
    address: &gtk::Entry,
    status: &gtk::Label,
    banner: &gtk::Label,
) {
    let raw = address.text().to_string();
    match normalize_address_input(&raw) {
        Ok(url) => {
            let verdict = allowlist.check(&url);
            if verdict.allowed {
                banner.set_visible(false);
                set_status(status, &format!("正在打开 {url}"), false);
                webview.load_uri(&url);
            } else {
                show_banner(banner, &blocked_message(Some(&url), &verdict.reason), true);
                set_status(status, "已拦截地址：不在校园白名单内。", true);
            }
        }
        Err(error) => {
            show_banner(banner, &format!("无法打开地址：{error}"), true);
            set_status(status, &error, true);
        }
    }
}

fn session_text(path: &Path) -> String {
    let loaded = load_session(path);
    let state = evaluate_session(Some(&loaded.record), now_unix());
    let mut text = format!(
        "本机会话：{} · {}",
        state.label(),
        describe_session(Some(&loaded.record), state, now_unix())
    );
    if let Some(warning) = loaded.warning.as_deref() {
        text.push('\n');
        text.push_str(warning);
    }
    text
}

fn ensure_bridge(webview: &webkit6::WebView, status: &gtk::Label, banner: &gtk::Label) {
    let script = format!(
        "{BRIDGE_SCRIPT}\n;(window.sciarkCampus && window.sciarkCampus.version) || ''"
    );
    let status = status.clone();
    let banner = banner.clone();
    webview.evaluate_javascript(
        &script,
        None,
        None,
        None::<&gtk::gio::Cancellable>,
        move |result| match result {
            Ok(value) => {
                let version = value.to_str().to_string();
                if version == BRIDGE_VERSION {
                    banner.set_visible(false);
                } else {
                    let message = format!(
                        "页面脚本未注入成功（版本：{version}）。请等待页面加载完成后再试；若页面设置了严格的内容安全策略，请改用「系统浏览器」导出 RIS。"
                    );
                    show_banner(&banner, &message, true);
                    set_status(&status, "页面脚本未注入成功。", true);
                }
            }
            Err(error) => {
                show_banner(
                    &banner,
                    &format!(
                        "页面脚本注入失败：{error}。请等页面加载完成后重试；若页面设置了严格的内容安全策略，请改用「系统浏览器」。"
                    ),
                    true,
                );
            }
        },
    );
}

fn probe_page(
    webview: &webkit6::WebView,
    done: impl FnOnce(Option<CampusProbe>, Option<Value>, Option<String>) + 'static,
) {
    let slot = RefCell::new(Some(done));
    // 页面脚本可能还没在 Finished 时注入（例如加载一直未结束），这里先跑一遍
    // 幂等的桥脚本，保证「我已登录」「分析页面结构」不依赖 Finished 的时序。
    let script = format!(
        "{BRIDGE_SCRIPT}
;(window.sciarkCampus && window.sciarkCampus.probe ? window.sciarkCampus.probe() : null)"
    );
    webview.evaluate_javascript(
        &script,
        None,
        None,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            let Some(done) = slot.into_inner() else {
                return;
            };
            match result {
                Ok(value) => {
                    let raw = value
                        .to_json(0)
                        .map(|text| text.to_string())
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
                    if raw.as_ref().map(Value::is_null).unwrap_or(true) {
                        done(None, None, None);
                    } else {
                        match raw.as_ref().and_then(parse_probe) {
                            Some(probe) => done(Some(probe), raw, None),
                            None => done(
                                None,
                                raw,
                                Some("页面探测结果不是可解析的 JSON 对象。".to_string()),
                            ),
                        }
                    }
                }
                Err(error) => done(
                    None,
                    None,
                    Some(format!("无法执行页面探测脚本：{error}")),
                ),
            }
        },
    );
}

fn extract_page(
    webview: &webkit6::WebView,
    done: impl FnOnce(Result<CampusExtract, String>) + 'static,
) {
    let slot = RefCell::new(Some(done));
    let script = format!(
        "{BRIDGE_SCRIPT}
;(window.sciarkCampus && window.sciarkCampus.extract ? window.sciarkCampus.extract({EXTRACT_LIMIT}) : null)"
    );
    webview.evaluate_javascript(
        &script,
        None,
        None,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            let Some(done) = slot.into_inner() else {
                return;
            };
            match result {
                Ok(value) => {
                    let raw = value
                        .to_json(0)
                        .map(|text| text.to_string())
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
                    match raw {
                        Some(raw) if !raw.is_null() => done(parse_extract(&raw)),
                        _ => done(Err(
                            "页面脚本没有返回提取结果：请确认页面已加载完成，并等脚本注入后重试。"
                                .to_string(),
                        )),
                    }
                }
                Err(error) => done(Err(format!("无法执行页面提取脚本：{error}"))),
            }
        },
    );
}

fn mark_signed_in(
    webview: &webkit6::WebView,
    allowlist: &CampusOriginAllowlist,
    source_id: Option<&str>,
    session_path: &Path,
    session_label: &gtk::Label,
    status: &gtk::Label,
    banner: &gtk::Label,
) {
    let uri = webview.uri().map(|uri| uri.to_string());
    let loaded = uri
        .as_deref()
        .map(|uri| {
            let trimmed = uri.trim();
            !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("about:blank")
        })
        .unwrap_or(false);
    if !loaded {
        let gate = evaluate_login_gate(uri.as_deref(), allowlist, None);
        set_status(status, &gate.message, !gate.allowed());
        if gate.blocked() {
            show_banner(banner, &gate.message, true);
        } else {
            banner.set_visible(false);
        }
        return;
    }

    let session_path = session_path.to_path_buf();
    let session_label = session_label.clone();
    let status = status.clone();
    let banner = banner.clone();
    let allowlist = allowlist.clone();
    let source_id = source_id.map(str::to_string);
    let page_uri = uri.unwrap_or_default();

    probe_page(webview, move |probe, _raw, probe_error| {
        let gate = evaluate_login_gate(Some(page_uri.as_str()), &allowlist, probe.as_ref());
        if gate.allowed() || gate.blocked() {
            let state = if gate.allowed() {
                CampusSessionState::SignedIn
            } else {
                CampusSessionState::Blocked
            };
            let record = CampusSessionRecord {
                state: state.as_str().to_string(),
                origin: gate.origin.clone(),
                source_id: source_id.clone().unwrap_or_default(),
                last_checked_at: format_iso8601_utc(now_unix()),
            };
            match save_session(&session_path, &record) {
                Ok(saved) => {
                    session_label.set_text(&session_text(&session_path));
                    let mut message = gate.message.clone();
                    if let Some(error) = probe_error.as_deref() {
                        message.push('\n');
                        message.push_str(error);
                    }
                    message.push_str(&format!(
                        "\n记录时间：{}，来源：{}。",
                        display_time(&saved.last_checked_at),
                        if saved.origin.is_empty() {
                            "（未知来源）"
                        } else {
                            saved.origin.as_str()
                        }
                    ));
                    if gate.allowed() {
                        set_status(&status, &message, false);
                        banner.set_visible(false);
                    } else {
                        show_banner(&banner, &message, true);
                        set_status(&status, "已记录被拦截状态。", true);
                    }
                }
                Err(error) => {
                    let message = if gate.allowed() {
                        format!("无法保存本地登录状态：{error}")
                    } else {
                        format!("{}（本地记录写入失败：{error}）", gate.message)
                    };
                    show_banner(&banner, &message, true);
                    set_status(&status, &message, true);
                }
            }
        } else {
            let mut message = gate.message.clone();
            if let Some(error) = probe_error.as_deref() {
                message.push('\n');
                message.push_str(error);
            }
            set_status(&status, &message, true);
            show_banner(&banner, &message, true);
        }
    });
}

fn extract_and_import(
    state: &Rc<AppState>,
    webview: &webkit6::WebView,
    project_id: Option<&str>,
    status: &gtk::Label,
    banner: &gtk::Label,
) {
    let state = state.clone();
    let status = status.clone();
    let banner = banner.clone();
    let project_id = project_id.map(str::to_string);
    extract_page(webview, move |result| match result {
        Ok(extract) => {
            if extract.records.is_empty() {
                let mut message = format!(
                    "当前页「{}」识别到 0 条文献（{}）。",
                    extract.page_label(),
                    if extract.extraction.trim().is_empty() {
                        "none"
                    } else {
                        extract.extraction.trim()
                    }
                );
                if !extract.warning.trim().is_empty() {
                    message.push(' ');
                    message.push_str(extract.warning.trim());
                }
                set_status(&status, &message, true);
                show_banner(&banner, &message, false);
                return;
            }
            let Some(project_id) = project_id.as_deref() else {
                set_status(&status, "未关联项目，无法导入文献。", true);
                return;
            };
            match state.client.import_papers(project_id, &extract.records) {
                Ok(summary) => {
                    let mut message = format!(
                        "当前页「{}」识别 {} 条，导入 {} 条，重复 {} 条。",
                        extract.page_label(),
                        extract.records.len(),
                        summary.imported,
                        summary.duplicates
                    );
                    if extract.warning.trim().is_empty() {
                        message.push_str(" 页面提取结果是未经验证的公开文本：请核对标题、年份和 DOI 后再在论文库中使用。");
                    } else {
                        message.push(' ');
                        message.push_str(extract.warning.trim());
                    }
                    set_status(&status, &message, false);
                    banner.set_visible(false);
                    state.refresh_ui();
                }
                Err(error) => {
                    let message = format!("导入失败：{}", error.user_message());
                    set_status(&status, &message, true);
                    show_banner(&banner, &message, true);
                }
            }
        }
        Err(error) => {
            set_status(&status, &error, true);
            show_banner(&banner, &error, true);
        }
    });
}

fn analyze_page(
    state: &Rc<AppState>,
    webview: &webkit6::WebView,
    parent: &gtk::Window,
    selection_name: &str,
    source_id: Option<&str>,
    status: &gtk::Label,
    banner: &gtk::Label,
) {
    let state = state.clone();
    let parent = parent.clone();
    let selection_name = selection_name.to_string();
    let source_id = source_id.map(str::to_string);
    let status = status.clone();
    let banner = banner.clone();
    probe_page(webview, move |probe, raw, error| {
        let Some(probe) = probe else {
            let message = error.unwrap_or_else(|| {
                "无法读取当前页面结构（可能被内容安全策略限制），因此无法生成页面规则。请等页面加载完成后重试。"
                    .to_string()
            });
            set_status(&status, &message, true);
            show_banner(&banner, &message, true);
            return;
        };
        if probe.url.trim().is_empty() {
            set_status(&status, "页面探测没有返回有效 URL，无法生成规则。", true);
            return;
        }
        let Some(raw) = raw else {
            set_status(&status, "页面探测没有返回 JSON，无法生成规则。", true);
            return;
        };
        match state.client.propose_campus_page_schema(&raw) {
            Ok(proposal) => {
                set_status(&status, "已根据当前页生成规则建议（启发式）。", false);
                open_proposal_window(
                    &state,
                    &parent,
                    &selection_name,
                    source_id.as_deref(),
                    &probe,
                    &proposal,
                    &status,
                );
            }
            Err(error) => {
                let message = format!(
                    "生成规则失败：{}",
                    core_hint_text(&error, "sciark-core 0.10+")
                );
                set_status(&status, &message, true);
                show_banner(&banner, &message, true);
            }
        }
    });
}

fn open_proposal_window(
    state: &Rc<AppState>,
    parent: &gtk::Window,
    selection_name: &str,
    source_id: Option<&str>,
    probe: &CampusProbe,
    proposal: &CampusPageProposal,
    main_status: &gtk::Label,
) {
    let window = modal_window(parent, "页面规则建议 · M2.5", 900, 820);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    window.set_child(Some(&root));

    let heading = gtk::Label::new(Some("页面规则建议（启发式）"));
    heading.set_xalign(0.0);
    heading.add_css_class("title-4");
    root.append(&heading);

    let notes = if proposal.notes.trim().is_empty() {
        "（没有额外说明）"
    } else {
        proposal.notes.trim()
    };
    let meta = gtk::Label::new(Some(&format!(
        "置信度 {:.2}（启发式）· {notes}",
        proposal.confidence
    )));
    meta.set_wrap(true);
    meta.set_xalign(0.0);
    root.append(&meta);

    let mut warnings: Vec<String> = Vec::new();
    if probe.login_wall {
        warnings.push("当前页看起来是登录页；请先完成学校登录，再在检索结果页重新分析。".to_string());
    }
    if probe.captcha {
        warnings.push("页面包含验证码或人机验证，自动提取可能无法完成。".to_string());
    }
    if probe.candidates == 0 {
        warnings.push("未识别到重复的结果条目容器，选择器可能为空；请打开检索结果页后重试。".to_string());
    }
    if !warnings.is_empty() {
        let label = gtk::Label::new(Some(&warnings.join("\n")));
        label.set_wrap(true);
        label.set_xalign(0.0);
        label.add_css_class("library-status-error");
        root.append(&label);
    }

    let schema = proposal.schema.clone().unwrap_or_default();
    let json_text = serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".to_string());
    let view = gtk::TextView::new();
    view.set_editable(false);
    view.set_monospace(true);
    view.buffer().set_text(&json_text);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&view));
    root.append(&scroll);

    let dialog_status = gtk::Label::new(Some(""));
    dialog_status.set_wrap(true);
    dialog_status.set_xalign(0.0);
    root.append(&dialog_status);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let save = gtk::Button::with_label("保存规则");
    save.set_widget_name("campus-schema-save");
    save.add_css_class("suggested-action");
    let close = gtk::Button::with_label("关闭");
    buttons.append(&save);
    buttons.append(&close);
    root.append(&buttons);

    let saved_heading = gtk::Label::new(Some("已保存的页面规则（campus.pageSchemas）"));
    saved_heading.set_xalign(0.0);
    root.append(&saved_heading);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    let list_scroll = gtk::ScrolledWindow::new();
    list_scroll.set_vexpand(true);
    list_scroll.set_child(Some(&list));
    root.append(&list_scroll);

    match state.client.campus_page_schemas() {
        Ok(schemas) => fill_schema_list(&list, &schemas, state, &dialog_status),
        Err(error) => set_status(
            &dialog_status,
            &format!("读取已保存规则失败：{}", core_hint_text(&error, "sciark-core 0.10+")),
            true,
        ),
    }

    {
        let state = state.clone();
        let list = list.clone();
        let dialog_status = dialog_status.clone();
        let main_status = main_status.clone();
        let selection_name = selection_name.to_string();
        let source_id = source_id.map(str::to_string);
        let schema = schema.clone();
        save.connect_clicked(move |_| {
            let mut schema = schema.clone();
            if schema.school.trim().is_empty() {
                schema.school = selection_name.clone();
            }
            if let Some(id) = source_id.as_deref() {
                if schema.source.trim().is_empty() {
                    schema.source = id.to_string();
                }
                if schema.platform_id.trim().is_empty() {
                    schema.platform_id = id.to_string();
                }
            }
            match state.client.save_campus_page_schema(&schema) {
                Ok((saved, schemas)) => {
                    let title = if saved.title.trim().is_empty() {
                        "未命名规则".to_string()
                    } else {
                        saved.title.trim().to_string()
                    };
                    set_status(&dialog_status, &format!("已保存「{title}」。"), false);
                    set_status(&main_status, "已保存页面规则（campus.savePageSchema）。", false);
                    fill_schema_list(&list, &schemas, &state, &dialog_status);
                }
                Err(error) => {
                    set_status(
                        &dialog_status,
                        &format!("保存失败：{}", core_hint_text(&error, "sciark-core 0.10+")),
                        true,
                    );
                }
            }
        });
    }
    {
        let window = window.clone();
        close.connect_clicked(move |_| window.close());
    }

    window.present();
}

fn fill_schema_list(
    list: &gtk::ListBox,
    schemas: &[CampusPageSchema],
    state: &Rc<AppState>,
    status: &gtk::Label,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    if schemas.is_empty() {
        let row = gtk::Label::new(Some("还没有保存的页面规则。"));
        row.set_xalign(0.0);
        list.append(&row);
        return;
    }
    for schema in schemas {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(2);
        row.set_margin_bottom(2);
        let title = if schema.title.trim().is_empty() {
            "（未命名规则）".to_string()
        } else {
            schema.title.trim().to_string()
        };
        let school = if schema.school.trim().is_empty() {
            "未记录学校"
        } else {
            schema.school.trim()
        };
        let id = if schema.id.trim().is_empty() {
            "（空 id）".to_string()
        } else {
            schema.id.trim().to_string()
        };
        let label = gtk::Label::new(Some(&format!("{title} · {school} · {id}")));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_wrap(true);
        row.append(&label);

        let delete = gtk::Button::with_label("删除");
        let state = state.clone();
        let list_for_fill = list.clone();
        let status = status.clone();
        let schema_id = schema.id.clone();
        delete.connect_clicked(move |_| {
            if schema_id.trim().is_empty() {
                set_status(&status, "这条规则的 id 为空，无法删除。", true);
                return;
            }
            match state.client.delete_campus_page_schema(&schema_id) {
                Ok(result) => {
                    set_status(
                        &status,
                        if result.deleted {
                            "已删除页面规则（campus.deletePageSchema）。"
                        } else {
                            "core 没有删除这条规则。"
                        },
                        !result.deleted,
                    );
                    fill_schema_list(&list_for_fill, &result.schemas, &state, &status);
                }
                Err(error) => {
                    set_status(&status, &format!("删除失败：{}", error.user_message()), true);
                }
            }
        });
        row.append(&delete);
        list.append(&row);
    }
}

fn open_logout_window(
    state: &Rc<AppState>,
    parent: &gtk::Window,
    network: &webkit6::NetworkSession,
    webview: &webkit6::WebView,
    session_path: &Path,
    session_label: &gtk::Label,
    status: &gtk::Label,
    banner: &gtk::Label,
) {
    let window = modal_window(parent, "退出并清除本地校园登录？", 640, 320);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);
    window.set_child(Some(&root));

    let body = gtk::Label::new(Some(
        "这会清除本机的校园登录记录（状态、来源与时间），并清除 WebKit 的网站数据（Cookie、LocalStorage、缓存）和 <数据目录>/campus-webview 配置目录。学校账号本身不会被退出或修改。",
    ));
    body.set_wrap(true);
    body.set_xalign(0.0);
    root.append(&body);

    let hint = gtk::Label::new(Some(&format!("登录记录：{}", session_path.display())));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("dim-label");
    root.append(&hint);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_vexpand(true);
    buttons.set_valign(gtk::Align::End);
    root.append(&buttons);
    let cancel = gtk::Button::with_label("取消");
    let confirm = gtk::Button::with_label("退出并清除");
    confirm.add_css_class("destructive-action");
    buttons.append(&cancel);
    buttons.append(&confirm);

    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let window_for_confirm = window.clone();
        let network = network.clone();
        let webview = webview.clone();
        let session_path = session_path.to_path_buf();
        let session_label = session_label.clone();
        let status = status.clone();
        let banner = banner.clone();
        let data_dir = state.data_dir.clone();
        confirm.connect_clicked(move |_| {
            let record = clear_session(&session_path);
            let outcome: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
            match network.website_data_manager() {
                Some(manager) => {
                    let slot = outcome.clone();
                    manager.clear(
                        webkit6::WebsiteDataTypes::ALL,
                        glib::TimeSpan(0),
                        None::<&gtk::gio::Cancellable>,
                        move |result| {
                            if let Ok(mut guard) = slot.lock() {
                                *guard = Some(result.map_err(|error| error.to_string()));
                            }
                        },
                    );
                }
                None => {
                    if let Ok(mut guard) = outcome.lock() {
                        *guard = Some(Err(
                            "当前 WebView 没有 WebsiteDataManager，WebKit 网站数据未清除。"
                                .to_string(),
                        ));
                    }
                }
            }

            let timer_outcome = outcome.clone();
            let webview = webview.clone();
            let session_label = session_label.clone();
            let status = status.clone();
            let banner = banner.clone();
            let session_path = session_path.clone();
            let data_dir = data_dir.clone();
            let mut waited = 0u32;
            glib::timeout_add_local(Duration::from_millis(60), move || {
                waited += 1;
                let value = timer_outcome
                    .lock()
                    .ok()
                    .and_then(|mut guard| guard.take());
                let value = match value {
                    Some(value) => Some(value),
                    None if waited > 250 => Some(Err("等待 WebKit 清除网站数据超时。".to_string())),
                    None => None,
                };
                let Some(value) = value else {
                    return glib::ControlFlow::Continue;
                };
                let profile = remove_profile(&Path::new(&data_dir).join("campus-webview"));
                let (message, complete) = logout_report(record.clone(), Some(value), profile);
                webview.load_uri("about:blank");
                session_label.set_text(&session_text(&session_path));
                set_status(&status, &message, !complete);
                show_banner(&banner, &message, !complete);
                glib::ControlFlow::Break
            });

            window_for_confirm.close();
        });
    }

    window.present();
}

/// 只允许删除校园配置目录（与 WinUI `CampusWebProfile` 的守卫一致）。
pub fn remove_profile(root: &Path) -> Result<(), String> {
    let shown = root.display().to_string();
    if !shown.contains("campus-webview") {
        return Err(format!("拒绝删除校园配置目录以外的路径：{shown}"));
    }
    if !root.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(root)
        .map_err(|error| format!("删除校园配置目录 {shown} 失败（可能仍有校园窗口占用）：{error}"))
}

fn modal_window(parent: &gtk::Window, title: &str, width: i32, height: i32) -> gtk::Window {
    let window = gtk::Window::builder()
        .title(title)
        .default_width(width)
        .default_height(height)
        .modal(true)
        .build();
    window.set_transient_for(Some(parent));
    window
}

fn core_hint_text(error: &CoreError, minimum: &str) -> String {
    let message = error.user_message();
    if matches!(
        error.code(),
        Some("method_not_found") | Some("unknown_method")
    ) {
        format!("{message}（需要 {minimum}；当前后端可能仍是旧版 core）")
    } else {
        message
    }
}

#[allow(deprecated)]
fn open_in_system_browser(url: &str) {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    let _ = gtk::show_uri(None::<&gtk::Window>, trimmed, gtk::gdk::CURRENT_TIME);
}

/// WSL 的 WSLg 只提供软件 GL；默认 DMABUF 渲染会黑屏或直接失败。
fn prepare_webkit_environment() {
    if !is_wsl() {
        return;
    }
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: GTK 尚未启动 WebKit 子进程，且这里是单线程初始化阶段。
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

fn is_wsl() -> bool {
    std::fs::read_to_string("/proc/version")
        .map(|version| version.to_ascii_lowercase().contains("microsoft"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: &str, url: &str) -> CampusSource {
        CampusSource {
            id: id.to_string(),
            label: id.to_string(),
            group: "foreign".to_string(),
            search_url: Some(url.to_string()),
            manual: false,
        }
    }

    fn selection() -> CampusSchoolSelection {
        let mut templates = std::collections::BTreeMap::new();
        templates.insert(
            "campus-db-1".to_string(),
            "https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421/search?q={q}"
                .to_string(),
        );
        let mut entries = std::collections::BTreeMap::new();
        entries.insert(
            "campus-db-2".to_string(),
            "https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421/sciencedirect"
                .to_string(),
        );
        CampusSchoolSelection {
            name: "青岛科技大学".to_string(),
            roots: vec!["qust.edu.cn".to_string(), "wvpn.qust.edu.cn".to_string()],
            vpn_host: "wvpn.qust.edu.cn".to_string(),
            vpn_type: "wengine".to_string(),
            vpn_login: String::new(),
            carsi_idp: String::new(),
            templates,
            entries,
            derived_at: String::new(),
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sciark-campus-browser-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("创建临时目录");
        path
    }

    #[test]
    fn session_roundtrip_preserves_the_four_contract_keys() {
        let json = r#"{
            "state": "signedIn",
            "origin": "https://www.webofscience.com",
            "sourceId": "campus-db-1",
            "lastCheckedAt": "2026-11-24T07:00:00Z"
        }"#;
        let record = parse_session_record(json).expect("解析记录");
        assert_eq!(record.state, "signedIn");
        assert_eq!(record.origin, "https://www.webofscience.com");
        assert_eq!(record.source_id, "campus-db-1");
        assert_eq!(record.last_checked_at, "2026-11-24T07:00:00Z");
    }

    #[test]
    fn session_signed_in_requires_an_origin() {
        let json = r#"{"state":"signedIn","origin":"","sourceId":"","lastCheckedAt":"2026-11-24T07:00:00Z"}"#;
        let error = parse_session_record(json).expect_err("缺少来源应拒绝");
        assert!(error.contains("缺少来源地址"), "{error}");
    }

    #[test]
    fn session_rejects_unknown_state() {
        let json = r#"{"state":"signedOn","origin":"https://example.edu","sourceId":"","lastCheckedAt":"2026-11-24T07:00:00Z"}"#;
        let error = parse_session_record(json).expect_err("未知状态应拒绝");
        assert!(error.contains("未知的登录状态"), "{error}");
    }

    #[test]
    fn session_signed_out_clears_origin_and_timestamp() {
        let json = r#"{"state":"signedOut","origin":"https://example.edu","sourceId":"x","lastCheckedAt":"2026-11-24T07:00:00Z"}"#;
        let record = parse_session_record(json).expect("解析记录");
        assert_eq!(record.origin, "");
        assert_eq!(record.last_checked_at, "");
        assert_eq!(record.source_id, "x");
    }

    #[test]
    fn session_blocked_allows_a_missing_origin() {
        let json = r#"{"state":"blocked","origin":"","sourceId":"campus-db-1","lastCheckedAt":"2026-11-24T07:00:00Z"}"#;
        let record = parse_session_record(json).expect("blocked 允许空 origin");
        assert_eq!(record.origin, "");
        assert_eq!(record.state, "blocked");
    }

    #[test]
    fn session_origin_is_normalized() {
        let json = r#"{"state":"signedIn","origin":"HTTPS://WVPN.QUST.EDU.CN:443/path?q=1","sourceId":"","lastCheckedAt":"2026-11-24T07:00:00Z"}"#;
        let record = parse_session_record(json).expect("解析记录");
        assert_eq!(record.origin, "https://wvpn.qust.edu.cn");
    }

    #[test]
    fn session_rejects_a_bad_timestamp() {
        let json = r#"{"state":"signedIn","origin":"https://example.edu","sourceId":"","lastCheckedAt":"昨天"}"#;
        let error = parse_session_record(json).expect_err("坏时间戳应拒绝");
        assert!(error.contains("ISO-8601"), "{error}");
    }

    #[test]
    fn session_source_id_is_trimmed_and_capped() {
        let long = "x".repeat(200);
        let json = format!(
            r#"{{"state":"signedIn","origin":"https://example.edu","sourceId":"  {long}  ","lastCheckedAt":"2026-11-24T07:00:00Z"}}"#
        );
        let record = parse_session_record(&json).expect("解析记录");
        assert_eq!(record.source_id.chars().count(), SOURCE_ID_LIMIT);
    }

    #[test]
    fn save_and_load_session_roundtrip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join(SESSION_FILE);
        let record = CampusSessionRecord {
            state: CampusSessionState::SignedIn.as_str().to_string(),
            origin: "https://www.webofscience.com".to_string(),
            source_id: "campus-db-1".to_string(),
            last_checked_at: "2026-11-24T07:00:00Z".to_string(),
        };
        let saved = save_session(&path, &record).expect("写入记录");
        assert_eq!(saved.origin, record.origin);
        let loaded = load_session(&path);
        assert!(loaded.warning.is_none());
        assert_eq!(loaded.record.state, "signedIn");
        assert_eq!(loaded.record.origin, record.origin);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_session_falls_back_to_signed_out_for_broken_files() {
        let dir = temp_dir("broken");
        let path = dir.join(SESSION_FILE);
        std::fs::write(&path, "not json").expect("写入坏记录");
        let loaded = load_session(&path);
        assert_eq!(loaded.record.state, "signedOut");
        assert!(loaded.warning.is_some(), "坏记录必须给出原因");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_session_removes_the_file_and_reports_missing() {
        let dir = temp_dir("clear");
        let path = dir.join(SESSION_FILE);
        assert_eq!(clear_session(&path).expect("缺失文件"), false);
        std::fs::write(&path, "{}").expect("写入文件");
        assert_eq!(clear_session(&path).expect("删除文件"), true);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn policy_expires_signed_in_after_eight_hours() {
        let record = CampusSessionRecord {
            state: "signedIn".to_string(),
            origin: "https://example.edu".to_string(),
            source_id: String::new(),
            last_checked_at: "2026-11-24T00:00:00Z".to_string(),
        };
        let checked = parse_iso8601_utc(&record.last_checked_at).expect("时间戳");
        assert_eq!(
            evaluate_session(Some(&record), checked + 60),
            CampusSessionState::SignedIn
        );
        assert_eq!(
            evaluate_session(Some(&record), checked + SESSION_LIFETIME_SECS),
            CampusSessionState::SignedIn
        );
        assert_eq!(
            evaluate_session(Some(&record), checked + SESSION_LIFETIME_SECS + 1),
            CampusSessionState::Expired
        );
    }

    #[test]
    fn policy_treats_a_future_timestamp_as_expired() {
        let record = CampusSessionRecord {
            state: "signedIn".to_string(),
            origin: "https://example.edu".to_string(),
            source_id: String::new(),
            last_checked_at: "2026-11-24T00:00:00Z".to_string(),
        };
        let checked = parse_iso8601_utc(&record.last_checked_at).expect("时间戳");
        assert_eq!(
            evaluate_session(Some(&record), checked - CLOCK_SKEW_SECS - 1),
            CampusSessionState::Expired
        );
    }

    #[test]
    fn policy_labels_cover_all_states() {
        assert_eq!(CampusSessionState::SignedOut.label(), "未登录");
        assert_eq!(CampusSessionState::SignedIn.label(), "已登录");
        assert_eq!(CampusSessionState::Expired.label(), "已过期");
        assert_eq!(CampusSessionState::Blocked.label(), "被拦截");
        assert_eq!(evaluate_session(None, 0), CampusSessionState::SignedOut);
    }

    #[test]
    fn describe_signed_in_mentions_the_local_record() {
        let record = CampusSessionRecord {
            state: "signedIn".to_string(),
            origin: "https://example.edu".to_string(),
            source_id: String::new(),
            last_checked_at: "2026-11-24T00:00:00Z".to_string(),
        };
        let text = describe_session(Some(&record), CampusSessionState::SignedIn, 0);
        assert!(text.contains("example.edu"), "{text}");
        assert!(text.contains("本机记录"), "{text}");
    }

    #[test]
    fn describe_expired_mentions_the_eight_hour_window() {
        let record = CampusSessionRecord {
            state: "expired".to_string(),
            origin: "https://example.edu".to_string(),
            source_id: String::new(),
            last_checked_at: "2026-11-24T00:00:00Z".to_string(),
        };
        let text = describe_session(Some(&record), CampusSessionState::Expired, 0);
        assert!(text.contains("8 小时"), "{text}");
    }

    #[test]
    fn iso8601_roundtrip_rejects_garbage() {
        let epoch = 1_764_000_000;
        let stamp = format_iso8601_utc(epoch);
        assert_eq!(parse_iso8601_utc(&stamp), Some(epoch));
        assert_eq!(parse_iso8601_utc("2026-02-30T00:00:00Z"), None);
        assert_eq!(parse_iso8601_utc("2026-11-24"), None);
        assert_eq!(parse_iso8601_utc(""), None);
    }

    #[test]
    fn iso8601_accepts_offsets_and_fractional_seconds() {
        assert_eq!(
            parse_iso8601_utc("2026-11-24T08:00:00+08:00"),
            parse_iso8601_utc("2026-11-24T00:00:00Z")
        );
        assert_eq!(
            parse_iso8601_utc("2026-11-24 00:00:00.250Z"),
            parse_iso8601_utc("2026-11-24T00:00:00Z")
        );
    }

    #[test]
    fn parse_url_drops_default_ports() {
        let parsed = parse_url("https://Example.EDU.:443/a/b?q=1").expect("解析");
        assert_eq!(parsed.host, "example.edu");
        assert_eq!(parsed.origin(), "https://example.edu");
        let custom = parse_url("http://example.edu:8080/x").expect("解析");
        assert_eq!(custom.origin(), "http://example.edu:8080");
    }

    #[test]
    fn parse_url_rejects_relative_and_non_http_urls() {
        assert_eq!(parse_url("/search?q=1"), Err(UrlProblem::NotAbsolute));
        assert_eq!(
            parse_url("javascript:alert(1)"),
            Err(UrlProblem::NotAbsolute)
        );
        assert_eq!(
            parse_url("file:///etc/passwd"),
            Err(UrlProblem::UnsupportedScheme("file".to_string()))
        );
        assert_eq!(parse_url(""), Err(UrlProblem::Empty));
    }

    #[test]
    fn allowlist_allows_source_hosts_and_school_subdomains() {
        let allowlist = CampusOriginAllowlist::build(
            &[source(
                "campus-db-1",
                "https://www.webofscience.com/wos/woscc/basic-search?q={q}",
            )],
            Some(&selection()),
        );
        assert!(allowlist.check("https://www.webofscience.com/wos/woscc/basic-search").allowed);
        assert!(allowlist.check("https://qust.edu.cn/library").allowed);
        assert!(allowlist.check("https://lib.qust.edu.cn/search").allowed);
        assert!(allowlist.check("https://wvpn.qust.edu.cn/https/x").allowed);
        assert!(!allowlist.check("https://qust.edu.cn.evil.com/").allowed);
        assert!(!allowlist.check("https://www.science.org/").allowed);
    }

    #[test]
    fn allowlist_rejects_empty_and_non_http_urls() {
        let allowlist = CampusOriginAllowlist::build(&[source("campus-db-1", "https://example.edu/a")], None);
        let empty = allowlist.check("");
        assert!(!empty.allowed);
        assert_eq!(empty.reason, "地址为空");
        let file = allowlist.check("file:///etc/passwd");
        assert!(!file.allowed);
        assert_eq!(file.reason, "只允许 http/https 地址（当前是 file）");
    }

    #[test]
    fn allowlist_describes_counts_and_empty_state() {
        let empty = CampusOriginAllowlist::empty();
        assert_eq!(
            empty.describe(),
            "白名单为空：没有校园来源或已选学校入口，无法确认登录。"
        );
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            Some(&selection()),
        );
        assert!(allowlist.count() >= 2);
        let text = allowlist.describe();
        assert!(text.contains("个来源域名"), "{text}");
        assert!(text.contains("个学校域名"), "{text}");
    }

    #[test]
    fn gate_reports_not_loaded_for_blank_pages() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let gate = evaluate_login_gate(Some("about:blank"), &allowlist, None);
        assert_eq!(gate.kind, CampusGateKind::NotLoaded);
        assert!(gate.message.contains("页面尚未加载完成"), "{}", gate.message);
    }

    #[test]
    fn gate_rejects_schemes_with_the_scheme_in_the_message() {
        let allowlist = CampusOriginAllowlist::empty();
        let gate = evaluate_login_gate(Some("javascript:alert(1)"), &allowlist, None);
        assert_eq!(gate.kind, CampusGateKind::SchemeRejected);
        assert!(gate.message.contains("javascript"), "{}", gate.message);
        assert!(gate.blocked());
    }

    #[test]
    fn gate_rejects_origins_outside_the_allowlist() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let probe = CampusProbe::default();
        let gate = evaluate_login_gate(Some("https://evil.example/"), &allowlist, Some(&probe));
        assert_eq!(gate.kind, CampusGateKind::NotAllowlisted);
        assert!(gate.message.contains("不在校园白名单内"), "{}", gate.message);
    }

    #[test]
    fn gate_requires_a_probe_after_the_allowlist_passes() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let gate = evaluate_login_gate(Some("https://example.edu/results"), &allowlist, None);
        assert_eq!(gate.kind, CampusGateKind::ProbeUnavailable);
        assert!(!gate.blocked());
    }

    #[test]
    fn gate_blocks_captcha_before_login_wall() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let probe = CampusProbe {
            url: "https://example.edu/login".to_string(),
            login_wall: true,
            captcha: true,
            ..CampusProbe::default()
        };
        let gate = evaluate_login_gate(Some("https://example.edu/login"), &allowlist, Some(&probe));
        assert_eq!(gate.kind, CampusGateKind::Captcha);
        assert!(gate.blocked());
    }

    #[test]
    fn gate_blocks_login_walls() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let probe = CampusProbe {
            login_wall: true,
            ..CampusProbe::default()
        };
        let gate = evaluate_login_gate(Some("https://example.edu/login"), &allowlist, Some(&probe));
        assert_eq!(gate.kind, CampusGateKind::LoginWall);
    }

    #[test]
    fn gate_allows_a_result_page() {
        let allowlist = CampusOriginAllowlist::build(
            &[source("campus-db-1", "https://example.edu/a")],
            None,
        );
        let probe = CampusProbe {
            url: "https://example.edu/results".to_string(),
            ..CampusProbe::default()
        };
        let gate = evaluate_login_gate(Some("https://example.edu/results"), &allowlist, Some(&probe));
        assert!(gate.allowed());
        assert_eq!(gate.origin, "https://example.edu");
    }

    #[test]
    fn parse_probe_reads_flags_and_counts() {
        let value = serde_json::json!({
            "url": "https://example.edu/results",
            "title": "检索",
            "loginWall": false,
            "captcha": true,
            "forms": [{"action": "/x"}, {"action": "/y"}],
            "candidates": [{"selector": "li"}]
        });
        let probe = parse_probe(&value).expect("解析 probe");
        assert_eq!(probe.forms, 2);
        assert_eq!(probe.candidates, 1);
        assert!(probe.captcha);
        assert!(!probe.login_wall);
    }

    #[test]
    fn parse_extract_trims_and_forces_the_campus_source() {
        let value = serde_json::json!({
            "url": "https://example.edu/results",
            "title": "检索",
            "extraction": "dom",
            "warning": "",
            "records": [{
                "title": "  A title  ",
                "authors": ["Ada ", " Ada ", ""],
                "year": 2024,
                "venue": " Venue ",
                "doi": " 10.1/x ",
                "abstract": " Abstract ",
                "url": " https://example.edu/paper "
            }]
        });
        let extract = parse_extract(&value).expect("解析提取结果");
        assert_eq!(extract.records.len(), 1);
        let record = &extract.records[0];
        assert_eq!(record.title, "A title");
        assert_eq!(record.authors, vec!["Ada".to_string()]);
        assert_eq!(record.year, Some(2024));
        assert_eq!(record.doi.as_deref(), Some("10.1/x"));
        assert_eq!(record.url.as_deref(), Some("https://example.edu/paper"));
        assert_eq!(record.source, "campus");
        assert_eq!(record.abstract_text, "Abstract");
    }

    #[test]
    fn parse_extract_skips_blank_titles_and_caps_records() {
        let mut records = Vec::new();
        for index in 0..(EXTRACT_LIMIT + 5) {
            records.push(serde_json::json!({"title": format!("Paper {index}")}));
        }
        records.push(serde_json::json!({"title": "   "}));
        let value = serde_json::json!({"url": "https://example.edu", "records": records});
        let extract = parse_extract(&value).expect("解析提取结果");
        assert_eq!(extract.records.len(), EXTRACT_LIMIT);
        assert_eq!(extract.records[0].title, "Paper 0");
    }

    #[test]
    fn normalize_address_adds_https_and_rejects_other_schemes() {
        assert_eq!(
            normalize_address_input("www.webofscience.com/wos").expect("补 https"),
            "https://www.webofscience.com/wos"
        );
        assert_eq!(
            normalize_address_input("file:///etc/passwd").expect_err("拒绝 file"),
            "只允许 http/https 地址（当前是 file）"
        );
        assert_eq!(
            normalize_address_input("").expect_err("空地址"),
            "地址为空"
        );
        assert_eq!(
            normalize_address_input("https://a b").expect_err("空白"),
            "地址不能包含空白字符"
        );
    }

    #[test]
    fn entry_url_prefers_the_derived_template() {
        let source = source(
            "campus-db-1",
            "https://www.webofscience.com/wos/woscc/basic-search?q={q}",
        );
        let url = entry_url_for(&source, Some(&selection())).expect("派生入口");
        assert!(url.starts_with("https://wvpn.qust.edu.cn/"), "{url}");
        let default = entry_url_for(&source, None).expect("默认入口");
        assert_eq!(default, "https://www.webofscience.com/wos/woscc/basic-search");
    }

    #[test]
    fn preferred_entry_falls_back_to_the_first_source_with_a_url() {
        let sources = vec![
            CampusSource {
                id: "campus-manual".to_string(),
                label: "手工".to_string(),
                group: String::new(),
                search_url: None,
                manual: true,
            },
            source("campus-db-9", "https://example.org/search?q={q}"),
        ];
        assert_eq!(
            preferred_entry(&sources, None).as_deref(),
            Some("https://example.org/search")
        );
    }

    #[test]
    fn logout_report_covers_success_and_partial_failures() {
        let (message, complete) = logout_report(
            Ok(true),
            Some(Ok(())),
            Ok(()),
        );
        assert!(complete);
        assert!(message.contains("本机登录记录已清除"), "{message}");
        assert!(message.contains("WebKit 网站数据"), "{message}");

        let (message, complete) = logout_report(
            Ok(false),
            Some(Err("超时".to_string())),
            Err("占用".to_string()),
        );
        assert!(!complete);
        assert!(message.contains("清除失败：超时"), "{message}");
        assert!(message.contains("占用"), "{message}");
    }

    #[test]
    fn remove_profile_refuses_paths_outside_the_campus_profile() {
        let error = remove_profile(Path::new("/tmp/not-a-campus-profile")).expect_err("拒绝越界路径");
        assert!(error.contains("拒绝删除"), "{error}");
    }
}
