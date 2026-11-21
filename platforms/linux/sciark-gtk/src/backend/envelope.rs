//! JSON 信封：native core 契约 v1 的传输格式。
//!
//! 请求为 `{"id","method","params"}`，响应为 `{"id","ok","result"}` 或
//! `{"id","ok":false,"error":{"code","message"}}`。所有后端（样例 / 真实 core）
//! 都走同一条路径，因此 UI 只需要面对一种错误形状。

use serde::Deserialize;
use serde_json::{json, Value};

use super::CoreError;

/// 核心返回的错误对象。额外字段（例如 `storage_error` 的 `data`）通过
/// `flatten` 原样保留，界面才能显示数据目录并给出恢复操作。
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ApiError {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub message: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// 最小响应信封。`id` 允许是任意 JSON 标量，便于宽容地报出契约错误。
#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    id: Option<Value>,
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<ApiError>,
}

/// 构造请求文本。参数必须是 JSON 对象（契约要求）。
pub fn request(id: &str, method: &str, params: Value) -> String {
    json!({ "id": id, "method": method, "params": params }).to_string()
}

/// 构造成功响应文本（样例后端使用）。
pub fn response_ok(id: &str, result: Value) -> String {
    json!({ "id": id, "ok": true, "result": result }).to_string()
}

/// 构造错误响应文本（样例后端使用）。
pub fn response_error(id: &str, code: &str, message: &str) -> String {
    json!({
        "id": id,
        "ok": false,
        "error": { "code": code, "message": message }
    })
    .to_string()
}

/// 构造带 `data` 的错误响应（样例后端使用；例如 `engine_unavailable` 的 `data.reason`）。
pub fn response_error_with_data(id: &str, code: &str, message: &str, data: Value) -> String {
    json!({
        "id": id,
        "ok": false,
        "error": { "code": code, "message": message, "data": data }
    })
    .to_string()
}

/// 解析响应文本，校验 `id` 回显并解出 `result`。
pub fn parse_response(raw: &str, expected_id: &str) -> Result<Value, CoreError> {
    let envelope: Envelope = serde_json::from_str(raw)
        .map_err(|err| CoreError::Decode(format!("响应不是合法 JSON：{err}")))?;

    let id = match envelope.id {
        Some(Value::String(text)) => text,
        Some(other) => other.to_string(),
        None => return Err(CoreError::Decode("响应缺少 id 字段".into())),
    };
    if id != expected_id {
        return Err(CoreError::Transport(format!(
            "响应 id 不匹配：期望 {expected_id}，实际 {id}"
        )));
    }

    if envelope.ok {
        envelope
            .result
            .ok_or_else(|| CoreError::Decode("响应 ok=true 但缺少 result".into()))
    } else {
        let error = envelope.error.unwrap_or(ApiError {
            code: "unknown".into(),
            message: "核心返回了未说明的错误".into(),
            extra: serde_json::Map::new(),
        });
        Err(CoreError::Rejected {
            code: error.code,
            message: error.message,
            detail: Value::Object(error.extra),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_has_contract_shape() {
        let text = request("call-1", "projects.list", json!({}));
        let value: Value = serde_json::from_str(&text).expect("请求应是合法 JSON");
        assert_eq!(value["id"], "call-1");
        assert_eq!(value["method"], "projects.list");
        assert_eq!(value["params"], json!({}));
    }

    #[test]
    fn parses_success_and_echoes_result() {
        let raw = response_ok("call-2", json!({ "value": 7 }));
        let result = parse_response(&raw, "call-2").expect("应解析成功");
        assert_eq!(result["value"], 7);
    }

    #[test]
    fn rejects_mismatched_id() {
        let raw = response_ok("call-a", json!({}));
        let error = parse_response(&raw, "call-b").expect_err("id 不同应报错");
        assert!(matches!(error, CoreError::Transport(_)));
    }

    #[test]
    fn maps_api_error() {
        let raw = response_error("call-3", "not_found", "没有该课题");
        let error = parse_response(&raw, "call-3").expect_err("应返回错误");
        match error {
            CoreError::Rejected { code, message, .. } => {
                assert_eq!(code, "not_found");
                assert_eq!(message, "没有该课题");
            }
            other => panic!("错误类型不对：{other:?}"),
        }
    }

    #[test]
    fn rejects_missing_result_and_broken_json() {
        assert!(matches!(
            parse_response(r#"{"id":"x","ok":true}"#, "x"),
            Err(CoreError::Decode(_))
        ));
        assert!(matches!(
            parse_response("not json", "x"),
            Err(CoreError::Decode(_))
        ));
    }
}
