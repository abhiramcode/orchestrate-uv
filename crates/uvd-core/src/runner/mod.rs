//! Process execution. **The only module allowed to spawn processes** (docs/SECURITY.md).
//!
//! - Argument vectors only, never a shell.
//! - Separate stdout/stderr capture with optional live line streaming.
//! - Timeouts and cancellation kill the whole process tree.
//! - Windows: no console window flashes (CREATE_NO_WINDOW).

mod fake;
mod tokio_runner;
mod tree_kill;

use std::ffi::OsString;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

pub use fake::{FakeResponse, FakeRunner};
pub use tokio_runner::TokioRunner;
pub use tokio_util::sync::CancellationToken;

use crate::env::EnvMap;

/// What to run. Built by the `uv` module; never from user-supplied strings.
#[derive(Debug, Clone)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: Option<PathBuf>,
    /// Full environment for the child (replaces the inherited one). `None` inherits.
    pub env: Option<Arc<EnvMap>>,
    /// Extra variables layered on top of `env`.
    pub extra_env: Vec<(OsString, OsString)>,
    pub timeout: Option<Duration>,
}

impl CommandSpec {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: None,
            env: None,
            extra_env: Vec::new(),
            timeout: None,
        }
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn env(mut self, env: Arc<EnvMap>) -> Self {
        self.env = Some(env);
        self
    }

    pub fn extra_env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.extra_env.push((key.into(), value.into()));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Human-readable command line for previews, logs and errors (never executed). Arguments are quoted
    /// like `display_arg`, so a copied command also works in a terminal.
    pub fn display(&self) -> String {
        // The last path segment on either separator (the same on every OS), minus a `.exe` suffix
        // only: `file_stem` would also cut `python3.11` down to `python3`.
        let full = self.program.to_string_lossy();
        let name = full.rsplit(['/', '\\']).next().unwrap_or(&full);
        let name = if name.len() > 4 && name.to_ascii_lowercase().ends_with(".exe") {
            &name[..name.len() - 4]
        } else {
            name
        };
        let mut out = name.to_owned();
        for arg in &self.args {
            out.push(' ');
            out.push_str(&display_arg(&arg.to_string_lossy()));
        }
        out
    }

    /// The argument list as plain strings (used by FakeRunner matching and logs).
    pub fn args_lossy(&self) -> Vec<String> {
        self.args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// Receives output lines as they arrive (for the Activity panel).
pub type LineSink = Arc<dyn Fn(Stream, &str) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Exit code; `None` if the process was killed by a signal.
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0)
    }

    /// The last `max_lines` lines of stderr, for error messages.
    pub fn stderr_tail(&self, max_lines: usize) -> String {
        let lines: Vec<&str> = self.stderr.lines().collect();
        let start = lines.len().saturating_sub(max_lines);
        lines[start..].join("\n")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("failed to start {program}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("I/O error while running the process: {0}")]
    Io(#[from] std::io::Error),
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    #[error("cancelled")]
    Cancelled,
}

/// One argument as shown to the user: plain when it only has characters no common shell treats specially,
/// otherwise double-quoted (inner quotes escaped). Display only; real calls pass argv entries unchanged.
pub fn display_arg(arg: &str) -> std::borrow::Cow<'_, str> {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.,/:@+=%".contains(c));
    if plain {
        arg.into()
    } else {
        format!("\"{}\"", arg.replace('"', "\\\"")).into()
    }
}

pub type RunFuture<'a> = Pin<Box<dyn Future<Output = Result<CommandOutput, RunError>> + Send + 'a>>;

/// Runs processes. `TokioRunner` in the app, `FakeRunner` in tests.
pub trait CommandRunner: Send + Sync {
    fn run<'a>(
        &'a self,
        spec: CommandSpec,
        cancel: CancellationToken,
        sink: Option<LineSink>,
    ) -> RunFuture<'a>;

    /// Start a program the user interacts with (a terminal window) and don't wait for it.
    /// No output is captured; it gets its own console / process group and outlives the app.
    fn launch(&self, spec: CommandSpec) -> Result<(), RunError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_quotes_arguments_with_spaces() {
        let spec = CommandSpec::new("/usr/bin/uv")
            .args(["add", "requests>=2", "--dev"])
            .arg("my dir");
        // Shell metacharacters are quoted too, so the shown command can be pasted into a terminal.
        assert_eq!(spec.display(), "uv add \"requests>=2\" --dev \"my dir\"");
    }

    #[test]
    fn display_strips_exe_extension() {
        let spec = CommandSpec::new(r"C:\Users\me\.local\bin\uv.EXE").arg("--version");
        assert_eq!(spec.display(), "uv --version");
        assert_eq!(CommandSpec::new("/home/me/.local/bin/uv").display(), "uv");
        assert_eq!(
            CommandSpec::new("/usr/bin/python3.11").display(),
            "python3.11"
        );
    }

    #[test]
    fn stderr_tail_keeps_last_lines() {
        let out = CommandOutput {
            exit_code: Some(1),
            stdout: String::new(),
            stderr: "a\nb\nc\nd".into(),
        };
        assert_eq!(out.stderr_tail(2), "c\nd");
        assert_eq!(out.stderr_tail(10), "a\nb\nc\nd");
    }
}
