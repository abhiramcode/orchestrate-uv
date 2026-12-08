# IPC contracts & data models

The Rust types are the source of truth. They derive `serde::Serialize/Deserialize` + `specta::Type`, and
`src/bindings.ts` is regenerated on every debug build. This file lists the **intended** v0.1 surface. Change it
here first, then in code.

Conventions: commands are `snake_case` (TS: `camelCase` via specta); fields are `camelCase` in TS
(`#[serde(rename_all = "camelCase")]`); paths travel as `String` (absolute, OS-native); sizes are `u64` bytes
(sent as `number`; safe below 2^53); timestamps are RFC 3339 strings.

## Errors

```rust
#[serde(tag = "code", rename_all = "camelCase")]
enum AppError {
  UvNotFound,
  UvTooOld { found: String, minimum: String },
  UvFailed { exitCode: Option<i32>, stderrTail: String, command: String },
  ParseFailed { what: String, detail: String },   // uv output we didn't understand
  InvalidInput { field: String, reason: String },
  NotFound { path: String },
  Io { path: Option<String>, message: String },
  Busy { resource: String },                        // only when queueing is impossible
  Timeout { command: String, seconds: u32 },
  Cancelled,
}
```
All commands return `Result<T, AppError>`. The frontend has one `ErrorState` component that renders each variant in plain language.

## Read commands (fast; no Operation)

| Command                                     | Returns                                                                                                                                                                                                                           |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_uv_status()`                           | `UvStatus { found, path?, version?, installMethod, minimumVersion, meetsMinimum, updateSupported, installCommand, updateCommand, capabilities: { cacheSize, cacheBreakdown, toolOutdated } }`                                     |
| `check_uv_update()`                         | `UvUpdateCheck { state: "upToDate"                                                                                                                                                                                                | "available" | "unknown", latest?, error? }` (`uv self update --dry-run`; standalone installs only, others are `unknown` without running anything; contacts GitHub) |
| `get_diagnostics()`                         | plain-text debug report (app/OS, uv status, locations with provenance, names of `UV_*` variables (never values), app settings summary, op counts). Shown before copying                                                           |
| `check_app_update()`                        | `AppUpdateCheck { state: "upToDate"                                                                                                                                                                                               | "available" | "notConfigured"                                                                                                                                      | "unknown", currentVersion, version?, notes?, error? }` (this app's update, GitHub Releases; only when the user asks) |
| `get_overview()`                            | `Overview { uv: UvStatus, pythonCount, toolCount, projectCount, cacheBytes?: u64, dirs: UvDirs }`                                                                                                                                 |
| `get_uv_dirs()`                             | `UvDirs { cache, python, pythonBin, tool, toolBin }` of `Location { path, source: "default"\|"env"\|"userConfig"\|"systemConfig", setBy?, configFile? }` (`null` if not reported)                                                 |
| `list_pythons()`                            | `PythonInstall[]`                                                                                                                                                                                                                 |
| `list_python_downloads(allVersions: bool)`  | `PythonDownload[]`                                                                                                                                                                                                                |
| `list_tools()`                              | `ToolsOverview { tools: Tool[], binDir?, binOnPath, updateShellCommand, upgradeAllCommand }`                                                                                                                                      |
| `list_outdated_tools()`                     | `OutdatedTool { name, current, latest }[]` (network; `[]` when `capabilities.toolOutdated` is false)                                                                                                                              |
| `get_cache_summary()`                       | `CacheSummary { totalBytes?, pruneCommand, cleanAllCommand }` (location comes from `get_uv_dirs`)                                                                                                                                 |
| `get_cache_breakdown()`                     | `{ status: "available", packages: { name, bytes, versions, removeCommand }[], other: { label, bytes }[], scannedBytes, staleBytes /* old-version buckets; freed by prune */ } \| { status: "unavailable", reason }` (approximate) |
| `preview_uv_config_change(key, value)`      | `UvConfigChange { path, createsFile, value, diff: { kind: "same"\|"added"\|"removed", text }[], backupPath?, overriddenBy?, configDisabled, base }` (writes nothing)                                                              |
| `list_projects()`                           | `ProjectsOverview { roots: { path, exists, projects: ProjectNode[], truncated }[], added: ProjectNode[] }`; `ProjectNode { summary, members: ProjectSummary[] }` (scans watched folders; files only, no uv spawn)                 |
| `get_project(path)`                         | `ProjectDetail { summary, groups: DepGroup[], members: ProjectSummary[] }` (files only)                                                                                                                                           |
| `get_project_status(path)`                  | `ProjectStatus { lock, env, changes: { name, version?, action }[], envPython?, error? }` (`uv sync --dry-run`; may contact the index; uv failures become `unknown` + `error`)                                                     |
| `list_env_packages(path)`                   | `{ name, version }[]` (the workspace root's `.venv` for members; `[]` without one)                                                                                                                                                |
| `preview_project_add(requirement, target?)` | the exact `uv add …` command (validates; writes nothing)                                                                                                                                                                          |
| `get_settings()`                            | `AppSettings`                                                                                                                                                                                                                     |
| `get_uv_config()`                           | `UvConfigView { userFile?, systemFile?, effective: { key, value, source }[] }`                                                                                                                                                    |
| `list_operations()`                         | `Operation[]` (history, newest first)                                                                                                                                                                                             |

## Mutating commands (return the queued `Operation` right away; progress via events)

`python_install(request, setDefault)` (one op: install, then `pin --global` if `setDefault`), `python_uninstall(key)` (uv-managed keys only), `python_pin_global(version)`,
`tool_install(spec, python?)`, `tool_upgrade(name?)` (null = `--all`), `tool_uninstall(name)` (must be listed by uv), `tool_update_shell()`,
`cache_prune()`, `cache_clean(packages: string[] /* empty = all */)`, `cache_clean_previous()` (the folder uv used before the last cache move),
`project_sync(path)`, `project_lock(path)`, `project_add(path, requirement, target?)`, `project_remove(path, name, target?)`
(`target` = `{ kind: "main"|"group"|"optional", name }`; null = main dependencies),
`uv_self_update()`, `uv_install()` (onboarding), `cancel_operation(id)`. `get_operation_log(id)` returns `OutputLine[]`.

Non-op commands with side effects: `add_watch_root(path)`, `remove_watch_root(path)`, `add_project(path)`,
`remove_project(path)` (only forgets it, never deletes files), `update_settings(patch)`,
`set_uv_config_value(key: "cacheDir", value, base)` → `UvConfigSaved { change, previousCacheDir?, cleanPreviousCommand? }`
(refused if uv.toml changed since the preview's `base`), `open_folder(path)` (absolute, existing, canonicalized folder, via the opener
plugin), `open_terminal(path)`, `open_log_folder()` (the app's own log dir), `reload_environment()` (captures PATH / UV_* again; docs/PLATFORM_SUPPORT.md), `install_app_update()` (after confirmation; restarts the app). Folder picking is the frontend's `@tauri-apps/plugin-dialog` `open` (`pickFolder()` in `ipc.ts`).

## Events

Typed event `opEventPayload` (wire name `op-event-payload`; `events.opEventPayload.listen` in `src/bindings.ts`):

```rust
#[serde(tag = "type", rename_all = "camelCase")]
enum OpEvent {
  Updated { op: Operation },                 // every status change: queued → running → succeeded|failed|cancelled
  Output  { id: OpId, lines: OutputLine[] }, // batched: ≤ 1 emit / 50 ms per op
}
struct Operation { id: u32, kind: OpKind, title, command /* as shown to the user */, resource,
  status: "queued"|"running"|"succeeded"|"failed"|"cancelled", cancellable: bool,
  queuedAt, startedAt?, finishedAt? /* epoch milliseconds (f64) */, exitCode?, error? }
struct OutputLine { stream: "stdout"|"stderr", text: String }
enum OpKind { UvSelfUpdate, UvInstall /* grows per phase; src/lib/invalidation.ts must map every kind */ }
```

## Core models

Byte counts are `u64` in Rust and plain JSON numbers (typed `number` in TS; exact up to 2^53).

```rust
struct PythonInstall { key: String /* uninstall target */, version: String, minor: String /* "3.12" */,
  implementation: String, variant: String /* default|freethreaded|debug… */, arch: String, os: String, libc: String,
  path: String /* absolute; the install's own dir when uv-managed */,
  aliases: String[] /* other paths to the same install: minor-version link dir, bin-dir executable */,
  managed: bool,        // lives under `uv python dir`
  isDefault: bool,      // what `uv python find --no-project` returns
  request: String,      // what "Make default" pins
  uninstallCommand: Option<String> } // for the confirm dialog; managed only
struct PythonDownload { key, version, minor, implementation, variant, arch, installed: bool,
  request: String /* "3.13.9", "3.14.2t" (free-threaded) or the key (PyPy, GraalPy…) */ }
// preview_python_install(request, setDefault) -> String: validates the request and returns the exact command(s).
struct Tool { name, version: Option<String> /* from `uv tool list` */,
  requirement: Option<String> /* "black[d]>=24" */, specifier: Option<String>, pinned: bool /* "==x": upgrade never moves it */,
  extras: String[], with: String[], pythonRequest: Option<String>, pythonVersion: Option<String> /* pyvenv.cfg */,
  envPath: Option<String>, executables: { name, path: Option<String> }[],
  problem: Option<String> /* no receipt, or uv doesn't list it */, upgradeCommand: String, uninstallCommand: String }
// preview_tool_install(spec, python?) -> String: validates and returns the exact command.
struct ProjectSummary { path, name: Option<String>, version: Option<String>, requiresPython: Option<String>,
  isWorkspaceRoot: bool, workspaceRoot: Option<String>, hasLock: bool, hasVenv: bool, venvPython: Option<String>,
  problem: Option<String> /* pyproject.toml unreadable */ }
struct DepGroup { kind: "main"|"group"|"optional", name /* "" for main */, deps: Dep[] }
struct Dep { name, specifier: Option<String>, extras: String[], marker: Option<String>, locked: Option<String>,
  requirement: String, removeCommand: Option<String> }
struct ProjectStatus { lock: "upToDate"|"outdated"|"missing"|"unknown", env: "inSync"|"outOfSync"|"missing"|"unknown",
  changes: PendingChange[], envPython: Option<String>, error: Option<String> }
struct AppSettings { version: u32, theme: "system"|"light"|"dark", uvPathOverride: Option<String>, autoOpenActivity: bool /* default true */,
  terminal: Option<String>, scanMaxDepth: u8 /* default 4 */, scanExclude: String[] /* node_modules, .git, .venv, venv, __pycache__, target, dist, build */ }
```
