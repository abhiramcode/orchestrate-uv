//! `uv python …`: argument builders and parsers (docs/UV_INTEGRATION.md → Command map).
//!
//! Output quirks handled here (see tests/fixtures/<version>/python_list_*.json):
//! - One install can appear several times under the same key: its own directory, the minor-version
//!   link directory (`cpython-3.11-…`), and the executable in uv's bin dir (`python3.11.exe`).
//!   Managed entries are merged into one row per key; the extra paths become `aliases`.
//! - Paths can be **relative to uv's working directory** (0.13 prints `.local\bin\python3.11.exe`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::uv::user_command;

pub const LIST_INSTALLED_ARGS: [&str; 5] = [
    "python",
    "list",
    "--only-installed",
    "--output-format",
    "json",
];

/// The interpreter uv uses by default outside any project (respects the global pin).
pub const FIND_DEFAULT_ARGS: [&str; 3] = ["python", "find", "--no-project"];

pub fn list_downloads_args(all_versions: bool) -> Vec<&'static str> {
    let mut args = vec![
        "python",
        "list",
        "--only-downloads",
        "--output-format",
        "json",
    ];
    if all_versions {
        args.push("--all-versions");
    }
    args
}

pub fn install_args(request: &str) -> Vec<String> {
    vec!["python".into(), "install".into(), request.into()]
}

pub fn uninstall_args(key: &str) -> Vec<String> {
    vec!["python".into(), "uninstall".into(), key.into()]
}

pub fn pin_global_args(version: &str) -> Vec<String> {
    vec![
        "python".into(),
        "pin".into(),
        "--global".into(),
        version.into(),
    ]
}

/// A Python request typed by the user ("3.13", "pypy@3.10", "cpython-3.12.4-windows-x86_64-none").
/// Passed as a single argv entry (never through a shell), but still validated so it can't be
/// read as a flag and stays within uv's request syntax.
pub fn validate_request(field: &str, input: &str) -> AppResult<String> {
    let value = input.trim();
    let invalid = |reason: &str| AppError::InvalidInput {
        field: field.into(),
        reason: reason.into(),
    };
    if value.is_empty() {
        return Err(invalid("enter a Python version, e.g. 3.13"));
    }
    if value.len() > 64 {
        return Err(invalid("too long"));
    }
    if value.starts_with('-') {
        return Err(invalid("can't start with '-'"));
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._+-@<>=!~,*".contains(c);
    if let Some(bad) = value.chars().find(|c| !allowed(*c)) {
        return Err(invalid(&format!(
            "'{bad}' isn't allowed in a Python version request"
        )));
    }
    Ok(value.to_string())
}

// ------------------------------------------------------------------ parsing

#[derive(Debug, Deserialize)]
struct Raw {
    key: String,
    version: String,
    #[serde(default)]
    version_parts: Option<RawParts>,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    os: String,
    #[serde(default)]
    variant: String,
    #[serde(default)]
    implementation: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    libc: String,
}

#[derive(Debug, Deserialize)]
struct RawParts {
    major: u32,
    minor: u32,
}

fn parse_raw(stdout: &str, what: &str) -> AppResult<Vec<Raw>> {
    serde_json::from_str(stdout.trim()).map_err(|e| AppError::parse(what, e))
}

impl Raw {
    /// What to pass to `uv python install` / `pin` for exactly this build:
    /// the version for standard CPython, `<version>t` for free-threaded CPython, otherwise the key.
    fn request(&self) -> String {
        match (self.implementation.as_str(), self.variant.as_str()) {
            ("cpython", "default") => self.version.clone(),
            ("cpython", "freethreaded") => format!("{}t", self.version),
            _ => self.key.clone(),
        }
    }

    /// "3.14" (falls back to the version string when `version_parts` is missing).
    fn minor(&self) -> String {
        match &self.version_parts {
            Some(p) => format!("{}.{}", p.major, p.minor),
            None => self
                .version
                .split('.')
                .take(2)
                .collect::<Vec<_>>()
                .join("."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PythonInstall {
    /// uv's key, e.g. `cpython-3.12.13-windows-x86_64-none`. Used as the uninstall target.
    pub key: String,
    pub version: String,
    /// "3.12", for grouping.
    pub minor: String,
    pub implementation: String,
    /// "default", "freethreaded", "debug", …
    pub variant: String,
    pub arch: String,
    pub os: String,
    pub libc: String,
    /// The interpreter's main path (absolute).
    pub path: String,
    /// Other paths that run the same install (minor-version link, executable in uv's bin dir).
    pub aliases: Vec<String>,
    /// Installed and owned by uv (lives in `uv python dir`). Only these can be uninstalled.
    pub managed: bool,
    /// What `uv python find` picks outside a project (the global default).
    pub is_default: bool,
    /// What "Make default" pins (`uv python pin --global <request>`).
    pub request: String,
    /// The uninstall command as the user would type it (managed installs only), for the confirm dialog.
    pub uninstall_command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PythonDownload {
    pub key: String,
    pub version: String,
    pub minor: String,
    pub implementation: String,
    pub variant: String,
    pub arch: String,
    /// Already installed (same key).
    pub installed: bool,
    /// What to pass to `uv python install` / `pin` for exactly this download:
    /// the version for standard CPython ("3.13.9"), `<version>t` for free-threaded CPython, else the key.
    pub request: String,
}

/// What the parser needs to know about the machine to interpret paths.
#[derive(Debug, Default, Clone)]
pub struct ListContext {
    /// uv's working directory when it ran (relative paths are relative to it).
    pub cwd: Option<PathBuf>,
    /// `uv python dir`.
    pub python_dir: Option<PathBuf>,
    /// `uv python dir --bin`.
    pub python_bin_dir: Option<PathBuf>,
    /// `uv python find --no-project`.
    pub default_exe: Option<PathBuf>,
}

/// Parse `uv python list --only-installed --output-format json`.
pub fn parse_installed(stdout: &str, ctx: &ListContext) -> AppResult<Vec<PythonInstall>> {
    let raws = parse_raw(stdout, "installed Python versions")?;
    let python_dir = ctx.python_dir.as_deref().map(norm);
    let bin_dir = ctx.python_bin_dir.as_deref().map(norm);

    let mut out: Vec<PythonInstall> = Vec::new();
    // key → index in `out`, for uv-owned entries only. System interpreters are never merged:
    // two separate system installs of the same version are two rows.
    let mut by_key: HashMap<String, usize> = HashMap::new();

    for raw in raws {
        let Some(path) = raw.path.as_deref().map(|p| absolute(p, ctx.cwd.as_deref())) else {
            continue;
        };
        let n = norm(&path);
        let in_python_dir = python_dir.as_ref().is_some_and(|d| n.starts_with(d));
        let in_bin_dir = bin_dir
            .as_ref()
            .is_some_and(|d| Path::new(&n).parent().map(norm).as_ref() == Some(d));
        let path_str = path.display().to_string();

        if in_python_dir || in_bin_dir {
            if let Some(&i) = by_key.get(&raw.key) {
                let row = &mut out[i];
                row.managed |= in_python_dir;
                // Prefer the install's own directory (named exactly like the key) as the main path.
                if in_python_dir && dir_named(&path, &raw.key) {
                    let old = std::mem::replace(&mut row.path, path_str);
                    row.aliases.insert(0, old);
                } else {
                    row.aliases.push(path_str);
                }
                continue;
            }
            by_key.insert(raw.key.clone(), out.len());
        }

        out.push(PythonInstall {
            request: raw.request(),
            minor: raw.minor(),
            key: raw.key,
            version: raw.version,
            implementation: raw.implementation,
            variant: raw.variant,
            arch: raw.arch,
            os: raw.os,
            libc: raw.libc,
            path: path_str,
            aliases: Vec::new(),
            managed: in_python_dir,
            is_default: false,
            uninstall_command: None,
        });
    }

    // If the main path ended up being the bin-dir executable, swap in a python-dir alias.
    for row in out.iter_mut().filter(|r| r.managed) {
        let main_in_dir = python_dir
            .as_ref()
            .is_some_and(|d| norm(Path::new(&row.path)).starts_with(d));
        if !main_in_dir
            && let Some(pos) = row.aliases.iter().position(|a| {
                python_dir
                    .as_ref()
                    .is_some_and(|d| norm(Path::new(a)).starts_with(d))
            })
        {
            let alias = row.aliases.remove(pos);
            let old = std::mem::replace(&mut row.path, alias);
            row.aliases.push(old);
        }
    }
    for row in out.iter_mut().filter(|r| r.managed) {
        row.uninstall_command = Some(user_command(&uninstall_args(&row.key)));
    }
    if let Some(i) = ctx
        .default_exe
        .as_deref()
        .and_then(|d| default_row(&out, d))
    {
        out[i].is_default = true;
    }
    Ok(out)
}

/// Which row is the interpreter `uv python find` returned?
///
/// `find` and `list` can name the same install by different paths: after `pin --global 3.14.6`,
/// `find` returns the install's own directory (`cpython-3.14.6-…`) while `list` only shows the
/// minor-version link (`cpython-3.14-…`). So match by identity, in order of confidence:
/// 1. the same path (normalized), 2. inside a directory named exactly like a uv-managed row's key,
/// 3. the same file once links are resolved (read-only `canonicalize`; skipped if paths don't exist).
fn default_row(rows: &[PythonInstall], default_exe: &Path) -> Option<usize> {
    let paths = |r: &PythonInstall| {
        std::iter::once(r.path.clone())
            .chain(r.aliases.iter().cloned())
            .collect::<Vec<_>>()
    };
    let wanted = norm(default_exe);
    if let Some(i) = rows
        .iter()
        .position(|r| paths(r).iter().any(|p| norm(Path::new(p)) == wanted))
    {
        return Some(i);
    }
    if let Some(i) = rows
        .iter()
        .position(|r| r.managed && dir_named(default_exe, &r.key))
    {
        return Some(i);
    }
    let canonical = |p: &Path| dunce::canonicalize(p).ok().map(|c| norm(&c));
    let wanted = canonical(default_exe)?;
    rows.iter().position(|r| {
        paths(r)
            .iter()
            .any(|p| canonical(Path::new(p)).as_deref() == Some(wanted.as_str()))
    })
}

/// Parse `uv python list --only-downloads --output-format json`.
pub fn parse_downloads(stdout: &str, installed_keys: &[&str]) -> AppResult<Vec<PythonDownload>> {
    Ok(parse_raw(stdout, "available Python downloads")?
        .into_iter()
        .map(|raw| PythonDownload {
            request: raw.request(),
            minor: raw.minor(),
            installed: installed_keys.contains(&raw.key.as_str()),
            key: raw.key,
            version: raw.version,
            implementation: raw.implementation,
            variant: raw.variant,
            arch: raw.arch,
        })
        .collect())
}

/// Parse `uv python find` (one path on stdout).
pub fn parse_find(stdout: &str, cwd: Option<&Path>) -> Option<PathBuf> {
    let line = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(absolute(line, cwd))
}

fn absolute(path: &str, cwd: Option<&Path>) -> PathBuf {
    let p = PathBuf::from(path);
    match cwd {
        Some(base) if p.is_relative() => base.join(p),
        _ => p,
    }
}

/// Comparison form of a path: separators unified, no trailing separator, case-folded on Windows.
fn norm(path: &Path) -> String {
    let mut s = path.to_string_lossy().replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// Is the interpreter inside a directory named exactly `key` (the install's own directory)?
fn dir_named(path: &Path, key: &str) -> bool {
    path.ancestors()
        .skip(1)
        .take(3)
        .any(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case(key)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Windows-path fixtures: only the Windows tests below use them (see the note there).
    #[cfg(windows)]
    const FIXTURES: [(&str, &str); 2] = [
        (
            "0.11.26",
            include_str!("../../tests/fixtures/0.11.26/python_list_installed.json"),
        ),
        (
            "0.13.13",
            include_str!("../../tests/fixtures/0.13.13/python_list_installed.json"),
        ),
    ];

    #[cfg(windows)]
    fn ctx() -> ListContext {
        ListContext {
            cwd: Some(PathBuf::from(r"C:\Users\user")),
            python_dir: Some(PathBuf::from(r"A:\PythonWorkspace\python_versions")),
            python_bin_dir: Some(PathBuf::from(r"C:\Users\user\.local\bin")),
            default_exe: Some(PathBuf::from(
                r"A:\PythonWorkspace\python_versions\cpython-3.14-windows-x86_64-none\python.exe",
            )),
        }
    }

    // The fixtures are Windows paths, so the path logic is asserted on Windows only.
    #[cfg(windows)]
    #[test]
    fn merges_duplicate_entries_per_install_on_every_fixture_version() {
        for (version, json) in FIXTURES {
            let list = parse_installed(json, &ctx()).unwrap();
            let keys: Vec<&str> = list.iter().map(|p| p.key.as_str()).collect();
            assert_eq!(
                keys,
                [
                    "cpython-3.14.6-windows-x86_64-none",
                    "cpython-3.12.13-windows-x86_64-none",
                    "cpython-3.11.15-windows-x86_64-none",
                ],
                "uv {version}"
            );
            assert!(list.iter().all(|p| p.managed), "uv {version}");

            let py311 = &list[2];
            assert_eq!(py311.minor, "3.11");
            assert_eq!(py311.request, "3.11.15");
            assert_eq!(
                py311.path,
                r"A:\PythonWorkspace\python_versions\cpython-3.11.15-windows-x86_64-none\python.exe",
                "the install's own directory is the main path (uv {version})"
            );
            assert_eq!(py311.aliases.len(), 2, "uv {version}");
            assert_eq!(
                py311.uninstall_command.as_deref(),
                Some("uv python uninstall cpython-3.11.15-windows-x86_64-none")
            );
            // 0.13 prints the bin-dir executable relative to uv's cwd: it must come out absolute.
            assert!(
                py311
                    .aliases
                    .iter()
                    .any(|a| a == r"C:\Users\user\.local\bin\python3.11.exe"),
                "uv {version}: {:?}",
                py311.aliases
            );

            let defaults: Vec<&str> = list
                .iter()
                .filter(|p| p.is_default)
                .map(|p| p.version.as_str())
                .collect();
            assert_eq!(defaults, ["3.14.6"], "uv {version}");
        }
    }

    /// Regression: after `uv python pin --global 3.14.6`, `find` returns the install's own directory,
    /// which `list` never prints for 3.14.6 (it only shows the minor-version link directory).
    #[cfg(windows)]
    #[test]
    fn default_is_found_when_find_and_list_use_different_paths() {
        for (version, json) in FIXTURES {
            let ctx = ListContext {
                default_exe: Some(PathBuf::from(
                    include_str!("../../tests/fixtures/0.13.13/python_find_pinned_patch.txt")
                        .trim(),
                )),
                ..ctx()
            };
            let list = parse_installed(json, &ctx).unwrap();
            let defaults: Vec<&str> = list
                .iter()
                .filter(|p| p.is_default)
                .map(|p| p.version.as_str())
                .collect();
            assert_eq!(defaults, ["3.14.6"], "uv {version}");
        }
    }

    #[test]
    fn only_one_row_is_default_and_unknown_paths_match_nothing() {
        let json = r#"[
          {"key":"cpython-3.12.0-linux-x86_64-gnu","version":"3.12.0","path":"/home/me/.local/share/uv/python/cpython-3.12.0-linux-x86_64-gnu/bin/python3.12","os":"linux","variant":"default","implementation":"cpython","arch":"x86_64","libc":"gnu"},
          {"key":"cpython-3.13.1-linux-x86_64-gnu","version":"3.13.1","path":"/home/me/.local/share/uv/python/cpython-3.13.1-linux-x86_64-gnu/bin/python3.13","os":"linux","variant":"default","implementation":"cpython","arch":"x86_64","libc":"gnu"}
        ]"#;
        let base = ListContext {
            python_dir: Some(PathBuf::from("/home/me/.local/share/uv/python")),
            ..Default::default()
        };
        // By key directory, even though the file name differs (python3 vs python3.13).
        let ctx = ListContext {
            default_exe: Some(PathBuf::from(
                "/home/me/.local/share/uv/python/cpython-3.13.1-linux-x86_64-gnu/bin/python3",
            )),
            ..base.clone()
        };
        let list = parse_installed(json, &ctx).unwrap();
        assert_eq!(list.iter().filter(|p| p.is_default).count(), 1);
        assert!(list[1].is_default);

        let ctx = ListContext {
            default_exe: Some(PathBuf::from("/usr/bin/python3")),
            ..base
        };
        assert!(
            parse_installed(json, &ctx)
                .unwrap()
                .iter()
                .all(|p| !p.is_default)
        );
    }

    #[test]
    fn system_interpreters_are_not_merged_or_managed() {
        let json = r#"[
          {"key":"cpython-3.12.0-linux-x86_64-gnu","version":"3.12.0","path":"/usr/bin/python3.12","os":"linux","variant":"default","implementation":"cpython","arch":"x86_64","libc":"gnu"},
          {"key":"cpython-3.12.0-linux-x86_64-gnu","version":"3.12.0","path":"/opt/py/bin/python3.12","os":"linux","variant":"default","implementation":"cpython","arch":"x86_64","libc":"gnu"},
          {"key":"cpython-3.13.1-linux-x86_64-gnu","version":"3.13.1","path":null,"os":"linux","variant":"default","implementation":"cpython","arch":"x86_64","libc":"gnu"}
        ]"#;
        let list = parse_installed(
            json,
            &ListContext {
                python_dir: Some(PathBuf::from("/home/me/.local/share/uv/python")),
                default_exe: Some(PathBuf::from("/usr/bin/python3.12")),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(list.len(), 2, "entries without a path are skipped");
        assert!(list.iter().all(|p| !p.managed && p.aliases.is_empty()));
        assert!(list.iter().all(|p| p.uninstall_command.is_none()));
        assert!(list[0].is_default && !list[1].is_default);
        assert_eq!(
            list[0].minor, "3.12",
            "minor falls back to the version string"
        );
    }

    #[test]
    fn parses_downloads_and_marks_installed() {
        let json = include_str!("../../tests/fixtures/0.13.13/python_list_downloads.json");
        let list = parse_downloads(json, &["cpython-3.16.0a2-windows-x86_64-none"]).unwrap();
        assert_eq!(list.len(), 22);
        assert!(list[0].installed);
        assert!(!list[1].installed);
        assert!(list.iter().any(|d| d.implementation == "pypy"));
        assert!(list.iter().any(|d| d.variant == "freethreaded"));
        assert_eq!(list[0].minor, "3.16");
        assert_eq!(list[0].request, "3.16.0a2");
        let ft = list.iter().find(|d| d.variant == "freethreaded").unwrap();
        assert!(ft.request.ends_with('t'));
        let pypy = list.iter().find(|d| d.implementation == "pypy").unwrap();
        assert_eq!(pypy.request, pypy.key);
    }

    #[test]
    fn find_output_is_trimmed_and_made_absolute() {
        let json = include_str!("../../tests/fixtures/0.13.13/python_find.txt");
        // A Windows fixture: compare as text (on Unix the whole string is one path component).
        let found = parse_find(json, None).unwrap();
        assert!(
            found.to_string_lossy().ends_with(r"\python.exe"),
            "{found:?}"
        );
        assert_eq!(
            parse_find("\n  rel/python3  \n", Some(Path::new("/home/me"))),
            Some(PathBuf::from("/home/me").join("rel/python3"))
        );
        assert_eq!(parse_find("  \n", None), None);
    }

    #[test]
    fn garbage_is_a_parse_error() {
        assert!(matches!(
            parse_installed("not json", &ListContext::default()),
            Err(AppError::ParseFailed { .. })
        ));
    }

    #[test]
    fn requests_are_validated() {
        for ok in [
            "3.13",
            "pypy@3.10",
            "cpython-3.12.4-windows-x86_64-none",
            ">=3.11,<3.13",
            "3.14t",
        ] {
            assert_eq!(validate_request("request", ok).unwrap(), ok);
        }
        assert_eq!(validate_request("request", "  3.12 ").unwrap(), "3.12");
        for bad in [
            "",
            "   ",
            "--default",
            "3.12; rm -rf /",
            "3.12 3.13",
            "$(x)",
        ] {
            assert!(
                matches!(
                    validate_request("request", bad),
                    Err(AppError::InvalidInput { .. })
                ),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn builds_arguments() {
        assert_eq!(install_args("3.13"), ["python", "install", "3.13"]);
        assert_eq!(
            pin_global_args("3.13"),
            ["python", "pin", "--global", "3.13"]
        );
        assert_eq!(uninstall_args("k"), ["python", "uninstall", "k"]);
        assert_eq!(list_downloads_args(true).last(), Some(&"--all-versions"));
    }
}
