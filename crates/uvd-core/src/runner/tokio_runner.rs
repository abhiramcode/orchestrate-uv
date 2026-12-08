use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::task::JoinHandle;

use super::tree_kill::ProcessTree;
use super::{
    CancellationToken, CommandOutput, CommandRunner, CommandSpec, LineSink, RunError, RunFuture,
    Stream,
};

/// Real process runner backed by `tokio::process`.
#[derive(Debug, Default, Clone)]
pub struct TokioRunner;

impl TokioRunner {
    pub fn new() -> Self {
        Self
    }
}

impl CommandRunner for TokioRunner {
    fn run<'a>(
        &'a self,
        spec: CommandSpec,
        cancel: CancellationToken,
        sink: Option<LineSink>,
    ) -> RunFuture<'a> {
        Box::pin(run(spec, cancel, sink))
    }

    fn launch(&self, spec: CommandSpec) -> Result<(), RunError> {
        let mut cmd = std::process::Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }
        if let Some(env) = &spec.env {
            cmd.env_clear();
            cmd.envs(env.iter().map(|(k, v)| (k.as_os_str(), v.as_os_str())));
        }
        for (k, v) in &spec.extra_env {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // A visible console of its own (PowerShell fallback), detached from our process group.
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn().map_err(|source| RunError::Spawn {
            program: spec.program.display().to_string(),
            source,
        })?;
        // Reap it when it exits (no zombie on Unix); never block the caller.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

async fn run(
    spec: CommandSpec,
    cancel: CancellationToken,
    sink: Option<LineSink>,
) -> Result<CommandOutput, RunError> {
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    if let Some(env) = &spec.env {
        cmd.env_clear();
        cmd.envs(env.iter().map(|(k, v)| (k.as_os_str(), v.as_os_str())));
    }
    for (k, v) in &spec.extra_env {
        cmd.env(k, v);
    }

    #[cfg(windows)]
    {
        // Never flash a console window for child processes.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        // New process group, so cancellation can signal the whole tree.
        cmd.process_group(0);
    }

    let mut child = cmd.spawn().map_err(|source| RunError::Spawn {
        program: spec.program.display().to_string(),
        source,
    })?;
    let tree = ProcessTree::attach(&child);

    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let out_task = spawn_reader(stdout, Stream::Stdout, sink.clone());
    let err_task = spawn_reader(stderr, Stream::Stderr, sink);

    let timeout = async {
        match spec.timeout {
            Some(d) => tokio::time::sleep(d).await,
            None => std::future::pending::<()>().await,
        }
    };

    let status = tokio::select! {
        status = child.wait() => status?,
        _ = cancel.cancelled() => {
            tree.kill(&mut child).await;
            return Err(RunError::Cancelled);
        }
        _ = timeout => {
            tree.kill(&mut child).await;
            return Err(RunError::Timeout(spec.timeout.unwrap_or_default()));
        }
    };

    // The pipes close when the process exits; collect the rest of the output.
    let stdout = out_task.await.unwrap_or_default();
    let stderr = err_task.await.unwrap_or_default();

    Ok(CommandOutput {
        exit_code: status.code(),
        stdout,
        stderr,
    })
}

fn spawn_reader<R>(reader: R, stream: Stream, sink: Option<LineSink>) -> JoinHandle<String>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        let mut buf = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(sink) = &sink {
                sink(stream, &line);
            }
            buf.push_str(&line);
            buf.push('\n');
        }
        buf
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Tiny cross-platform child processes for tests only. (Production code never runs a shell.
    /// Windows has no standalone `echo`/`sleep` binaries, so the tests use cmd/PowerShell builtins.)
    fn echo_spec(text: &str) -> CommandSpec {
        if cfg!(windows) {
            CommandSpec::new("cmd.exe").args(["/D", "/C", "echo", text])
        } else {
            CommandSpec::new("/bin/echo").arg(text)
        }
    }

    fn sleep_spec(seconds: u32) -> CommandSpec {
        if cfg!(windows) {
            CommandSpec::new("powershell.exe").args([
                "-NoProfile".to_string(),
                "-Command".to_string(),
                format!("Start-Sleep -Seconds {seconds}"),
            ])
        } else {
            CommandSpec::new("/bin/sleep").arg(seconds.to_string())
        }
    }

    #[tokio::test]
    async fn captures_stdout_and_streams_lines() {
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen2 = seen.clone();
        let sink: LineSink = Arc::new(move |stream, line| {
            if stream == Stream::Stdout {
                seen2.lock().unwrap().push(line.to_string());
            }
        });
        let out = TokioRunner::new()
            .run(echo_spec("hello"), CancellationToken::new(), Some(sink))
            .await
            .unwrap();
        assert!(out.success());
        assert_eq!(out.stdout.trim(), "hello");
        assert_eq!(seen.lock().unwrap().as_slice(), ["hello"]);
    }

    #[tokio::test]
    async fn reports_spawn_failure() {
        let err = TokioRunner::new()
            .run(
                CommandSpec::new("definitely-not-a-real-program-uvd"),
                CancellationToken::new(),
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(err, RunError::Spawn { .. }));
    }

    #[tokio::test]
    async fn times_out() {
        let err = TokioRunner::new()
            .run(
                sleep_spec(30).timeout(Duration::from_millis(300)),
                CancellationToken::new(),
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(err, RunError::Timeout(_)));
    }

    #[tokio::test]
    async fn cancels() {
        let token = CancellationToken::new();
        let t2 = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            t2.cancel();
        });
        let started = std::time::Instant::now();
        let err = TokioRunner::new()
            .run(sleep_spec(30), token, None)
            .await
            .unwrap_err();
        assert!(matches!(err, RunError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
