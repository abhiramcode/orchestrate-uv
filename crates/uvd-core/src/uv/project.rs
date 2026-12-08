//! Project commands (`uv sync`, `uv lock`, `uv add`, `uv remove`, `uv pip list`) and their output formats
//! (docs/UV_INTEGRATION.md → Command map). All run with the project folder as working directory.
//!
//! Status comes from **one** `uv sync --dry-run --output-format json` call: its `lock.action` says whether
//! `uv.lock` is up to date (`check`), stale (`update`) or missing (`create`), and `sync.action` / `sync.changes`
//! say whether `.venv` matches. The JSON is `schema.version = "preview"`, so parsing is tolerant: unknown
//! values map to "unknown" instead of errors. Verified on 0.13.13 (tests/fixtures/0.13.13/project/).

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::projects::manifest::DepKind;

/// `--no-python-downloads`: a status check must never download an interpreter.
pub const STATUS_ARGS: [&str; 6] = [
    "sync",
    "--dry-run",
    "--output-format",
    "json",
    "--no-python-downloads",
    "--quiet",
];
pub const SYNC_ARGS: [&str; 1] = ["sync"];
pub const LOCK_ARGS: [&str; 1] = ["lock"];

/// Where `uv add` / `uv remove` put the dependency.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DepTarget {
    pub kind: DepKind,
    /// Group or extra name (ignored for `main`).
    pub name: String,
}

fn target_args(target: Option<&DepTarget>) -> AppResult<Vec<String>> {
    let Some(t) = target else {
        return Ok(Vec::new());
    };
    let flag = match t.kind {
        DepKind::Main => return Ok(Vec::new()),
        DepKind::Group => "--group",
        DepKind::Optional => "--optional",
    };
    Ok(vec![flag.to_string(), validate_group(&t.name)?])
}

/// `uv add <requirement> [--group G | --optional E]`.
pub fn add_args(requirement: &str, target: Option<&DepTarget>) -> AppResult<Vec<String>> {
    let mut args = vec!["add".to_string(), requirement.to_string()];
    args.extend(target_args(target)?);
    Ok(args)
}

/// `uv remove <name> [--group G | --optional E]`.
pub fn remove_args(name: &str, target: Option<&DepTarget>) -> AppResult<Vec<String>> {
    let mut args = vec!["remove".to_string(), name.to_string()];
    args.extend(target_args(target)?);
    Ok(args)
}

/// `uv pip list --format json --python <venv>`.
pub fn pip_list_args(venv: &str) -> Vec<String> {
    ["pip", "list", "--format", "json", "--python", venv]
        .map(String::from)
        .to_vec()
}

/// Group / extra names (PEP 735 / PEP 685 style).
pub fn validate_group(input: &str) -> AppResult<String> {
    let v = input.trim();
    let ok = !v.is_empty()
        && v.len() <= 100
        && !v.starts_with('-')
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if ok {
        Ok(v.to_string())
    } else {
        Err(AppError::InvalidInput {
            field: "group".into(),
            reason: format!("'{v}' isn't a valid group name"),
        })
    }
}

// ------------------------------------------------------------------ status

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum LockStatus {
    UpToDate,
    Outdated,
    Missing,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum EnvStatus {
    InSync,
    OutOfSync,
    Missing,
    Unknown,
}

/// A package `uv sync` would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PendingChange {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    /// `installed`, `removed`, `reinstalled`, … as uv reports it.
    #[serde(default)]
    pub action: String,
}

/// `get_project_status` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectStatus {
    pub lock: LockStatus,
    pub env: EnvStatus,
    /// What `uv sync` would change in `.venv`.
    pub changes: Vec<PendingChange>,
    /// The environment's Python, as uv reports it.
    pub env_python: Option<String>,
    /// Why the status is unknown (uv's error), if it is.
    pub error: Option<String>,
}

impl ProjectStatus {
    pub fn unknown(error: String) -> Self {
        Self {
            lock: LockStatus::Unknown,
            env: EnvStatus::Unknown,
            changes: Vec::new(),
            env_python: None,
            error: Some(error),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawReport {
    sync: Option<RawSync>,
    lock: Option<RawAction>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawSync {
    action: String,
    changes: Vec<PendingChange>,
    environment: Option<RawEnv>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawEnv {
    python: Option<RawPython>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPython {
    version: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawAction {
    action: String,
}

/// Parse `uv sync --dry-run --output-format json`.
pub fn parse_status(stdout: &str) -> AppResult<ProjectStatus> {
    let raw: RawReport = serde_json::from_str(stdout).map_err(|e| AppError::ParseFailed {
        what: "uv sync --dry-run".into(),
        detail: e.to_string(),
    })?;
    let lock = match raw.lock.as_ref().map(|l| l.action.as_str()) {
        Some("check" | "use") => LockStatus::UpToDate,
        Some("update") => LockStatus::Outdated,
        Some("create") => LockStatus::Missing,
        _ => LockStatus::Unknown,
    };
    let sync = raw.sync.unwrap_or_default();
    let env = match sync.action.as_str() {
        "create" => EnvStatus::Missing,
        "check" | "update" | "replace" if sync.changes.is_empty() && sync.action == "check" => {
            EnvStatus::InSync
        }
        "check" | "update" | "replace" => EnvStatus::OutOfSync,
        _ => EnvStatus::Unknown,
    };
    Ok(ProjectStatus {
        lock,
        env,
        env_python: sync
            .environment
            .and_then(|e| e.python)
            .and_then(|p| p.version),
        changes: sync.changes,
        error: None,
    })
}

/// One installed package (`uv pip list --format json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EnvPackage {
    pub name: String,
    pub version: String,
}

pub fn parse_pip_list(stdout: &str) -> AppResult<Vec<EnvPackage>> {
    serde_json::from_str(stdout.trim()).map_err(|e| AppError::ParseFailed {
        what: "uv pip list".into(),
        detail: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../../tests/fixtures/0.13.13/project/", $name))
        };
    }

    #[test]
    fn status_from_sync_dry_run() {
        let s = parse_status(fixture!("sync_dry_run_in_sync.json")).unwrap();
        assert_eq!((s.lock, s.env), (LockStatus::UpToDate, EnvStatus::InSync));
        assert_eq!(s.env_python.as_deref(), Some("3.14.6"));

        let s = parse_status(fixture!("sync_dry_run_no_venv.json")).unwrap();
        assert_eq!((s.lock, s.env), (LockStatus::UpToDate, EnvStatus::Missing));
        assert_eq!(s.changes.len(), 2);

        // No uv.lock yet (as printed by 0.13.13 before the first `uv lock`).
        let s = parse_status(
            r#"{"schema":{"version":"preview"},"target":"project","sync":{"action":"create","changes":[]},
                "lock":{"path":"x/uv.lock","action":"create"},"dry_run":true}"#,
        )
        .unwrap();
        assert_eq!(s.lock, LockStatus::Missing);

        let s = parse_status(fixture!("sync_dry_run_env_outdated.json")).unwrap();
        assert_eq!(
            (s.lock, s.env),
            (LockStatus::UpToDate, EnvStatus::OutOfSync)
        );
        assert_eq!(s.changes[0].name, "six");
        assert_eq!(s.changes[0].action, "installed");

        let s = parse_status(fixture!("sync_dry_run_lock_outdated.json")).unwrap();
        assert_eq!(s.lock, LockStatus::Outdated);

        let s = parse_status(fixture!("sync_dry_run_workspace.json")).unwrap();
        assert_ne!(s.lock, LockStatus::Unknown);
    }

    #[test]
    fn tolerates_unknown_values() {
        let s = parse_status(r#"{"schema":{"version":"preview"},"sync":{"action":"teleport"},"lock":{"action":"x"}}"#)
            .unwrap();
        assert_eq!((s.lock, s.env), (LockStatus::Unknown, EnvStatus::Unknown));
        assert!(parse_status("not json").is_err());
    }

    #[test]
    fn builds_add_and_remove_args() {
        let group = DepTarget {
            kind: DepKind::Group,
            name: "dev".into(),
        };
        assert_eq!(
            add_args("pytest>=8", Some(&group)).unwrap(),
            ["add", "pytest>=8", "--group", "dev"]
        );
        let extra = DepTarget {
            kind: DepKind::Optional,
            name: "cli".into(),
        };
        assert_eq!(
            remove_args("click", Some(&extra)).unwrap(),
            ["remove", "click", "--optional", "cli"]
        );
        assert_eq!(add_args("six", None).unwrap(), ["add", "six"]);
        let bad = DepTarget {
            kind: DepKind::Group,
            name: "--all".into(),
        };
        assert!(add_args("six", Some(&bad)).is_err());
    }

    #[test]
    fn parses_pip_list() {
        let pkgs = parse_pip_list(fixture!("pip_list.json")).unwrap();
        assert_eq!(
            pkgs[1],
            EnvPackage {
                name: "six".into(),
                version: "1.17.0".into()
            }
        );
    }
}
