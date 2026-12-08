//! `uv tool …`: argument builders and parsers (docs/UV_INTEGRATION.md → Command map, Tools).
//!
//! `uv tool list` has **no JSON output**, so tools are assembled from three read-only sources:
//! - `<tool dir>/<name>/uv-receipt.toml`: what the user asked for (requirement, extras, `--with`,
//!   Python request, executables). Primary source.
//! - `uv tool list` (plain text, stable across versions): the installed version.
//! - `<tool dir>/<name>/pyvenv.cfg`: the Python version the tool actually runs on.
//!
//! Text formats verified on uv 0.13.13 (tests/fixtures/0.13.13/tool_list*.txt):
//! ```text
//! black v25.12.0                       ← header: `<name> v<version>` (+ optional `[...]` / `(...)` parts)
//! - black                              ← one line per executable
//! black v25.12.0 [latest: 26.12.0]     ← `--outdated`
//! ```
//! Note: `--outdated` ignores the tool's version constraint, while `upgrade` respects it.

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::uv::user_command;

pub const LIST_ARGS: [&str; 2] = ["tool", "list"];
pub const OUTDATED_ARGS: [&str; 3] = ["tool", "list", "--outdated"];
pub const UPDATE_SHELL_ARGS: [&str; 2] = ["tool", "update-shell"];

pub fn install_args(spec: &str, python: Option<&str>) -> Vec<String> {
    let mut args = vec!["tool".to_string(), "install".to_string(), spec.to_string()];
    if let Some(py) = python {
        args.push("--python".into());
        args.push(py.into());
    }
    args
}

/// `None` = upgrade every tool (`--all`).
pub fn upgrade_args(name: Option<&str>) -> Vec<String> {
    let mut args = vec!["tool".to_string(), "upgrade".to_string()];
    match name {
        Some(n) => args.push(n.into()),
        None => args.push("--all".into()),
    }
    args
}

pub fn uninstall_args(name: &str) -> Vec<String> {
    vec!["tool".into(), "uninstall".into(), name.into()]
}

/// A package spec typed by the user: `ruff`, `black[colorama]>=24`, `ruff@latest`,
/// `git+https://github.com/org/repo`. Passed as one argv entry (never a shell); validated so it
/// can't be read as a flag and contains no whitespace or shell metacharacters.
pub fn validate_spec(input: &str) -> AppResult<String> {
    let value = input.trim();
    let invalid = |reason: &str| AppError::InvalidInput {
        field: "spec".into(),
        reason: reason.into(),
    };
    if value.is_empty() {
        return Err(invalid("enter a package name, e.g. ruff"));
    }
    if value.len() > 300 {
        return Err(invalid("too long"));
    }
    if value.starts_with('-') {
        return Err(invalid("can't start with '-'"));
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._+-@<>=!~,*[]:/#%".contains(c);
    if let Some(bad) = value.chars().find(|c| !allowed(*c)) {
        return Err(invalid(&format!("'{bad}' isn't allowed in a package spec")));
    }
    Ok(value.to_string())
}

/// Tool names come from the list, but are still checked before reaching argv.
pub fn validate_name(input: &str) -> AppResult<String> {
    let value = input.trim();
    let ok = !value.is_empty()
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if ok {
        Ok(value.to_string())
    } else {
        Err(AppError::InvalidInput {
            field: "name".into(),
            reason: format!("'{value}' isn't a valid tool name"),
        })
    }
}

// ------------------------------------------------------------------ list / outdated

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTool {
    pub name: String,
    pub version: Option<String>,
    /// From `[latest: x]` (only in `--outdated` output).
    pub latest: Option<String>,
    pub executables: Vec<String>,
}

/// Parse `uv tool list` or `uv tool list --outdated` (plain text).
pub fn parse_list(stdout: &str) -> Vec<ListedTool> {
    let mut out: Vec<ListedTool> = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() || trimmed.starts_with("No tools installed") {
            continue;
        }
        if let Some(exe) = trimmed.strip_prefix("- ") {
            if let Some(tool) = out.last_mut() {
                // Executables may carry a path suffix with `--show-paths`: `- black (C:\…\black.exe)`.
                let name = exe.split(" (").next().unwrap_or(exe).trim();
                tool.executables.push(name.to_string());
            }
            continue;
        }
        if trimmed.starts_with(char::is_whitespace) {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let version = parts
            .next()
            .and_then(|v| v.strip_prefix('v'))
            .map(str::to_string);
        out.push(ListedTool {
            name: name.to_string(),
            version,
            latest: bracket_value(trimmed, "latest:"),
            executables: Vec::new(),
        });
    }
    out
}

/// `[latest: 1.2.3]` → `1.2.3`.
fn bracket_value(line: &str, label: &str) -> Option<String> {
    let start = line.find(&format!("[{label}"))? + label.len() + 1;
    let end = line[start..].find(']')? + start;
    Some(line[start..end].trim().to_string())
}

// ------------------------------------------------------------------ receipt / pyvenv.cfg

#[derive(Debug, Deserialize)]
struct RawReceipt {
    tool: RawTool,
}

#[derive(Debug, Deserialize)]
struct RawTool {
    #[serde(default)]
    requirements: Vec<RawRequirement>,
    #[serde(default)]
    python: Option<String>,
    #[serde(default)]
    entrypoints: Vec<RawEntrypoint>,
}

#[derive(Debug, Deserialize)]
struct RawRequirement {
    name: String,
    #[serde(default)]
    extras: Vec<String>,
    #[serde(default)]
    specifier: Option<String>,
    // Direct sources (`uv tool install git+…` / a URL / a path).
    #[serde(default)]
    git: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    directory: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawEntrypoint {
    name: String,
    #[serde(rename = "install-path", default)]
    install_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// The tool's own requirement, as it would be typed: `black[colorama]>=24,<26`.
    pub requirement: String,
    pub specifier: Option<String>,
    pub extras: Vec<String>,
    /// Extra packages installed with `--with`.
    pub with: Vec<String>,
    /// The `--python` request, if one was given.
    pub python: Option<String>,
    /// (name, install path)
    pub entrypoints: Vec<(String, Option<String>)>,
}

pub fn parse_receipt(text: &str) -> AppResult<Receipt> {
    let raw: RawReceipt = toml::from_str(text).map_err(|e| AppError::parse("tool receipt", e))?;
    let mut reqs = raw.tool.requirements.into_iter();
    let main = reqs.next().ok_or_else(|| AppError::ParseFailed {
        what: "tool receipt".into(),
        detail: "no requirements".into(),
    })?;
    Ok(Receipt {
        requirement: display_requirement(&main),
        specifier: main.specifier.clone(),
        extras: main.extras.clone(),
        with: reqs.map(|r| display_requirement(&r)).collect(),
        python: raw.tool.python,
        entrypoints: raw
            .tool
            .entrypoints
            .into_iter()
            .map(|e| (e.name, e.install_path))
            .collect(),
    })
}

fn display_requirement(r: &RawRequirement) -> String {
    let mut s = r.name.clone();
    if !r.extras.is_empty() {
        s.push('[');
        s.push_str(&r.extras.join(","));
        s.push(']');
    }
    if let Some(spec) = &r.specifier {
        s.push_str(spec);
    }
    if let Some(src) = r
        .git
        .as_deref()
        .map(|g| format!("git+{g}"))
        .or_else(|| r.url.clone())
        .or_else(|| r.directory.clone())
        .or_else(|| r.path.clone())
    {
        s.push_str(" @ ");
        s.push_str(&src);
    }
    s
}

/// `version_info = 3.12.13` from a venv's `pyvenv.cfg`.
pub fn parse_pyvenv_version(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "version_info").then(|| value.trim().to_string())
    })
}

// ------------------------------------------------------------------ assembled model

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ToolExecutable {
    pub name: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Tool {
    pub name: String,
    /// Installed version (from `uv tool list`).
    pub version: Option<String>,
    /// What was asked for, e.g. `black[colorama]>=24,<26`.
    pub requirement: Option<String>,
    /// The version constraint, if any (`>=24,<26`, `==0.8.0`).
    pub specifier: Option<String>,
    /// `==x`: `uv tool upgrade` will never move it.
    pub pinned: bool,
    pub extras: Vec<String>,
    /// Extra packages installed with `--with`.
    pub with: Vec<String>,
    /// The `--python` request used at install time.
    pub python_request: Option<String>,
    /// The Python version the tool's environment runs on.
    pub python_version: Option<String>,
    /// The tool's environment directory.
    pub env_path: Option<String>,
    pub executables: Vec<ToolExecutable>,
    /// Something is off (no receipt, or uv doesn't list it); shown as a warning.
    pub problem: Option<String>,
    pub upgrade_command: String,
    pub uninstall_command: String,
}

/// `list_tools` result: the tools plus whether their executables are reachable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ToolsOverview {
    pub tools: Vec<Tool>,
    /// `uv tool dir --bin`.
    pub bin_dir: Option<String>,
    /// Whether `bin_dir` is on the user's PATH (otherwise tool commands won't be found in a terminal).
    pub bin_on_path: bool,
    pub update_shell_command: String,
    pub upgrade_all_command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OutdatedTool {
    pub name: String,
    pub current: Option<String>,
    pub latest: String,
}

pub fn outdated(listed: Vec<ListedTool>) -> Vec<OutdatedTool> {
    listed
        .into_iter()
        .filter_map(|t| {
            Some(OutdatedTool {
                latest: t.latest?,
                name: t.name,
                current: t.version,
            })
        })
        .collect()
}

/// What the service read from one `<tool dir>/<name>/` directory.
#[derive(Debug, Clone, Default)]
pub struct ToolDir {
    pub name: String,
    pub env_path: String,
    pub receipt: Option<String>,
    pub pyvenv: Option<String>,
}

/// Merge `uv tool list` with the tool directories. Every tool from either source appears once,
/// sorted by name; inconsistencies become `problem` text instead of errors.
pub fn assemble(listed: Vec<ListedTool>, dirs: Vec<ToolDir>) -> Vec<Tool> {
    use std::collections::BTreeMap;
    let mut by_name: BTreeMap<String, (Option<ListedTool>, Option<ToolDir>)> = BTreeMap::new();
    for l in listed {
        let key = l.name.to_lowercase();
        by_name.entry(key).or_default().0 = Some(l);
    }
    for d in dirs {
        let key = d.name.to_lowercase();
        by_name.entry(key).or_default().1 = Some(d);
    }

    by_name
        .into_values()
        .map(|(listed, dir)| {
            let name = listed
                .as_ref()
                .map(|l| l.name.clone())
                .or_else(|| dir.as_ref().map(|d| d.name.clone()))
                .unwrap_or_default();
            let receipt = dir.as_ref().and_then(|d| d.receipt.as_deref()).map(parse_receipt);
            let (receipt, receipt_error) = match receipt {
                Some(Ok(r)) => (Some(r), None),
                Some(Err(e)) => (None, Some(e.to_string())),
                None => (None, None),
            };
            let problem = if listed.is_none() {
                Some("uv doesn't list this tool; its environment may be broken. Reinstalling it usually fixes this.".to_string())
            } else if dir.is_none() || (receipt.is_none() && receipt_error.is_none()) {
                Some("The tool's install record (uv-receipt.toml) is missing.".to_string())
            } else {
                receipt_error.map(|e| format!("The tool's install record couldn't be read: {e}"))
            };

            let executables = match (&receipt, &listed) {
                (Some(r), _) if !r.entrypoints.is_empty() => r
                    .entrypoints
                    .iter()
                    .map(|(n, p)| ToolExecutable {
                        name: n.clone(),
                        path: p.as_ref().map(|p| p.replace('/', std::path::MAIN_SEPARATOR_STR)),
                    })
                    .collect(),
                (_, Some(l)) => l
                    .executables
                    .iter()
                    .map(|n| ToolExecutable { name: n.clone(), path: None })
                    .collect(),
                _ => Vec::new(),
            };

            Tool {
                upgrade_command: user_command(&upgrade_args(Some(&name))),
                uninstall_command: user_command(&uninstall_args(&name)),
                version: listed.as_ref().and_then(|l| l.version.clone()),
                pinned: is_exact_pin(receipt.as_ref().and_then(|r| r.specifier.as_deref())),
                requirement: receipt.as_ref().map(|r| r.requirement.clone()),
                specifier: receipt.as_ref().and_then(|r| r.specifier.clone()),
                extras: receipt.as_ref().map(|r| r.extras.clone()).unwrap_or_default(),
                with: receipt.as_ref().map(|r| r.with.clone()).unwrap_or_default(),
                python_request: receipt.as_ref().and_then(|r| r.python.clone()),
                python_version: dir.as_ref().and_then(|d| d.pyvenv.as_deref()).and_then(parse_pyvenv_version),
                env_path: dir.as_ref().map(|d| d.env_path.clone()),
                executables,
                problem,
                name,
            }
        })
        .collect()
}

/// An exact pin (`==x.y.z`) means `uv tool upgrade` never moves it.
pub fn is_exact_pin(specifier: Option<&str>) -> bool {
    specifier.is_some_and(|s| s.trim_start().starts_with("==") && !s.contains(','))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = include_str!("../../tests/fixtures/0.13.13/tool_list.txt");
    const OUTDATED: &str = include_str!("../../tests/fixtures/0.13.13/tool_list_outdated.txt");
    const LIST_USER: &str = include_str!("../../tests/fixtures/0.13.13/tool_list_user.txt");
    const BLACK: &str = include_str!("../../tests/fixtures/0.13.13/tools/black/uv-receipt.toml");
    const RUFF: &str = include_str!("../../tests/fixtures/0.13.13/tools/ruff/uv-receipt.toml");

    #[test]
    fn parses_plain_list_with_multiple_executables() {
        let tools = parse_list(LIST);
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "black");
        assert_eq!(tools[0].version.as_deref(), Some("25.12.0"));
        assert_eq!(tools[0].executables, ["black", "blackd"]);
        assert_eq!(tools[1].executables, ["ruff"]);
        assert!(tools.iter().all(|t| t.latest.is_none()));
        assert_eq!(parse_list(LIST_USER).len(), 2);
    }

    #[test]
    fn parses_outdated_latest_versions() {
        let tools = parse_list(OUTDATED);
        assert_eq!(tools[0].latest.as_deref(), Some("26.12.0"));
        assert_eq!(tools[1].latest.as_deref(), Some("0.17.6"));
        assert_eq!(tools[1].version.as_deref(), Some("0.8.0"));
    }

    #[test]
    fn tolerates_show_flags_and_empty_output() {
        let text = "black v25.12.0 [required: >=24, <26] [extras: colorama] [with: rich] [CPython 3.12.13] (A:\\t\\black)\n- black (A:\\b\\black.exe)\n";
        let tools = parse_list(text);
        assert_eq!(tools[0].version.as_deref(), Some("25.12.0"));
        assert_eq!(tools[0].executables, ["black"]);
        assert!(parse_list("No tools installed\n").is_empty());
        assert!(parse_list("").is_empty());
    }

    #[test]
    fn parses_receipts_with_extras_specifier_and_with() {
        let r = parse_receipt(BLACK).unwrap();
        assert_eq!(r.requirement, "black[colorama]>=24,<26");
        assert_eq!(r.with, ["rich"]);
        assert_eq!(r.python.as_deref(), Some("3.12"));
        assert_eq!(r.entrypoints.len(), 2);
        assert!(!is_exact_pin(r.specifier.as_deref()));

        let r = parse_receipt(RUFF).unwrap();
        assert_eq!(r.requirement, "ruff==0.8.0");
        assert!(r.with.is_empty() && r.python.is_none());
        assert!(is_exact_pin(r.specifier.as_deref()));
    }

    #[test]
    fn receipt_with_direct_source() {
        let text = r#"[tool]
requirements = [{ name = "mytool", git = "https://github.com/org/mytool" }]
entrypoints = []
"#;
        assert_eq!(
            parse_receipt(text).unwrap().requirement,
            "mytool @ git+https://github.com/org/mytool"
        );
        assert!(matches!(
            parse_receipt("not toml ["),
            Err(AppError::ParseFailed { .. })
        ));
    }

    #[test]
    fn reads_pyvenv_version() {
        let cfg = include_str!("../../tests/fixtures/0.13.13/tools/black/pyvenv.cfg");
        assert_eq!(parse_pyvenv_version(cfg).as_deref(), Some("3.12.13"));
        assert_eq!(parse_pyvenv_version("home = x\n"), None);
    }

    #[test]
    fn validates_specs_and_names() {
        for ok in [
            "ruff",
            "black[colorama]>=24,<26",
            "ruff@latest",
            "git+https://github.com/org/repo#subdirectory=x",
        ] {
            assert_eq!(validate_spec(ok).unwrap(), ok);
        }
        for bad in ["", "--force", "ruff black", "ruff;rm", "$(x)", "a|b"] {
            assert!(validate_spec(bad).is_err(), "{bad:?}");
        }
        assert!(validate_name("black").is_ok());
        assert!(validate_name("-x").is_err());
        assert!(validate_name("a b").is_err());
    }

    fn dir(name: &str, receipt: Option<&str>, pyvenv: Option<&str>) -> ToolDir {
        ToolDir {
            name: name.into(),
            env_path: format!("/tools/{name}"),
            receipt: receipt.map(str::to_string),
            pyvenv: pyvenv.map(str::to_string),
        }
    }

    #[test]
    fn assembles_list_receipts_and_python() {
        let tools = assemble(
            parse_list(LIST),
            vec![
                dir(
                    "ruff",
                    Some(RUFF),
                    Some(include_str!(
                        "../../tests/fixtures/0.13.13/tools/ruff/pyvenv.cfg"
                    )),
                ),
                dir(
                    "black",
                    Some(BLACK),
                    Some(include_str!(
                        "../../tests/fixtures/0.13.13/tools/black/pyvenv.cfg"
                    )),
                ),
            ],
        );
        assert_eq!(
            tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["black", "ruff"]
        );
        let black = &tools[0];
        assert_eq!(black.version.as_deref(), Some("25.12.0"));
        assert_eq!(
            black.requirement.as_deref(),
            Some("black[colorama]>=24,<26")
        );
        assert_eq!(black.with, ["rich"]);
        assert_eq!(black.python_version.as_deref(), Some("3.12.13"));
        assert_eq!(black.python_request.as_deref(), Some("3.12"));
        assert_eq!(black.executables.len(), 2);
        assert!(
            black.executables[0]
                .path
                .as_deref()
                .unwrap()
                .ends_with("black.exe")
        );
        assert!(black.problem.is_none() && !black.pinned);
        assert_eq!(black.upgrade_command, "uv tool upgrade black");
        assert!(tools[1].pinned);
        assert_eq!(tools[1].python_version.as_deref(), Some("3.14.6"));
    }

    #[test]
    fn inconsistencies_become_problems_not_errors() {
        let tools = assemble(
            parse_list("listed-only v1.0\n- listed-only\n"),
            vec![
                dir("broken", None, None),
                dir("garbled", Some("[tool"), None),
            ],
        );
        let get = |n: &str| tools.iter().find(|t| t.name == n).unwrap();
        assert!(
            get("broken")
                .problem
                .as_deref()
                .unwrap()
                .contains("doesn't list")
        );
        assert!(
            get("listed-only")
                .problem
                .as_deref()
                .unwrap()
                .contains("missing")
        );
        assert_eq!(get("listed-only").executables[0].name, "listed-only");
        assert!(get("garbled").problem.is_some());
    }

    #[test]
    fn outdated_keeps_only_tools_with_a_latest_version() {
        let o = outdated(parse_list(OUTDATED));
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].latest, "26.12.0");
        assert!(outdated(parse_list(LIST)).is_empty());
    }

    #[test]
    fn builds_arguments() {
        assert_eq!(
            install_args("ruff", Some("3.12")),
            ["tool", "install", "ruff", "--python", "3.12"]
        );
        assert_eq!(upgrade_args(None), ["tool", "upgrade", "--all"]);
        assert_eq!(upgrade_args(Some("ruff")), ["tool", "upgrade", "ruff"]);
        assert_eq!(uninstall_args("ruff"), ["tool", "uninstall", "ruff"]);
    }
}
