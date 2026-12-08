//! uv integration. **The only module that knows uv's CLI syntax and output formats**
//! (docs/UV_INTEGRATION.md).

pub mod cache;
pub mod capabilities;
pub mod dirs;
pub mod install_method;
pub mod installer;
pub mod locator;
pub mod project;
pub mod python;
pub mod self_update;
pub mod tools;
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

/// Timeout for read-only queries that contact the package index (e.g. `uv tool list --outdated`).
pub const NETWORK_TIMEOUT: Duration = Duration::from_secs(120);

/// Timeout for read-only queries that walk a large directory (e.g. `uv cache size` on a multi-GB cache).
pub const DISK_TIMEOUT: Duration = Duration::from_secs(180);

/// Oldest uv version this app supports. Gate new features with capability checks, not this.
pub const MINIMUM_UV_VERSION: &str = "0.9.0";

/// `uv self update` (standalone installs only).
pub const SELF_UPDATE_ARGS: [&str; 2] = ["self", "update"];

/// What the user would type for an argument list (shown in confirm dialogs; global flags omitted).
/// Arguments with shell metacharacters are double-quoted so a copied command works in a terminal.
pub fn user_command<S: AsRef<str>>(args: &[S]) -> String {
    let mut out = String::from("uv");
    for arg in args {
        out.push(' ');
        out.push_str(&crate::runner::display_arg(arg.as_ref()));
    }
    out
}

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

    /// The working directory uv commands run in (the user's home). uv prints some paths relative to it.
    pub fn cwd(&self) -> Option<PathBuf> {
        home_dir(&self.env)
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
        self.query_with_timeout(runner, args, READ_TIMEOUT).await
    }

    pub async fn query_with_timeout<I, S>(
        &self,
        runner: &dyn CommandRunner,
        args: I,
        timeout: Duration,
    ) -> AppResult<CommandOutput>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let spec = self.command(args).timeout(timeout);
        run_checked(runner, spec, CancellationToken::new()).await
    }

    /// A read-only query run in `cwd` (project commands; docs/UV_INTEGRATION.md → Golden rules 6).
    pub async fn query_in<I, S>(
        &self,
        runner: &dyn CommandRunner,
        args: I,
        cwd: &Path,
        timeout: Duration,
    ) -> AppResult<CommandOutput>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let spec = self.command(args).cwd(cwd).timeout(timeout);
        run_checked(runner, spec, CancellationToken::new()).await
    }

    /// A query that prints one path (`uv tool dir`, `uv python find`, …). Relative output is resolved
    /// against uv's working directory. A failing query is `None` (optional context), other errors propagate.
    pub async fn query_path(
        &self,
        runner: &dyn CommandRunner,
        args: &[&str],
    ) -> AppResult<Option<PathBuf>> {
        match self.query(runner, args.iter().copied()).await {
            Ok(out) => Ok(python::parse_find(&out.stdout, self.cwd().as_deref())),
            Err(AppError::UvFailed { .. }) => Ok(None),
            Err(e) => Err(e),
        }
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
    fn user_command_quotes_shell_metacharacters() {
        assert_eq!(
            user_command(&["tool", "install", "black[d]>=24,<26", "--python", "3.12"]),
            "uv tool install \"black[d]>=24,<26\" --python 3.12"
        );
        assert_eq!(
            user_command(&["tool", "install", "ruff==0.8.0"]),
            "uv tool install ruff==0.8.0"
        );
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
