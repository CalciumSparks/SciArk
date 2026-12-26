//! Local deterministic workflow runs with checkpoints and single-step reruns
//! (Phase 8.2, migration `010_workflow_runs`).
//!
//! Workflows pause at human checkpoints (`awaiting_confirm`), never auto-overwrite manuscript
//! prose, record attempt history on single-step rerun, and persist across restarts in SQLite.

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowOption {
    pub id: String,
    pub label: String,
    pub reason: String,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepSpec {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub group: String,
    pub summary: String,
    #[serde(default)]
    pub options: Vec<WorkflowOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplate {
    pub id: String,
    pub title: String,
    pub description: String,
    pub steps: Vec<WorkflowStepSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepArtifactVersion {
    pub attempt: u32,
    pub at: String,
    pub note: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_option: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepState {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub group: String,
    pub summary: String,
    pub status: String,
    pub attempt: u32,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_option: Option<String>,
    #[serde(default)]
    pub options: Vec<WorkflowOption>,
    #[serde(default)]
    pub artifacts: Vec<StepArtifactVersion>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub id: String,
    pub project_id: String,
    pub template_id: String,
    pub params: Value,
    pub status: String,
    pub current_step: usize,
    pub steps: Vec<WorkflowStepState>,
    pub requirements: Vec<Value>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateParams {
    pub project_id: String,
    pub template_id: String,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub step_profiles: Option<std::collections::HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckpointParams {
    pub project_id: String,
    pub id: String,
    pub step_id: String,
    pub decision: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub selected_option: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepParams {
    pub project_id: String,
    pub id: String,
    pub step_id: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
}

pub fn built_in_templates() -> Vec<WorkflowTemplate> {
    vec![
        WorkflowTemplate {
            id: "review-draft".into(),
            title: "综述初稿".into(),
            description: "协议 → 候选导入/筛选 → 证据表 → 断言/建议 → 分节成稿 → 复核 → 导出"
                .into(),
            steps: vec![
                step(
                    "protocol",
                    "界定综述协议",
                    "local",
                    "分析与报告",
                    "明确研究问题、检索范围与纳入/排除标准",
                    vec![
                        opt("pico", "PICO 框架", "适合干预与效果比较类综述", true),
                        opt("spider", "SPIDER 框架", "适合质性或混合方法研究", false),
                    ],
                ),
                step(
                    "screening",
                    "候选导入与筛选",
                    "local",
                    "题目与原始数据",
                    "核对题录来源、去重并完成初步筛选",
                    vec![],
                ),
                step(
                    "evidence-table",
                    "构建证据表",
                    "local",
                    "分析与报告",
                    "汇总已摘录证据卡及其 [P#] 锚点",
                    vec![],
                ),
                step(
                    "synthesis",
                    "断言与冲突审阅",
                    "checkpoint",
                    "分析与报告",
                    "人工确认支持/矛盾关系，不自动写入正文",
                    vec![],
                ),
                step(
                    "draft",
                    "分节起草建议",
                    "checkpoint",
                    "最终成果",
                    "AI 只产出建议收件箱条目，需保真校验后采纳",
                    vec![],
                ),
                step(
                    "review",
                    "提交前复核",
                    "local",
                    "分析与报告",
                    "运行本地确定性规则复核与可选对抗审稿",
                    vec![],
                ),
                step(
                    "export",
                    "打包导出",
                    "local",
                    "最终成果",
                    "导出本地稿件、证据表与 SHA-256 清单",
                    vec![],
                ),
            ],
        },
        WorkflowTemplate {
            id: "evidence-table".into(),
            title: "证据表提取".into(),
            description: "筛选证据卡 → 核对定位与来源状态 → 生成结构化对比表".into(),
            steps: vec![
                step(
                    "collect",
                    "汇总有效证据卡",
                    "local",
                    "题目与原始数据",
                    "只纳入 active 状态且带锚点的证据卡",
                    vec![],
                ),
                step(
                    "align",
                    "对齐对比维度",
                    "checkpoint",
                    "分析与报告",
                    "确认样本量、方法、关键指标与局限字段",
                    vec![],
                ),
                step(
                    "render",
                    "输出证据表",
                    "local",
                    "最终成果",
                    "生成可核验的 Markdown/CSV 对比表",
                    vec![],
                ),
            ],
        },
        WorkflowTemplate {
            id: "figure-plan".into(),
            title: "图表清单与溯源".into(),
            description: "盘点章节所需图表 → 绑定证据卡与配色检查 → 生成图表清单".into(),
            steps: vec![
                step(
                    "inventory",
                    "盘点图表需求",
                    "local",
                    "论文图表",
                    "按章节列出待制作或待核查图表",
                    vec![],
                ),
                step(
                    "provenance",
                    "绑定来源与配色",
                    "checkpoint",
                    "论文图表",
                    "核对数据源、证据卡 ID 与 WCAG 对比度",
                    vec![],
                ),
                step(
                    "checklist",
                    "导出图表清单",
                    "local",
                    "最终成果",
                    "输出图表溯源记录清单",
                    vec![],
                ),
            ],
        },
        WorkflowTemplate {
            id: "response-letter".into(),
            title: "审稿回复骨架".into(),
            description: "汇集复核/审稿意见 → 逐条拟定回应占位 → 关联修改锚点".into(),
            steps: vec![
                step(
                    "collect-comments",
                    "汇集审稿意见",
                    "local",
                    "题目与原始数据",
                    "整理来自复核或对抗审稿的意见列表",
                    vec![],
                ),
                step(
                    "draft-replies",
                    "生成回应骨架",
                    "checkpoint",
                    "最终成果",
                    "需要实验或数据处以 [待作者补充] 占位",
                    vec![],
                ),
                step(
                    "verify-anchors",
                    "核对修改位置",
                    "local",
                    "分析与报告",
                    "确认每条回复均指向有效章节与段落",
                    vec![],
                ),
            ],
        },
        WorkflowTemplate {
            id: "submission-pack".into(),
            title: "论文投稿包".into(),
            description: "检查完整性 → 核对图表与参考文献 → 诚信披露核查 → 打包导出".into(),
            steps: vec![
                step(
                    "integrity",
                    "完整性核查",
                    "local",
                    "分析与报告",
                    "汇总过期证据、待确认断言与统计一致性线索",
                    vec![],
                ),
                step(
                    "refs",
                    "参考文献核对",
                    "checkpoint",
                    "分析与报告",
                    "核对 DOI/年份/缺失字段，仅作线索提示",
                    vec![],
                ),
                step(
                    "disclosure",
                    "AI 与数据声明",
                    "checkpoint",
                    "最终成果",
                    "确认 AI 参与披露与模拟数据说明（如有）",
                    vec![],
                ),
                step(
                    "bundle",
                    "生成投稿包",
                    "local",
                    "最终成果",
                    "输出包含 manifest.json 与 SHA-256 的本地目录",
                    vec![],
                ),
            ],
        },
    ]
}

fn step(
    id: &str,
    title: &str,
    kind: &str,
    group: &str,
    summary: &str,
    options: Vec<WorkflowOption>,
) -> WorkflowStepSpec {
    WorkflowStepSpec {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        group: group.into(),
        summary: summary.into(),
        options,
    }
}

fn opt(id: &str, label: &str, reason: &str, recommended: bool) -> WorkflowOption {
    WorkflowOption {
        id: id.into(),
        label: label.into(),
        reason: reason.into(),
        recommended,
    }
}

pub fn templates() -> Value {
    json!({
        "schema": "sciark-workflow-templates@1",
        "templates": built_in_templates(),
    })
}

fn build_requirements(steps: &[WorkflowStepState]) -> Vec<Value> {
    steps
        .iter()
        .map(|s| {
            let status = match s.status.as_str() {
                "done" | "skipped" => "met",
                "failed" | "cancelled" => "unmet",
                _ => "cannot_verify",
            };
            json!({
                "stepId": s.id,
                "title": s.title,
                "status": status,
                "stepStatus": s.status,
            })
        })
        .collect()
}

fn row_to_run(row: &rusqlite::Row<'_>) -> Result<WorkflowRun, rusqlite::Error> {
    let params_str: String = row.get(3)?;
    let steps_str: String = row.get(6)?;
    let params: Value = serde_json::from_str(&params_str).unwrap_or_else(|_| json!({}));
    let steps: Vec<WorkflowStepState> = serde_json::from_str(&steps_str).unwrap_or_default();
    let requirements = build_requirements(&steps);
    Ok(WorkflowRun {
        id: row.get(0)?,
        project_id: row.get(1)?,
        template_id: row.get(2)?,
        params,
        status: row.get(4)?,
        current_step: row.get::<_, i64>(5)?.max(0) as usize,
        steps,
        requirements,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn load_run(conn: &Connection, project_id: &str, id: &str) -> Result<WorkflowRun, CoreError> {
    conn.query_row(
        "SELECT id, project_id, template_id, params_json, status, current_step, steps_json, created_at, updated_at
         FROM checkpoint_workflow_runs WHERE project_id = ?1 AND id = ?2",
        params![project_id, id],
        row_to_run,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot load workflow run: {err}")))?
    .ok_or_else(|| CoreError::not_found("workflow run not found"))
}

fn persist_run(conn: &Connection, run: &WorkflowRun) -> Result<(), CoreError> {
    let steps_json = serde_json::to_string(&run.steps)
        .map_err(|err| CoreError::internal(format!("cannot serialize steps: {err}")))?;
    conn.execute(
        "UPDATE checkpoint_workflow_runs
         SET status = ?1, current_step = ?2, steps_json = ?3, updated_at = ?4
         WHERE project_id = ?5 AND id = ?6",
        params![
            run.status,
            run.current_step as i64,
            steps_json,
            run.updated_at,
            run.project_id,
            run.id
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot update workflow run: {err}")))?;
    Ok(())
}

pub fn create(conn: &Connection, input: CreateParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let template_id = input.template_id.trim();
    let template = built_in_templates()
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or_else(|| CoreError::invalid_params(format!("unknown templateId '{template_id}'")))?;

    let now = now_iso();
    let overrides = input.step_profiles.unwrap_or_default();
    let steps: Vec<WorkflowStepState> = template
        .steps
        .into_iter()
        .enumerate()
        .map(|(idx, spec)| WorkflowStepState {
            profile_id: overrides
                .get(&spec.id)
                .cloned()
                .filter(|s| !s.trim().is_empty()),
            id: spec.id,
            title: spec.title,
            kind: spec.kind,
            group: spec.group,
            summary: spec.summary,
            status: if idx == 0 {
                "awaiting_confirm".into()
            } else {
                "pending".into()
            },
            attempt: 1,
            note: String::new(),
            selected_option: None,
            options: spec.options,
            artifacts: Vec::new(),
            updated_at: now.clone(),
        })
        .collect();

    let id = format!("wf-{}", Uuid::new_v4().simple());
    let params_val = input.params.unwrap_or_else(|| json!({}));
    let params_json = serde_json::to_string(&params_val).unwrap_or_else(|_| "{}".into());
    let steps_json = serde_json::to_string(&steps)
        .map_err(|err| CoreError::internal(format!("cannot serialize workflow steps: {err}")))?;

    conn.execute(
        "INSERT INTO checkpoint_workflow_runs (id, project_id, template_id, params_json, status, current_step, steps_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'awaiting_confirm', 0, ?5, ?6, ?6)",
        params![id, project_id, template_id, params_json, steps_json, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot create workflow run: {err}")))?;

    let run = load_run(conn, project_id, &id)?;
    Ok(json!({ "run": run }))
}

pub fn list(conn: &Connection, input: ListParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, template_id, params_json, status, current_step, steps_json, created_at, updated_at
             FROM checkpoint_workflow_runs WHERE project_id = ?1
             ORDER BY updated_at DESC, id DESC",
        )
        .map_err(|err| CoreError::storage(format!("cannot list workflow runs: {err}")))?;
    let runs: Vec<WorkflowRun> = stmt
        .query_map(params![project_id], row_to_run)
        .map_err(|err| CoreError::storage(format!("cannot query workflow runs: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot decode workflow run: {err}")))?;
    Ok(json!({ "runs": runs, "count": runs.len() }))
}

pub fn get(conn: &Connection, input: IdParams) -> Result<Value, CoreError> {
    let run = load_run(conn, input.project_id.trim(), input.id.trim())?;
    Ok(json!({ "run": run }))
}

pub fn update_checkpoint(conn: &Connection, input: CheckpointParams) -> Result<Value, CoreError> {
    let decision = input.decision.trim().to_ascii_lowercase();
    if !matches!(decision.as_str(), "confirm" | "revise" | "skip") {
        return Err(CoreError::invalid_params(
            "decision must be confirm, revise or skip",
        ));
    }
    let mut run = load_run(conn, input.project_id.trim(), input.id.trim())?;
    if run.status == "cancelled" {
        return Err(CoreError::invalid_params(
            "cannot update checkpoint on a cancelled workflow",
        ));
    }
    let idx = run
        .steps
        .iter()
        .position(|s| s.id == input.step_id.trim())
        .ok_or_else(|| CoreError::not_found("workflow step not found"))?;
    let now = now_iso();
    let note = input
        .note
        .unwrap_or_default()
        .trim()
        .chars()
        .take(1000)
        .collect::<String>();

    {
        let step = &mut run.steps[idx];
        if let Some(opt_id) = input
            .selected_option
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !step.options.is_empty() && !step.options.iter().any(|o| o.id == opt_id) {
                return Err(CoreError::invalid_params(format!(
                    "unknown option '{opt_id}' for step '{}'",
                    step.id
                )));
            }
            step.selected_option = Some(opt_id.to_string());
        }
        if let Some(prof) = input
            .profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            step.profile_id = Some(prof.to_string());
        }
        step.note = note.clone();
        step.updated_at = now.clone();
        match decision.as_str() {
            "confirm" => {
                step.status = "done".into();
                step.artifacts.push(StepArtifactVersion {
                    attempt: step.attempt,
                    at: now.clone(),
                    note,
                    summary: format!("步骤「{}」已确认完成。", step.title),
                    selected_option: step.selected_option.clone(),
                    profile_id: step.profile_id.clone(),
                });
            }
            "skip" => {
                step.status = "skipped".into();
            }
            _ => {
                step.status = "awaiting_confirm".into();
            }
        }
    }

    if decision == "confirm" || decision == "skip" {
        if let Some(next_idx) = run
            .steps
            .iter()
            .enumerate()
            .find(|(i, s)| *i > idx && s.status == "pending")
            .map(|(i, _)| i)
        {
            run.current_step = next_idx;
            run.steps[next_idx].status = "awaiting_confirm".into();
            run.steps[next_idx].updated_at = now.clone();
            run.status = "awaiting_confirm".into();
        } else if run
            .steps
            .iter()
            .all(|s| matches!(s.status.as_str(), "done" | "skipped"))
        {
            run.status = "done".into();
        } else {
            run.status = "awaiting_confirm".into();
        }
    } else {
        run.current_step = idx;
        run.status = "awaiting_confirm".into();
    }

    run.updated_at = now;
    persist_run(conn, &run)?;
    run.requirements = build_requirements(&run.steps);
    Ok(json!({ "run": run }))
}

pub fn rerun_step(conn: &Connection, input: StepParams) -> Result<Value, CoreError> {
    let mut run = load_run(conn, input.project_id.trim(), input.id.trim())?;
    if run.status == "cancelled" {
        return Err(CoreError::invalid_params(
            "cannot rerun step on a cancelled workflow",
        ));
    }
    let idx = run
        .steps
        .iter()
        .position(|s| s.id == input.step_id.trim())
        .ok_or_else(|| CoreError::not_found("workflow step not found"))?;
    let now = now_iso();
    {
        let step = &mut run.steps[idx];
        step.attempt += 1;
        step.status = "awaiting_confirm".into();
        if let Some(note) = input
            .note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            step.note = note.chars().take(1000).collect();
        }
        if let Some(prof) = input
            .profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            step.profile_id = Some(prof.to_string());
        }
        step.updated_at = now.clone();
    }
    run.current_step = idx;
    run.status = "awaiting_confirm".into();
    run.updated_at = now;
    persist_run(conn, &run)?;
    run.requirements = build_requirements(&run.steps);
    Ok(json!({ "run": run }))
}

pub fn cancel(conn: &Connection, input: IdParams) -> Result<Value, CoreError> {
    let mut run = load_run(conn, input.project_id.trim(), input.id.trim())?;
    let now = now_iso();
    for step in &mut run.steps {
        if matches!(
            step.status.as_str(),
            "pending" | "awaiting_confirm" | "running"
        ) {
            step.status = "cancelled".into();
            step.updated_at = now.clone();
        }
    }
    run.status = "cancelled".into();
    run.updated_at = now;
    persist_run(conn, &run)?;
    run.requirements = build_requirements(&run.steps);
    Ok(json!({ "run": run }))
}

pub fn step_artifact(conn: &Connection, input: StepParams) -> Result<Value, CoreError> {
    let run = load_run(conn, input.project_id.trim(), input.id.trim())?;
    let step = run
        .steps
        .into_iter()
        .find(|s| s.id == input.step_id.trim())
        .ok_or_else(|| CoreError::not_found("workflow step not found"))?;
    Ok(json!({
        "runId": run.id,
        "stepId": step.id,
        "title": step.title,
        "group": step.group,
        "attempt": step.attempt,
        "artifacts": step.artifacts,
    }))
}
