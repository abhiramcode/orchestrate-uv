//! Projects: discovery under watched folders, workspace grouping, and read-only summaries
//! (docs/ROADMAP.md → Phase 5; docs/SECURITY.md → scanner rules). uv is not spawned here.

pub mod manifest;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use manifest::{DepGroup, Manifest};

/// What the app remembers (`projects.json`). Removing an entry only forgets it; files are never touched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectsStore {
    pub version: u32,
    /// Watched folders, scanned for projects.
    pub roots: Vec<String>,
    /// Projects added one by one.
    pub projects: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectSummary {
    pub path: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub requires_python: Option<String>,
    pub is_workspace_root: bool,
    /// For workspace members: the root that owns the lock file and environment.
    pub workspace_root: Option<String>,
    pub has_lock: bool,
    pub has_venv: bool,
    /// Python version of the project's `.venv` (from `pyvenv.cfg`).
    pub venv_python: Option<String>,
    /// `pyproject.toml` couldn't be read; shown as a warning.
    pub problem: Option<String>,
}

/// A project plus, for workspace roots, its members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectNode {
    pub summary: ProjectSummary,
    pub members: Vec<ProjectSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct WatchedRoot {
    pub path: String,
    pub exists: bool,
    pub projects: Vec<ProjectNode>,
    /// The scan stopped early (time budget); some projects may be missing.
    pub truncated: bool,
}

/// `list_projects` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectsOverview {
    pub roots: Vec<WatchedRoot>,
    /// Projects added individually (outside any watched folder).
    pub added: Vec<ProjectNode>,
}

/// `get_project` result (files only; status comes from `get_project_status`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectDetail {
    pub summary: ProjectSummary,
    pub groups: Vec<DepGroup>,
    pub members: Vec<ProjectSummary>,
}

/// Scan limits (from settings).
#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub max_depth: u8,
    pub exclude: Vec<String>,
    /// Stop walking after this long and report `truncated`.
    pub budget: std::time::Duration,
}

// ------------------------------------------------------------------ paths

/// Validate a path coming from the UI: absolute, existing directory, canonical (docs/SECURITY.md → paths).
pub fn canonical_dir(input: &str) -> AppResult<PathBuf> {
    let p = Path::new(input.trim());
    let invalid = |reason: &str| AppError::InvalidInput {
        field: "path".into(),
        reason: reason.into(),
    };
    if input.trim().is_empty() || !p.is_absolute() {
        return Err(invalid("Use a full folder path."));
    }
    if !p.is_dir() {
        return Err(invalid("That folder doesn't exist."));
    }
    dunce::canonicalize(p).map_err(|e| AppError::io(Some(p), &e))
}

/// A project directory: canonical and containing `pyproject.toml`.
pub fn canonical_project(input: &str) -> AppResult<PathBuf> {
    let dir = canonical_dir(input)?;
    if !dir.join("pyproject.toml").is_file() {
        return Err(AppError::InvalidInput {
            field: "path".into(),
            reason: "That folder has no pyproject.toml.".into(),
        });
    }
    Ok(dir)
}

/// Comparison key for paths (case-insensitive on Windows and macOS; docs/PLATFORM_SUPPORT.md).
pub fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

// ------------------------------------------------------------------ summaries

fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(dir.join("pyproject.toml"))
        .map_err(|e| format!("Can't read pyproject.toml: {e}"))?;
    manifest::parse_pyproject(&text)
}

/// Summary of the project at `dir`. `workspace_root`: where its lock file and `.venv` live, if it's a member.
pub fn summarize(dir: &Path, workspace_root: Option<&Path>) -> (ProjectSummary, Option<Manifest>) {
    let (manifest, problem) = match read_manifest(dir) {
        Ok(m) => (Some(m), None),
        Err(e) => (None, Some(e)),
    };
    let home = workspace_root.unwrap_or(dir);
    let venv = home.join(".venv");
    let summary = ProjectSummary {
        path: dir.display().to_string(),
        name: manifest.as_ref().and_then(|m| m.name.clone()),
        version: manifest.as_ref().and_then(|m| m.version.clone()),
        requires_python: manifest.as_ref().and_then(|m| m.requires_python.clone()),
        is_workspace_root: manifest.as_ref().is_some_and(|m| m.workspace.is_some()),
        workspace_root: workspace_root.map(|r| r.display().to_string()),
        has_lock: home.join("uv.lock").is_file(),
        has_venv: venv.join("pyvenv.cfg").is_file(),
        venv_python: manifest::venv_python_version(&venv),
        problem,
    };
    (summary, manifest)
}

/// Members of the workspace rooted at `root` (empty if it isn't one).
fn members_of(root: &Path, manifest: Option<&Manifest>) -> Vec<PathBuf> {
    match manifest.and_then(|m| m.workspace.as_ref()) {
        Some((members, exclude)) => manifest::expand_members(root, members, exclude),
        None => Vec::new(),
    }
}

/// The workspace root that lists `dir` as a member, searching up to 8 parent folders.
pub fn find_workspace_root(dir: &Path) -> Option<PathBuf> {
    let key = path_key(dir);
    dir.ancestors().skip(1).take(8).find_map(|parent| {
        let m = read_manifest(parent).ok()?;
        let members = members_of(parent, Some(&m));
        members
            .iter()
            .any(|p| path_key(p) == key)
            .then(|| parent.to_path_buf())
    })
}

/// A project and, if it's a workspace root, its members.
pub fn node(dir: &Path) -> ProjectNode {
    let root = find_workspace_root(dir);
    let (summary, manifest) = summarize(dir, root.as_deref());
    let members = members_of(dir, manifest.as_ref())
        .iter()
        .map(|m| summarize(m, Some(dir)).0)
        .collect();
    ProjectNode { summary, members }
}

/// Detail view: summary, dependencies with locked versions, members.
pub fn detail(dir: &Path) -> ProjectDetail {
    let root = find_workspace_root(dir);
    let (summary, manifest) = summarize(dir, root.as_deref());
    let lock_home = root.as_deref().unwrap_or(dir);
    let locked = std::fs::read_to_string(lock_home.join("uv.lock"))
        .map(|t| manifest::parse_lock(&t))
        .unwrap_or_default();
    let mut groups = manifest
        .as_ref()
        .map(|m| m.groups.clone())
        .unwrap_or_default();
    manifest::apply_lock(&mut groups, &locked);
    let members = members_of(dir, manifest.as_ref())
        .iter()
        .map(|m| summarize(m, Some(dir)).0)
        .collect();
    ProjectDetail {
        summary,
        groups,
        members,
    }
}

// ------------------------------------------------------------------ scanner

/// Find projects under `root`: depth-limited, excluded and hidden folders skipped, links never followed,
/// unreadable folders skipped. Workspace members are grouped under their root. Blocking.
pub fn scan_root(root: &Path, opts: &ScanOptions) -> WatchedRoot {
    let started = Instant::now();
    let exclude: BTreeSet<String> = opts.exclude.iter().map(|e| e.to_lowercase()).collect();
    let mut found: Vec<PathBuf> = Vec::new();
    let mut truncated = false;
    let mut stack = vec![(root.to_path_buf(), 0u8)];
    while let Some((dir, depth)) = stack.pop() {
        if started.elapsed() > opts.budget {
            truncated = true;
            break;
        }
        if dir.join("pyproject.toml").is_file() {
            found.push(dir.clone());
        }
        if depth >= opts.max_depth {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir()); // false for links
            if is_dir && !name.starts_with('.') && !exclude.contains(&name.to_lowercase()) {
                stack.push((e.path(), depth + 1));
            }
        }
    }

    // Group: workspace roots claim their members; everything else is standalone.
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    let mut nodes: BTreeMap<String, ProjectNode> = BTreeMap::new();
    for dir in &found {
        let (summary, manifest) = summarize(dir, None);
        if manifest.as_ref().is_some_and(|m| m.workspace.is_some()) {
            let members: Vec<ProjectSummary> = members_of(dir, manifest.as_ref())
                .iter()
                .map(|m| {
                    claimed.insert(path_key(m));
                    summarize(m, Some(dir)).0
                })
                .collect();
            nodes.insert(path_key(dir), ProjectNode { summary, members });
        }
    }
    for dir in &found {
        let key = path_key(dir);
        if !claimed.contains(&key) && !nodes.contains_key(&key) {
            nodes.insert(key, node(dir));
        }
    }
    WatchedRoot {
        path: root.display().to_string(),
        exists: true,
        projects: nodes.into_values().collect(),
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn opts() -> ScanOptions {
        ScanOptions {
            max_depth: 4,
            exclude: vec!["node_modules".into(), ".venv".into()],
            budget: Duration::from_secs(10),
        }
    }

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// The Phase 5 exit layout: a workspace with two members, a standalone project, noise.
    fn layout(root: &Path) {
        write(
            &root.join("ws/pyproject.toml"),
            "[project]\nname='ws-root'\n[tool.uv.workspace]\nmembers=['packages/*']\n",
        );
        write(&root.join("ws/uv.lock"), "version = 1\n");
        write(
            &root.join("ws/packages/a/pyproject.toml"),
            "[project]\nname='a'\n",
        );
        write(
            &root.join("ws/packages/b/pyproject.toml"),
            "[project]\nname='b'\n",
        );
        write(
            &root.join("solo/pyproject.toml"),
            "[project]\nname='solo'\nversion='1.0.0'\ndependencies=['six']\n",
        );
        write(
            &root.join("solo/.venv/pyvenv.cfg"),
            "version_info = 3.14.6\n",
        );
        write(&root.join("broken/pyproject.toml"), "not = = toml");
        write(
            &root.join("node_modules/x/pyproject.toml"),
            "[project]\nname='hidden'\n",
        );
        write(
            &root.join("deep/1/2/3/4/5/pyproject.toml"),
            "[project]\nname='too-deep'\n",
        );
    }

    #[test]
    fn scans_and_groups_workspaces() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let root = scan_root(tmp.path(), &opts());
        assert!(!root.truncated);
        let names: Vec<_> = root
            .projects
            .iter()
            .map(|n| n.summary.name.clone().unwrap_or_else(|| "?".into()))
            .collect();
        assert_eq!(
            names,
            ["?", "solo", "ws-root"],
            "broken listed with a problem; members grouped"
        );
        let broken = &root.projects[0].summary;
        assert!(
            broken
                .problem
                .as_deref()
                .unwrap()
                .contains("isn't valid TOML")
        );
        let solo = &root.projects[1].summary;
        assert!(solo.has_venv && !solo.has_lock);
        assert_eq!(solo.venv_python.as_deref(), Some("3.14.6"));
        let ws = &root.projects[2];
        assert!(ws.summary.is_workspace_root && ws.summary.has_lock);
        let members: Vec<_> = ws
            .members
            .iter()
            .map(|m| m.name.as_deref().unwrap())
            .collect();
        assert_eq!(members, ["a", "b"]);
        assert!(ws.members[0].has_lock, "members use the workspace lock");
        assert_eq!(
            ws.members[0].workspace_root.as_deref(),
            Some(ws.summary.path.as_str())
        );
    }

    #[test]
    fn members_know_their_root_when_opened_directly() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let a = tmp.path().join("ws/packages/a");
        assert_eq!(
            find_workspace_root(&a).as_deref(),
            Some(tmp.path().join("ws").as_path())
        );
        let d = detail(&a);
        assert!(d.summary.has_lock);
        assert_eq!(find_workspace_root(&tmp.path().join("solo")), None);
    }

    #[test]
    fn budget_truncates() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let mut o = opts();
        o.budget = Duration::ZERO;
        assert!(scan_root(tmp.path(), &o).truncated);
    }

    #[test]
    fn validates_paths() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        assert!(canonical_project(tmp.path().join("solo").to_str().unwrap()).is_ok());
        assert!(
            canonical_project(tmp.path().to_str().unwrap()).is_err(),
            "no pyproject"
        );
        assert!(canonical_dir("relative").is_err());
        assert!(canonical_dir(tmp.path().join("missing").to_str().unwrap()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn never_follows_links() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        std::os::unix::fs::symlink(tmp.path(), tmp.path().join("loop")).unwrap();
        let root = scan_root(tmp.path(), &opts());
        assert_eq!(root.projects.len(), 3);
    }

    #[cfg(windows)]
    #[test]
    fn never_follows_links() {
        // Creating symlinks needs privileges on Windows; `DirEntry::file_type` (no follow) is used on both.
    }
}
