# Architecture

## Decisions (final for v0.1)

| Area            | Choice                                                                                                                                                                                                                                                                                                                                                     | Why                                                                                                        |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Shell           | **Tauri 2**                                                                                                                                                                                                                                                                                                                                                | Small binaries, uses the OS webview, Rust backend for process/filesystem work                              |
| Backend         | **Rust (stable)**, Tokio                                                                                                                                                                                                                                                                                                                                   | Same language as uv, good process control                                                                  |
| Frontend        | **React 19 + TypeScript (strict) + Vite**                                                                                                                                                                                                                                                                                                                  | Large ecosystem, and AI agents generate it reliably                                                        |
| Scaffold        | **[agmmnn/tauri-ui](https://github.com/agmmnn/tauri-ui)** (`create-tauri-ui`, Vite + React adapter)                                                                                                                                                                                                                                                        | Tauri 2 + shadcn/ui with desktop defaults already wired                                                    |
| Styling         | **Tailwind CSS v4** + cascade layers; Lucide icons                                                                                                                                                                                                                                                                                                         | Utilities can adjust any library component                                                                 |
| Components      | **shadcn/ui** (primary, via tauri-ui) + **[Ant Design v6](https://github.com/ant-design/ant-design)** (tables, data display) + **[Blueprint v6](https://github.com/palantir/blueprint)** (trees, hotkeys). [tiktoka-studio-app-tauri-ui](https://github.com/wanghaisheng/tiktoka-studio-app-tauri-ui) is a reference (Cargo size profile, window controls) | Each need has exactly one owner. See the component source map in `UI_DESIGN.md`                            |
| Server state    | **TanStack Query**                                                                                                                                                                                                                                                                                                                                         | Every piece of system data is "remote" (it lives in uv)                                                    |
| Client state    | **Zustand** (small, UI-only: theme, panels, activity list)                                                                                                                                                                                                                                                                                                 |                                                                                                            |
| Tables          | **antd `Table`** wrapped as `DataTable` (virtual scroll for long lists)                                                                                                                                                                                                                                                                                    | Sorting/filtering/virtualisation built in, so no TanStack Table is needed                                  |
| Routing         | **React Router** (library mode, ~7 routes)                                                                                                                                                                                                                                                                                                                 |                                                                                                            |
| IPC types       | **tauri-specta + specta**: TS bindings generated from Rust                                                                                                                                                                                                                                                                                                 | One source of truth for contracts, so AI agents can't drift                                                |
| App storage     | **JSON files** in the app config/data dir (serde) behind a `Store` trait                                                                                                                                                                                                                                                                                   | v0.1 has ~3 small collections; SQLite adds weight for nothing. Revisit if operation history needs querying |
| Logging         | `tracing` + `tauri-plugin-log` (rotating file in app log dir)                                                                                                                                                                                                                                                                                              |                                                                                                            |
| Lint/format     | **Biome** (TS), **rustfmt + clippy** (Rust)                                                                                                                                                                                                                                                                                                                |                                                                                                            |
| Package manager | **pnpm**                                                                                                                                                                                                                                                                                                                                                   |                                                                                                            |
| Tests           | Rust unit tests with golden-file fixtures; **Vitest** + Testing Library with mocked IPC                                                                                                                                                                                                                                                                    | Tauri WebDriver e2e doesn't support macOS, so it's deferred                                                |
| Window          | Native decorations (no custom title bar in v0.1)                                                                                                                                                                                                                                                                                                           | Avoids cross-platform title-bar bugs                                                                       |

Rejected: Electron (size), separate Python backend (pointless, since uv is the engine), SQLite in v0.1,
a monorepo with `apps/` (there is only one app), `tauri-plugin-shell` exposed to the frontend (security),
TanStack Table (antd `Table` covers it), `@ant-design/icons` / Blueprint icons in app code (Lucide only),
using antd or Blueprint versions of components shadcn already provides (buttons, dialogs, menus, tabs, toasts).

## Release profile (from the tiktoka-studio / tauri-ui size-optimised template)

```toml
[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
strip = true
# NOT panic = "abort" (the template has it): a panic in one background task must not kill the whole app.
```

## Repository layout

```text
orchestrate-uv/
├── CLAUDE.md                  # rules for AI coding agents (read first)
├── docs/                      # these specs
├── package.json  pnpm-lock.yaml  biome.json  vite.config.ts  tsconfig.json
├── src/                       # React frontend
│   ├── main.tsx  App.tsx  routes.tsx
│   ├── bindings.ts            # GENERATED by tauri-specta. Never edit by hand
│   ├── lib/                   # ipc wrappers, query keys, formatters (bytes, dates, paths)
│   ├── components/ui/         # shadcn components (generated, then owned)
│   ├── components/            # app components + ADAPTERS over antd/Blueprint (DataTable, DetailList, StatGroup, TreeView,
│   │                          #   ResultPanel, EmptyState, ErrorState, hotkeys/, ConfirmDialog, CommandPreview, PageHeader, PathText)
│   │                          #   antd / @blueprintjs imports are allowed ONLY under src/components/**
│   ├── theme/                 # antd-theme.ts, blueprint-overrides.css, ThemeBridge.tsx (sync shadcn/antd/Blueprint dark mode)
│   ├── features/
│   │   ├── overview/  python/  tools/  cache/  projects/  settings/  activity/
│   │   │   └── each: <Feature>Page.tsx, components/, queries.ts (TanStack hooks), index.ts
│   ├── stores/                # zustand stores (ui.ts, activity.ts)
│   └── styles/globals.css
├── src-tauri/                 # Tauri app crate: thin layer
│   ├── Cargo.toml  tauri.conf.json  capabilities/default.json  icons/
│   └── src/
│       ├── main.rs  lib.rs    # builder, plugin setup, specta export
│       ├── commands/          # #[tauri::command] fns, one file per feature. ONLY translate & delegate
│       ├── state.rs           # AppState { core: Arc<Core> }
│       └── events.rs          # bridge core OperationEvents -> Tauri events
└── crates/
    └── uvd-core/              # pure Rust library, NO tauri dependency. All logic lives here
        └── src/
            ├── lib.rs  error.rs  core.rs        # Core = facade wiring services
            ├── runner/        # CommandRunner trait, TokioRunner, FakeRunner (tests), cancellation, process-tree kill
            ├── env/           # login-shell env capture (mac/linux), effective env for uv
            ├── uv/            # UvLocator, UvVersion, capability gates, arg builders, output parsers
            ├── python/        # service + models
            ├── tools/         # service + models (reads uv-receipt.toml)
            ├── cache/         # service + models (size, prune, clean, read-only breakdown)
            ├── projects/      # discovery scanner, pyproject/uv.lock parsing, service
            ├── config/        # uv.toml read/write (user-level only), settings provenance
            ├── operations/    # OperationManager: queue, per-resource locks, event stream, history ring buffer
            ├── store/         # Store trait + JsonStore (atomic write: temp file + rename)
            └── platform/      # open folder, open terminal, path helpers per OS
        └── tests/fixtures/<uv-version>/*.txt|json   # captured real uv outputs
```

Cargo workspace root at the repo root: `members = ["src-tauri", "crates/uvd-core"]`.

## Layering rules

```
React feature page ──► queries.ts (TanStack) ──► bindings.ts (generated) ──► Tauri command
     ──► uvd-core service ──► uv module (arg builder + parser) ──► CommandRunner ──► uv process
```

1. **Frontend** renders state and calls generated commands. No business logic, no path manipulation, no command strings.
2. **Tauri commands** take typed args, call one `Core` method, map the error. ≤ 15 lines each.
3. **uvd-core services** hold the logic and are testable with `FakeRunner` and temp dirs.
4. **uv module** is the only place that knows uv argument syntax and output formats.
5. **CommandRunner** is the only place that spawns processes.

## Operations model (long-running and mutating actions)

Everything that changes the system is an **Operation**:

```rust
struct Operation { id: OpId, kind: OpKind, target: OpTarget, command_preview: String,
                   status: OpStatus /* Queued|Running|Succeeded|Failed|Cancelled */,
                   started_at, finished_at, exit_code: Option<i32> }
```

- A command like `python_install(version)` returns an `OpId` right away. Output lines, status
  changes, and completion go out as Tauri events (`op://event`), each carrying the `OpId`.
- The **Activity panel** subscribes to these events globally, so any page can start an op and the user sees it everywhere.
- **Concurrency**: one mutating op per _resource key_ at a time (`python`, `tools`, `cache`,
  `project:<path>`). Others queue. Read-only queries never queue. uv's own file locks are a second layer of safety.
- **Cancellation**: kill the whole process tree (Windows job object / Unix process group). Cache
  clean/prune is marked non-cancellable in the UI.
- When an op finishes, the frontend invalidates the related TanStack query keys (mapping table in `src/lib/invalidation.ts`).
- History: last 200 ops kept in memory and saved to `history.json` (output truncated to the last 500 lines each).

## Read model (queries)

Read commands (`get_uv_status`, `list_pythons`, …) run uv with a timeout (default 30 s), parse the
output, and return typed data. The frontend caches them with TanStack Query (`staleTime` 30 s,
refetch on window focus). No polling.

## App storage (JSON, in Tauri's `app_config_dir` / `app_data_dir`)

- `settings.json`: theme, uv path override, terminal preference, scan depth, exclusions.
- `projects.json`: watched root folders and pinned projects (paths plus last-seen metadata used only for instant first paint).
- `history.json`: operation history ring buffer.
  Each file has a `version` field. Migrations are simple functions in `store/`.

## Startup sequence

1. Show the window with the shell plus skeletons (no blocking work before first paint).
2. Backend: capture the environment (login-shell env on macOS/Linux), locate uv, read its version, compute capabilities.
3. Frontend queries `get_uv_status`. If uv is missing or too old, show the onboarding screen; otherwise show Overview.
