//! `Core`: the facade the Tauri layer calls. Wires runner, environment and services together.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use serde::Serialize;
use tokio::sync::OnceCell;

use crate::env::{self, EnvMap};
use crate::error::{AppError, AppResult};
use crate::runner::{CommandRunner, TokioRunner};
use crate::uv::install_method::{self, InstallMethod};
use crate::uv::{MINIMUM_UV_VERSION, Uv, locator, version};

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
}

pub struct Core {
    runner: Arc<dyn CommandRunner>,
    env: OnceCell<Arc<EnvMap>>,
    /// Captures the environment on first use. Replaceable for tests.
    env_source: Box<
        dyn Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = EnvMap> + Send>>
            + Send
            + Sync,
    >,
    uv_override: RwLock<Option<PathBuf>>,
}

impl Core {
    /// Production wiring: real processes, real user environment.
    pub fn new() -> Self {
        Self::with_parts(Arc::new(TokioRunner::new()), || Box::pin(env::capture()))
    }

    /// Test wiring: inject a runner and an environment source.
    pub fn with_parts<F>(runner: Arc<dyn CommandRunner>, env_source: F) -> Self
    where
        F: Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = EnvMap> + Send>>
            + Send
            + Sync
            + 'static,
    {
        Self {
            runner,
            env: OnceCell::new(),
            env_source: Box::new(env_source),
            uv_override: RwLock::new(None),
        }
    }

    pub fn set_uv_override(&self, path: Option<PathBuf>) {
        *self.uv_override.write().expect("uv_override lock poisoned") = path;
    }

    /// The user's effective environment (captured once, lazily).
    pub async fn env(&self) -> Arc<EnvMap> {
        self.env
            .get_or_init(|| async { Arc::new((self.env_source)().await) })
            .await
            .clone()
    }

    /// Locate uv in the effective environment.
    pub async fn uv(&self) -> AppResult<Uv> {
        let env = self.env().await;
        let override_path = self
            .uv_override
            .read()
            .expect("uv_override lock poisoned")
            .clone();
        let exe = locator::locate(override_path.as_deref(), &env).ok_or(AppError::UvNotFound)?;
        Ok(Uv::new(exe, env))
    }

    /// docs/IPC_CONTRACTS.md → `get_uv_status`. "uv missing" is a normal status, not an error.
    pub async fn uv_status(&self) -> AppResult<UvStatus> {
        let minimum_version = MINIMUM_UV_VERSION.to_string();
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
                });
            }
            Err(e) => return Err(e),
        };

        let out = uv.query(self.runner.as_ref(), version::ARGS).await?;
        let parsed = version::parse(&out.stdout)?;
        let method = install_method::detect(uv.exe());

        Ok(UvStatus {
            found: true,
            path: Some(uv.exe().display().to_string()),
            meets_minimum: version::meets_minimum(&parsed, &minimum_version),
            version: Some(parsed.version),
            install_method: method,
            minimum_version,
            update_supported: method.supports_self_update(),
        })
    }

    pub fn runner(&self) -> &dyn CommandRunner {
        self.runner.as_ref()
    }
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{FakeResponse, FakeRunner};

    fn core_with(runner: FakeRunner, uv_exe: Option<PathBuf>) -> Core {
        let core = Core::with_parts(Arc::new(runner), || Box::pin(async { EnvMap::new() }));
        core.set_uv_override(uv_exe);
        core
    }

    #[tokio::test]
    async fn reports_missing_uv_as_status() {
        // Empty env + an override that doesn't exist → not found.
        let core = core_with(
            FakeRunner::new(),
            Some(PathBuf::from("/definitely/missing/uv")),
        );
        let status = core.uv_status().await.unwrap();
        assert!(!status.found);
        assert_eq!(status.minimum_version, MINIMUM_UV_VERSION);
    }

    #[tokio::test]
    async fn reports_version_and_install_method() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join(if cfg!(windows) { "uv.exe" } else { "uv" });
        std::fs::write(&exe, b"").unwrap();

        let runner = FakeRunner::new().on(
            &version::ARGS,
            FakeResponse::ok(include_str!("../tests/fixtures/0.11.26/self_version.json")),
        );
        let status = core_with(runner, Some(exe)).uv_status().await.unwrap();
        assert!(status.found);
        assert_eq!(status.version.as_deref(), Some("0.11.26"));
        assert_eq!(status.install_method, InstallMethod::Standalone);
        assert!(status.update_supported);
        assert!(status.meets_minimum);
    }
}
