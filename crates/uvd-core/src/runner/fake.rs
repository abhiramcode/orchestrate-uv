use std::collections::VecDeque;
use std::sync::Mutex;

use super::{
    CancellationToken, CommandOutput, CommandRunner, CommandSpec, LineSink, RunError, RunFuture,
    Stream,
};

/// Canned response for `FakeRunner`.
#[derive(Debug, Clone)]
pub enum FakeResponse {
    Output(CommandOutput),
    SpawnNotFound,
    Timeout,
}

impl FakeResponse {
    pub fn ok(stdout: impl Into<String>) -> Self {
        FakeResponse::Output(CommandOutput {
            exit_code: Some(0),
            stdout: stdout.into(),
            stderr: String::new(),
        })
    }

    pub fn fail(exit_code: i32, stderr: impl Into<String>) -> Self {
        FakeResponse::Output(CommandOutput {
            exit_code: Some(exit_code),
            stdout: String::new(),
            stderr: stderr.into(),
        })
    }
}

struct Rule {
    /// Matches when the spec's args contain this sequence contiguously.
    args: Vec<String>,
    response: FakeResponse,
}

/// Test double for `CommandRunner`: returns canned responses and records every call.
#[derive(Default)]
pub struct FakeRunner {
    rules: Mutex<Vec<Rule>>,
    queue: Mutex<VecDeque<FakeResponse>>,
    calls: Mutex<Vec<CommandSpec>>,
    delay: Mutex<Option<std::time::Duration>>,
}

impl FakeRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Respond to any call whose args contain `args` (contiguously) with `response`.
    pub fn on(self, args: &[&str], response: FakeResponse) -> Self {
        self.rules.lock().unwrap().push(Rule {
            args: args.iter().map(|s| s.to_string()).collect(),
            response,
        });
        self
    }

    /// Respond to the next unmatched call with `response` (FIFO).
    pub fn then(self, response: FakeResponse) -> Self {
        self.queue.lock().unwrap().push_back(response);
        self
    }

    /// Make every call take `delay` (cancellation still interrupts it). For queueing/cancel tests.
    pub fn with_delay(self, delay: std::time::Duration) -> Self {
        *self.delay.lock().unwrap() = Some(delay);
        self
    }

    pub fn calls(&self) -> Vec<CommandSpec> {
        self.calls.lock().unwrap().clone()
    }

    fn respond(&self, spec: &CommandSpec) -> FakeResponse {
        let args = spec.args_lossy();
        let rules = self.rules.lock().unwrap();
        if let Some(rule) = rules.iter().find(|r| {
            r.args.is_empty() || args.windows(r.args.len()).any(|w| w == r.args.as_slice())
        }) {
            return rule.response.clone();
        }
        drop(rules);
        self.queue.lock().unwrap().pop_front().unwrap_or_else(|| {
            panic!(
                "FakeRunner: no response configured for `{}`",
                spec.display()
            )
        })
    }
}

impl CommandRunner for FakeRunner {
    fn launch(&self, spec: CommandSpec) -> Result<(), RunError> {
        self.calls.lock().unwrap().push(spec.clone());
        match self.respond(&spec) {
            FakeResponse::SpawnNotFound => Err(RunError::Spawn {
                program: spec.program.display().to_string(),
                source: std::io::Error::from(std::io::ErrorKind::NotFound),
            }),
            _ => Ok(()),
        }
    }

    fn run<'a>(
        &'a self,
        spec: CommandSpec,
        cancel: CancellationToken,
        sink: Option<LineSink>,
    ) -> RunFuture<'a> {
        Box::pin(async move {
            self.calls.lock().unwrap().push(spec.clone());
            if cancel.is_cancelled() {
                return Err(RunError::Cancelled);
            }
            let delay = *self.delay.lock().unwrap();
            if let Some(delay) = delay {
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = cancel.cancelled() => return Err(RunError::Cancelled),
                }
            }
            match self.respond(&spec) {
                FakeResponse::Output(out) => {
                    if let Some(sink) = sink {
                        out.stdout.lines().for_each(|l| sink(Stream::Stdout, l));
                        out.stderr.lines().for_each(|l| sink(Stream::Stderr, l));
                    }
                    Ok(out)
                }
                FakeResponse::SpawnNotFound => Err(RunError::Spawn {
                    program: spec.program.display().to_string(),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                }),
                FakeResponse::Timeout => Err(RunError::Timeout(spec.timeout.unwrap_or_default())),
            }
        })
    }
}
