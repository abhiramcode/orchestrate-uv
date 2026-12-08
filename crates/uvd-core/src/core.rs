//! `Core`: the facade the Tauri layer calls. Wires runner, environment, settings, operations and services.

mod cache;
mod diagnostics;
mod projects;
mod python;
mod tools;
mod uv_config;

pub use diagnostics::ShellInfo;
pub use uv_config::UvConfigSaved;

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

use serde::Serialize;

use crate::env::{self, EnvMap};
use crate::error::{AppError, AppResult};
use crate::operations::{
    EventSink, OpId, OpKind, OpRequest, Operation, OperationManager, OutputLine,
};
use crate::projects::ProjectsStore;
use crate::runner::{CommandRunner, TokioRunner};
use crate::settings::{AppSettings, SettingsPatch};
use crate::store::JsonStore;
use crate::uv::capabilities::Capabilities;
use crate::uv::dirs::{self, ConfigView, UvDirs};
use crate::uv::install_method::{self, InstallMethod};
use crate::uv::{
    MINIMUM_UV_VERSION, SELF_UPDATE_ARGS, Uv, installer, locator, user_command, version,
};

/// docs/IPC_CONTRACTS.md → `get_uv_status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UvStatus {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub install_method: InstallMethod,
    pub minimum_version: String,
    pub meets_minimum: bool,
    pub update_supported: bool,
    /// The command "Update uv" runs, as the user would type it (shown before running).
    pub update_command: String,
    /// Feature gates for this uv version (all false when uv is missing).
    pub capabilities: Capabilities,
    /// The exact command the onboarding "Install uv" button runs (shown before running).
    pub install_command: String,
}

/// Where the app keeps its own files (Tauri's app config / data dirs). `None` = in memory (tests).
#[derive(Debug, Clone)]
pub struct CorePaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

type EnvFuture = Pin<Box<dyn Future<Output = EnvMap> + Send>>;
type EnvSource = Box<dyn Fn() -> EnvFuture + Send + Sync>;

pub struct Core {
    runner: Arc<dyn CommandRunner>,
    env: tokio::sync::Mutex<Option<Arc<EnvMap>>>,
    env_source: EnvSource,
    settings: RwLock<AppSettings>,
    settings_store: Option<JsonStore<AppSettings>>,
    projects: RwLock<ProjectsStore>,
    projects_store: Option<JsonStore<ProjectsStore>>,
    ops: Arc<OperationManager>,
    /// The cache folder uv used before the user moved it in Settings (offered for cleaning).
    previous_cache_dir: std::sync::Mutex<Option<PathBuf>>,
}

impl Core {
    /// Production wiring: real processes, real user environment, files under `paths`.
    pub fn new(paths: CorePaths, sink: EventSink) -> Self {
        Self::with_parts(
            Arc::new(TokioRunner::new()),
            || Box::pin(env::capture()),
            Some(paths),
            sink,
        )
    }

    /// Test wiring: inject a runner, an environment source, optional paths and an event sink.
    pub fn with_parts<F>(
        runner: Arc<dyn CommandRunner>,
        env_source: F,
        paths: Option<CorePaths>,
        sink: EventSink,
    ) -> Self
    where
        F: Fn() -> EnvFuture + Send + Sync + 'static,
    {
        let settings_store = paths
            .as_ref()
            .map(|p| JsonStore::<AppSettings>::new(p.config_dir.join("settings.json")));
        let settings = settings_store
            .as_ref()
            .map(JsonStore::load)
            .unwrap_or_default();
        let projects_store = paths
            .as_ref()
            .map(|p| JsonStore::<ProjectsStore>::new(p.config_dir.join("projects.json")));
        let projects = projects_store
            .as_ref()
            .map(JsonStore::load)
            .unwrap_or_default();
        let ops = OperationManager::new(
            runner.clone(),
            sink,
            paths.as_ref().map(|p| p.data_dir.join("history.json")),
        );
        Self {
            runner,
            env: tokio::sync::Mutex::new(None),
            env_source: Box::new(env_source),
            settings: RwLock::new(settings),
            settings_store,
            projects: RwLock::new(projects),
            projects_store,
            ops,
            previous_cache_dir: std::sync::Mutex::new(None),
        }
    }

    // ---------------------------------------------------------------- environment & uv

    /// The user's effective environment (captured lazily, kept until [`Core::reload_env`]).
    pub async fn env(&self) -> Arc<EnvMap> {
        let mut env = self.env.lock().await;
        if env.is_none() {
            *env = Some(Arc::new((self.env_source)().await));
        }
        env.as_ref().expect("set above").clone()
    }

    /// Capture the environment again: picks up variables (PATH, UV_*) changed since the app
    /// started (docs/PLATFORM_SUPPORT.md → Environment capture). Operations already running keep
    /// the environment they started with.
    pub async fn reload_env(&self) {
        let fresh = Arc::new((self.env_source)().await);
        *self.env.lock().await = Some(fresh);
    }

    /// Locate uv in the effective environment (honouring the settings override).
    pub async fn uv(&self) -> AppResult<Uv> {
        let env = self.env().await;
        let override_path = self.settings().uv_path_override.map(PathBuf::from);
        let exe = locator::locate(override_path.as_deref(), &env).ok_or(AppError::UvNotFound)?;
        Ok(Uv::new(exe, env))
    }

    /// docs/IPC_CONTRACTS.md → `get_uv_status`. "uv missing" is a normal status, not an error.
    pub async fn uv_status(&self) -> AppResult<UvStatus> {
        let minimum_version = MINIMUM_UV_VERSION.to_string();
        let install_command = installer::install_command_display();
        let uv = match self.uv().await {
            Ok(uv) => uv,
            Err(AppError::UvNotFound) => {
                return Ok(UvStatus {
                    found: false,
                    path: None,
                    version: None,
                    install_method: InstallMethod::Unknown,
                    minimum_version,
                    meets_minimum: false,
                    update_supported: false,
                    install_command,
                    update_command: user_command(&SELF_UPDATE_ARGS),
                    capabilities: Capabilities::default(),
                });
            }
            Err(e) => return Err(e),
        };

        let out = uv.query(self.runner.as_ref(), version::ARGS).await?;
        let parsed = version::parse(&out.stdout)?;
        let method = install_method::detect(uv.exe());

        let capabilities = parsed
            .semver
            .as_ref()
            .map(Capabilities::for_version)
            .unwrap_or_default();
        Ok(UvStatus {
            found: true,
            capabilities,
            path: Some(uv.exe().display().to_string()),
            meets_minimum: version::meets_minimum(&parsed, &minimum_version),
            version: Some(parsed.version),
            install_method: method,
            minimum_version,
            update_supported: method.supports_self_update(),
            install_command,
            update_command: user_command(&SELF_UPDATE_ARGS),
        })
    }

    /// docs/IPC_CONTRACTS.md → `get_uv_dirs`. Each directory is asked from uv in parallel.
    pub async fn uv_dirs(&self) -> AppResult<UvDirs> {
        let uv = self.uv().await?;
        let env = self.env().await;
        let cfg = ConfigView::load(&env);
        let runner = self.runner.as_ref();

        let ask = |spec: &'static dirs::DirSpec| {
            let uv = &uv;
            let env = &env;
            let cfg = &cfg;
            async move {
                match uv.query(runner, spec.args.iter().copied()).await {
                    Ok(out) => Ok(dirs::locate(spec, &out.stdout, env, cfg)),
                    // A single failing query shouldn't hide the other locations.
                    Err(AppError::UvFailed { .. }) => Ok(None),
                    Err(e) => Err(e),
                }
            }
        };

        let (cache, python, python_bin, tool, tool_bin) = tokio::try_join!(
            ask(&dirs::CACHE),
            ask(&dirs::PYTHON),
            ask(&dirs::PYTHON_BIN),
            ask(&dirs::TOOL),
            ask(&dirs::TOOL_BIN),
        )?;
        Ok(UvDirs {
            cache,
            python,
            python_bin,
            tool,
            tool_bin,
        })
    }

    // ---------------------------------------------------------------- settings

    pub fn settings(&self) -> AppSettings {
        self.settings.read().expect("settings lock").clone()
    }

    pub fn update_settings(&self, patch: SettingsPatch) -> AppResult<AppSettings> {
        let mut guard = self.settings.write().expect("settings lock");
        let next = guard.apply(patch)?;
        if let Some(store) = &self.settings_store {
            store.save(&next)?;
        }
        *guard = next.clone();
        Ok(next)
    }

    // ---------------------------------------------------------------- operations

    pub fn list_operations(&self) -> Vec<Operation> {
        self.ops.list()
    }

    pub fn operation_log(&self, id: OpId) -> AppResult<Vec<OutputLine>> {
        self.ops.log(id)
    }

    pub fn cancel_operation(&self, id: OpId) -> AppResult<()> {
        self.ops.cancel(id)
    }

    /// `uv self update` as an Operation. Refused for package-manager installs, which can't self-update.
    pub async fn uv_self_update(&self) -> AppResult<Operation> {
        let uv = self.uv().await?;
        let method = install_method::detect(uv.exe());
        if !method.supports_self_update() {
            return Err(AppError::InvalidInput {
                field: "uv".into(),
                reason: format!(
                    "uv was installed with {method:?}; update it with that tool instead of `uv self update`"
                ),
            });
        }
        Ok(self.ops.start(OpRequest {
            kind: OpKind::UvSelfUpdate,
            title: "Update uv".into(),
            resource: "uv".into(),
            steps: vec![uv.command(SELF_UPDATE_ARGS)],
            cancellable: true,
        }))
    }

    /// Run the official uv installer (onboarding). Only allowed when uv is missing.
    pub async fn uv_install(&self) -> AppResult<Operation> {
        if self.uv().await.is_ok() {
            return Err(AppError::InvalidInput {
                field: "uv".into(),
                reason: "uv is already installed".into(),
            });
        }
        let user_env = self.env().await;
        let home_key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let home = env::get(user_env.as_ref(), home_key).map(PathBuf::from);
        let mut spec = installer::install_spec().env(user_env);
        if let Some(home) = home.filter(|h| h.is_dir()) {
            spec = spec.cwd(home);
        }
        Ok(self.ops.start(OpRequest {
            kind: OpKind::UvInstall,
            title: "Install uv".into(),
            resource: "uv".into(),
            steps: vec![spec],
            cancellable: true,
        }))
    }

    pub fn runner(&self) -> &dyn CommandRunner {
        self.runner.as_ref()
    }
}

/// Helpers shared by Core's tests (here and in child modules).
#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::runner::FakeRunner;

    pub(crate) fn noop_sink() -> EventSink {
        Arc::new(|_| {})
    }

    pub(crate) fn core_with(runner: FakeRunner, env: EnvMap, paths: Option<CorePaths>) -> Core {
        core_with_runner_arc(Arc::new(runner), env, paths)
    }

    /// Like `core_with`, keeping a handle on the runner to inspect its calls.
    pub(crate) fn core_with_runner_arc(
        runner: Arc<FakeRunner>,
        env: EnvMap,
        paths: Option<CorePaths>,
    ) -> Core {
        Core::with_parts(
            runner,
            move || {
                let env = env.clone();
                Box::pin(async move { env })
            },
            paths,
            noop_sink(),
        )
    }

    /// A fake standalone uv at `<tmp>/.local/bin/uv[.exe]`, used via the settings override.
    pub(crate) fn fake_uv(tmp: &std::path::Path) -> PathBuf {
        let bin = tmp.join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join(if cfg!(windows) { "uv.exe" } else { "uv" });
        std::fs::write(&exe, b"").unwrap();
        exe
    }

    pub(crate) fn with_override(core: &Core, exe: &std::path::Path) {
        core.update_settings(SettingsPatch {
            uv_path_override: Some(exe.display().to_string()),
            ..Default::default()
        })
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::operations::OpStatus;
    use crate::runner::{FakeResponse, FakeRunner};
    use std::time::Duration;

    #[tokio::test]
    async fn env_is_captured_once_until_reloaded() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let captures = Arc::new(AtomicUsize::new(0));
        let counter = captures.clone();
        let core = Core::with_parts(
            Arc::new(FakeRunner::new()),
            move || {
                let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
                Box::pin(async move { EnvMap::from([("CAPTURE".into(), n.to_string().into())]) })
            },
            None,
            noop_sink(),
        );
        let value = |env: Arc<EnvMap>| env.get(std::ffi::OsStr::new("CAPTURE")).cloned();
        assert_eq!(value(core.env().await), Some("1".into()));
        assert_eq!(value(core.env().await), Some("1".into()));
        core.reload_env().await;
        assert_eq!(value(core.env().await), Some("2".into()));
        assert_eq!(captures.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn reports_missing_uv_as_status() {
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        let status = core.uv_status().await.unwrap();
        assert!(!status.found);
        assert_eq!(status.minimum_version, MINIMUM_UV_VERSION);
        assert!(status.install_command.contains("astral.sh/uv/install"));
    }

    #[tokio::test]
    async fn reports_version_and_install_method() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let runner = FakeRunner::new().on(
            &version::ARGS,
            FakeResponse::ok(include_str!("../tests/fixtures/0.11.26/self_version.json")),
        );
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &exe);
        let status = core.uv_status().await.unwrap();
        assert!(status.found);
        assert_eq!(status.version.as_deref(), Some("0.11.26"));
        assert_eq!(status.install_method, InstallMethod::Standalone);
        assert!(status.update_supported);
        assert_eq!(status.update_command, "uv self update");
        assert!(status.meets_minimum);
    }

    #[tokio::test]
    async fn dirs_come_from_uv_with_provenance() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let runner = FakeRunner::new()
            .on(
                &["cache", "dir"],
                FakeResponse::ok("A:\\PythonWorkspace\\uv_cache\n"),
            )
            .on(
                &["python", "dir", "--bin"],
                FakeResponse::ok("C:\\Users\\me\\.local\\bin\n"),
            )
            .on(
                &["python", "dir"],
                FakeResponse::ok("A:\\PythonWorkspace\\python_versions\n"),
            )
            .on(
                &["tool", "dir", "--bin"],
                FakeResponse::ok("C:\\Users\\me\\.local\\bin\n"),
            )
            .on(&["tool", "dir"], FakeResponse::fail(2, "error: boom"));
        let mut env = EnvMap::new();
        env.insert(
            "UV_CACHE_DIR".into(),
            "A:\\PythonWorkspace\\uv_cache".into(),
        );
        let core = core_with(runner, env, None);
        with_override(&core, &exe);

        let dirs = core.uv_dirs().await.unwrap();
        let cache = dirs.cache.unwrap();
        assert_eq!(cache.path, "A:\\PythonWorkspace\\uv_cache");
        assert_eq!(cache.source, dirs::Provenance::Env);
        assert_eq!(dirs.python.unwrap().source, dirs::Provenance::Default);
        assert!(dirs.python_bin.is_some());
        assert!(
            dirs.tool.is_none(),
            "a failing query yields None, not an error"
        );
    }

    #[tokio::test]
    async fn settings_persist_across_restarts() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = CorePaths {
            config_dir: tmp.path().join("config"),
            data_dir: tmp.path().join("data"),
        };
        let core = core_with(FakeRunner::new(), EnvMap::new(), Some(paths.clone()));
        core.update_settings(SettingsPatch {
            scan_max_depth: Some(7),
            ..Default::default()
        })
        .unwrap();
        drop(core);
        let again = core_with(FakeRunner::new(), EnvMap::new(), Some(paths));
        assert_eq!(again.settings().scan_max_depth, 7);
    }

    #[tokio::test]
    async fn self_update_runs_as_operation() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let runner =
            FakeRunner::new().on(&["self", "update"], FakeResponse::ok("success: upgraded"));
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &exe);

        let op = core.uv_self_update().await.unwrap();
        assert_eq!(op.kind, OpKind::UvSelfUpdate);
        assert!(op.command.ends_with("self update"));
        for _ in 0..100 {
            if core.list_operations()[0].status == OpStatus::Succeeded {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("self update did not finish");
    }

    #[tokio::test]
    async fn self_update_refused_for_package_manager_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let brew = tmp.path().join("homebrew").join("bin");
        std::fs::create_dir_all(&brew).unwrap();
        let exe = brew.join(if cfg!(windows) { "uv.exe" } else { "uv" });
        std::fs::write(&exe, b"").unwrap();
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        with_override(&core, &exe);
        assert!(matches!(
            core.uv_self_update().await,
            Err(AppError::InvalidInput { .. })
        ));
    }

    #[tokio::test]
    async fn install_refused_when_uv_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        with_override(&core, &exe);
        assert!(matches!(
            core.uv_install().await,
            Err(AppError::InvalidInput { .. })
        ));
    }
}
