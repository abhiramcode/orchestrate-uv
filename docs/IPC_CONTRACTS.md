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

| Command                                    | Returns                                                                                                                                  |
| ------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `get_uv_status()`                          | `UvStatus { found, path?, version?, installMethod, minimumVersion, meetsMinimum, updateSupported }` (capabilities: later)                |
| `get_overview()`                           | `Overview { uv: UvStatus, pythonCount, toolCount, projectCount, cacheBytes?: u64, dirs: UvDirs }`                                        |
| `get_uv_dirs()`                            | `UvDirs { cache, python, pythonBin, tool, toolBin }` with provenance: `{ path, source: "default"\|"env"\|"userConfig"\|"systemConfig" }` |
| `list_pythons()`                           | `PythonInstall[]`                                                                                                                        |
| `list_python_downloads(allVersions: bool)` | `PythonDownload[]`                                                                                                                       |
| `list_tools()`                             | `Tool[]`                                                                                                                                 |
| `list_outdated_tools()`                    | `{ name, current, latest }[]`                                                                                                            |
| `get_cache_summary()`                      | `CacheSummary { dir, totalBytes }`                                                                                                       |
| `get_cache_breakdown()`                    | `CacheBreakdown { approximate: true, entries: { package, bytes }[] } \| unavailable`                                                     |
| `list_projects()`                          | `ProjectSummary[]` (from store + cheap file reads; no uv spawn)                                                                          |
| `get_project(path)`                        | `ProjectDetail` (spawns `uv lock --check`, `uv sync --dry-run`)                                                                          |
| `list_env_packages(projectPath)`           | `{ name, version }[]`                                                                                                                    |
| `get_settings()`                           | `AppSettings`                                                                                                                            |
| `get_uv_config()`                          | `UvConfigView { userFile?, systemFile?, effective: { key, value, source }[] }`                                                           |
| `list_operations()`                        | `Operation[]` (history)                                                                                                                  |

## Mutating commands (return `OpId` right away; progress via events)

`python_install(request, setDefault)`, `python_uninstall(key)`, `python_pin_global(version)`,
`tool_install(spec, python?)`, `tool_upgrade(name | all)`, `tool_uninstall(name)`,
`cache_prune()`, `cache_clean(packages: string[] /* empty = all */)`,
`project_sync(path)`, `project_lock(path)`, `project_add(path, requirement, group?)`, `project_remove(path, name, group?)`,
`uv_self_update()`, `uv_install()` (onboarding), `cancel_operation(id)`.

Non-op commands with side effects: `add_watch_root(path)`, `remove_watch_root(path)`, `add_project(path)`,
`remove_project(path)` (only forgets it, never deletes files), `rescan_projects()` (op), `update_settings(patch)`,
`set_uv_config_value(key, value)`, `open_path(path)`, `open_terminal(path)`, `pick_folder()` (dialog plugin).

## Events

`op://event` payload:

```rust
enum OpEvent {
  Queued   { op: Operation },
  Started  { id },
  Output   { id, stream: "stdout"|"stderr", line: String },   // batched: ≤ 1 emit / 50 ms per op
  Finished { id, status, exitCode, durationMs },
}
```

## Core models

```rust
struct PythonInstall { key: String, version: String, implementation: String, variant: String,
  arch: String, os: String, path: Option<String>, symlink: Option<String>,
  managed: bool,        // path is under `uv python dir`
  isDefault: bool }     // matches global pin / default executable
struct PythonDownload { key, version, implementation, variant, arch }
struct Tool { name, version, requirement: Option<String>, python: Option<String>,
  envPath: String, executables: { name, path }[] }
struct ProjectSummary { path, name: Option<String>, isWorkspaceRoot: bool, workspaceRoot: Option<String>,
  requiresPython: Option<String>, hasLock: bool, hasVenv: bool, lastOpenedAt: Option<String> }
struct ProjectDetail { summary: ProjectSummary, version: Option<String>, dependencies: Dep[],
  groups: { name, deps: Dep[] }[], lockStatus: "upToDate"|"outdated"|"missing"|"unknown",
  envStatus: "inSync"|"outOfSync"|"missing"|"unknown", venvPython: Option<String>, members: String[] }
struct Dep { name, specifier: Option<String>, locked: Option<String>, extras: String[], marker: Option<String> }
struct AppSettings { theme: "system"|"light"|"dark", uvPathOverride: Option<String>,
  terminal: Option<String>, scanMaxDepth: u8 /* default 4 */, scanExclude: String[] /* node_modules, .git, .venv, venv, __pycache__, target, dist, build */ }
```
