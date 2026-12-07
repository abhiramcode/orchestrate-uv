# uv Desktop: findings, decisions & implementation plan

*Prepared 2026-12-06. Builds on `.temp/ai-response.md`; the detailed specs are in `docs/` and `CLAUDE.md`.*

---

## 0. Progress log

**2026-12-07: Phase 0 done (CI written, not yet run); Phase 1 tasks 1.1–1.3 done, 1.7/1.8 partial.** Details in the status table of `docs/ROADMAP.md`.

- The app launches with `pnpm tauri dev` and the Overview shows the **real** uv from the Rust backend
  (uv 0.11.26, `C:\Users\abhid\.local\bin\uv.exe`, standalone), in dark mode following the OS.
- Checks: 28 Rust tests + 7 frontend tests pass; clippy has zero warnings (`-D warnings`); Biome and `tsc -b` are clean.
- The Rust toolchain now runs from `A:\RustCWorkspace\{cargo,rustup}`, the pnpm store is `A:\.pnpm-store`, and build output is `target/` on A:.

Deviations and findings during implementation:
- `create-tauri-ui` hard-requires **Bun**, so I used the planned fallback (create-tauri-app + shadcn CLI) and ported tauri-ui's batteries by hand.
- shadcn's CLI couldn't read the `@/` alias from a references-only `tsconfig.json`. The root tsconfig now also declares `paths`.
- tauri-specta is still RC: `tauri-specta =2.0.0-rc.29` + `specta =2.0.0-rc.28` + `specta-typescript 0.0.15` (pinned together).
- Raised MSRV to 1.92, because current Tauri (2.13) needs it.
- `uv cache size` is **experimental** in 0.11.x (prints a preview warning), so the Cache page must gate it.
- Blueprint pulls ~600 KB of lazily loaded icon chunks (loaded only when a Blueprint icon renders). Initial JS is 231 KB gzip (budget 350 KB).
- Added an `AppError::Timeout` variant (contracts updated).

How to run locally:
```powershell
pnpm install
pnpm tauri dev        # app window; use the "Kitchen sink" sidebar item (dev builds) to compare UI libraries
pnpm check            # Biome + tsc + Vitest
cargo test --workspace  # Rust tests (+ regenerates src/bindings.ts)
```

Next up: 1.4 settings store → 1.5 OperationManager → 1.6 op events → Activity drawer → Overview locations + onboarding.

---

## 1. TL;DR

- **Stack**: Tauri 2 + Rust (Tokio) backend, React 19 + TypeScript + Vite + Tailwind v4 frontend,
  TanStack Query, and **tauri-specta** to generate the TypeScript types from Rust. pnpm. Biome. This matches the earlier
  response, with a few changes listed in §3.
- **UI libraries** (updated 2026-12-06, see §3a): scaffold with **agmmnn/tauri-ui** (shadcn/ui = primary components),
  **Ant Design v6** for tables and data display, **Blueprint v6** for trees and hotkeys, and **tiktoka-studio-app-tauri-ui** as a reference.
  One library per UI need, enforced by a component source map and adapter components.
- **Core idea**: the app is a thin, transparent layer over the real `uv` CLI. uv stays the only source of truth.
  The app never touches uv's internal files directly.
- **The real hard problems** aren't the UI. They're: (1) running uv with *exactly the user's environment*,
  (2) parsing uv output that has no JSON, (3) process control on 3 OSes, (4) project discovery.
- **Build order**: Scaffold → Foundation → Python → Tools → Cache → Projects → Polish → Distribution
  (~6–8 weeks of part-time AI-assisted work to v0.1).
- **Toolchain status (re-checked 2026-12-06)**: ✅ everything needed is installed. Rust 1.100.1 (MSVC), VS 2022 C++ tools
  + Windows SDK 10.0.26100, pnpm 12.26.0 (installed by me), plus Node 22.16, Git, uv, WebView2. **Your C: drive has only ~1.5 GB free**. See §7 for how to keep build output off C:.

---

## 2. What I verified on your machine

I checked your uv install (0.11.26) directly instead of relying on memory:

| Finding | Why it matters |
|---|---|
| `uv python list --output-format json` gives rich JSON (key, version, path, arch, variant…) | The Python manager is easy and reliable |
| `uv self version --output-format json` exists | Clean version detection |
| `uv sync --dry-run --output-format json` and `uv version --output-format json` exist, but are marked `schema.version: "preview"` | Use them for project status, with tolerant parsing |
| `uv pip list --format json` exists | Installed packages in a project's `.venv` |
| `uv cache size` (raw bytes) and `uv cache dir` exist | Cache page is straightforward |
| **`uv tool list` has NO JSON output** | Read `<tool dir>/<tool>/uv-receipt.toml` files (structured TOML) plus a small text parser for versions |
| `uv workspace metadata` / `list` exist but are **experimental** | Parse `[tool.uv.workspace]` from pyproject ourselves; use these only behind a flag |
| **Your cache dir comes from the env var `UV_CACHE_DIR=A:\PythonWorkspace\uv_cache`**, Python dir `A:\PythonWorkspace\python_versions` | Proof that the app **must** run uv with the user's real environment and never assume default paths. On macOS/Linux, apps launched from the dock don't inherit shell env vars, so we capture the login-shell env at startup |
| No Rust, no MSVC Build Tools, no pnpm installed; Node 22.16, Git, WebView2 (v158) present | Install list in §7 |

---

## 3. Decisions, and where I differ from the earlier response

| Topic | Earlier response | **Decision** | Reason |
|---|---|---|---|
| Framework | Tauri 2 + React + TS + Rust | **Keep** | Right call for a lightweight system tool |
| Repo layout | Monorepo `apps/desktop/...` | **Single app at root** (`src/`, `src-tauri/`) + a Cargo workspace with **`crates/uvd-core`** (pure Rust, no Tauri) | There's only one app. Moving all logic into a Tauri-free crate makes it unit-testable and gives AI agents a hard boundary |
| Frontend↔backend types | "Typed commands" (unspecified) | **tauri-specta generates `src/bindings.ts` from Rust types** | Types are defined once and can't drift. This is the biggest guard against AI agents inventing mismatched contracts. (Check the current tauri-specta release at setup; fallback: `ts-rs` + a hand-written invoke wrapper) |
| Storage | SQLite | **JSON files** (settings, projects, history) behind a `Store` trait | v0.1 stores ~3 tiny collections. SQLite adds size and migration work for no benefit. Easy to swap later |
| Long-running ops | "tasks module" | **OperationManager**: every mutating action is an Operation with an ID, a per-resource queue, streamed output events, cancel (process-tree kill), and history | Powers the Activity panel and prevents two conflicting uv operations on the same thing |
| Changing cache/Python dirs | "supported configuration" | **Write `cache-dir` / `python-install-dir` to the user-level `uv.toml`** (with `toml_edit`, backup, diff preview). Warn when an env var overrides it. **Never move cache contents** | Cross-platform and uv-native, and avoids editing shell profiles or the registry |
| Per-package cache view | "inspect where feasible" | **Approximate, read-only walk** of cache buckets, behind a capability flag. Deletion only via `uv cache clean <pkg>` | The cache layout is internal to uv and can change. Hardlinks mean "freed" space can be smaller than shown, and the UI says so |
| Progress bars | "stream progress" | **Indeterminate spinner + live log lines** | uv draws progress bars only on a real terminal. We pass `--no-progress` and show line output instead of fake percentages |
| uv updates | n/a | **Detect install method** (standalone / brew / winget / pip / cargo). Only standalone installs get a "self update" button; others get the right instruction | `uv self update` fails for package-manager installs |
| Window chrome | n/a | **Native title bar** in v0.1 | Custom title bars cause a stream of per-OS bugs |
| E2E testing | Playwright | **Vitest + mocked IPC** for UI, **golden-file fixture tests** for uv parsers, plus a manual clean-VM checklist | Tauri's WebDriver e2e doesn't support macOS; fixtures catch the real risk (uv output changes) |
| Phase order | Python/Tools → Projects → Cache | **Python → Tools → Cache → Projects** | Cache is simpler and very valuable to general users ("why is my disk full?"). Projects is the largest and riskiest phase, so it comes after the foundation has been proven |
| Name | "uv Desktop" | **Working name only.** Add an "unofficial" disclaimer, no Astral logo, decide on the final name before public release | Avoid implying it's an official Astral product |

### 3a. UI libraries (added at your request)

| Library | GitHub | How we use it |
|---|---|---|
| **tauri-ui** | https://github.com/agmmnn/tauri-ui | **Scaffold** (`pnpm dlx create-tauri-ui@latest`, Vite/React adapter) and **primary components** via shadcn/ui + Radix: buttons, inputs, dialogs, menus, tabs, sidebar, toasts, command palette. Keep its theme provider, external-link guard and debug panel. shadcn's CSS variables are the single design-token source |
| **tiktoka-studio-app-tauri-ui** | https://github.com/wanghaisheng/tiktoka-studio-app-tauri-ui | A fork of an **older** tauri-ui snapshot (adds SvelteKit, nothing else new). **Reference only, no dependency**: borrow its size-optimised Cargo release profile and `tauri-controls` window buttons if we ever go custom-title-bar |
| **Ant Design v6** | https://github.com/ant-design/ant-design | **Data tables** (`Table`, virtual scroll; replaces TanStack Table), `Descriptions`, `Statistic`, `Result`, `Steps`, `Empty`. Themed from our tokens via `ConfigProvider` (dark/compact algorithms) and the antd-documented Tailwind integration (`StyleProvider layer` + `@layer`) |
| **Blueprint v6** | https://github.com/palantir/blueprint | Built for dense desktop UIs: **`Tree`** (projects navigator, dependency tree) and **`HotkeysProvider`/`useHotkeys`** (shortcuts + `?` help dialog). CSS imported into its own cascade layer, `bp6-dark` synced with our theme |

**My honest caveat.** Three component libraries (shadcn, antd, Blueprint) each have their own look and styling system.
Used naively, they would make the UI inconsistent and the app heavier. The docs prevent that with:
1. **A component source map** (`docs/UI_DESIGN.md`) that gives every UI need exactly **one** owning library. For example, no antd buttons and no Blueprint dialogs.
2. **Adapters**: antd/Blueprint can only be imported inside `src/components/**` (Biome lint rule). Features use `DataTable`, `TreeView`, etc.
3. **One token source**: shadcn CSS variables feed antd's theme and Blueprint's overrides, and `ThemeBridge` keeps light/dark in sync across all three.
4. **CSS layer order** `theme, base, blueprint, antd, components, utilities`, so Tailwind utilities always win.
5. **Lucide icons only**, lazy-loaded routes, and an initial JS budget of ≤ 350 KB gzip.
6. A Phase 0 **kitchen-sink page** to check visually that the libraries match before building features.

If you find later that antd or Blueprint adds little, the adapters let you drop it without touching feature code.

Unchanged from the earlier response: no Python backend, no reimplementing uv, no plugins/accounts/telemetry, separate Cache vs Environment-packages concepts, user-chosen project folders rather than full-disk scans.

---

## 4. Architecture in one picture

```
React page ─► features/*/queries.ts (TanStack Query) ─► src/bindings.ts (generated)
     │                                                        │ invoke / events
     ▼                                                        ▼
Activity drawer ◄── op://event ◄── src-tauri/commands/* (thin: translate + delegate)
                                                              │
                                                              ▼
                                   crates/uvd-core (all logic; no Tauri)
         python/ tools/ cache/ projects/ config/ ─► uv/ (arg builders + parsers + capabilities)
                     operations/ (queue, locks, history)  ─► runner/ (ONLY place that spawns processes)
                     env/ (user's effective environment)  store/ (JSON)  platform/ (open folder/terminal)
                                                              │
                                                              ▼
                                                     the user's real `uv` executable
```

Full detail: [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md).

---

## 5. Artifacts created (read these before coding)

| File | Contents |
|---|---|
| [CLAUDE.md](../CLAUDE.md) | Rules for AI coding agents: what to read, hard rules, check commands. Claude Code loads it automatically |
| [docs/PRODUCT.md](../docs/PRODUCT.md) | Vision, users, v0.1 goals, **non-goals**, success metrics, principles |
| [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) | Final stack table, folder layout, layering rules, operations model, storage, startup |
| [docs/UV_INTEGRATION.md](../docs/UV_INTEGRATION.md) | Exact uv commands per feature with output format (verified on 0.11.26), locating uv, install-method detection, files read vs written, cache rules, fixture workflow |
| [docs/IPC_CONTRACTS.md](../docs/IPC_CONTRACTS.md) | Every v0.1 Tauri command, event, error type and data model |
| [docs/UI_DESIGN.md](../docs/UI_DESIGN.md) | **UI libraries + component source map** (tauri-ui/shadcn, antd, Blueprint), adapter rule, theming bridge, CSS layers, layout, per-page spec, patterns, tokens |
| [docs/SECURITY.md](../docs/SECURITY.md) | Process/filesystem rules, input validation, Tauri capability lockdown, destructive-action list |
| [docs/PLATFORM_SUPPORT.md](../docs/PLATFORM_SUPPORT.md) | Per-OS bundles/signing, env capture, process kill, open-terminal logic, test matrix |
| [docs/ROADMAP.md](../docs/ROADMAP.md) | Phases broken into AI-session-sized tasks with exit criteria |

These are living documents. When a decision changes, update the doc first and then the code, and tell the AI agent to do the same.

---

## 6. Implementation plan

| Phase | What | Exit check | Est. |
|---|---|---|---|
| **0 Scaffold** | create-tauri-app, move to target layout, Cargo workspace, Tailwind+shadcn, Biome, tauri-specta `ping`, CI matrix (Win/mac/Linux) | Empty shell runs; CI green on 3 OSes | ½–1 day |
| **1 Foundation** | CommandRunner (no console window, streaming, timeout, tree-kill), env capture, uv locator/version/capabilities, JSON store, OperationManager, Tauri bridge + events, app shell (sidebar, Activity drawer, shared states/dialogs), Overview v1, Onboarding (uv missing/old) | Shows the correct uv version **and your real `A:\PythonWorkspace\uv_cache`**; `uv self update` runs as a live-logged op | ~1 wk |
| **2 Python** | list installed/downloads, managed vs system, default; install/uninstall/pin; UI | Install → set default → uninstall, all from the UI | 3–4 d |
| **3 Tools** | receipts + text parser, outdated; install/upgrade/uninstall; PATH check (`update-shell`); UI | ruff install/upgrade/uninstall | ~3 d |
| **4 Cache** | size/dir, prune, clean all/pkg, approximate breakdown, change cache dir via uv.toml | Numbers match `uv cache size` | ~3 d |
| **5 Projects** | folder scanner (workspace-aware), pyproject/uv.lock parsing, lock/sync status, sync/lock/add/remove, env packages, open folder/terminal | 3 projects incl. a workspace show correct status; add/remove dep works | 1.5–2 wk |
| **6 Polish** | command palette, shortcuts, filters, update badges, diagnostics, a11y | | ~1 wk |
| **7 Distribution** | tauri-action releases, signing, notarization, updater, clean-VM matrix, rename | Signed installers for 3 OSes | ~1 wk + cert wait |

### How to work with the AI agent
1. Do **one ROADMAP task per session** (e.g. "Do task 1.1 from docs/ROADMAP.md"). CLAUDE.md makes it read the right docs.
2. For backend tasks, ask for the core service + tests first, then the Tauri command, then the UI in a separate session.
3. After each task: run the checks, try it in `pnpm tauri dev`, commit. Small commits make bad AI output easy to revert.
4. Capture uv output fixtures early (Phase 1). They are your safety net when uv releases change output.
5. Initialise git now (`git init`) and push to GitHub so CI can run on macOS/Linux, which you can't test locally on Windows.

### Top risks & mitigations
| Risk | Mitigation |
|---|---|
| uv changes CLI/output between releases | JSON where possible, fixture tests per uv version, minimum-version gate, capability flags |
| Wrong environment → app shows a different cache/Python than the terminal | `env/` module + explicit test case with a custom `UV_CACHE_DIR` (your machine is the perfect test) |
| Can't test macOS/Linux locally | CI matrix from day 1; a Linux VM/WSL2 for occasional manual testing; borrow a Mac for pre-release |
| AI agent bloats the codebase | CLAUDE.md hard rules, generated bindings, one task per session, review diffs |
| macOS signing cost/complexity | Defer to Phase 7; ship unsigned betas to testers first |

---

## 7. Toolchain status & disk space (re-checked 2026-12-06)

| Tool | Status | Location |
|---|---|---|
| Rust 1.100.1 + cargo (stable, `x86_64-pc-windows-msvc`) | ✅ installed | `C:\Users\abhid\.cargo`, `C:\Users\abhid\.rustup` |
| MSVC C++ build tools + Windows SDK 10.0.26100 | ✅ installed (Visual Studio Community 2022, MSVC 14.44) | `C:\Program Files\Microsoft Visual Studio\2022\Community` |
| pnpm 12.26.0 | ✅ installed by me (`npm install -g pnpm`, ~10 MB) | `%APPDATA%\npm` |
| Node.js 22.16, Git 2.50, uv 0.11.26, WebView2 158 | ✅ already present | |

Nothing else is required. **Open a new terminal / restart VS Code** so `cargo` and `pnpm` are on PATH. (The session I
checked from had a stale PATH, but the binaries and your user PATH entry for `C:\Users\abhid\.cargo\bin` are correct.)

Sanity check in a new terminal:
```powershell
rustc --version; cargo --version; node --version; pnpm --version; uv --version
```

### Keeping C: free (only ~1.5 GB left; A: has ~7 GB)
The project lives on A:, so most build output already lands there:
- **Rust `target/`** (the biggest item, 2–5 GB for a Tauri app) → inside the project on **A:** ✅
- **pnpm store** → pnpm puts it on the *same drive as the project* (e.g. `A:\.pnpm-store`) because hardlinks can't cross drives ✅
- **Cargo crate downloads** (`~/.cargo/registry`, ~0.3–0.8 GB for Tauri's dependencies) → **C:** ⚠️
- **npm cache** (`%LOCALAPPDATA%\npm-cache`) → **C:** ⚠️ (small, since we use pnpm)
- `tauri build` downloads NSIS/WiX tools to `%LOCALAPPDATA%\tauri` (~50 MB) → C:

Recommended before Phase 0 (do it yourself; it changes your user environment):
1. Move Cargo's home to A:. Close VS Code and all terminals, then in PowerShell:
   ```powershell
   Move-Item "$env:USERPROFILE\.cargo" "A:\DevCache\cargo"
   [Environment]::SetEnvironmentVariable("CARGO_HOME", "A:\DevCache\cargo", "User")
   # then edit your user PATH: replace C:\Users\abhid\.cargo\bin with A:\DevCache\cargo\bin
   ```
   Optionally move `~/.rustup` (the toolchain itself, ~1–1.5 GB) the same way, using `RUSTUP_HOME`. That frees the most C: space.
2. `npm config set cache "A:\DevCache\npm-cache"`
3. Occasionally: `cargo clean` in old projects; `pnpm store prune`.

Recommended VS Code extensions: **rust-analyzer**, **Tauri**, **Tailwind CSS IntelliSense**, **Biome**, **Even Better TOML**, **CodeLLDB**.

Optional / later: **WSL2 + Ubuntu** for local Linux builds (several GB, so skip it and rely on CI unless you have space);
a **GitHub repo** for macOS/Linux CI builds; Phase 7 only: Apple Developer Program (US$99/yr), Azure Trusted Signing / SignPath.
**Do not install**: Bun (tauri-ui's default; we use pnpm), Python (uv manages it), Electron, Docker, a database.

Next step: **Phase 0, task 0.1** (scaffold with tauri-ui).
