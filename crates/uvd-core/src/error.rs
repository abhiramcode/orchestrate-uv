//! The single error type that crosses the IPC boundary (docs/IPC_CONTRACTS.md → Errors).

use serde::Serialize;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum AppError {
    #[error("uv was not found")]
    UvNotFound,

    #[error("uv {found} is older than the minimum supported version {minimum}")]
    UvTooOld { found: String, minimum: String },

    #[error("`{command}` failed with exit code {exit_code:?}")]
    UvFailed {
        exit_code: Option<i32>,
        stderr_tail: String,
        command: String,
    },

    #[error("could not understand uv output for {what}: {detail}")]
    ParseFailed { what: String, detail: String },

    #[error("invalid {field}: {reason}")]
    InvalidInput { field: String, reason: String },

    #[error("not found: {path}")]
    NotFound { path: String },

    #[error("I/O error: {message}")]
    Io {
        path: Option<String>,
        message: String,
    },

    #[error("{resource} is busy")]
    Busy { resource: String },

    #[error("`{command}` timed out after {seconds}s")]
    Timeout { command: String, seconds: u32 },

    #[error("cancelled")]
    Cancelled,
}

impl AppError {
    pub fn io(path: Option<&std::path::Path>, err: &std::io::Error) -> Self {
        AppError::Io {
            path: path.map(|p| p.display().to_string()),
            message: err.to_string(),
        }
    }

    pub fn parse(what: impl Into<String>, detail: impl std::fmt::Display) -> Self {
        AppError::ParseFailed {
            what: what.into(),
            detail: detail.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_code_tag_and_camel_case_fields() {
        let err = AppError::UvFailed {
            exit_code: Some(2),
            stderr_tail: "boom".into(),
            command: "uv sync".into(),
        };
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "code": "uvFailed", "exitCode": 2, "stderrTail": "boom", "command": "uv sync" })
        );
        assert_eq!(
            serde_json::to_value(AppError::UvNotFound).unwrap(),
            serde_json::json!({ "code": "uvNotFound" })
        );
    }
}
