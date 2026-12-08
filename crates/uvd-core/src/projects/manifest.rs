//! Read-only parsing of a project's files: `pyproject.toml`, `uv.lock`, `.venv/pyvenv.cfg`
//! (docs/UV_INTEGRATION.md → Files we READ directly). No uv process is spawned here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// One requirement from `pyproject.toml`, e.g. `black[d]>=24; python_version < "3.13"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Dep {
    /// As written (what `uv remove` takes after normalization).
    pub name: String,
    pub specifier: Option<String>,
    pub extras: Vec<String>,
    pub marker: Option<String>,
    /// Version in `uv.lock`, if locked.
    pub locked: Option<String>,
    /// The full requirement string as written.
    pub requirement: String,
    /// `uv remove …` for this dependency (filled in by the service; shown in the confirmation).
    pub remove_command: Option<String>,
}

/// Where a dependency is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum DepKind {
    /// `[project] dependencies`
    Main,
    /// `[dependency-groups]` (and legacy `[tool.uv] dev-dependencies`, shown as group `dev`)
    Group,
    /// `[project.optional-dependencies]` (extras)
    Optional,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DepGroup {
    pub kind: DepKind,
    /// Group or extra name; empty for `Main`.
    pub name: String,
    pub deps: Vec<Dep>,
}

/// What we read from a `pyproject.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub requires_python: Option<String>,
    pub groups: Vec<DepGroup>,
    /// `[tool.uv.workspace] members` / `exclude` globs (present = this is a workspace root).
    pub workspace: Option<(Vec<String>, Vec<String>)>,
}

/// Parse `pyproject.toml` text. Errors are short, user-facing messages.
pub fn parse_pyproject(text: &str) -> Result<Manifest, String> {
    let doc: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        format!("pyproject.toml isn't valid TOML: {}", e.message())
    })?;
    let project = doc.get("project").and_then(|v| v.as_table());
    let tool_uv = doc
        .get("tool")
        .and_then(|t| t.get("uv"))
        .and_then(|v| v.as_table());
    let str_of = |t: Option<&toml::Table>, k: &str| {
        t.and_then(|t| t.get(k))
            .and_then(|v| v.as_str())
            .map(String::from)
    };
    let strings = |v: Option<&toml::Value>| -> Vec<String> {
        v.and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };

    let mut groups = vec![DepGroup {
        kind: DepKind::Main,
        name: String::new(),
        deps: strings(project.and_then(|p| p.get("dependencies")))
            .iter()
            .map(|r| parse_requirement(r))
            .collect(),
    }];
    if let Some(extras) = project
        .and_then(|p| p.get("optional-dependencies"))
        .and_then(|v| v.as_table())
    {
        for (name, reqs) in extras {
            groups.push(DepGroup {
                kind: DepKind::Optional,
                name: name.clone(),
                deps: strings(Some(reqs))
                    .iter()
                    .map(|r| parse_requirement(r))
                    .collect(),
            });
        }
    }
    let mut dep_groups: BTreeMap<String, Vec<Dep>> = BTreeMap::new();
    if let Some(table) = doc.get("dependency-groups").and_then(|v| v.as_table()) {
        for (name, reqs) in table {
            // Entries can also be `{ include-group = "…" }`; only strings are requirements.
            dep_groups
                .entry(name.clone())
                .or_default()
                .extend(strings(Some(reqs)).iter().map(|r| parse_requirement(r)));
        }
    }
    let legacy_dev = strings(tool_uv.and_then(|t| t.get("dev-dependencies")));
    if !legacy_dev.is_empty() {
        dep_groups
            .entry("dev".into())
            .or_default()
            .extend(legacy_dev.iter().map(|r| parse_requirement(r)));
    }
    groups.extend(dep_groups.into_iter().map(|(name, deps)| DepGroup {
        kind: DepKind::Group,
        name,
        deps,
    }));

    let workspace = tool_uv
        .and_then(|t| t.get("workspace"))
        .and_then(|v| v.as_table())
        .map(|w| (strings(w.get("members")), strings(w.get("exclude"))));

    Ok(Manifest {
        name: str_of(project, "name"),
        version: str_of(project, "version"),
        requires_python: str_of(project, "requires-python"),
        groups,
        workspace,
    })
}

/// Split a PEP 508 requirement into name / extras / specifier / marker (tolerant: anything odd stays in `specifier`).
pub fn parse_requirement(req: &str) -> Dep {
    let (body, marker) = match req.split_once(';') {
        Some((b, m)) => (
            b.trim(),
            Some(m.trim().to_string()).filter(|m| !m.is_empty()),
        ),
        None => (req.trim(), None),
    };
    let name_end = body
        .find(|c: char| !(c.is_ascii_alphanumeric() || "._-".contains(c)))
        .unwrap_or(body.len());
    let name = body[..name_end].to_string();
    let mut rest = body[name_end..].trim_start();
    let mut extras = Vec::new();
    if let Some(after) = rest.strip_prefix('[')
        && let Some((inner, tail)) = after.split_once(']')
    {
        extras = inner
            .split(',')
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
        rest = tail.trim_start();
    }
    let specifier = Some(rest.trim().to_string()).filter(|s| !s.is_empty());
    Dep {
        name,
        specifier,
        extras,
        marker,
        locked: None,
        requirement: req.trim().to_string(),
        remove_command: None,
    }
}

/// PEP 503 normalization: lowercase, runs of `-_.` become `-`.
pub fn normalize_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut sep = false;
    for c in name.chars() {
        if "-_.".contains(c) {
            sep = true;
        } else {
            if sep && !out.is_empty() {
                out.push('-');
            }
            sep = false;
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// `uv.lock` → normalized package name → version.
pub fn parse_lock(text: &str) -> BTreeMap<String, String> {
    let Ok(doc) = text.parse::<toml::Table>() else {
        return BTreeMap::new();
    };
    doc.get("package")
        .and_then(|p| p.as_array())
        .map(|pkgs| {
            pkgs.iter()
                .filter_map(|p| {
                    let name = p.get("name")?.as_str()?;
                    let version = p.get("version")?.as_str()?;
                    Some((normalize_name(name), version.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Fill `locked` versions from a lock file's package map.
pub fn apply_lock(groups: &mut [DepGroup], locked: &BTreeMap<String, String>) {
    for dep in groups.iter_mut().flat_map(|g| g.deps.iter_mut()) {
        dep.locked = locked.get(&normalize_name(&dep.name)).cloned();
    }
}

/// `version_info` from a venv's `pyvenv.cfg` (uv writes `version_info`; virtualenv writes `version`).
pub fn venv_python_version(venv: &Path) -> Option<String> {
    let text = std::fs::read_to_string(venv.join("pyvenv.cfg")).ok()?;
    let mut fallback = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "version_info" => return Some(v.trim().to_string()),
            "version" => fallback = Some(v.trim().to_string()),
            _ => {}
        }
    }
    fallback
}

// ------------------------------------------------------------------ workspace member globs

/// Expand `[tool.uv.workspace] members` globs relative to `root` into existing directories with a
/// `pyproject.toml`, minus `exclude`. Supports `*`/`?` within a path segment (what uv users write).
pub fn expand_members(root: &Path, members: &[String], exclude: &[String]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = members
        .iter()
        .flat_map(|pattern| expand_glob(root, pattern))
        .filter(|p| p.join("pyproject.toml").is_file())
        .filter(|p| {
            let rel = relative_slash(root, p);
            !exclude.iter().any(|ex| glob_match_path(ex, &rel))
        })
        .filter(|p| p != root)
        .collect();
    found.sort();
    found.dedup();
    found
}

fn relative_slash(root: &Path, p: &Path) -> String {
    p.strip_prefix(root)
        .unwrap_or(p)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn expand_glob(root: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut current = vec![root.to_path_buf()];
    for segment in pattern
        .split(['/', '\\'])
        .filter(|s| !s.is_empty() && *s != ".")
    {
        let mut next = Vec::new();
        for dir in &current {
            if segment.contains(['*', '?']) {
                let Ok(entries) = std::fs::read_dir(dir) else {
                    continue;
                };
                for e in entries.flatten() {
                    // Never follow links (docs/SECURITY.md → scanner).
                    if e.file_type().is_ok_and(|t| t.is_dir()) {
                        let name = e.file_name().to_string_lossy().into_owned();
                        if wildcard(segment, &name) {
                            next.push(e.path());
                        }
                    }
                }
            } else if segment == ".." {
                // Members outside the workspace root aren't supported by uv either.
                return Vec::new();
            } else {
                let p = dir.join(segment);
                if p.is_dir() {
                    next.push(p);
                }
            }
        }
        current = next;
    }
    current
}

fn glob_match_path(pattern: &str, rel: &str) -> bool {
    let pat: Vec<&str> = pattern
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .collect();
    let parts: Vec<&str> = rel.split('/').collect();
    pat.len() == parts.len() && pat.iter().zip(&parts).all(|(p, s)| wildcard(p, s))
}

/// `*` and `?` wildcard match of one path segment (case-insensitive on Windows).
fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = if cfg!(windows) {
        (
            pattern.to_lowercase().chars().collect(),
            text.to_lowercase().chars().collect(),
        )
    } else {
        (pattern.chars().collect(), text.chars().collect())
    };
    let (mut pi, mut ti, mut star, mut mark) = (0, 0, None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: &str = "../tests/fixtures/0.13.13/project";

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src")
                .join(FIX)
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn parses_requirements() {
        let d = parse_requirement("black[d, jupyter]>=24,<26 ; python_version < \"3.13\"");
        assert_eq!(d.name, "black");
        assert_eq!(d.extras, ["d", "jupyter"]);
        assert_eq!(d.specifier.as_deref(), Some(">=24,<26"));
        assert_eq!(d.marker.as_deref(), Some("python_version < \"3.13\""));
        let d = parse_requirement("six");
        assert_eq!((d.name.as_str(), d.specifier), ("six", None));
        let d = parse_requirement("pkg @ https://example.org/pkg.whl");
        assert_eq!(
            d.specifier.as_deref(),
            Some("@ https://example.org/pkg.whl")
        );
    }

    #[test]
    fn parses_a_project_with_groups_and_lock() {
        let mut m = parse_pyproject(&fixture("solo_pyproject.toml")).unwrap();
        assert_eq!(m.name.as_deref(), Some("solo"));
        assert_eq!(m.version.as_deref(), Some("1.0.0"));
        assert_eq!(m.requires_python.as_deref(), Some(">=3.12"));
        assert!(m.workspace.is_none());
        let lock = parse_lock(&fixture("solo_uv.lock"));
        apply_lock(&mut m.groups, &lock);
        assert_eq!(m.groups[0].kind, DepKind::Main);
        assert_eq!(m.groups[0].deps[0].name, "six");
        assert_eq!(m.groups[0].deps[0].locked.as_deref(), Some("1.17.0"));
        let dev = m.groups.iter().find(|g| g.name == "dev").unwrap();
        assert_eq!(dev.kind, DepKind::Group);
        assert_eq!(dev.deps[0].locked.as_deref(), Some("2.3.1"));
    }

    #[test]
    fn parses_extras_legacy_dev_and_workspace() {
        let m = parse_pyproject(
            "[project]\nname='x'\ndependencies=[]\n[project.optional-dependencies]\ncli=['click']\n\
             [tool.uv]\ndev-dependencies=['pytest']\n[tool.uv.workspace]\nmembers=['packages/*']\nexclude=['packages/old']\n",
        )
        .unwrap();
        let kinds: Vec<_> = m.groups.iter().map(|g| (g.kind, g.name.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (DepKind::Main, ""),
                (DepKind::Optional, "cli"),
                (DepKind::Group, "dev")
            ]
        );
        assert_eq!(
            m.workspace,
            Some((vec!["packages/*".into()], vec!["packages/old".into()]))
        );
        assert!(parse_pyproject("not = = toml").is_err());

        let ws = parse_pyproject(&fixture("ws_pyproject.toml")).unwrap();
        assert_eq!(ws.workspace.unwrap().0, ["packages/*"]);
        assert_eq!(parse_lock(&fixture("ws_uv.lock"))["b"], "0.3.0");
    }

    #[test]
    fn expands_member_globs_with_excludes() {
        let tmp = tempfile::tempdir().unwrap();
        for m in [
            "packages/a",
            "packages/b",
            "packages/old",
            "packages/notpkg",
            "tools/x",
        ] {
            std::fs::create_dir_all(tmp.path().join(m)).unwrap();
            if m != "packages/notpkg" {
                std::fs::write(tmp.path().join(m).join("pyproject.toml"), "").unwrap();
            }
        }
        let found = expand_members(
            tmp.path(),
            &["packages/*".into(), "tools/x".into()],
            &["packages/old".into()],
        );
        let rel: Vec<String> = found
            .iter()
            .map(|p| relative_slash(tmp.path(), p))
            .collect();
        assert_eq!(rel, ["packages/a", "packages/b", "tools/x"]);
    }

    #[test]
    fn wildcards_and_names() {
        assert!(wildcard("pkg-*", "pkg-core"));
        assert!(wildcard("*", "anything"));
        assert!(wildcard("a?c", "abc"));
        assert!(!wildcard("a*d", "abc"));
        assert_eq!(normalize_name("Foo__Bar.baz"), "foo-bar-baz");
    }

    #[test]
    fn reads_venv_python_version() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("pyvenv.cfg"),
            "home = x\nimplementation = CPython\nuv = 0.13.13\nversion_info = 3.14.6\n",
        )
        .unwrap();
        assert_eq!(venv_python_version(tmp.path()).as_deref(), Some("3.14.6"));
        assert_eq!(venv_python_version(&tmp.path().join("nope")), None);
    }
}
