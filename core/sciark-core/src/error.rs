//! Stable contract error codes and the internal error type.
//!
//! The codes in [`ErrorCode`] are part of `protocol/native-core-v1.md`; native clients
//! branch on them, so they must not be renamed or reused for a different meaning.

use std::fmt;

/// Stable contract error codes. See `protocol/native-core-v1.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// The request envelope is not valid JSON, not an object, or has no string `method`.
    InvalidRequest,
    /// The method parameters are missing or do not match the method schema.
    InvalidParams,
    /// `method` is not part of contract v1.
    UnknownMethod,
    /// The requested project/row does not exist.
    NotFound,
    /// The local SQLite store could not be opened, migrated, or queried.
    StorageError,
    /// The core panicked or hit an unexpected internal failure.
    InternalError,
    /// M3.1: Tectonic is absent, not executable, or cannot be started.
    EngineUnavailable,
    /// M3.1: a Tectonic compilation exceeded the 75 second contract limit.
    CompileTimeout,
    /// M5.1: an update manifest request failed (transport error or non-2xx status).
    NetworkError,
    /// Document/vector optimistic concurrency precondition failed (0.22+).
    Conflict,
}

impl ErrorCode {
    /// Wire value used in `error.code`. Stable for contract v1.
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorCode::InvalidRequest => "invalid_request",
            ErrorCode::InvalidParams => "invalid_params",
            ErrorCode::UnknownMethod => "unknown_method",
            ErrorCode::NotFound => "not_found",
            ErrorCode::StorageError => "storage_error",
            ErrorCode::InternalError => "internal_error",
            ErrorCode::EngineUnavailable => "engine_unavailable",
            ErrorCode::CompileTimeout => "compile_timeout",
            ErrorCode::NetworkError => "network_error",
            ErrorCode::Conflict => "conflict",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A contract-level error: a stable code plus a human readable message.
///
/// Messages are English, intended for logs/telemetry, and never contain API keys,
/// cookies, tokens, or other credentials. SQLite messages may include file paths.
///
/// Optional structured `data` is part of the transport for errors that clients can act
/// on (`storage_error` and `engine_unavailable`); see `protocol/native-core-v1.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreError {
    code: ErrorCode,
    message: String,
    data: Option<serde_json::Value>,
}

impl CoreError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidRequest, message)
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidParams, message)
    }

    pub fn unknown_method(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UnknownMethod, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::StorageError, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InternalError, message)
    }

    pub fn engine_unavailable(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::EngineUnavailable, message)
    }

    pub fn compile_timeout(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::CompileTimeout, message)
    }

    pub fn network(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NetworkError, message)
    }

    /// Attach structured transport data (`storage_error`, `engine_unavailable`).
    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = Some(data);
        self
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// Structured transport data, if any (serialized next to `error.message`).
    pub fn data(&self) -> Option<&serde_json::Value> {
        self.data.as_ref()
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for CoreError {}

impl From<rusqlite::Error> for CoreError {
    fn from(value: rusqlite::Error) -> Self {
        CoreError::storage(format!("sqlite error: {value}"))
    }
}
