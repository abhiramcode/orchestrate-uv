//! Projects service (docs/ROADMAP.md → Phase 5; docs/IPC_CONTRACTS.md).
//! Files are only *read*; every change to a project goes through uv (`sync`, `lock`, `add`, `remove`).
//! Removing a project or folder from the app only forgets it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::Core;
use crate::error::{AppError, AppResult};
use crate::operations::{OpKind, OpRequest, Operation};
use crate::platform;
use crate::projects::{
    self, ProjectDetail, ProjectsOverview, ProjectsStore, ScanOptions, WatchedRoot, path_key,
};
use crate::uv::project::{self as uvp, DepTarget, EnvPackage, ProjectStatus};
use crate::uv::{NETWORK_TIMEOUT, READ_TIMEOUT, tools, user_command};

/// Time budget per watched folder; the result is marked `truncated` when it runs out.
const SCAN_BUDGET: Duration = Duration::from_secs(15);

impl Core {
    // ---------------------------------------------------------------- watched folders & projects

    pub fn projects_store(&self) -> ProjectsStore {
        self.projects.read().expect("projects lock").clone()
    }

    fn update_projects(&self, f: impl FnOnce(&mut ProjectsStore)) -> AppResult<ProjectsStore> {
        let mut guard = self.projects.write().expect("projects lock");
        let mut next = guard.clone();
        f(&mut next);
        if let Some(store) = &self.projects_store {
            store.save(&next)?;
        }
        *guard = next.clone();
        Ok(next)
    }

    /// Watch a folder: projects under it are found by the scanner.
    pub fn add_watch_root(&self, path: &str) -> AppResult<ProjectsStore> {
        let dir = projects::canonical_dir(path)?.display().to_string();
        self.update_projects(|s| {
            if !s
                .roots
                .iter()
                .any(|r| path_key(Path::new(r)) == path_key(Path::new(&dir)))
            {
                s.roots.push(dir);
            }
        })
    }

    /// Stop watching a folder (nothing on disk changes).
    pub fn remove_watch_root(&self, path: &str) -> AppResult<ProjectsStore> {
        let keys = removal_keys(path);
        self.update_projects(|s| s.roots.retain(|r| !keys.contains(&path_key(Path::new(r)))))
    }

    /// Add one project folder (must contain `pyproject.toml`).
    pub fn add_project(&self, path: &str) -> AppResult<ProjectsStore> {
        let dir = projects::canonical_project(path)?.display().to_string();
        self.update_projects(|s| {
            if !s
                .projects
                .iter()
                .any(|p| path_key(Path::new(p)) == path_key(Path::new(&dir)))
            {
                s.projects.push(dir);
            }
        })
    }

    /// Forget a project added on its own (nothing on disk changes).
    pub fn remove_project(&self, path: &str) -> AppResult<ProjectsStore> {
        let keys = removal_keys(path);
        self.update_projects(|s| {
            s.projects
                .retain(|p| !keys.contains(&path_key(Path::new(p))))
        })
    }

    /// Scan every watched folder and summarize added projects. Read-only; runs off the async runtime.
    pub async fn list_projects(&self) -> AppResult<ProjectsOverview> {
        let store = self.projects_store();
        let settings = self.settings();
        let opts = ScanOptions {
            max_depth: settings.scan_max_depth,
            exclude: settings.scan_exclude,
            budget: SCAN_BUDGET,
        };
        tokio::task::spawn_blocking(move || {
            let roots = store
                .roots
                .iter()
                .map(|r| {
                    let path = Path::new(r);
                    if path.is_dir() {
                        projects::scan_root(path, &opts)
                    } else {
                        WatchedRoot {
                            path: r.clone(),
                            exists: false,
                            projects: Vec::new(),
                            truncated: false,
                        }
                    }
                })
                .collect();
            let added = store
                .projects
                .iter()
                .map(|p| {
                    let mut node = projects::node(Path::new(p));
                    if !Path::new(p).join("pyproject.toml").is_file() {
                        node.summary.problem =
                            Some("This folder or its pyproject.toml is gone.".into());
                    }
                    node
                })
                .collect();
            ProjectsOverview { roots, added }
        })
        .await
        .map_err(|e| AppError::Io {
            path: None,
            message: format!("project scan failed: {e}"),
        })
    }

    /// Dependencies (with locked versions), members and summary. Reads files only.
    pub async fn get_project(&self, path: &str) -> AppResult<ProjectDetail> {
        let dir = projects::canonical_project(path)?;
        let mut detail = tokio::task::spawn_blocking(move || projects::detail(&dir))
            .await
            .map_err(|e| AppError::Io {
                path: None,
                message: e.to_string(),
            })?;
        for group in &mut detail.groups {
            let target = DepTarget {
                kind: group.kind,
                name: group.name.clone(),
            };
            for dep in &mut group.deps {
                dep.remove_command = uvp::remove_args(&dep.name, Some(&target))
                    .ok()
                    .map(|args| user_command(&args));
            }
        }
        Ok(detail)
    }

    /// Lock and environment status from `uv sync --dry-run`. May contact the index; never downloads Python.
    /// uv failures (e.g. an unresolvable requirement) become an "unknown" status with uv's message.
    pub async fn get_project_status(&self, path: &str) -> AppResult<ProjectStatus> {
        let dir = projects::canonical_project(path)?;
        let uv = self.uv().await?;
        match uv
            .query_in(
                self.runner.as_ref(),
                uvp::STATUS_ARGS,
                &dir,
                NETWORK_TIMEOUT,
            )
            .await
        {
            Ok(out) => uvp::parse_status(&out.stdout),
            Err(AppError::UvFailed { stderr_tail, .. }) => Ok(ProjectStatus::unknown(stderr_tail)),
            Err(AppError::Timeout { seconds, .. }) => Ok(ProjectStatus::unknown(format!(
                "uv didn't answer within {seconds} s."
            ))),
            Err(e) => Err(e),
        }
    }

    /// Packages installed in the project's `.venv` (the workspace's, for members). Empty if there's none.
    pub async fn list_env_packages(&self, path: &str) -> AppResult<Vec<EnvPackage>> {
        let dir = projects::canonical_project(path)?;
        let venv = env_home(&dir).join(".venv");
        if !venv.join("pyvenv.cfg").is_file() {
            return Ok(Vec::new());
        }
        let uv = self.uv().await?;
        let out = uv
            .query_in(
                self.runner.as_ref(),
                uvp::pip_list_args(&venv.display().to_string()),
                &dir,
                READ_TIMEOUT,
            )
            .await?;
        uvp::parse_pip_list(&out.stdout)
    }

    // ---------------------------------------------------------------- operations

    fn project_op(
        &self,
        uv: &crate::uv::Uv,
        dir: &Path,
        kind: OpKind,
        title: String,
        args: Vec<String>,
    ) -> Operation {
        self.ops.start(OpRequest {
            kind,
            title,
            // One op at a time per workspace (members share its lock file and environment).
            resource: format!("project:{}", path_key(&env_home(dir))),
            steps: vec![uv.command(args).cwd(dir)],
            cancellable: true,
        })
    }

    pub async fn project_sync(&self, path: &str) -> AppResult<Operation> {
        let dir = projects::canonical_project(path)?;
        let uv = self.uv().await?;
        let title = format!("Sync {}", display_name(&dir));
        Ok(self.project_op(
            &uv,
            &dir,
            OpKind::ProjectSync,
            title,
            uvp::SYNC_ARGS.map(String::from).to_vec(),
        ))
    }

    pub async fn project_lock(&self, path: &str) -> AppResult<Operation> {
        let dir = projects::canonical_project(path)?;
        let uv = self.uv().await?;
        let title = format!("Lock {}", display_name(&dir));
        Ok(self.project_op(
            &uv,
            &dir,
            OpKind::ProjectLock,
            title,
            uvp::LOCK_ARGS.map(String::from).to_vec(),
        ))
    }

    /// `uv add` (updates pyproject.toml and uv.lock, then syncs; all done by uv).
    pub async fn project_add(
        &self,
        path: &str,
        requirement: &str,
        target: Option<&DepTarget>,
    ) -> AppResult<Operation> {
        let dir = projects::canonical_project(path)?;
        let (requirement, args) = add_command(requirement, target)?;
        let uv = self.uv().await?;
        let title = format!("Add {requirement} to {}", display_name(&dir));
        Ok(self.project_op(&uv, &dir, OpKind::ProjectAdd, title, args))
    }

    /// The exact command `project_add` would run (validates the input; used for the live preview).
    pub fn project_add_preview(
        &self,
        requirement: &str,
        target: Option<&DepTarget>,
    ) -> AppResult<String> {
        add_command(requirement, target).map(|(_, args)| user_command(&args))
    }

    /// `uv remove`.
    pub async fn project_remove(
        &self,
        path: &str,
        name: &str,
        target: Option<&DepTarget>,
    ) -> AppResult<Operation> {
        let dir = projects::canonical_project(path)?;
        let name = tools::validate_name(name).map_err(|_| AppError::InvalidInput {
            field: "name".into(),
            reason: format!("'{}' isn't a valid package name", name.trim()),
        })?;
        let args = uvp::remove_args(&name, target)?;
        let uv = self.uv().await?;
        let title = format!("Remove {name} from {}", display_name(&dir));
        Ok(self.project_op(&uv, &dir, OpKind::ProjectRemove, title, args))
    }

    // ---------------------------------------------------------------- OS integration

    /// A validated project or watched folder, for "Open folder" (opened by the Tauri layer).
    pub fn openable_folder(&self, path: &str) -> AppResult<PathBuf> {
        projects::canonical_dir(path)
    }

    /// Open a terminal in the folder: the configured one, else the platform's candidates in order.
    pub async fn open_terminal(&self, path: &str) -> AppResult<()> {
        let dir = projects::canonical_dir(path)?;
        let env = self.env().await;
        let configured = self.settings().terminal;
        let mut last = None;
        for spec in platform::terminal_candidates(&dir, configured.as_deref(), &env) {
            match self.runner.launch(spec) {
                Ok(()) => return Ok(()),
                Err(e) => last = Some(e.to_string()),
            }
        }
        Err(AppError::NotFound {
            path: format!(
                "a terminal app ({})",
                last.unwrap_or_else(|| "none configured".into())
            ),
        })
    }
}

/// Where the lock file and `.venv` live: the workspace root for members, else the project itself.
/// The keys a stored path may match when removing: the path as given and, while it still exists,
/// its canonical form. Stored paths are canonical (8.3 short names expanded on Windows, `/var` →
/// `/private/var` on macOS), so the raw spelling alone can miss them. Read-only.
fn removal_keys(path: &str) -> Vec<String> {
    let raw = Path::new(path.trim());
    let mut keys = vec![path_key(raw)];
    if let Ok(canonical) = dunce::canonicalize(raw) {
        keys.push(path_key(&canonical));
    }
    keys
}

fn env_home(dir: &Path) -> PathBuf {
    projects::find_workspace_root(dir).unwrap_or_else(|| dir.to_path_buf())
}

fn display_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string())
}

/// Validated requirement plus the `uv add` arguments for it.
fn add_command(requirement: &str, target: Option<&DepTarget>) -> AppResult<(String, Vec<String>)> {
    let requirement = tools::validate_spec(requirement).map_err(|_| AppError::InvalidInput {
        field: "requirement".into(),
        reason: format!("'{}' isn't a valid requirement", requirement.trim()),
    })?;
    let args = uvp::add_args(&requirement, target)?;
    Ok((requirement, args))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::env::EnvMap;
    use crate::operations::OpKind;
    use crate::projects::manifest::DepKind;
    use crate::runner::{FakeResponse, FakeRunner};
    use crate::uv::project::{DepTarget, EnvStatus, LockStatus};
    use std::path::Path;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn layout(root: &Path) {
        write(
            &root.join("ws/pyproject.toml"),
            "[project]\nname='ws-root'\n[tool.uv.workspace]\nmembers=['packages/*']\n",
        );
        write(
            &root.join("ws/packages/a/pyproject.toml"),
            "[project]\nname='a'\n",
        );
        write(&root.join("ws/.venv/pyvenv.cfg"), "version_info = 3.14.6\n");
        write(
            &root.join("solo/pyproject.toml"),
            "[project]\nname='solo'\ndependencies=['six>=1.16']\n",
        );
    }

    #[test]
    fn removal_matches_the_stored_canonical_path() {
        // Stored paths are canonical; a caller may name the same folder another way
        // (here with `..`; on CI runners an 8.3 short name or macOS's /var → /private/var).
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        let root = tmp.path().to_str().unwrap();
        let solo = tmp.path().join("solo");
        core.add_watch_root(root).unwrap();
        core.add_project(solo.to_str().unwrap()).unwrap();

        let roundabout = |p: &Path| p.join("solo").join("..").display().to_string();
        core.remove_watch_root(&roundabout(tmp.path())).unwrap();
        core.remove_project(&format!("{}", solo.join(".").display()))
            .unwrap();
        let store = core.projects_store();
        assert!(store.roots.is_empty(), "{:?}", store.roots);
        assert!(store.projects.is_empty(), "{:?}", store.projects);

        // A folder that no longer exists is still matched by its stored spelling.
        core.add_project(solo.to_str().unwrap()).unwrap();
        let stored = core.projects_store().projects[0].clone();
        std::fs::remove_dir_all(&solo).unwrap();
        core.remove_project(&stored).unwrap();
        assert!(core.projects_store().projects.is_empty());
    }

    #[tokio::test]
    async fn watched_folders_are_remembered_and_scanned() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        let root = tmp.path().to_str().unwrap();
        core.add_watch_root(root).unwrap();
        core.add_watch_root(root).unwrap();
        assert_eq!(core.projects_store().roots.len(), 1, "no duplicates");
        assert!(core.add_watch_root("relative/path").is_err());
        assert!(core.add_project(root).is_err(), "no pyproject.toml");

        let overview = core.list_projects().await.unwrap();
        assert_eq!(overview.roots[0].projects.len(), 2);

        core.remove_watch_root(root).unwrap();
        assert!(core.list_projects().await.unwrap().roots.is_empty());
        assert!(
            tmp.path().join("ws/pyproject.toml").is_file(),
            "nothing deleted"
        );
    }

    #[tokio::test]
    async fn detail_offers_the_exact_remove_command() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        std::fs::write(
            tmp.path().join("solo/pyproject.toml"),
            "[project]
name='solo'
dependencies=['six>=1.16']
[dependency-groups]
dev=['pytest']
",
        )
        .unwrap();
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        let d = core
            .get_project(tmp.path().join("solo").to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(
            d.groups[0].deps[0].remove_command.as_deref(),
            Some("uv remove six")
        );
        assert_eq!(
            d.groups[1].deps[0].remove_command.as_deref(),
            Some("uv remove pytest --group dev")
        );
    }

    #[tokio::test]
    async fn status_runs_in_the_project_and_uv_errors_become_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let solo = tmp.path().join("solo");
        let ok = FakeRunner::new().on(
            &["sync", "--dry-run"],
            FakeResponse::ok(include_str!(
                "../../tests/fixtures/0.13.13/project/sync_dry_run_env_outdated.json"
            )),
        );
        let core = core_with(ok, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let s = core
            .get_project_status(solo.to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(
            (s.lock, s.env),
            (LockStatus::UpToDate, EnvStatus::OutOfSync)
        );

        let failing = FakeRunner::new().on(
            &["sync", "--dry-run"],
            FakeResponse::fail(1, "error: No solution found when resolving dependencies"),
        );
        let core = core_with(failing, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let s = core
            .get_project_status(solo.to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(s.lock, LockStatus::Unknown);
        assert!(s.error.unwrap().contains("No solution"));
    }

    #[tokio::test]
    async fn operations_run_in_the_project_and_lock_the_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let runner = FakeRunner::new().on(&[], FakeResponse::ok(""));
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let member = tmp.path().join("ws/packages/a");
        let root = tmp.path().join("ws");

        let op = core.project_sync(member.to_str().unwrap()).await.unwrap();
        assert_eq!(op.kind, OpKind::ProjectSync);
        assert_eq!(
            op.resource,
            format!(
                "project:{}",
                crate::projects::path_key(&dunce::canonicalize(&root).unwrap())
            )
        );

        let dev = DepTarget {
            kind: DepKind::Group,
            name: "dev".into(),
        };
        let op = core
            .project_add(member.to_str().unwrap(), "pytest>=8", Some(&dev))
            .await
            .unwrap();
        assert!(
            op.command.ends_with("add \"pytest>=8\" --group dev"),
            "{}",
            op.command
        );
        assert_eq!(
            core.project_add_preview("pytest>=8", Some(&dev)).unwrap(),
            "uv add \"pytest>=8\" --group dev"
        );
        assert!(core.project_add_preview("--index-url=x", None).is_err());
        assert!(
            core.project_add(member.to_str().unwrap(), "--index-url=x", None)
                .await
                .is_err()
        );
        let op = core
            .project_remove(member.to_str().unwrap(), "six", None)
            .await
            .unwrap();
        assert!(op.command.ends_with("remove six"));
        assert!(
            core.project_remove(member.to_str().unwrap(), "a b", None)
                .await
                .is_err()
        );
        assert!(
            core.project_sync(tmp.path().to_str().unwrap())
                .await
                .is_err(),
            "not a project"
        );
    }

    #[tokio::test]
    async fn env_packages_come_from_the_workspace_venv() {
        let tmp = tempfile::tempdir().unwrap();
        layout(tmp.path());
        let runner = FakeRunner::new().on(
            &["pip", "list"],
            FakeResponse::ok(include_str!(
                "../../tests/fixtures/0.13.13/project/pip_list.json"
            )),
        );
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let pkgs = core
            .list_env_packages(tmp.path().join("ws/packages/a").to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(pkgs.len(), 2);
        // No .venv: empty, and uv isn't called.
        assert!(
            core.list_env_packages(tmp.path().join("solo").to_str().unwrap())
                .await
                .unwrap()
                .is_empty()
        );
    }

    // macOS has a single candidate (`open -a`), so the fallback chain is tested on Windows/Linux.
    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn terminal_falls_back_until_one_starts() {
        let tmp = tempfile::tempdir().unwrap();
        let runner = std::sync::Arc::new(
            FakeRunner::new()
                .then(FakeResponse::SpawnNotFound)
                .then(FakeResponse::ok("")),
        );
        let core = core_with_runner_arc(runner.clone(), EnvMap::new(), None);
        core.open_terminal(tmp.path().to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(
            runner.calls().len(),
            2,
            "first candidate missing, second started"
        );

        let none = std::sync::Arc::new(FakeRunner::new().on(&[], FakeResponse::SpawnNotFound));
        let core = core_with_runner_arc(none, EnvMap::new(), None);
        assert!(
            core.open_terminal(tmp.path().to_str().unwrap())
                .await
                .is_err()
        );
    }
}
