//! Local AI usage ledger and daily token budget (0.22+).
//!
//! Clients report token usage after each model call; the core stores only non-secret
//! accounting metadata (task, model profile id, prompt/completion/total tokens, elapsed ms and
//! outcome). A daily token limit is persisted next to the other non-secret settings and is
//! checked by clients through \`ai.usage.summary\` before a request is sent.

use std::path::Path;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::settings::{read_settings_object, write_settings_object};
use crate::store::now_iso8601;

pub const USAGE_SCHEMA: &str = "sciark-ai-usage@1";
pub const MAX_TOKENS_PER_CALL: i64 = 1_000_000_000;
pub const MAX_DAILY_TOKEN_LIMIT: i64 = 1_000_000_000;
pub const MAX_ELAPSED_MS: i64 = 3_600_000;
pub const OUTCOMES: [&str; 3] = ["ok", "failed", "cancelled"];
const BUDGET_KEY: &str = "aiBudget";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiBudgetSettings {
    /// Zero means unlimited.
    #[serde(default)]
    pub daily_token_limit: i64,
}

fn clean_optional(value: Option<&str>, max: usize, field: &str) -> Result<String, CoreError> {
    let text = value.unwrap_or("").trim();
    if text.chars().count() > max {
        return Err(CoreError::invalid_params(format!(
            "{field} must be at most {max} characters"
        )));
    }
    if text.chars().any(char::is_control) {
        return Err(CoreError::invalid_params(format!(
            "{field} must not contain control characters"
        )));
    }
    Ok(text.to_string())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordUsageParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub task_id: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub model_id: String,
    #[serde(default)]
    pub prompt_tokens: Option<i64>,
    #[serde(default)]
    pub completion_tokens: Option<i64>,
    #[serde(default)]
    pub total_tokens: Option<i64>,
    #[serde(default)]
    pub elapsed_ms: Option<i64>,
    #[serde(default)]
    pub outcome: Option<String>,
}

fn check_tokens(value: i64, field: &str) -> Result<i64, CoreError> {
    if !(0..=MAX_TOKENS_PER_CALL).contains(&value) {
        return Err(CoreError::invalid_params(format!(
            "{field} must be between 0 and {MAX_TOKENS_PER_CALL}"
        )));
    }
    Ok(value)
}

/// \`ai.usage.record\`: append one accounting row for a model call.
pub fn record_usage(conn: &Connection, params: RecordUsageParams) -> Result<Value, CoreError> {
    let project_id = params.project_id.unwrap_or_default().trim().to_string();
    if project_id.chars().count() > 80 {
        return Err(CoreError::invalid_params(
            "projectId must be at most 80 characters",
        ));
    }
    let task_id = params.task_id.trim();
    if task_id.is_empty() || task_id.chars().count() > 80 {
        return Err(CoreError::invalid_params(
            "taskId must be 1..=80 characters",
        ));
    }
    let version = clean_optional(params.version.as_deref(), 40, "version")?;
    let model_id = clean_optional(Some(params.model_id.as_str()), 160, "modelId")?;
    let prompt_tokens = check_tokens(params.prompt_tokens.unwrap_or(0), "promptTokens")?;
    let completion_tokens =
        check_tokens(params.completion_tokens.unwrap_or(0), "completionTokens")?;
    let computed_total = prompt_tokens
        .saturating_add(completion_tokens)
        .min(MAX_TOKENS_PER_CALL);
    let total_tokens = match params.total_tokens {
        Some(value) => check_tokens(value, "totalTokens")?.max(computed_total),
        None => computed_total,
    };
    let elapsed_ms = params.elapsed_ms.unwrap_or(0);
    if !(0..=MAX_ELAPSED_MS).contains(&elapsed_ms) {
        return Err(CoreError::invalid_params(format!(
            "elapsedMs must be between 0 and {MAX_ELAPSED_MS}"
        )));
    }
    let outcome = params
        .outcome
        .unwrap_or_else(|| "ok".to_string())
        .trim()
        .to_ascii_lowercase();
    let outcome = if outcome.is_empty() {
        "ok".to_string()
    } else {
        outcome
    };
    if !OUTCOMES.contains(&outcome.as_str()) {
        return Err(CoreError::invalid_params(
            "outcome must be ok, failed or cancelled",
        ));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let created_at = now_iso8601();
    conn.execute(
        "INSERT INTO ai_usage(id, project_id, task_id, version, model_id, prompt_tokens, completion_tokens, total_tokens, elapsed_ms, outcome, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![id, project_id, task_id, version, model_id, prompt_tokens, completion_tokens, total_tokens, elapsed_ms, outcome, created_at],
    )
    .map_err(|err| CoreError::storage(format!("cannot record AI usage: {err}")))?;
    Ok(
        json!({ "schema": USAGE_SCHEMA, "id": id, "createdAt": created_at, "totalTokens": total_tokens, "outcome": outcome }),
    )
}

/// \`ai.usage.summary\` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryParams {
    #[serde(default)]
    pub project_id: Option<String>,
    /// Inclusive ISO-8601 UTC lower bound (for example the client's local day start in UTC).
    #[serde(default)]
    pub since: Option<String>,
}

fn validate_since(since: Option<&str>) -> Result<Option<String>, CoreError> {
    let Some(text) = since.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > 40
        || !text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | ':' | '.' | 'T' | 'Z' | '+'))
    {
        return Err(CoreError::invalid_params(
            "since must be an ISO-8601 timestamp",
        ));
    }
    Ok(Some(text.to_string()))
}

/// Load the non-secret budget; malformed or missing settings yield unlimited (0).
pub fn load_budget(data_dir: &Path) -> AiBudgetSettings {
    let path = data_dir.join("settings.json");
    let Ok(root) = read_settings_object(&path) else {
        return AiBudgetSettings::default();
    };
    root.get(BUDGET_KEY)
        .and_then(|value| serde_json::from_value::<AiBudgetSettings>(value.clone()).ok())
        .map(|settings| AiBudgetSettings {
            daily_token_limit: settings.daily_token_limit.clamp(0, MAX_DAILY_TOKEN_LIMIT),
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetBudgetParams {
    #[serde(default)]
    pub daily_token_limit: Option<i64>,
}

/// \`ai.budget.set\`: persist the daily token limit (0 clears it to unlimited).
pub fn set_budget(data_dir: &Path, params: SetBudgetParams) -> Result<Value, CoreError> {
    let limit = params.daily_token_limit.unwrap_or(0);
    if !(0..=MAX_DAILY_TOKEN_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "dailyTokenLimit must be between 0 and {MAX_DAILY_TOKEN_LIMIT}"
        )));
    }
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let value = serde_json::to_value(AiBudgetSettings {
        daily_token_limit: limit,
    })
    .map_err(|err| CoreError::internal(format!("cannot serialize AI budget: {err}")))?;
    root.insert(BUDGET_KEY.to_string(), value);
    write_settings_object(data_dir, &path, &root)?;
    Ok(json!({ "schema": USAGE_SCHEMA, "budget": { "dailyTokenLimit": limit } }))
}

pub fn get_budget(data_dir: &Path) -> Value {
    let settings = load_budget(data_dir);
    json!({ "schema": USAGE_SCHEMA, "budget": { "dailyTokenLimit": settings.daily_token_limit } })
}

/// \`ai.usage.summary\`: totals for a project (or all projects) since an optional ISO instant,
/// plus the budget window evaluated from the same lower bound.
pub fn summarize(
    conn: &Connection,
    data_dir: &Path,
    params: SummaryParams,
) -> Result<Value, CoreError> {
    let project_id = params.project_id.unwrap_or_default().trim().to_string();
    let since = validate_since(params.since.as_deref())?;
    let effective_since = since
        .clone()
        .unwrap_or_else(|| format!("{}T00:00:00.000Z", chrono::Utc::now().format("%Y-%m-%d")));
    let (calls, prompt_tokens, completion_tokens, total_tokens, elapsed_ms): (i64, i64, i64, i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(prompt_tokens),0), COALESCE(SUM(completion_tokens),0), COALESCE(SUM(total_tokens),0), COALESCE(SUM(elapsed_ms),0)
             FROM ai_usage WHERE (?1 = '' OR project_id = ?1) AND (?2 IS NULL OR created_at >= ?2)",
            params![project_id, since],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage: {err}")))?;

    let mut by_task_stmt = conn
        .prepare(
            "SELECT task_id, COUNT(*), COALESCE(SUM(total_tokens),0) FROM ai_usage
             WHERE (?1 = '' OR project_id = ?1) AND (?2 IS NULL OR created_at >= ?2)
             GROUP BY task_id ORDER BY SUM(total_tokens) DESC, task_id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage by task: {err}")))?;
    let by_task: Vec<Value> = by_task_stmt
        .query_map(params![project_id, since], |row| {
            Ok(json!({ "taskId": row.get::<_, String>(0)?, "calls": row.get::<_, i64>(1)?, "totalTokens": row.get::<_, i64>(2)? }))
        })
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage by task: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read AI usage by task: {err}")))?;

    let mut by_model_stmt = conn
        .prepare(
            "SELECT model_id, COUNT(*), COALESCE(SUM(total_tokens),0) FROM ai_usage
             WHERE (?1 = '' OR project_id = ?1) AND (?2 IS NULL OR created_at >= ?2)
             GROUP BY model_id ORDER BY SUM(total_tokens) DESC, model_id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage by model: {err}")))?;
    let by_model: Vec<Value> = by_model_stmt
        .query_map(params![project_id, since], |row| {
            Ok(json!({ "modelId": row.get::<_, String>(0)?, "calls": row.get::<_, i64>(1)?, "totalTokens": row.get::<_, i64>(2)? }))
        })
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage by model: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read AI usage by model: {err}")))?;

    // Budget window: same project scope, from the provided local-day start (or UTC midnight).
    let used_window: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(total_tokens),0) FROM ai_usage WHERE (?1 = '' OR project_id = ?1) AND created_at >= ?2",
            params![project_id, effective_since],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot read AI budget usage: {err}")))?;
    let limit = load_budget(data_dir).daily_token_limit;
    let exceeded = limit > 0 && used_window >= limit;
    let remaining = if limit > 0 {
        Some((limit - used_window).max(0))
    } else {
        None
    };
    let mut daily_stmt = conn
        .prepare(
            "SELECT substr(created_at, 1, 10) AS day, COUNT(*), COALESCE(SUM(total_tokens),0)
             FROM ai_usage
             WHERE (?1 = '' OR project_id = ?1) AND (?2 IS NULL OR created_at >= ?2)
             GROUP BY day ORDER BY day DESC LIMIT 30",
        )
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage daily: {err}")))?;
    let daily: Vec<Value> = daily_stmt
        .query_map(params![project_id, since], |row| {
            Ok(json!({
                "date": row.get::<_, String>(0)?,
                "calls": row.get::<_, i64>(1)?,
                "totalTokens": row.get::<_, i64>(2)?
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot summarize AI usage daily: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read AI usage daily: {err}")))?;

    let mut recent_stmt = conn
        .prepare(
            "SELECT id, task_id, model_id, prompt_tokens, completion_tokens, total_tokens, elapsed_ms, outcome, created_at
             FROM ai_usage
             WHERE (?1 = '' OR project_id = ?1) AND (?2 IS NULL OR created_at >= ?2)
             ORDER BY created_at DESC LIMIT 50",
        )
        .map_err(|err| CoreError::storage(format!("cannot read recent AI usage: {err}")))?;
    let recent: Vec<Value> = recent_stmt
        .query_map(params![project_id, since], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "taskId": row.get::<_, String>(1)?,
                "modelId": row.get::<_, String>(2)?,
                "promptTokens": row.get::<_, i64>(3)?,
                "completionTokens": row.get::<_, i64>(4)?,
                "totalTokens": row.get::<_, i64>(5)?,
                "elapsedMs": row.get::<_, i64>(6)?,
                "outcome": row.get::<_, String>(7)?,
                "createdAt": row.get::<_, String>(8)?
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot read recent AI usage: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot map recent AI usage: {err}")))?;

    let avg_tokens_per_call = if calls == 0 {
        0.0
    } else {
        ((total_tokens as f64) / (calls as f64) * 10.0).round() / 10.0
    };

    Ok(json!({
        "schema": USAGE_SCHEMA,
        "calls": calls,
        "promptTokens": prompt_tokens,
        "completionTokens": completion_tokens,
        "totalTokens": total_tokens,
        "avgTokensPerCall": avg_tokens_per_call,
        "elapsedMs": elapsed_ms,
        "byTask": by_task,
        "byModel": by_model,
        "daily": daily,
        "recent": recent,
        "budget": {
            "dailyTokenLimit": limit,
            "windowStart": effective_since,
            "usedInWindow": used_window,
            "remaining": remaining,
            "exceeded": exceeded,
        }
    }))
}
