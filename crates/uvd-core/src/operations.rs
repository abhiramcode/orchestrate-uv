//! Operations: every action that changes the system (docs/ARCHITECTURE.md → Operations model).
//!
//! - `start` returns immediately with a `Queued` operation; work happens on a background task.
//! - One mutating operation per *resource key* at a time (`uv`, `python`, `tools`, `cache`,
//!   `project:<path>`); others wait in line.
//! - Output is streamed as batched `OpEvent::Output` events (at most one per op every 50 ms).
//! - Cancellation kills the process tree (via the runner). Queued ops can be cancelled before they start.
//! - The last `HISTORY_LIMIT` operations (with the last `OUTPUT_LIMIT` lines each) persist to `history.json`.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::runner::{CommandRunner, CommandSpec, LineSink, RunError, Stream};
use crate::store::JsonStore;

pub const HISTORY_LIMIT: usize = 200;
pub const OUTPUT_LIMIT: usize = 500;
const FLUSH_INTERVAL: Duration = Duration::from_millis(50);

pub type OpId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum OpStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl OpStatus {
    pub fn is_finished(self) -> bool {
        matches!(
            self,
            OpStatus::Succeeded | OpStatus::Failed | OpStatus::Cancelled
        )
    }
}

/// What an operation does. The frontend uses this to decide which queries to refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum OpKind {
    UvSelfUpdate,
    UvInstall,
    PythonInstall,
    PythonUninstall,
    PythonPin,
    ToolInstall,
    ToolUpgrade,
    ToolUninstall,
    ToolUpdateShell,
    CachePrune,
    CacheClean,
    ProjectSync,
    ProjectLock,
    ProjectAdd,
    ProjectRemove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Operation {
    pub id: OpId,
    pub kind: OpKind,
    /// Plain-language title, e.g. "Update uv".
    pub title: String,
    /// The exact command line, for display.
    pub command: String,
    pub resource: String,
    pub status: OpStatus,
    pub cancellable: bool,
    /// Unix epoch milliseconds.
    pub queued_at: f64,
    pub started_at: Option<f64>,
    pub finished_at: Option<f64>,
    pub exit_code: Option<i32>,
    /// Failure reason when the process couldn't run or uv failed (stderr tail).
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OutputLine {
    pub stream: OutputStream,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum OutputStream {
    Stdout,
    Stderr,
}

impl From<Stream> for OutputStream {
    fn from(s: Stream) -> Self {
        match s {
            Stream::Stdout => OutputStream::Stdout,
            Stream::Stderr => OutputStream::Stderr,
        }
    }
}

/// Pushed to the UI (docs/IPC_CONTRACTS.md → Events).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum OpEvent {
    /// Sent on every status change (queued, running, finished). Carries the full operation.
    Updated { op: Operation },
    /// A batch of new output lines.
    Output { id: OpId, lines: Vec<OutputLine> },
}

pub type EventSink = Arc<dyn Fn(OpEvent) + Send + Sync>;

/// A request to run something as an operation. Built by services, never by the frontend.
pub struct OpRequest {
    pub kind: OpKind,
    pub title: String,
    pub resource: String,
    /// Commands run in order under one resource lock; the first failure stops the rest.
    /// Usually one; e.g. "install, then pin as default" is two.
    pub steps: Vec<CommandSpec>,
    pub cancellable: bool,
}

/// Shown to the user for a multi-step operation: `uv a && uv b`.
fn display_steps(steps: &[CommandSpec]) -> String {
    steps
        .iter()
        .map(CommandSpec::display)
        .collect::<Vec<_>>()
        .join(" && ")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    op: Operation,
    output: VecDeque<OutputLine>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct History {
    version: u32,
    records: Vec<Record>,
}

struct Inner {
    next_id: OpId,
    /// Newest last.
    records: VecDeque<Record>,
    tokens: HashMap<OpId, CancellationToken>,
}

pub struct OperationManager {
    runner: Arc<dyn CommandRunner>,
    sink: EventSink,
    inner: Mutex<Inner>,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    history: Option<JsonStore<History>>,
}

impl OperationManager {
    /// `history_path`: where to persist history (`None` = in memory only, for tests).
    pub fn new(
        runner: Arc<dyn CommandRunner>,
        sink: EventSink,
        history_path: Option<std::path::PathBuf>,
    ) -> Arc<Self> {
        let history = history_path.map(JsonStore::<History>::new);
        let mut records: VecDeque<Record> = history
            .as_ref()
            .map(|h| h.load().records.into())
            .unwrap_or_default();

        // Anything still queued/running belonged to a previous session that ended mid-operation.
        for rec in records.iter_mut() {
            if !rec.op.status.is_finished() {
                rec.op.status = OpStatus::Failed;
                rec.op.error =
                    Some("Interrupted: the app was closed while this was running.".into());
                rec.op.finished_at.get_or_insert(now_ms());
            }
        }
        while records.len() > HISTORY_LIMIT {
            records.pop_front();
        }
        let next_id = records.iter().map(|r| r.op.id).max().unwrap_or(0) + 1;

        Arc::new(Self {
            runner,
            sink,
            inner: Mutex::new(Inner {
                next_id,
                records,
                tokens: HashMap::new(),
            }),
            locks: Mutex::new(HashMap::new()),
            history,
        })
    }

    /// Queue an operation and start it in the background. Returns the queued operation.
    pub fn start(self: &Arc<Self>, req: OpRequest) -> Operation {
        let token = CancellationToken::new();
        let op = {
            let mut inner = self.inner.lock().expect("ops lock");
            let id = inner.next_id;
            inner.next_id += 1;
            let op = Operation {
                id,
                kind: req.kind,
                title: req.title,
                command: display_steps(&req.steps),
                resource: req.resource,
                status: OpStatus::Queued,
                cancellable: req.cancellable,
                queued_at: now_ms(),
                started_at: None,
                finished_at: None,
                exit_code: None,
                error: None,
            };
            inner.records.push_back(Record {
                op: op.clone(),
                output: VecDeque::new(),
            });
            while inner.records.len() > HISTORY_LIMIT {
                inner.records.pop_front();
            }
            inner.tokens.insert(id, token.clone());
            op
        };
        (self.sink)(OpEvent::Updated { op: op.clone() });

        let this = Arc::clone(self);
        let id = op.id;
        let resource = op.resource.clone();
        tokio::spawn(async move { this.run(id, resource, req.steps, token).await });
        op
    }

    /// Request cancellation. Queued ops are cancelled before they start.
    pub fn cancel(&self, id: OpId) -> AppResult<()> {
        let inner = self.inner.lock().expect("ops lock");
        let rec = inner
            .records
            .iter()
            .find(|r| r.op.id == id)
            .ok_or_else(|| AppError::InvalidInput {
                field: "id".into(),
                reason: format!("no operation with id {id}"),
            })?;
        if rec.op.status.is_finished() {
            return Ok(());
        }
        if !rec.op.cancellable && rec.op.status == OpStatus::Running {
            return Err(AppError::InvalidInput {
                field: "id".into(),
                reason: "this operation can't be stopped safely once it has started".into(),
            });
        }
        if let Some(token) = inner.tokens.get(&id) {
            token.cancel();
        }
        Ok(())
    }

    /// All known operations, newest first.
    pub fn list(&self) -> Vec<Operation> {
        let inner = self.inner.lock().expect("ops lock");
        inner.records.iter().rev().map(|r| r.op.clone()).collect()
    }

    pub fn get(&self, id: OpId) -> Option<Operation> {
        let inner = self.inner.lock().expect("ops lock");
        inner
            .records
            .iter()
            .find(|r| r.op.id == id)
            .map(|r| r.op.clone())
    }

    /// The retained output of one operation.
    pub fn log(&self, id: OpId) -> AppResult<Vec<OutputLine>> {
        let inner = self.inner.lock().expect("ops lock");
        inner
            .records
            .iter()
            .find(|r| r.op.id == id)
            .map(|r| r.output.iter().cloned().collect())
            .ok_or_else(|| AppError::InvalidInput {
                field: "id".into(),
                reason: format!("no operation with id {id}"),
            })
    }

    fn resource_lock(&self, resource: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.locks
            .lock()
            .expect("locks lock")
            .entry(resource.to_string())
            .or_default()
            .clone()
    }

    fn update(&self, id: OpId, f: impl FnOnce(&mut Operation)) -> Option<Operation> {
        let op = {
            let mut inner = self.inner.lock().expect("ops lock");
            let rec = inner.records.iter_mut().find(|r| r.op.id == id)?;
            f(&mut rec.op);
            rec.op.clone()
        };
        (self.sink)(OpEvent::Updated { op: op.clone() });
        Some(op)
    }

    fn append_output(&self, id: OpId, lines: Vec<OutputLine>) {
        if lines.is_empty() {
            return;
        }
        {
            let mut inner = self.inner.lock().expect("ops lock");
            if let Some(rec) = inner.records.iter_mut().find(|r| r.op.id == id) {
                rec.output.extend(lines.iter().cloned());
                while rec.output.len() > OUTPUT_LIMIT {
                    rec.output.pop_front();
                }
            }
        }
        (self.sink)(OpEvent::Output { id, lines });
    }

    async fn run(
        self: Arc<Self>,
        id: OpId,
        resource: String,
        steps: Vec<CommandSpec>,
        token: CancellationToken,
    ) {
        // Wait for our turn on this resource (or for cancellation while queued).
        let lock = self.resource_lock(&resource);
        // `biased`: if the lock frees up at the same moment we're cancelled, cancellation wins.
        let guard = tokio::select! {
            biased;
            _ = token.cancelled() => None,
            guard = lock.lock_owned() => Some(guard),
        };
        let Some(_guard) = guard.filter(|_| !token.is_cancelled()) else {
            self.finish(id, OpStatus::Cancelled, None, None);
            return;
        };

        self.update(id, |op| {
            op.status = OpStatus::Running;
            op.started_at = Some(now_ms());
            // Logs record commands and exit codes, never output (docs/SECURITY.md → Privacy).
            tracing::info!(id, command = %op.command, "operation started");
        });

        let multi = steps.len() > 1;
        let mut last_exit = None;
        for spec in steps {
            if multi {
                // Mark where each command starts in the combined log.
                self.append_output(
                    id,
                    vec![OutputLine {
                        stream: OutputStream::Stdout,
                        text: format!("$ {}", spec.display()),
                    }],
                );
            }
            match self.run_step(id, spec, &token).await {
                Ok(out) if out.success() => last_exit = out.exit_code,
                Ok(out) => {
                    let tail = out.stderr_tail(20);
                    let error = if tail.is_empty() { None } else { Some(tail) };
                    return self.finish(id, OpStatus::Failed, out.exit_code, error);
                }
                Err(RunError::Cancelled) => {
                    return self.finish(id, OpStatus::Cancelled, None, None);
                }
                Err(e) => return self.finish(id, OpStatus::Failed, None, Some(e.to_string())),
            }
            if token.is_cancelled() {
                return self.finish(id, OpStatus::Cancelled, last_exit, None);
            }
        }
        self.finish(id, OpStatus::Succeeded, last_exit, None);
    }

    /// Run one command, streaming its output in batches.
    async fn run_step(
        &self,
        id: OpId,
        spec: CommandSpec,
        token: &CancellationToken,
    ) -> Result<crate::runner::CommandOutput, RunError> {
        let buffer: Arc<Mutex<Vec<OutputLine>>> = Arc::default();
        let buf2 = buffer.clone();
        let line_sink: LineSink = Arc::new(move |stream, text| {
            buf2.lock().expect("buffer lock").push(OutputLine {
                stream: stream.into(),
                text: text.to_string(),
            });
        });

        let take =
            |b: &Mutex<Vec<OutputLine>>| std::mem::take(&mut *b.lock().expect("buffer lock"));
        let mut fut = self.runner.run(spec, token.clone(), Some(line_sink));
        let mut ticker = tokio::time::interval(FLUSH_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        let result = loop {
            tokio::select! {
                res = &mut fut => break res,
                _ = ticker.tick() => self.append_output(id, take(&buffer)),
            }
        };
        drop(fut);
        self.append_output(id, take(&buffer));
        result
    }

    fn finish(&self, id: OpId, status: OpStatus, exit_code: Option<i32>, error: Option<String>) {
        self.update(id, |op| {
            op.status = status;
            op.exit_code = exit_code;
            op.error = error;
            op.finished_at = Some(now_ms());
            tracing::info!(id, status = ?op.status, exit_code = ?op.exit_code, "operation finished");
        });
        self.inner.lock().expect("ops lock").tokens.remove(&id);
        self.persist();
    }

    fn persist(&self) {
        let Some(store) = &self.history else { return };
        let records: Vec<Record> = {
            let inner = self.inner.lock().expect("ops lock");
            inner.records.iter().cloned().collect()
        };
        if let Err(e) = store.save(&History {
            version: 1,
            records,
        }) {
            tracing::warn!(error = %e, "could not save operation history");
        }
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{FakeResponse, FakeRunner};

    fn collecting_sink() -> (EventSink, Arc<Mutex<Vec<OpEvent>>>) {
        let events: Arc<Mutex<Vec<OpEvent>>> = Arc::default();
        let e2 = events.clone();
        (Arc::new(move |ev| e2.lock().unwrap().push(ev)), events)
    }

    fn request(resource: &str) -> OpRequest {
        OpRequest {
            kind: OpKind::UvSelfUpdate,
            title: "Update uv".into(),
            resource: resource.into(),
            steps: vec![CommandSpec::new("uv").args(["self", "update"])],
            cancellable: true,
        }
    }

    async fn wait_finished(mgr: &OperationManager, id: OpId) -> Operation {
        for _ in 0..200 {
            if let Some(op) = mgr.get(id).filter(|op| op.status.is_finished()) {
                return op;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("operation {id} did not finish");
    }

    #[tokio::test]
    async fn runs_to_success_and_streams_output() {
        let runner = Arc::new(FakeRunner::new().then(FakeResponse::Output(
            crate::runner::CommandOutput {
                exit_code: Some(0),
                stdout: "line 1\nline 2".into(),
                stderr: "info: updated".into(),
            },
        )));
        let (sink, events) = collecting_sink();
        let mgr = OperationManager::new(runner, sink, None);

        let queued = mgr.start(request("uv"));
        assert_eq!(queued.status, OpStatus::Queued);
        assert_eq!(queued.command, "uv self update");

        let done = wait_finished(&mgr, queued.id).await;
        assert_eq!(done.status, OpStatus::Succeeded);
        assert_eq!(done.exit_code, Some(0));
        assert!(done.started_at.is_some() && done.finished_at.is_some());

        let log = mgr.log(queued.id).unwrap();
        assert_eq!(log.len(), 3);
        assert!(log.contains(&OutputLine {
            stream: OutputStream::Stderr,
            text: "info: updated".into()
        }));

        let events = events.lock().unwrap();
        let statuses: Vec<OpStatus> = events
            .iter()
            .filter_map(|e| match e {
                OpEvent::Updated { op } => Some(op.status),
                _ => None,
            })
            .collect();
        assert_eq!(
            statuses,
            [OpStatus::Queued, OpStatus::Running, OpStatus::Succeeded]
        );
        assert!(events.iter().any(|e| matches!(e, OpEvent::Output { .. })));
    }

    fn two_steps() -> OpRequest {
        OpRequest {
            steps: vec![
                CommandSpec::new("uv").args(["python", "install", "3.13"]),
                CommandSpec::new("uv").args(["python", "pin", "--global", "3.13"]),
            ],
            ..request("python")
        }
    }

    #[tokio::test]
    async fn multi_step_runs_every_command_in_order() {
        let runner = Arc::new(
            FakeRunner::new()
                .then(FakeResponse::ok("installed"))
                .then(FakeResponse::ok("pinned")),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner.clone(), sink, None);

        let queued = mgr.start(two_steps());
        assert_eq!(
            queued.command,
            "uv python install 3.13 && uv python pin --global 3.13"
        );
        let done = wait_finished(&mgr, queued.id).await;
        assert_eq!(done.status, OpStatus::Succeeded);
        assert_eq!(runner.calls().len(), 2);

        let texts: Vec<String> = mgr
            .log(queued.id)
            .unwrap()
            .into_iter()
            .map(|l| l.text)
            .collect();
        assert_eq!(
            texts,
            [
                "$ uv python install 3.13",
                "installed",
                "$ uv python pin --global 3.13",
                "pinned"
            ]
        );
    }

    #[tokio::test]
    async fn multi_step_stops_at_first_failure() {
        let runner = Arc::new(
            FakeRunner::new()
                .then(FakeResponse::fail(1, "error: no download found"))
                .then(FakeResponse::ok("pinned")),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner.clone(), sink, None);
        let done = wait_finished(&mgr, mgr.start(two_steps()).id).await;
        assert_eq!(done.status, OpStatus::Failed);
        assert_eq!(done.error.as_deref(), Some("error: no download found"));
        assert_eq!(runner.calls().len(), 1, "the pin must not run");
    }

    #[tokio::test]
    async fn failure_keeps_exit_code_and_stderr() {
        let runner = Arc::new(
            FakeRunner::new().then(FakeResponse::fail(2, "error: self-update is not available")),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner, sink, None);
        let done = wait_finished(&mgr, mgr.start(request("uv")).id).await;
        assert_eq!(done.status, OpStatus::Failed);
        assert_eq!(done.exit_code, Some(2));
        assert_eq!(
            done.error.as_deref(),
            Some("error: self-update is not available")
        );
    }

    #[tokio::test]
    async fn same_resource_runs_one_at_a_time() {
        let runner = Arc::new(
            FakeRunner::new()
                .on(&[], FakeResponse::ok(""))
                .with_delay(Duration::from_millis(150)),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner, sink, None);

        let a = mgr.start(request("python"));
        let b = mgr.start(request("python"));
        let c = mgr.start(request("tools")); // different resource: runs in parallel with `a`

        tokio::time::sleep(Duration::from_millis(60)).await;
        assert_eq!(mgr.get(a.id).unwrap().status, OpStatus::Running);
        assert_eq!(mgr.get(b.id).unwrap().status, OpStatus::Queued);
        assert_eq!(mgr.get(c.id).unwrap().status, OpStatus::Running);

        let a_done = wait_finished(&mgr, a.id).await;
        let b_done = wait_finished(&mgr, b.id).await;
        assert!(b_done.started_at.unwrap() >= a_done.finished_at.unwrap());
    }

    #[tokio::test]
    async fn cancels_running_and_queued_operations() {
        let runner = Arc::new(
            FakeRunner::new()
                .on(&[], FakeResponse::ok(""))
                .with_delay(Duration::from_secs(30)),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner, sink, None);

        let running = mgr.start(request("uv"));
        let queued = mgr.start(request("uv"));
        tokio::time::sleep(Duration::from_millis(50)).await;

        mgr.cancel(queued.id).unwrap();
        mgr.cancel(running.id).unwrap();
        assert_eq!(
            wait_finished(&mgr, running.id).await.status,
            OpStatus::Cancelled
        );
        let q = wait_finished(&mgr, queued.id).await;
        assert_eq!(q.status, OpStatus::Cancelled);
        assert_eq!(
            q.started_at, None,
            "a queued op must not start after being cancelled"
        );
    }

    #[tokio::test]
    async fn non_cancellable_running_op_refuses_cancel() {
        let runner = Arc::new(
            FakeRunner::new()
                .on(&[], FakeResponse::ok(""))
                .with_delay(Duration::from_millis(300)),
        );
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner, sink, None);
        let mut req = request("cache");
        req.cancellable = false;
        let op = mgr.start(req);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(matches!(
            mgr.cancel(op.id),
            Err(AppError::InvalidInput { .. })
        ));
        assert_eq!(wait_finished(&mgr, op.id).await.status, OpStatus::Succeeded);
    }

    #[tokio::test]
    async fn history_persists_and_interrupted_ops_are_marked_failed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");

        let runner = Arc::new(FakeRunner::new().on(&[], FakeResponse::ok("done")));
        let (sink, _) = collecting_sink();
        let mgr = OperationManager::new(runner.clone(), sink.clone(), Some(path.clone()));
        let op = mgr.start(request("uv"));
        wait_finished(&mgr, op.id).await;

        // Simulate a crash mid-operation by writing a "running" record.
        let store = JsonStore::<History>::new(&path);
        let mut history = store.load();
        let mut stuck = history.records[0].clone();
        stuck.op.id = 99;
        stuck.op.status = OpStatus::Running;
        history.records.push(stuck);
        store.save(&history).unwrap();

        let reloaded = OperationManager::new(runner, sink, Some(path));
        let ops = reloaded.list();
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].id, 99);
        assert_eq!(ops[0].status, OpStatus::Failed);
        assert!(ops[0].error.as_deref().unwrap().contains("Interrupted"));
        assert_eq!(reloaded.log(op.id).unwrap()[0].text, "done");
        // New ids continue after the highest persisted one.
        assert_eq!(reloaded.start(request("uv")).id, 100);
    }
}
