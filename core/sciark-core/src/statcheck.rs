//! Deterministic, neutral statistics consistency checks (Phase 5 / 0.28.0).
//!
//! The scanners here are lightweight, regex-free and operate on the paragraph text exactly
//! as written. They never judge intent: every finding pairs a verifiable observation with a
//! benign alternative and a neutral clarification question.
//!
//! Two layers use these scanners:
//!
//! - [`run`] (`statcheck.run`) reports per-item verdicts `compatible`, `incompatible` or
//!   `cannot_verify` with explicit input preconditions (GRIM/GRIMMER are only valid for
//!   integer counts and reasonably small samples; otherwise they say `cannot_verify`).
//! - [`review_findings_for_block`] feeds additional `clarify` findings into `review.run`.
//!
//! All scanners skip digits glued to Latin identifiers (for example `P3`, `SD1`) so labels
//! and years are not mistaken for quantities.

use std::collections::HashSet;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::review::{self, ReviewAnchor};
use crate::store::now_iso8601;

/// Rule version for `statcheck.run` and the statistical checks added to `review.run`.
pub const STAT_RULE_VERSION: &str = "sciark-statcheck@1";

/// Maximum number of arithmetic / percentage mismatch findings emitted per paragraph.
const MAX_MISMATCH_PER_KIND: usize = 3;

// ---------------------------------------------------------------------------
// Pure GRIM / GRIMMER helpers
// ---------------------------------------------------------------------------

/// Result of a GRIM (granularity-related inconsistency of means) boundary check.
#[derive(Debug, Clone, PartialEq)]
pub struct GrimResult {
    /// Whether a percentage can arise from `nearest_count` out of `n` integers at the
    /// written number of decimals.
    pub attainable: bool,
    /// Integer count closest to `percent / 100 * n`.
    pub nearest_count: i64,
    /// Percentage produced by `nearest_count / n`, rounded to `decimals` decimals.
    pub expected_percent: f64,
}

fn round_to(value: f64, decimals: usize) -> f64 {
    let factor = 10f64.powi(decimals as i32);
    (value * factor).round() / factor
}

fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = (value * 10_000.0).round() / 10_000.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        return format!("{}", rounded.round() as i64);
    }
    let text = format!("{rounded:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// GRIM check: with `n` integer responses and an integer count `k`, a percentage written
/// with `decimals` fractional digits must equal `round(k * 100 / n, decimals)`.
///
/// Returns `None` when the inputs are outside the domain where GRIM is meaningful
/// (`percent` not finite or not in `0..=100`, `decimals > 6`, `n < 2`).
pub fn grim_check(percent: f64, decimals: usize, n: i64) -> Option<GrimResult> {
    if !percent.is_finite() || !(0.0..=100.0).contains(&percent) || n < 2 || decimals > 6 {
        return None;
    }
    let nf = n as f64;
    let nearest_count = ((percent / 100.0) * nf).round() as i64;
    let expected_percent = round_to(nearest_count as f64 * 100.0 / nf, decimals);
    let tolerance = 0.5 * 10f64.powi(-(decimals as i32)) + 1e-9;
    let attainable = (expected_percent - percent).abs() <= tolerance;
    Some(GrimResult {
        attainable,
        nearest_count,
        expected_percent,
    })
}

/// Result of a conservative GRIMMER-style check for integer-scored item data.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrimmerResult {
    /// `compatible`, `incompatible` or `cannot_verify`.
    pub status: String,
    /// Neutral Chinese explanation of the outcome.
    pub detail: String,
    /// Nearest integer sum implied by `mean * n` (0 when not an integer).
    pub integer_sum: i64,
    /// Minimal variance of `n` integers summing to `integer_sum` (0 when unknown).
    pub min_variance: f64,
}

const GRIMMER_MAX_N: i64 = 10_000;

/// Conservative GRIMMER-style check for integer response data.
///
/// Preconditions: response values are integers, `n` is a positive integer, `sd` is a
/// non-negative sample standard deviation (denominator `n - 1`). For `n > 10000`, non-finite
/// inputs or `n < 2` the result is `cannot_verify`; a mean whose `mean * n` is not an
/// integer is `incompatible`; otherwise the minimal sum of squared deviations for `n`
/// integers summing to `round(mean * n)` gives a lower bound on the variance, and an SD
/// below that bound is `incompatible`.
pub fn grimmer_check(mean: f64, sd: f64, n: i64) -> GrimmerResult {
    let cannot = |detail: &str| GrimmerResult {
        status: "cannot_verify".to_string(),
        detail: detail.to_string(),
        integer_sum: 0,
        min_variance: 0.0,
    };
    if !mean.is_finite() || !sd.is_finite() || sd < 0.0 || n < 2 {
        return cannot("输入不完整或不满足整数计分前提（均值、标准差有限且标准差不为负、样本量至少为 2），无法核验。");
    }
    if n > GRIMMER_MAX_N {
        return cannot("样本量过大，GRIMMER 近似已超出可核验范围。");
    }
    let nf = n as f64;
    let product = mean * nf;
    let rounded_sum = product.round();
    if (product - rounded_sum).abs() > 1e-6 {
        return GrimmerResult {
            status: "incompatible".to_string(),
            detail: format!(
                "均值×样本量 = {} 不是整数，与整数计分数据的计数之和不相容。",
                format_number(product)
            ),
            integer_sum: 0,
            min_variance: 0.0,
        };
    }
    let sum = rounded_sum as i64;
    let q = sum.div_euclid(n);
    let rem = sum.rem_euclid(n);
    let min_ssd =
        rem as f64 * (q + 1) as f64 * (q + 1) as f64 + (n - rem) as f64 * q as f64 * q as f64;
    let centered = min_ssd - (sum as f64 * sum as f64) / nf;
    let min_variance = (centered / (nf - 1.0)).max(0.0);
    let observed_centered = sd * sd * (nf - 1.0);
    if observed_centered + 1e-9 < centered {
        GrimmerResult {
            status: "incompatible".to_string(),
            detail: format!(
                "按 n={n} 个整数计分数据，均值 {} 对应的最小方差约为 {}；所写标准差的平方 {} 低于该下界。",
                format_number(mean),
                format_number(min_variance),
                format_number(sd * sd)
            ),
            integer_sum: sum,
            min_variance,
        }
    } else {
        GrimmerResult {
            status: "compatible".to_string(),
            detail: format!(
                "按 n={n} 个整数计分数据检验，均值 {} 与标准差 {} 未低于整数计分的最小方差下界 {}。",
                format_number(mean),
                format_number(sd),
                format_number(min_variance)
            ),
            integer_sum: sum,
            min_variance,
        }
    }
}

// ---------------------------------------------------------------------------
// Character-level scanning helpers
// ---------------------------------------------------------------------------

fn skip_ws(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// True when the character before `start` (ignoring whitespace) is a Latin word character
/// or a decimal point, so digits glued to identifiers (`P3`, `0.5`) are skipped.
fn preceded_by_word_char(chars: &[char], start: usize) -> bool {
    let mut p = start;
    while p > 0 && chars[p - 1].is_whitespace() {
        p -= 1;
    }
    if p == 0 {
        return false;
    }
    let prev = chars[p - 1];
    is_word_char(prev) || prev == '.'
}

struct Number {
    value: f64,
    raw: String,
    decimals: usize,
    end: usize,
}

/// Parse a number starting exactly at a digit (thousands commas allowed, one decimal part).
fn number_at(chars: &[char], start: usize) -> Option<Number> {
    if start >= chars.len() || !chars[start].is_ascii_digit() {
        return None;
    }
    let mut i = start;
    while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',') {
        i += 1;
    }
    while i > start && chars[i - 1] == ',' {
        i -= 1;
    }
    let mut decimals = 0usize;
    if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
        i += 1;
        let fraction_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        decimals = i - fraction_start;
    }
    let raw: String = chars[start..i].iter().collect();
    let value: f64 = raw.replace(',', "").parse().ok()?;
    Some(Number {
        value,
        raw,
        decimals,
        end: i,
    })
}

/// Parse an optionally negative number (unary minus directly before a digit).
fn signed_number_at(chars: &[char], start: usize, allow_negative: bool) -> Option<(Number, bool)> {
    if allow_negative
        && start < chars.len()
        && chars[start] == '-'
        && start + 1 < chars.len()
        && chars[start + 1].is_ascii_digit()
    {
        let mut number = number_at(chars, start + 1)?;
        number.value = -number.value;
        number.raw = format!("-{}", number.raw);
        return Some((number, true));
    }
    number_at(chars, start).map(|number| (number, false))
}

fn starts_with_ci(chars: &[char], at: usize, needle: &str) -> bool {
    let target: Vec<char> = needle.to_lowercase().chars().collect();
    if at + target.len() > chars.len() {
        return false;
    }
    for (offset, want) in target.iter().enumerate() {
        if chars[at + offset].to_ascii_lowercase() != *want {
            return false;
        }
    }
    true
}

fn slice_text(chars: &[char], start: usize, end: usize) -> String {
    chars[start.min(chars.len())..end.min(chars.len())]
        .iter()
        .collect::<String>()
        .trim()
        .to_string()
}

// ---------------------------------------------------------------------------
// Arithmetic scanner
// ---------------------------------------------------------------------------

/// One arithmetic equation (`A op B = C`) found in a paragraph.
#[derive(Debug, Clone)]
pub(crate) struct ArithmeticMatch {
    pub start: usize,
    pub end: usize,
    /// `compatible`, `incompatible` or `cannot_verify` (division by zero).
    pub status: &'static str,
    pub claim: String,
    pub calculated: String,
    pub target_raw: String,
    pub detail: String,
    pub inputs: Vec<String>,
}

fn is_equation_op(ch: char) -> bool {
    matches!(ch, '+' | '-' | '*' | '×' | 'x' | 'X' | '/' | '÷')
}

fn apply_op(acc: &mut f64, op: char, rhs: f64, div_zero: &mut bool) {
    match op {
        '+' => *acc += rhs,
        '-' => *acc -= rhs,
        '*' | '×' | 'x' | 'X' => *acc *= rhs,
        '/' | '÷' => {
            if rhs == 0.0 {
                *div_zero = true;
            } else {
                *acc /= rhs;
            }
        }
        _ => {}
    }
}

fn arithmetic_tolerance(decimals: usize) -> f64 {
    if decimals == 0 {
        0.01
    } else {
        0.5 * 10f64.powi(-(decimals as i32)) + 1e-9
    }
}

fn scan_arithmetic(chars: &[char]) -> Vec<ArithmeticMatch> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let negative_start = c == '-' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
        if !c.is_ascii_digit() && !negative_start {
            i += 1;
            continue;
        }
        if preceded_by_word_char(chars, i) {
            i += 1;
            continue;
        }
        let allow_negative = i == 0
            || chars[i - 1].is_whitespace()
            || matches!(chars[i - 1], '=' | '(' | '（' | '，' | ',' | '：' | ':');
        let Some((first, _)) = signed_number_at(chars, i, allow_negative) else {
            i += 1;
            continue;
        };
        let start = i;
        let mut acc = first.value;
        let mut div_zero = false;
        let mut inputs = vec![first.raw];
        let mut ops_count = 0usize;
        let mut j = first.end;
        let mut matched: Option<(usize, Number)> = None;
        loop {
            j = skip_ws(chars, j);
            if j >= chars.len() {
                break;
            }
            if chars[j] == '=' {
                if j + 1 < chars.len() && chars[j + 1] == '=' {
                    break;
                }
                if ops_count == 0 {
                    break;
                }
                let k = skip_ws(chars, j + 1);
                let Some((target, _)) = signed_number_at(chars, k, true) else {
                    break;
                };
                let after = skip_ws(chars, target.end);
                if after < chars.len()
                    && matches!(
                        chars[after],
                        '%' | '倍' | '+' | '-' | '*' | '×' | 'x' | 'X' | '/' | '÷' | '.'
                    )
                {
                    break;
                }
                if target.end < chars.len()
                    && (chars[target.end].is_ascii_alphabetic() || chars[target.end] == '_')
                {
                    break;
                }
                matched = Some((target.end, target));
                break;
            }
            if !is_equation_op(chars[j]) {
                break;
            }
            let k = skip_ws(chars, j + 1);
            let Some((rhs, _)) = signed_number_at(chars, k, true) else {
                break;
            };
            if (chars[j] == 'x' || chars[j] == 'X') && (j == k.saturating_sub(1)) {
                // `x` must be separated from the number like an operator; otherwise skip.
            }
            apply_op(&mut acc, chars[j], rhs.value, &mut div_zero);
            inputs.push(chars[j].to_string());
            inputs.push(rhs.raw);
            ops_count += 1;
            j = rhs.end;
        }
        if let Some((end, target)) = matched {
            let claim = slice_text(chars, start, end);
            let calculated = format_number(acc);
            let status = if div_zero {
                "cannot_verify"
            } else if (acc - target.value).abs() <= arithmetic_tolerance(target.decimals) {
                "compatible"
            } else {
                "incompatible"
            };
            let detail = match status {
                "cannot_verify" => "除数为 0，无法按段落内算式核验。".to_string(),
                "compatible" => "按段落内算式重算，结果与所写数值一致。".to_string(),
                _ => format!(
                    "按段落内算式重算应为 {calculated}，与所写 {} 不一致。",
                    target.raw
                ),
            };
            matches.push(ArithmeticMatch {
                start,
                end,
                status,
                claim,
                calculated,
                target_raw: target.raw,
                detail,
                inputs,
            });
            i = end;
        } else {
            i = start + 1;
        }
    }
    matches
}

// ---------------------------------------------------------------------------
// Percentage scanner
// ---------------------------------------------------------------------------

/// One percentage expression (`X / Y = Z%` or `A 占 B 的 C%`) found in a paragraph.
#[derive(Debug, Clone)]
pub(crate) struct PercentMatch {
    pub start: usize,
    pub end: usize,
    /// `compatible`, `incompatible` or `cannot_verify` (zero denominator).
    pub status: &'static str,
    pub claim: String,
    pub computed: String,
    pub target_raw: String,
    pub detail: String,
    pub inputs: Vec<String>,
}

fn scan_percent(chars: &[char]) -> Vec<PercentMatch> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        if preceded_by_word_char(chars, i) {
            i += 1;
            continue;
        }
        let Some(a) = number_at(chars, i) else {
            i += 1;
            continue;
        };
        let start = i;
        let mut j = skip_ws(chars, a.end);
        let (b, c) = if j < chars.len() && chars[j] == '占' {
            j = skip_ws(chars, j + 1);
            let Some(b) = number_at(chars, j) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, b.end);
            if j >= chars.len() || chars[j] != '的' {
                i = start + 1;
                continue;
            }
            j = skip_ws(chars, j + 1);
            let Some(c) = number_at(chars, j) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, c.end);
            if j >= chars.len() || chars[j] != '%' {
                i = start + 1;
                continue;
            }
            j += 1;
            (b, c)
        } else if j < chars.len() && (chars[j] == '/' || chars[j] == '÷') {
            j = skip_ws(chars, j + 1);
            let Some(b) = number_at(chars, j) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, b.end);
            if j >= chars.len() || chars[j] != '=' || (j + 1 < chars.len() && chars[j + 1] == '=') {
                i = start + 1;
                continue;
            }
            j = skip_ws(chars, j + 1);
            let Some(c) = number_at(chars, j) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, c.end);
            if j >= chars.len() || chars[j] != '%' {
                i = start + 1;
                continue;
            }
            j += 1;
            (b, c)
        } else {
            i = start + 1;
            continue;
        };
        let end = j;
        let claim = slice_text(chars, start, end);
        let computed_value = if b.value == 0.0 {
            f64::NAN
        } else {
            a.value / b.value * 100.0
        };
        let computed = if b.value == 0.0 {
            String::new()
        } else {
            format_number(computed_value)
        };
        let status = if b.value == 0.0 {
            "cannot_verify"
        } else {
            let tolerance = if c.decimals == 0 {
                0.1
            } else {
                0.5 * 10f64.powi(-(c.decimals as i32)) + 1e-9
            };
            if (computed_value - c.value).abs() <= tolerance {
                "compatible"
            } else {
                "incompatible"
            }
        };
        let detail = match status {
            "cannot_verify" => "除数为 0，无法按段落内比例核验。".to_string(),
            "compatible" => "按段落内比例重算，结果与所写百分比一致。".to_string(),
            _ => format!(
                "按段落内比例重算应为 {computed}%，与所写 {}% 不一致。",
                c.raw
            ),
        };
        matches.push(PercentMatch {
            start,
            end,
            status,
            claim,
            computed,
            target_raw: c.raw.clone(),
            detail,
            inputs: vec![a.raw, b.raw, format!("{}%", c.raw)],
        });
        i = end;
    }
    matches
}

// ---------------------------------------------------------------------------
// p-value scanner
// ---------------------------------------------------------------------------

/// One `p` value token written with a comparison operator.
#[derive(Debug, Clone)]
pub(crate) struct PValueToken {
    pub start: usize,
    pub raw: String,
    pub value: f64,
    pub out_of_range: bool,
}

fn scan_p_values(chars: &[char]) -> Vec<PValueToken> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != 'p' && c != 'P' {
            i += 1;
            continue;
        }
        // Word boundary before the `p` (skip `mp`, `pH`, `prop`, `.p`).
        if i > 0 && (is_word_char(chars[i - 1]) || chars[i - 1] == '.') {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if j < chars.len() && (is_word_char(chars[j]) || chars[j] == '%') {
            // Allow the plain English suffix "-value" (`p-value = 0.03`).
            if chars[j] == '-' && starts_with_ci(chars, j + 1, "value") {
                j += 6;
            } else {
                i += 1;
                continue;
            }
        }
        j = skip_ws(chars, j);
        if j < chars.len() && chars[j] == '值' {
            j += 1;
            j = skip_ws(chars, j);
        }
        if j >= chars.len() {
            i += 1;
            continue;
        }
        let op_len = if j + 1 < chars.len()
            && ((chars[j] == '<' && chars[j + 1] == '=')
                || (chars[j] == '>' && chars[j + 1] == '='))
        {
            2
        } else if matches!(chars[j], '<' | '>' | '=' | '≈' | '≤' | '≥') {
            if chars[j] == '=' && j + 1 < chars.len() && chars[j + 1] == '=' {
                i += 1;
                continue;
            }
            1
        } else {
            i += 1;
            continue;
        };
        j = skip_ws(chars, j + op_len);
        let Some((number, _)) = signed_number_at(chars, j, true) else {
            i += 1;
            continue;
        };
        if number.end < chars.len()
            && (chars[number.end].is_ascii_alphabetic() || chars[number.end] == '_')
        {
            i += 1;
            continue;
        }
        let end = number.end;
        let raw = slice_text(chars, i, end);
        let out_of_range = !number.value.is_finite() || number.value < 0.0 || number.value > 1.0;
        tokens.push(PValueToken {
            start: i,
            raw,
            value: number.value,
            out_of_range,
        });
        i = end;
    }
    tokens
}

// ---------------------------------------------------------------------------
// GRIMMER pattern scanner
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct GrimmerPattern {
    pub start: usize,
    pub end: usize,
    pub claim: String,
    pub mean: f64,
    pub sd: f64,
    pub n: i64,
}

fn find_n_after(chars: &[char], from: usize, limit: usize) -> Option<(i64, usize, usize)> {
    // Search a short window for `n = N`, `N = N`, `样本量 N`, `样本量 = N`, `n: N`.
    let end_limit = (from + limit).min(chars.len());
    let mut j = from;
    while j < end_limit {
        if j + 2 <= chars.len() && starts_with_ci(chars, j, "样本量") {
            let mut k = skip_ws(chars, j + 3);
            if k < chars.len() && matches!(chars[k], '为' | '是' | '=' | '：' | ':') {
                k = skip_ws(chars, k + 1);
            }
            if let Some(number) = number_at(chars, k) {
                if number.decimals == 0 {
                    return Some((number.value.round() as i64, j, number.end));
                }
            }
        }
        if (chars[j] == 'n' || chars[j] == 'N')
            && (j == 0 || !(is_word_char(chars[j - 1]) || chars[j - 1] == '.'))
            && (j + 1 >= chars.len() || !is_word_char(chars[j + 1]))
        {
            let mut k = skip_ws(chars, j + 1);
            if k < chars.len() && (chars[k] == '=' || chars[k] == ':' || chars[k] == '：') {
                k = skip_ws(chars, k + 1);
                if let Some(number) = number_at(chars, k) {
                    if number.decimals == 0 {
                        return Some((number.value.round() as i64, j, number.end));
                    }
                }
            }
        }
        if j >= chars.len() {
            break;
        }
        if matches!(chars[j], '。' | '；' | '\n' | ';') {
            break;
        }
        j += 1;
    }
    None
}

fn scan_grimmer(chars: &[char]) -> Vec<GrimmerPattern> {
    let mut patterns: Vec<GrimmerPattern> = Vec::new();
    let mut add = |start: usize, end: usize, mean: f64, sd: f64, n: i64| {
        if n < 2 || !mean.is_finite() || !sd.is_finite() {
            return;
        }
        if patterns.iter().any(|p| start < p.end && end > p.start) {
            return;
        }
        let claim = slice_text(chars, start, end);
        patterns.push(GrimmerPattern {
            start,
            end,
            claim,
            mean,
            sd,
            n,
        });
    };

    let mut i = 0;
    while i < chars.len() {
        // 1. `3.2 ± 0.8 (n = 20)` / `3.2 ± 0.8, n = 20`
        if chars[i] == '±' {
            // mean is the closest number ending before `±`.
            let mut end = i;
            while end > 0 && chars[end - 1].is_whitespace() {
                end -= 1;
            }
            let mut begin = end;
            while begin > 0
                && (chars[begin - 1].is_ascii_digit()
                    || chars[begin - 1] == ','
                    || chars[begin - 1] == '.')
            {
                begin -= 1;
            }
            let mut sd_start = skip_ws(chars, i + 1);
            if sd_start < chars.len() && (chars[sd_start] == '-' || chars[sd_start] == '+') {
                sd_start += 1;
                sd_start = skip_ws(chars, sd_start);
            }
            if begin < end {
                if let (Some(mean), Some(sd)) =
                    (number_at(chars, begin), number_at(chars, sd_start))
                {
                    let after_sd = sd.end;
                    let window = (sd.end + 24).min(chars.len());
                    if let Some((n, _, n_end)) = find_n_after(chars, after_sd, window - after_sd) {
                        add(begin, n_end, mean.value, sd.value, n);
                        i = n_end;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    // 2. Chinese: `均值 3.2，标准差 0.8，样本量 20`
    let mut i = 0;
    while i < chars.len() {
        if starts_with_ci(chars, i, "均值") {
            let mut j = skip_ws(chars, i + 2);
            if j < chars.len() && matches!(chars[j], '为' | '是' | '=' | '：' | ':') {
                j = skip_ws(chars, j + 1);
            }
            if let Some(mean) = number_at(chars, j) {
                j = skip_ws(chars, mean.end);
                if j < chars.len() && matches!(chars[j], '，' | ',' | '；' | ';') {
                    j = skip_ws(chars, j + 1);
                }
                if starts_with_ci(chars, j, "标准差") {
                    let mut k = skip_ws(chars, j + 3);
                    if k < chars.len() && matches!(chars[k], '为' | '是' | '=' | '：' | ':') {
                        k = skip_ws(chars, k + 1);
                    }
                    if let Some(sd) = number_at(chars, k) {
                        k = skip_ws(chars, sd.end);
                        if k < chars.len() && matches!(chars[k], '，' | ',' | '；' | ';') {
                            k = skip_ws(chars, k + 1);
                        }
                        let limit = (k + 24).min(chars.len()) - k.min(chars.len());
                        if let Some((n, _, n_end)) = find_n_after(chars, k, limit) {
                            add(i, n_end, mean.value, sd.value, n);
                            i = n_end;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }

    // 3. Latin: `(M = 3.2, SD = 0.8, n = 20)`
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == 'M'
            && (i == 0 || !(is_word_char(chars[i - 1]) || chars[i - 1] == '.'))
            && (i + 1 >= chars.len() || !is_word_char(chars[i + 1]))
        {
            let mut j = skip_ws(chars, i + 1);
            if j < chars.len() && chars[j] == '=' && !(j + 1 < chars.len() && chars[j + 1] == '=') {
                j = skip_ws(chars, j + 1);
                if let Some(mean) = number_at(chars, j) {
                    j = skip_ws(chars, mean.end);
                    if j < chars.len() && matches!(chars[j], ',' | '，' | ';' | '；') {
                        j = skip_ws(chars, j + 1);
                    }
                    if j + 2 <= chars.len()
                        && chars[j].eq_ignore_ascii_case(&'s')
                        && chars[j + 1].eq_ignore_ascii_case(&'d')
                        && (j + 2 >= chars.len() || !is_word_char(chars[j + 2]))
                    {
                        let mut k = skip_ws(chars, j + 2);
                        if k < chars.len()
                            && chars[k] == '='
                            && !(k + 1 < chars.len() && chars[k + 1] == '=')
                        {
                            k = skip_ws(chars, k + 1);
                            if let Some(sd) = number_at(chars, k) {
                                k = skip_ws(chars, sd.end);
                                if k < chars.len() && matches!(chars[k], ',' | '，' | ';' | '；')
                                {
                                    k = skip_ws(chars, k + 1);
                                }
                                let limit = (k + 16).min(chars.len()) - k.min(chars.len());
                                if let Some((n, _, n_end)) = find_n_after(chars, k, limit) {
                                    add(i, n_end, mean.value, sd.value, n);
                                    i = n_end;
                                    continue;
                                }
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }

    patterns.sort_by_key(|pattern| pattern.start);
    patterns
}

// ---------------------------------------------------------------------------
// Percentage tokens and sample sizes (shared by GRIM detection)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct PercentToken {
    pub start: usize,
    pub end: usize,
    pub raw: String,
    pub value: f64,
    pub decimals: usize,
}

struct SampleSizeToken {
    start: usize,
    end: usize,
    value: i64,
    raw: String,
}

/// Percentages (`12.5%`) not glued to identifiers and not followed by `倍`.
fn scan_percent_tokens(chars: &[char], excluded: &[(usize, usize)]) -> Vec<PercentToken> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        if preceded_by_word_char(chars, i) {
            i += 1;
            continue;
        }
        let Some(number) = number_at(chars, i) else {
            i += 1;
            continue;
        };
        let j = skip_ws(chars, number.end);
        if j >= chars.len() || chars[j] != '%' {
            i = number.end;
            continue;
        }
        let start = i;
        let end = j + 1;
        if excluded.iter().any(|(s, e)| start < *e && end > *s) {
            i = end;
            continue;
        }
        tokens.push(PercentToken {
            start,
            end,
            raw: number.raw.clone(),
            value: number.value,
            decimals: number.decimals,
        });
        i = end;
    }
    tokens
}

/// Sample sizes written as `n = 20`, `N=1,200`, `样本量 20`, `样本量为 20`, `样本量：20`,
/// `20 名` or `20 例`. Returns tokens with their character spans.
fn scan_sample_sizes(chars: &[char]) -> Vec<SampleSizeToken> {
    let mut tokens: Vec<SampleSizeToken> = Vec::new();
    let mut push = |start: usize, end: usize, value: i64, raw: String| {
        if tokens.iter().any(|t| start < t.end && end > t.start) {
            return;
        }
        tokens.push(SampleSizeToken {
            start,
            end,
            value,
            raw,
        });
    };
    let mut i = 0;
    while i < chars.len() {
        // `n = 20` / `N = 1,200`
        if (chars[i] == 'n' || chars[i] == 'N')
            && (i == 0 || !(is_word_char(chars[i - 1]) || chars[i - 1] == '.'))
            && (i + 1 >= chars.len() || !is_word_char(chars[i + 1]))
        {
            let mut j = skip_ws(chars, i + 1);
            if j < chars.len() && chars[j] == '=' && !(j + 1 < chars.len() && chars[j + 1] == '=') {
                j = skip_ws(chars, j + 1);
                if let Some(number) = number_at(chars, j) {
                    if number.decimals == 0 {
                        push(i, number.end, number.value.round() as i64, number.raw);
                        i = number.end;
                        continue;
                    }
                }
            }
        }
        // `样本量 20` / `样本量为 20`
        if starts_with_ci(chars, i, "样本量") && (i == 0 || !is_word_char(chars[i - 1])) {
            let mut j = skip_ws(chars, i + 3);
            if j < chars.len() && matches!(chars[j], '为' | '是' | '=' | '：' | ':') {
                j = skip_ws(chars, j + 1);
            }
            if let Some(number) = number_at(chars, j) {
                if number.decimals == 0 {
                    push(i, number.end, number.value.round() as i64, number.raw);
                    i = number.end;
                    continue;
                }
            }
        }
        // `20 名受试者` / `20 例` / `20 人`
        if chars[i].is_ascii_digit() && !preceded_by_word_char(chars, i) {
            if let Some(number) = number_at(chars, i) {
                if number.decimals == 0 {
                    let j = skip_ws(chars, number.end);
                    if j < chars.len() && matches!(chars[j], '名' | '例' | '人') {
                        // Avoid `20 名称` / `20 例子` style words: require the measure word
                        // to be followed by whitespace, punctuation, a verb-like boundary
                        // or characters common in participant phrases.
                        let after = j + 1;
                        let ok_after = if after >= chars.len() {
                            true
                        } else {
                            let next = chars[after];
                            !next.is_ascii_alphanumeric()
                        };
                        if ok_after {
                            push(i, j + 1, number.value.round() as i64, number.raw);
                            i = j + 1;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    tokens
}

// ---------------------------------------------------------------------------
// Group sample size scanner
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct GroupCount {
    pub value: i64,
    pub start: usize,
    pub end: usize,
    pub raw: String,
}

struct GroupSumScan {
    groups: Vec<GroupCount>,
    total: Option<(usize, usize, i64, String)>,
}

fn scan_group_sum(chars: &[char]) -> GroupSumScan {
    let mut groups: Vec<GroupCount> = Vec::new();
    let mut total: Option<(usize, usize, i64, String)> = None;

    // Group counts: `A 组 n = 10`, `B组 15 例`, `组别 n = 8`, `组 12`.
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '组' {
            let mut j = skip_ws(chars, i + 1);
            if j < chars.len() && chars[j] == '别' {
                j += 1;
                j = skip_ws(chars, j);
            }
            if j < chars.len() && (chars[j] == 'n' || chars[j] == 'N') {
                let k = skip_ws(chars, j + 1);
                if k < chars.len() && chars[k] == '=' {
                    j = skip_ws(chars, k + 1);
                }
            }
            if j < chars.len() && chars[j].is_ascii_digit() {
                if let Some(number) = number_at(chars, j) {
                    if number.decimals == 0 {
                        let value = number.value.round() as i64;
                        if !groups.iter().any(|g| i < g.end && number.end > g.start) {
                            groups.push(GroupCount {
                                value,
                                start: i,
                                end: number.end,
                                raw: number.raw,
                            });
                        }
                    }
                }
            }
        }
        i += 1;
    }

    // Totals: `总样本量 N = 30`, `总例数 30`, `总计 30`, `共 30 名`, `total = 30`,
    // `30 名受试者`, `30 例患者`.
    let mut consider_total = |start: usize, end: usize, value: i64, raw: String| {
        if total.is_none() {
            total = Some((start, end, value, raw));
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let keyword_len = if starts_with_ci(chars, i, "总样本量") {
            Some(5)
        } else if starts_with_ci(chars, i, "总例数") {
            Some(3)
        } else if starts_with_ci(chars, i, "总计") || starts_with_ci(chars, i, "total") {
            if starts_with_ci(chars, i, "total") {
                Some(5)
            } else {
                Some(2)
            }
        } else if chars[i] == '共' {
            Some(1)
        } else {
            None
        };
        if let Some(len) = keyword_len {
            if i == 0 || !is_word_char(chars[i - 1]) {
                let mut j = skip_ws(chars, i + len);
                if j < chars.len() && (chars[j] == 'n' || chars[j] == 'N') {
                    let k = skip_ws(chars, j + 1);
                    if k < chars.len() && chars[k] == '=' {
                        j = skip_ws(chars, k + 1);
                    }
                } else if j + 3 <= chars.len() && starts_with_ci(chars, j, "样本量") {
                    j = skip_ws(chars, j + 3);
                    if j < chars.len() && matches!(chars[j], '为' | '是' | '=' | '：' | ':') {
                        j = skip_ws(chars, j + 1);
                    }
                } else if j + 2 <= chars.len() && starts_with_ci(chars, j, "纳入") {
                    j = skip_ws(chars, j + 2);
                }
                if let Some(number) = number_at(chars, j) {
                    if number.decimals == 0 {
                        consider_total(
                            i,
                            number.end,
                            number.value.round() as i64,
                            number.raw.clone(),
                        );
                    }
                }
            }
        }
        // `30 名受试者` / `30 例患者` / `30 个对象`
        if (i == 0 || !preceded_by_word_char(chars, i)) && chars[i].is_ascii_digit() {
            if let Some(number) = number_at(chars, i) {
                if number.decimals == 0 {
                    let j = skip_ws(chars, number.end);
                    if j < chars.len() && matches!(chars[j], '名' | '例' | '人' | '个') {
                        let k = skip_ws(chars, j + 1);
                        let noun = ["受试者", "参与者", "患者", "对象", "样本"];
                        for word in noun {
                            if starts_with_ci(chars, k, word) {
                                consider_total(
                                    i,
                                    k + word.chars().count(),
                                    number.value.round() as i64,
                                    number.raw.clone(),
                                );
                                break;
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }

    groups.sort_by_key(|group| group.start);
    GroupSumScan { groups, total }
}

// ---------------------------------------------------------------------------
// Review findings fed into `review.run`
// ---------------------------------------------------------------------------

/// A `clarify` statistics finding appended by `review.run` for one paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReviewStatFinding {
    pub title: &'static str,
    pub observation: String,
    pub alternative: &'static str,
    pub question: &'static str,
}

/// Deterministic statistical findings for one paragraph, in a fixed order:
/// arithmetic mismatches, percentage mismatches, GRIM, GRIMMER, p-value boundaries and
/// group/total sample size mismatches. Only mismatches are emitted, at most three per
/// arithmetic/percentage/p kind per paragraph.
pub(crate) fn review_findings_for_block(block: &str) -> Vec<ReviewStatFinding> {
    let chars: Vec<char> = block.chars().collect();
    let mut findings = Vec::new();

    let arithmetic = scan_arithmetic(&chars);
    for item in arithmetic
        .iter()
        .filter(|item| item.status == "incompatible")
        .take(MAX_MISMATCH_PER_KIND)
    {
        findings.push(ReviewStatFinding {
            title: "表格或段内算式与重算结果不一致",
            observation: format!(
                "段落中的算式「{}」按所写数字重算应为 {}，与所写 {} 不一致。",
                item.claim, item.calculated, item.target_raw
            ),
            alternative: "可能是四舍五入、单位换算、加权汇总或笔误；也可能是不同统计口径。",
            question: "请核对该算式的原始数据与舍入规则，并在正文或补充材料中说明计算口径。",
        });
    }

    let percent = scan_percent(&chars);
    for item in percent
        .iter()
        .filter(|item| item.status == "incompatible")
        .take(MAX_MISMATCH_PER_KIND)
    {
        findings.push(ReviewStatFinding {
            title: "百分比重算与所写数值不一致",
            observation: format!(
                "段落中的比例式「{}」按所写数字重算应为 {}%，与所写 {}% 不一致。",
                item.claim, item.computed, item.target_raw
            ),
            alternative: "可能是四舍五入、分母口径、缺失值或笔误；也可能是不同统计口径。",
            question: "请核对分子、分母与原表数值，并说明百分比的计算口径。",
        });
    }

    let excluded: Vec<(usize, usize)> = arithmetic
        .iter()
        .map(|item| (item.start, item.end))
        .chain(percent.iter().map(|item| (item.start, item.end)))
        .collect();
    let pcts = scan_percent_tokens(&chars, &excluded);
    let sample_sizes = scan_sample_sizes(&chars);
    let unique_ns: Vec<i64> = dedupe_ints(sample_sizes.iter().map(|token| token.value));
    let unique_pcts: Vec<&PercentToken> = dedupe_percent_tokens(&pcts);

    // GRIM: only when exactly one sample size N (2..=1000) and one percentage (0..=100)
    // are present in the paragraph with at most two decimals, and the percentage is not
    // attainable from integer counts out of N. Beyond N=1000 the granularity is too fine
    // to claim an inconsistency, so no finding is emitted.
    if unique_ns.len() == 1 && unique_pcts.len() == 1 {
        let n = unique_ns[0];
        let pct = unique_pcts[0];
        if (2..=1000).contains(&n) && (0.0..=100.0).contains(&pct.value) && pct.decimals <= 2 {
            if let Some(result) = grim_check(pct.value, pct.decimals, n) {
                if !result.attainable {
                    let expected = format_number(result.expected_percent);
                    let diff = format_number((result.expected_percent - pct.value).abs());
                    findings.push(ReviewStatFinding {
                        title: "百分比与样本量不相容（GRIM）",
                        observation: format!(
                            "段落同时给出样本量 N 与百分比 {}%；按 N={n} 计算，最接近的整数计数为 {}/{n}，对应百分比应为 {expected}%，与所写 {}% 相差 {diff} 个百分点。",
                            pct.raw, result.nearest_count, pct.raw
                        ),
                        alternative: "可能样本量 N 指总样本而百分比基于某子组、存在缺失数据，或四舍五入位数不同。",
                        question: "请说明该百分比的分子分母与有效样本量；若为子组，请补充对应子组样本量。",
                    });
                }
            }
        }
    }

    // GRIMMER: explicit mean / SD / n patterns only; `cannot_verify` stays silent here.
    for pattern in scan_grimmer(&chars) {
        let outcome = grimmer_check(pattern.mean, pattern.sd, pattern.n);
        if outcome.status == "incompatible" {
            findings.push(ReviewStatFinding {
                title: "均值/标准差与样本量不相容（GRIMMER 近似）",
                observation: format!(
                    "段落给出均值 {}、标准差 {}、样本量 n={}；按整数计分近似约束重算：{}",
                    format_number(pattern.mean),
                    format_number(pattern.sd),
                    pattern.n,
                    outcome.detail
                ),
                alternative: "可能数据不是整数、方差为样本方差或存在小数取整；GRIMMER 仅适用于整数型题目数据。",
                question: "请确认题目是否为整数计分及均值/标准差的舍入方式；若为连续变量，本条不适用。",
            });
        }
    }

    // p-value boundary: only values outside 0..1 (or negative) are flagged.
    let p_values = scan_p_values(&chars);
    let mut seen_p: HashSet<String> = HashSet::new();
    for token in p_values.iter().filter(|token| token.out_of_range) {
        if !seen_p.insert(token.raw.clone()) {
            continue;
        }
        findings.push(ReviewStatFinding {
            title: "p 值超出 0–1 范围或写法有歧义",
            observation: format!("段落中的 p 值写法「{}」超出 0 到 1 的合法范围。", token.raw),
            alternative: "可能是排版错误或把检验统计量误写为 p 值。",
            question: "请核对该 p 值的原始输出与写法（如 p < 0.001）。",
        });
        if seen_p.len() >= MAX_MISMATCH_PER_KIND {
            break;
        }
    }

    // Group sample sizes vs. explicit total.
    let group_scan = scan_group_sum(&chars);
    if group_scan.groups.len() >= 2 {
        if let Some((_, _, total, _)) = group_scan.total.as_ref() {
            let sum: i64 = group_scan.groups.iter().map(|group| group.value).sum();
            if sum != *total {
                let listed = group_scan
                    .groups
                    .iter()
                    .map(|group| group.raw.as_str())
                    .collect::<Vec<_>>()
                    .join("+");
                findings.push(ReviewStatFinding {
                    title: "分组样本量之和与总样本量不一致",
                    observation: format!(
                        "段落列出 {} 个分组样本量 {listed}={sum}，与总样本量 {total} 不一致。",
                        group_scan.groups.len()
                    ),
                    alternative: "总样本量可能包含未列出的分组、存在重复纳入或缺失数据，也可能其中一组并非样本量。",
                    question: "请核对各分组样本量与总样本量的定义与来源；若总样本还包含其他组，请补充说明。",
                });
            }
        }
    }

    findings
}

fn dedupe_ints<I: Iterator<Item = i64>>(values: I) -> Vec<i64> {
    let mut out = Vec::new();
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

fn dedupe_percent_tokens(tokens: &[PercentToken]) -> Vec<&PercentToken> {
    let mut out: Vec<&PercentToken> = Vec::new();
    for token in tokens {
        if out
            .iter()
            .any(|existing| existing.raw == token.raw && existing.decimals == token.decimals)
        {
            continue;
        }
        out.push(token);
    }
    out
}

// ---------------------------------------------------------------------------
// `statcheck.run`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub section_key: Option<String>,
    #[serde(default)]
    pub block_index: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatCheckItem {
    pub id: String,
    /// `grim`, `grimmer`, `p_value`, `arithmetic`, `percentage`, `group_sum` or
    /// `sample_size`.
    pub kind: String,
    /// `compatible`, `incompatible` or `cannot_verify`.
    pub status: String,
    pub claim: String,
    pub detail: String,
    pub inputs: Vec<String>,
    pub anchor: ReviewAnchor,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatCheckSummary {
    pub total: usize,
    pub compatible: usize,
    pub incompatible: usize,
    pub cannot_verify: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatCheckResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub generated_at: String,
    pub rule_version: String,
    pub items: Vec<StatCheckItem>,
    pub summary: StatCheckSummary,
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "arithmetic" => 0,
        "percentage" => 1,
        "grim" => 2,
        "grimmer" => 3,
        "p_value" => 4,
        "group_sum" => 5,
        _ => 6,
    }
}

struct PendingItem {
    position: usize,
    kind: &'static str,
    status: &'static str,
    claim: String,
    detail: String,
    inputs: Vec<String>,
}

fn items_for_block(block: &str) -> Vec<PendingItem> {
    let chars: Vec<char> = block.chars().collect();
    let mut pending: Vec<PendingItem> = Vec::new();

    let arithmetic = scan_arithmetic(&chars);
    for item in &arithmetic {
        pending.push(PendingItem {
            position: item.start,
            kind: "arithmetic",
            status: item.status,
            claim: item.claim.clone(),
            detail: item.detail.clone(),
            inputs: item.inputs.clone(),
        });
    }

    let percent = scan_percent(&chars);
    for item in &percent {
        pending.push(PendingItem {
            position: item.start,
            kind: "percentage",
            status: item.status,
            claim: item.claim.clone(),
            detail: item.detail.clone(),
            inputs: item.inputs.clone(),
        });
    }

    let excluded: Vec<(usize, usize)> = arithmetic
        .iter()
        .map(|item| (item.start, item.end))
        .chain(percent.iter().map(|item| (item.start, item.end)))
        .collect();
    let pcts = scan_percent_tokens(&chars, &excluded);
    let sample_sizes = scan_sample_sizes(&chars);

    // GRIM pairing: percentage + sample size.
    if !pcts.is_empty() && !sample_sizes.is_empty() {
        let unique_ns = dedupe_ints(sample_sizes.iter().map(|token| token.value));
        let mut seen: HashSet<String> = HashSet::new();
        if unique_ns.len() == 1 {
            let n = unique_ns[0];
            let n_token = sample_sizes
                .iter()
                .find(|token| token.value == n)
                .expect("sample size token");
            for pct in &pcts {
                if !(0.0..=100.0).contains(&pct.value) {
                    continue;
                }
                let claim = {
                    let start = pct.start.min(n_token.start);
                    let end = pct.end.max(n_token.end);
                    let slice = slice_text(&chars, start, end);
                    if slice.chars().count() <= 200 {
                        slice
                    } else {
                        review::snippet(block)
                    }
                };
                if !seen.insert(format!("grim\u{1f}{claim}")) {
                    continue;
                }
                let inputs = vec![format!("{}%", pct.raw), format!("N={n}")];
                let (status, detail) = if n > 1000 {
                    (
                        "cannot_verify",
                        "样本量过大，GRIM 粒度已超出可核验范围。".to_string(),
                    )
                } else {
                    match grim_check(pct.value, pct.decimals, n) {
                        None => (
                            "cannot_verify",
                            "百分比或样本量超出 GRIM 可用范围，无法核验。".to_string(),
                        ),
                        Some(result) if result.attainable => (
                            "compatible",
                            "按样本量与百分比重算，最接近的整数计数对应百分比与所写一致。"
                                .to_string(),
                        ),
                        Some(result) => (
                            "incompatible",
                            format!(
                                "按 N={n} 计算，最接近的整数计数为 {}/{n}，对应百分比应为 {}%，与所写 {}% 不一致。",
                                result.nearest_count,
                                format_number(result.expected_percent),
                                pct.raw
                            ),
                        ),
                    }
                };
                pending.push(PendingItem {
                    position: pct.start.min(n_token.start),
                    kind: "grim",
                    status,
                    claim,
                    detail,
                    inputs,
                });
            }
        } else {
            let claim = review::snippet(block);
            let key = format!("grim\u{1f}{claim}");
            if seen.insert(key) {
                pending.push(PendingItem {
                    position: pcts[0].start,
                    kind: "grim",
                    status: "cannot_verify",
                    claim,
                    detail: "段落包含多个不同的样本量，无法唯一确定 GRIM 分母。".to_string(),
                    inputs: vec![sample_sizes
                        .iter()
                        .map(|token| token.raw.clone())
                        .collect::<Vec<_>>()
                        .join(",")],
                });
            }
        }
    }

    // GRIMMER patterns.
    let mut seen_grimmer: HashSet<String> = HashSet::new();
    for pattern in scan_grimmer(&chars) {
        let outcome = grimmer_check(pattern.mean, pattern.sd, pattern.n);
        if !seen_grimmer.insert(pattern.claim.clone()) {
            continue;
        }
        pending.push(PendingItem {
            position: pattern.start,
            kind: "grimmer",
            status: match outcome.status.as_str() {
                "compatible" => "compatible",
                "incompatible" => "incompatible",
                _ => "cannot_verify",
            },
            claim: pattern.claim,
            detail: outcome.detail,
            inputs: vec![
                format!("M={}", format_number(pattern.mean)),
                format!("SD={}", format_number(pattern.sd)),
                format!("n={}", pattern.n),
            ],
        });
    }

    // p values: only the 0..1 boundary can be checked without the test statistic.
    let mut seen_p: HashSet<String> = HashSet::new();
    for token in scan_p_values(&chars) {
        if !seen_p.insert(token.raw.clone()) {
            continue;
        }
        let (status, detail) = if token.out_of_range {
            (
                "incompatible",
                format!("p 值写法「{}」超出 0 到 1 的合法范围。", token.raw),
            )
        } else {
            (
                "cannot_verify",
                "仅能核对 p 值写法边界（0–1）；完整重算需要检验统计量与自由度。".to_string(),
            )
        };
        pending.push(PendingItem {
            position: token.start,
            kind: "p_value",
            status,
            claim: token.raw.clone(),
            detail,
            inputs: vec![format!("p={}", format_number(token.value))],
        });
    }

    // Group sample sizes vs. total.
    let group_scan = scan_group_sum(&chars);
    if group_scan.groups.len() >= 2 {
        if let Some((total_start, total_end, total, total_raw)) = group_scan.total.as_ref() {
            let sum: i64 = group_scan.groups.iter().map(|group| group.value).sum();
            let start = group_scan.groups[0].start.min(*total_start);
            let end = group_scan
                .groups
                .last()
                .map(|g| g.end)
                .unwrap_or(*total_end)
                .max(*total_end);
            let slice = slice_text(&chars, start, end);
            let claim = if slice.chars().count() <= 200 {
                slice
            } else {
                review::snippet(block)
            };
            let mut inputs: Vec<String> = group_scan
                .groups
                .iter()
                .map(|group| group.raw.clone())
                .collect();
            inputs.push(format!("total={total_raw}"));
            let (status, detail) = if sum == *total {
                (
                    "compatible",
                    format!("各分组样本量之和 {sum} 与总样本量 {total} 一致。"),
                )
            } else {
                (
                    "incompatible",
                    format!("各分组样本量之和 {sum} 与总样本量 {total} 不一致。"),
                )
            };
            pending.push(PendingItem {
                position: start,
                kind: "group_sum",
                status,
                claim,
                detail,
                inputs,
            });
        }
    }

    pending.sort_by_key(|item| (item.position, kind_rank(item.kind)));
    pending
}

/// `statcheck.run`: deterministic statistics consistency report for a draft (or a selected
/// section / paragraph).
pub fn run(conn: &Connection, params: RunParams) -> Result<StatCheckResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id_filter = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let draft: DraftDocument = drafts::get_draft(conn, &project_id, draft_id_filter)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let section_key = params
        .section_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let block_index = params.block_index;
    if let Some(index) = block_index {
        if index < 0 {
            return Err(CoreError::invalid_params(
                "blockIndex must be greater than or equal to 0",
            ));
        }
    }
    let sections: Vec<(String, String, Vec<String>)> = draft
        .sections
        .iter()
        .map(|section| {
            (
                section.key.clone(),
                section.title.clone(),
                review::split_blocks(&section.content),
            )
        })
        .collect();
    if let Some(key) = section_key.as_deref() {
        let section = sections
            .iter()
            .find(|(section_key, _, _)| section_key == key)
            .ok_or_else(|| CoreError::not_found(format!("section not found: {key}")))?;
        if let Some(index) = block_index {
            if index as usize >= section.2.len() {
                return Err(CoreError::invalid_params(
                    "blockIndex is outside this section",
                ));
            }
        }
    }

    let mut items: Vec<StatCheckItem> = Vec::new();
    for (key, title, blocks) in &sections {
        if let Some(filter) = section_key.as_deref() {
            if key != filter {
                continue;
            }
        }
        for (index, block) in blocks.iter().enumerate() {
            if let Some(filter) = block_index {
                if filter as usize != index {
                    continue;
                }
            }
            if block.trim().is_empty() {
                continue;
            }
            let anchor = ReviewAnchor {
                section_key: key.clone(),
                section_title: title.clone(),
                paragraph_index: index as i64,
                snippet: review::snippet(block),
            };
            for pending in items_for_block(block) {
                items.push(StatCheckItem {
                    id: String::new(),
                    kind: pending.kind.to_string(),
                    status: pending.status.to_string(),
                    claim: pending.claim,
                    detail: pending.detail,
                    inputs: pending.inputs,
                    anchor: anchor.clone(),
                });
            }
        }
    }
    for (index, item) in items.iter_mut().enumerate() {
        item.id = format!("stat-{:03}", index + 1);
    }

    let compatible = items
        .iter()
        .filter(|item| item.status == "compatible")
        .count();
    let incompatible = items
        .iter()
        .filter(|item| item.status == "incompatible")
        .count();
    let cannot_verify = items
        .iter()
        .filter(|item| item.status == "cannot_verify")
        .count();

    Ok(StatCheckResult {
        schema: STAT_RULE_VERSION.to_string(),
        project_id,
        draft_id: draft.id,
        generated_at: now_iso8601(),
        rule_version: STAT_RULE_VERSION.to_string(),
        summary: StatCheckSummary {
            total: items.len(),
            compatible,
            incompatible,
            cannot_verify,
        },
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grim_check_boundaries_and_attainability() {
        // 13% of 20 = 2.6 -> nearest 3 -> 15% != 13%.
        let bad = grim_check(13.0, 0, 20).expect("valid input");
        assert!(!bad.attainable);
        assert_eq!(bad.nearest_count, 3);
        assert_eq!(bad.expected_percent, 15.0);
        // 15% of 20 = 3 -> attainable.
        let good = grim_check(15.0, 0, 20).expect("valid input");
        assert!(good.attainable);
        assert_eq!(good.nearest_count, 3);
        // One decimal: 1/8 = 12.5% exactly.
        assert!(grim_check(12.5, 1, 8).unwrap().attainable);
        assert!(!grim_check(12.6, 1, 8).unwrap().attainable);
        assert!(grim_check(13.0, 0, 1).is_none());
        assert!(grim_check(101.0, 0, 20).is_none());
        assert!(grim_check(f64::NAN, 0, 20).is_none());
    }

    #[test]
    fn grimmer_check_integer_sum_variance_and_cannot_verify() {
        let ok = grimmer_check(3.2, 0.8, 20);
        assert_eq!(ok.status, "compatible", "{ok:?}");
        assert_eq!(ok.integer_sum, 64);
        assert!((ok.min_variance - (3.2 / 19.0)).abs() < 1e-9);

        let too_small_sd = grimmer_check(3.2, 0.1, 20);
        assert_eq!(too_small_sd.status, "incompatible", "{too_small_sd:?}");

        let non_integer_sum = grimmer_check(3.25, 0.5, 10);
        assert_eq!(non_integer_sum.status, "incompatible");
        assert_eq!(non_integer_sum.integer_sum, 0);

        assert_eq!(grimmer_check(3.2, 0.8, 10_001).status, "cannot_verify");
        assert_eq!(grimmer_check(3.2, -0.5, 20).status, "cannot_verify");
        assert_eq!(grimmer_check(3.2, 0.8, 1).status, "cannot_verify");
        assert_eq!(grimmer_check(f64::NAN, 0.8, 20).status, "cannot_verify");
    }

    #[test]
    fn p_value_scanner_checks_boundaries_and_ignores_words() {
        let chars: Vec<char> = "结果显著（p < 0.05），另一项 p = 1.2，pH = 7，mp = 0.5。"
            .chars()
            .collect();
        let tokens = scan_p_values(&chars);
        let raws: Vec<&str> = tokens.iter().map(|t| t.raw.as_str()).collect();
        assert_eq!(raws, vec!["p < 0.05", "p = 1.2"]);
        assert!(!tokens[0].out_of_range);
        assert!(tokens[1].out_of_range);
    }

    #[test]
    fn arithmetic_and_percent_scanners_flag_only_mismatches_for_review() {
        let bad = review_findings_for_block("样本结果为 2 + 3 = 6，且该组占 4/10 = 30%。");
        let titles: Vec<&str> = bad.iter().map(|item| item.title).collect();
        assert!(titles.contains(&"表格或段内算式与重算结果不一致"));
        assert!(titles.contains(&"百分比重算与所写数值不一致"));
        let good = review_findings_for_block("样本结果为 2 + 3 = 5，且该组占 4/10 = 40%。");
        assert!(good.is_empty(), "{good:?}");
    }

    #[test]
    fn group_sum_scanner_matches_and_flags() {
        let scan = scan_group_sum(
            &"A 组 n = 10，B 组 15 例，共 30 名受试者。"
                .chars()
                .collect::<Vec<_>>(),
        );
        assert_eq!(scan.groups.len(), 2);
        assert_eq!(scan.groups[0].value, 10);
        assert_eq!(scan.groups[1].value, 15);
        let (_, _, total, _) = scan.total.expect("total");
        assert_eq!(total, 30);
        let findings = review_findings_for_block("A 组 n = 10，B 组 15 例，共 30 名受试者。");
        assert!(findings
            .iter()
            .any(|item| item.title == "分组样本量之和与总样本量不一致"));
        let good = review_findings_for_block("A 组 n = 10，B 组 15 例，共 25 名受试者。");
        assert!(!good
            .iter()
            .any(|item| item.title == "分组样本量之和与总样本量不一致"));
    }

    #[test]
    fn grimmer_pattern_scanner_finds_chinese_latin_and_pm_forms() {
        for text in [
            "数据为（M = 3.2, SD = 0.8, n = 20）。",
            "均值 3.2，标准差 0.8，样本量 20。",
            "得分为 3.2 ± 0.8 (n = 20)。",
        ] {
            let found = scan_grimmer(&text.chars().collect::<Vec<_>>());
            assert_eq!(found.len(), 1, "{text}: {found:?}");
            assert!((found[0].mean - 3.2).abs() < 1e-9);
            assert!((found[0].sd - 0.8).abs() < 1e-9);
            assert_eq!(found[0].n, 20);
        }
    }
}
