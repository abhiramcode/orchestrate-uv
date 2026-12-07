//! uv integration. **The only module that knows uv's CLI syntax and output formats**
//! (docs/UV_INTEGRATION.md).

pub mod install_method;
pub mod locator;
pub mod version;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::env::EnvMap;
use crate::error::{AppError, AppResult};
use crate::runner::{CancellationToken, CommandOutput, CommandRunner, CommandSpec, RunError};

/// Default timeout for read-only uv queries (docs/SECURITY.md).
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Oldest uv version this app supports. Gate new features with capability checks, not this.
pub const MINIMUM_UV_VERSION: &str = "0.9.0";

/// A located uv executable plus the environment to run it with.
#[derive(Debug, Clone)]
pub struct Uv {
    exe: PathBuf,
    env: Arc<EnvMap>,
}

impl Uv {
    pub fn new(exe: PathBuf, env: Arc<EnvMap>) -> Self {
        Self { exe, env }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    /// Build a uv invocation with the global flags every call gets (UV_INTEGRATION.md → Golden rules).
    pub fn command<I, S>(&self, args: I) -> CommandSpec
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut spec = CommandSpec::new(&self.exe)
            .args(["--color", "never", "--no-progress"])
            .args(args)
            .env(self.env.clone())
            .extra_env("NO_COLOR", "1");
        if let Some(home) = home_dir(&self.env) {
            spec = spec.cwd(home);
        }
        spec
    }

    /// Run a read-only query with the default timeout and map failures to `AppError`.
    pub async fn query<I, S>(&self, runner: &dyn CommandRunner, args: I) -> AppResult<CommandOutput>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let spec = self.command(args).timeout(READ_TIMEOUT);
        run_checked(runner, spec, CancellationToken::new()).await
    }
}

/// Run a spec and turn non-zero exits and runner errors into `AppError`.
pub async fn run_checked(
    runner: &dyn CommandRunner,
    spec: CommandSpec,
    cancel: CancellationToken,
) -> AppResult<CommandOutput> {
    let display = spec.display();
    let timeout = spec.timeout;
    match runner.run(spec, cancel, None).await {
        Ok(out) if out.success() => Ok(out),
        Ok(out) => Err(AppError::UvFailed {
            exit_code: out.exit_code,
            stderr_tail: out.stderr_tail(40),
            command: display,
        }),
        Err(RunError::Spawn { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Err(AppError::UvNotFound)
        }
        Err(RunError::Spawn { program, source }) => Err(AppError::Io {
            path: Some(program),
            message: source.to_string(),
        }),
        Err(RunError::Io(err)) => Err(AppError::io(None, &err)),
        Err(RunError::Timeout(_)) => Err(AppError::Timeout {
            command: display,
            seconds: timeout.map(|d| d.as_secs() as u32).unwrap_or(0),
        }),
        Err(RunError::Cancelled) => Err(AppError::Cancelled),
    }
}

fn home_dir(env: &EnvMap) -> Option<PathBuf> {
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    crate::env::get(env, key)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{FakeResponse, FakeRunner};

    fn uv() -> Uv {
        Uv::new(PathBuf::from("uv"), Arc::new(EnvMap::new()))
    }

    #[test]
    fn adds_global_flags_and_no_color() {
        let spec = uv().command(["cache", "dir"]);
        assert_eq!(
            spec.args_lossy(),
            ["--color", "never", "--no-progress", "cache", "dir"]
        );
        assert!(
            spec.extra_env
                .iter()
                .any(|(k, v)| k == "NO_COLOR" && v == "1")
        );
    }

    #[tokio::test]
    async fn maps_nonzero_exit_to_uv_failed() {
        let runner = FakeRunner::new().on(&["cache", "dir"], FakeResponse::fail(2, "error: nope"));
        let err = uv().query(&runner, ["cache", "dir"]).await.unwrap_err();
        match err {
            AppError::UvFailed {
                exit_code,
                stderr_tail,
                command,
            } => {
                assert_eq!(exit_code, Some(2));
                assert_eq!(stderr_tail, "error: nope");
                assert_eq!(command, "uv --color never --no-progress cache dir");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[tokio::test]
    async fn maps_missing_executable_to_uv_not_found() {
        let runner = FakeRunner::new().then(FakeResponse::SpawnNotFound);
        assert_eq!(
            uv().query(&runner, ["--version"]).await.unwrap_err(),
            AppError::UvNotFound
        );
    }
}
