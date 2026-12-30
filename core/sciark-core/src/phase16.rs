//! Phase 16 (0.40.0): offline interactive sandbox demo project generator (`sandbox.seedDemo`).
//!
//! Creates a self-contained project clearly labeled as synthetic demo data so new users can
//! explore the full 6-station Meridian workflow without connecting any model or campus network.

use crate::error::CoreError;
use chrono::{Duration, Utc};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeedDemoParams {
    #[serde(default)]
    pub title: Option<String>,
}

pub fn seed_demo(conn: &Connection, input: SeedDemoParams) -> Result<Value, CoreError> {
    crate::papers::ensure_papers_schema(conn)?;
    crate::drafts::ensure_drafts_schema(conn)?;
    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let project_id = Uuid::new_v4().to_string();
    let title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("【示例数据】城市微塑料沉降与降雨关系示范课题");

    conn.execute(
        "INSERT INTO projects (id, title, field, question, summary, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![
            project_id,
            title,
            "环境科学（示例）",
            "降雨强度如何影响城市大气微塑料的湿沉降通量？",
            "离线合成示范课题：所有文献、证据、文稿与计划条目均为示例数据，仅用于体验 SciArk 六站闭环，请勿用于正式投稿。",
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("seed demo project: {err}")))?;

    let demo_papers = [
        (
            "示例文献 1：强降雨事件下的城市微塑料湿沉降特征",
            vec!["Lin Demo"],
            2024,
            "Urban Env J (Demo)",
            "10.0000/sciark-demo-1",
        ),
        (
            "示例文献 2：长三角城市群微塑料沉降通量季节变化",
            vec!["Chen Demo", "Wu Demo"],
            2023,
            "SciArk Demo Letters",
            "10.0000/sciark-demo-2",
        ),
        (
            "示例文献 3：干沉降与湿沉降对总通量的贡献比较",
            vec!["Zhang Demo"],
            2022,
            "Atmos Demo",
            "10.0000/sciark-demo-3",
        ),
        (
            "示例文献 4：不同采样高度对微塑料计数的影响",
            vec!["Li Demo"],
            2021,
            "Method Demo",
            "10.0000/sciark-demo-4",
        ),
        (
            "示例文献 5：微塑料拉曼光谱识别误差来源综述",
            vec!["Zhao Demo"],
            2024,
            "Anal Demo Rev",
            "10.0000/sciark-demo-5",
        ),
        (
            "示例文献 6：交通干道邻近区纤维类微塑料富集规律",
            vec!["Wang Demo"],
            2023,
            "City Sci Demo",
            "10.0000/sciark-demo-6",
        ),
    ];

    let mut first_paper_id = String::new();
    let mut second_paper_id = String::new();
    for (idx, (p_title, authors, year, venue, doi)) in demo_papers.iter().enumerate() {
        let pid = Uuid::new_v4().to_string();
        if idx == 0 {
            first_paper_id = pid.clone();
        } else if idx == 1 {
            second_paper_id = pid.clone();
        }
        let abs = if idx == 1 {
            format!("【示例摘要】第 {} 篇虚构城市大气微塑料湿沉降示例文献，用于展示检索、筛选、冲突核验与证据卡摘录流程。强降雨持续期不同站点沉降通量出现 15% vs 32% 分歧。", idx + 1)
        } else {
            format!("【示例摘要】第 {} 篇虚构城市大气微塑料湿沉降示例文献，用于展示检索、筛选与证据卡摘录流程。观测样本显示降雨初期通量上升。", idx + 1)
        };
        let authors_json = serde_json::to_string(authors).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO papers (id, project_id, title, authors_json, year, venue, doi, abstract, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'demo', ?9)",
            params![pid, project_id, p_title, authors_json, year, venue, doi, abs, now],
        )
        .map_err(|err| CoreError::storage(format!("seed demo paper: {err}")))?;
    }

    // Sync real passages from the seeded abstracts so evidence cards validate cleanly on revalidateAll.
    crate::evidence::sync_passages(conn, &project_id)?;
    let passage_for = |paper_id: &str| -> String {
        conn.query_row(
            "SELECT id FROM passages WHERE project_id=?1 AND paper_id=?2 ORDER BY ordinal ASC LIMIT 1",
            params![project_id, paper_id],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_else(|_| format!("demo-passage-{}", Uuid::new_v4().simple()))
    };

    let quote_1 = "观测样本显示降雨初期通量上升。";
    let ev_id_1 = Uuid::new_v4().to_string();
    let passage_id_1 = passage_for(&first_paper_id);
    conn.execute(
        "INSERT INTO evidence_cards (id, project_id, paper_id, passage_id, quote, quote_hash, note, tags_json, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '[\"示例数据\"]', 'active', ?8, ?8)",
        params![
            ev_id_1,
            project_id,
            first_paper_id,
            passage_id_1,
            quote_1,
            sha256_hex(quote_1),
            "示范证据卡（示例数据·支持）",
            now
        ],
    )
    .ok();

    let quote_2 = "强降雨持续期不同站点沉降通量出现 15% vs 32% 分歧。";
    let ev_id_2 = Uuid::new_v4().to_string();
    let passage_id_2 = passage_for(&second_paper_id);
    conn.execute(
        "INSERT INTO evidence_cards (id, project_id, paper_id, passage_id, quote, quote_hash, note, tags_json, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '[\"示例数据\"]', 'active', ?8, ?8)",
        params![
            ev_id_2,
            project_id,
            second_paper_id,
            passage_id_2,
            quote_2,
            sha256_hex(quote_2),
            "示范证据卡（示例数据·分歧）",
            now
        ],
    )
    .ok();

    let draft_id = Uuid::new_v4().to_string();
    let sections = json!([
        {
            "key": "intro",
            "title": "引言（示例）",
            "content": "随着社会的发展，城市微塑料问题具有重要意义。已有示例研究表明，降雨初期沉降通量明显上升 [P1]。\n\n然而不同站点在强降雨持续期的结论存在分歧（例如 15% vs 32%），需要进一步核验样本量与采样口径。"
        },
        {
            "key": "results",
            "title": "初步观察（示例）",
            "content": "【示例数据】本示范稿故意保留模板化表达与待核对数值，方便在「05 成稿」和「06 复核」中体验诊断、差异守卫与统计一致性提示。"
        }
    ]);
    let sections_str = serde_json::to_string(&sections).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT INTO drafts (id, project_id, title, sections, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![
            draft_id,
            project_id,
            "【示例数据】城市微塑料沉降初稿",
            sections_str,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("seed demo draft: {err}")))?;

    // Seed two opposing claim links anchored verbatim to block 1 of `intro` so the Synthesis
    // station (Matrix, Conflicts, Consensus Meter) is immediately populated and accepting works.
    let claim_text = "不同站点在强降雨持续期的结论存在分歧";
    let claim_hash = sha256_hex(claim_text);
    for (passage_id, ev_id, relation, score) in [
        (&passage_id_1, &ev_id_1, "support", 0.86_f64),
        (&passage_id_2, &ev_id_2, "contradict", 0.72_f64),
    ] {
        let claim_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO claim_links (id, project_id, draft_id, section_key, block_index, claim_text, claim_hash, passage_id, evidence_card_id, relation, score, model_id, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'intro', 1, ?4, ?5, ?6, ?7, ?8, ?9, 'demo', 'proposed', ?10, ?10)",
            params![
                claim_id,
                project_id,
                draft_id,
                claim_text,
                claim_hash,
                passage_id,
                ev_id,
                relation,
                score,
                now
            ],
        )
        .ok();
    }

    // Two sample SRS practice cards.
    for (i, (front, back)) in [
        (
            "湿沉降通量（示例术语）",
            "单位时间内随降雨等湿沉降过程落到地表的微塑料颗粒数量或质量。",
        ),
        (
            "证据过期检测（示例概念）",
            "当原文段落哈希变化时，依赖该段落的证据卡会自动标记为 stale，等待人工重验。",
        ),
    ]
    .iter()
    .enumerate()
    {
        let card_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO practice_cards (id, project_id, source_type, source_id, front, back, due_at, interval_days, ease, lapses, created_at, updated_at)
             VALUES (?1, ?2, 'term', ?3, ?4, ?5, ?6, 1, 2.5, 0, ?6, ?6)",
            params![card_id, project_id, format!("demo-term-{i}"), front, back, now],
        )
        .ok();
    }

    // Two sample plan items.
    for (kind, p_title, days) in [
        ("milestone", "完成示例文献两轮筛选（PRISMA）", 3i64),
        ("review_due", "运行提交前复核与 AI 合规声明检查", 7i64),
    ] {
        let id = Uuid::new_v4().to_string();
        let due = (now_dt + Duration::days(days)).to_rfc3339();
        conn.execute(
            "INSERT INTO plan_items (id, project_id, kind, title, due_at, status, linked_target, notes, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'open', '', '示例计划条目', ?6, ?6)",
            params![id, project_id, kind, p_title, due, now_iso()],
        )
        .ok();
    }

    Ok(json!({
        "schema": "sciark-sandbox-demo@1",
        "projectId": project_id,
        "title": title,
        "isDemo": true,
        "counts": {
            "papers": demo_papers.len(),
            "evidenceCards": 2,
            "claims": 2,
            "drafts": 1,
            "practiceCards": 2,
            "planItems": 2
        }
    }))
}
