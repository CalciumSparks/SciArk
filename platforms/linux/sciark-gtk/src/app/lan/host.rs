//! 主机会话：配对 POST + 只读摘要 GET。
//!
//! 服务只监听局域网明文 HTTP，生命周期与进程一致；配对码只在本进程内存里
//! 保留到过期或兑换成功。配对密钥写入 `<dataDir>/lan/<grantId>.secret`（0600），
//! core 与 SQLite 都不接触它。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::json;
use soup::prelude::*;

use crate::app::AppState;
use crate::backend::{LanPeer, LanPeerAccount};
use crate::lan::{
    load_secret, normalize_invite_code, random_secret, save_secret, secret_bytes, verify_signature, Summary, SummaryCounts, SummaryDraft, SummaryProject, GRANT_HEADER, PAIR_PATH,
    SIGNATURE_HEADER, SUMMARY_PATH, TIMESTAMP_HEADER,
};

/// 主机会话里保留的邀请（仅本进程，core 只存哈希）。
#[derive(Debug, Clone)]
pub struct HostInvite {
    pub invite_id: String,
    pub code: String,
    pub expires_at: i64,
}

pub struct HostSession {
    pub port: Cell<u16>,
    pub invites: RefCell<Vec<HostInvite>>,
    pub device_id: String,
    pub device_name: String,
    pub state: Rc<AppState>,
    _server: soup::Server,
}

thread_local! {
    static HOST: RefCell<Option<Rc<HostSession>>> = const { RefCell::new(None) };
}

/// 已启动的主机会话；页面重建时复用同一个监听端口。
pub fn running() -> Option<Rc<HostSession>> {
    HOST.with(|slot| slot.borrow().clone())
}

/// 启动主机会话（幂等）。端口由系统分配，之后通过发现广播发出去。
pub fn start(state: Rc<AppState>, device_id: &str, device_name: &str) -> Result<Rc<HostSession>, String> {
    if let Some(session) = running() {
        return Ok(session);
    }
    if device_id.trim().is_empty() {
        return Err("设备身份尚未加载，无法启动主机会话".into());
    }

    let server = soup::Server::builder().build();
    let session = Rc::new(HostSession {
        port: Cell::new(0),
        invites: RefCell::new(Vec::new()),
        device_id: device_id.trim().to_string(),
        device_name: device_name.trim().to_string(),
        state: state.clone(),
        _server: server.clone(),
    });

    let weak_pair = Rc::downgrade(&session);
    server.add_handler(Some(PAIR_PATH), move |_server, msg, _path, _query| {
        if let Some(session) = weak_pair.upgrade() {
            handle_pair(&session, msg);
        }
    });
    let weak_summary = Rc::downgrade(&session);
    server.add_handler(Some(SUMMARY_PATH), move |_server, msg, _path, query| {
        if let Some(session) = weak_summary.upgrade() {
            handle_summary(&session, msg, &query);
        }
    });

    server
        .listen_all(0, soup::ServerListenOptions::empty())
        .map_err(|error| format!("主机会话监听失败：{error}"))?;
    let port = server
        .uris()
        .first()
        .map(|uri| uri.port())
        .filter(|port| *port > 0)
        .map(|port| port as u16)
        .ok_or_else(|| "主机会话未返回监听端口".to_string())?;
    session.port.set(port);
    HOST.with(|slot| *slot.borrow_mut() = Some(session.clone()));
    Ok(session)
}

fn handle_pair(session: &Rc<HostSession>, msg: &soup::ServerMessage) {
    if msg.method().as_deref() != Some("POST") {
        respond_error(msg, 405, "method_not_allowed", "配对只接受 POST");
        return;
    }
    let body = msg
        .request_body()
        .and_then(|body| body.flatten())
        .map(|bytes| bytes.as_ref().to_vec())
        .unwrap_or_default();
    let request: crate::lan::PairRequest = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(error) => {
            respond_error(msg, 400, "invalid_params", &format!("配对请求不是合法 JSON：{error}"));
            return;
        }
    };
    let code = normalize_invite_code(&request.code);
    let invite = {
        let mut invites = session.invites.borrow_mut();
        let now = crate::lan::unix_now();
        invites.retain(|invite| invite.expires_at > now);
        let index = invites
            .iter()
            .position(|invite| invite.code == code && invite.expires_at > now);
        index.map(|index| invites.remove(index))
    };
    let Some(invite) = invite else {
        respond_error(msg, 403, "invite_code", "邀请码无效或已过期");
        return;
    };

    let account = request
        .account
        .as_ref()
        .map(|account| LanPeerAccount {
            email: account.email.clone(),
            display_name: account.display_name.clone(),
        });
    let peer = LanPeer {
        device_id: request.device.device_id.clone(),
        name: request.device.name.clone(),
        account,
    };
    let result = match session
        .state
        .client
        .lan_redeem_invite(&invite.invite_id, &code, &peer)
    {
        Ok(result) => result,
        Err(error) => {
            respond_error(
                msg,
                400,
                error.code().unwrap_or("redeem_failed"),
                &error.user_message(),
            );
            return;
        }
    };
    let (secret_text, _) = match random_secret() {
        Ok(secret) => secret,
        Err(error) => {
            respond_error(msg, 500, "secret_storage", &error);
            return;
        }
    };
    if let Err(error) = save_secret(&session.state.data_dir, &result.grant.grant_id, &secret_text) {
        respond_error(msg, 500, "secret_storage", &error);
        return;
    }

    let response = json!({
        "grantId": result.grant.grant_id,
        "projectId": result.project_id,
        "projectTitle": result.project_title,
        "role": result.grant.role,
        "hostDevice": {
            "deviceId": session.device_id.clone(),
            "name": session.device_name.clone(),
        },
        "secret": secret_text,
    });
    respond_json(msg, 200, &response);
}

fn handle_summary(
    session: &Rc<HostSession>,
    msg: &soup::ServerMessage,
    query: &HashMap<&str, &str>,
) {
    if msg.method().as_deref() != Some("GET") {
        respond_error(msg, 405, "method_not_allowed", "摘要只接受 GET");
        return;
    }
    let headers = msg.request_headers();
    let grant_id = headers
        .as_ref()
        .and_then(|headers| headers.one(GRANT_HEADER))
        .map(|value| value.to_string())
        .unwrap_or_default();
    let timestamp = headers
        .as_ref()
        .and_then(|headers| headers.one(TIMESTAMP_HEADER))
        .and_then(|value| value.parse::<i64>().ok());
    let signature = headers
        .as_ref()
        .and_then(|headers| headers.one(SIGNATURE_HEADER))
        .map(|value| value.to_string())
        .unwrap_or_default();
    let project_id = query
        .get("projectId")
        .map(|value| (*value).to_string())
        .unwrap_or_default();
    if grant_id.is_empty() || project_id.is_empty() {
        respond_error(msg, 400, "invalid_params", "缺少 X-SciArk-Grant 或 projectId");
        return;
    }
    let Some(timestamp) = timestamp else {
        respond_error(msg, 400, "invalid_params", "缺少或非法的 X-SciArk-Timestamp");
        return;
    };
    if !crate::lan::timestamp_fresh(timestamp, crate::lan::unix_now()) {
        respond_error(msg, 401, "stale_timestamp", "签名时间戳超出 ±300 秒窗口");
        return;
    }
    let secret_text = match load_secret(&session.state.data_dir, &grant_id) {
        Ok(Some(secret)) => secret,
        Ok(None) => {
            respond_error(msg, 403, "unknown_grant", "没有这个授权的配对密钥");
            return;
        }
        Err(_) => {
            respond_error(msg, 403, "unknown_grant", "没有这个授权的配对密钥");
            return;
        }
    };
    let secret = secret_bytes(&secret_text);
    let target = request_target(msg);
    if !verify_signature(&secret, &grant_id, timestamp, "GET", &target, &signature) {
        respond_error(msg, 401, "bad_signature", "签名校验失败");
        return;
    }
    if !grant_active(&session.state, &project_id, &grant_id) {
        respond_error(msg, 403, "unknown_grant", "授权不存在、已撤销或不属于该课题");
        return;
    }
    let summary = build_summary(&session.state, &project_id);
    let body = json!({
        "project": summary.project,
        "counts": summary.counts,
        "recentDrafts": summary.recent_drafts,
    });
    respond_json(msg, 200, &body);
}

/// 签名原文里的 path 是实际请求目标（含查询串），与客户端发送的字符串逐字一致。
fn request_target(msg: &soup::ServerMessage) -> String {
    let Some(uri) = msg.uri() else {
        return SUMMARY_PATH.to_string();
    };
    let mut target = uri.path().to_string();
    if let Some(query) = uri.query() {
        if !query.is_empty() {
            target.push('?');
            target.push_str(&query);
        }
    }
    target
}

fn grant_active(state: &AppState, project_id: &str, grant_id: &str) -> bool {
    match state.client.lan_grants(Some(project_id)) {
        Ok(grants) => grants
            .iter()
            .any(|grant| grant.grant_id == grant_id && !grant.is_revoked()),
        Err(_) => false,
    }
}

/// 只读摘要：课题标题、四类计数、最近 5 份草稿。
fn build_summary(state: &AppState, project_id: &str) -> Summary {
    let (title, updated_at) = {
        let projects = state.projects.borrow();
        projects
            .iter()
            .find(|project| project.id == project_id)
            .map(|project| (project.title.clone(), project.updated_at.clone()))
            .unwrap_or_else(|| (project_id.to_string(), String::new()))
    };

    let (papers, recent_drafts, annotation_count) = match state.client.list_papers(project_id, 200, 0) {
        Ok(list) => {
            let mut annotations = 0u64;
            for paper in list.papers.iter().take(50) {
                if let Ok(found) = state.client.paper_annotations(project_id, &paper.id) {
                    annotations += found.len() as u64;
                }
            }
            let mut drafts = state
                .client
                .list_drafts(project_id)
                .map(|list| list.drafts)
                .unwrap_or_default();
            drafts.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
            let recent: Vec<SummaryDraft> = drafts
                .iter()
                .take(5)
                .map(|draft| SummaryDraft {
                    title: draft.title.clone(),
                    updated_at: draft.updated_at.clone(),
                })
                .collect();
            (list.total, recent, annotations)
        }
        Err(_) => (0, Vec::new(), 0),
    };
    let drafts = state.client.list_drafts(project_id).map(|list| list.drafts.len()).unwrap_or(0);
    let jobs = state
        .client
        .jobs_list(project_id, Some(200))
        .map(|jobs| jobs.len())
        .unwrap_or(0);
    Summary {
        project: SummaryProject { id: project_id.to_string(), title, updated_at },
        counts: SummaryCounts {
            papers,
            drafts: drafts as u64,
            annotations: annotation_count,
            jobs: jobs as u64,
        },
        recent_drafts,
    }
}

/// 页面收到摘要响应后渲染出的文本行。
pub fn summary_document(summary: &Summary) -> String {
    format!(
        "{}\n论文 {} · 草稿 {} · 批注 {} · 任务 {}\n最近草稿：\n{}",
        summary.project.title,
        summary.counts.papers,
        summary.counts.drafts,
        summary.counts.annotations,
        summary.counts.jobs,
        summary
            .recent_drafts
            .iter()
            .map(|draft| format!("· {}", draft.title))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

fn respond_json(msg: &soup::ServerMessage, status: u32, value: &serde_json::Value) {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    msg.set_status(status, None);
    msg.set_response(
        Some("application/json"),
        soup::MemoryUse::Copy,
        &body,
    );
}

fn respond_error(msg: &soup::ServerMessage, status: u32, code: &str, message: &str) {
    respond_json(msg, status, &json!({ "error": { "code": code, "message": message } }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_document_lists_counts_and_drafts() {
        let summary = Summary {
            project: SummaryProject {
                id: "p-1".into(),
                title: "示例课题".into(),
                updated_at: String::new(),
            },
            counts: SummaryCounts { papers: 2, drafts: 1, annotations: 3, jobs: 4 },
            recent_drafts: vec![SummaryDraft {
                title: "引言".into(),
                updated_at: String::new(),
            }],
        };
        let text = summary_document(&summary);
        assert!(text.contains("论文 2"));
        assert!(text.contains("· 引言"));
    }
}
