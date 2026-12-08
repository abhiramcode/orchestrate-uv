# CLAUDE.md: rules for AI coding agents

Cross-platform (Windows/macOS/Linux) Tauri 2 desktop app that manages the user's uv installation through a GUI.

## Before any task

1. Read `docs/ARCHITECTURE.md`. Then read the doc(s) for the area you touch:
   uv calls → `docs/UV_INTEGRATION.md`; commands/types → `docs/IPC_CONTRACTS.md`; UI → `docs/UI_DESIGN.md`;
   anything touching processes/files → `docs/SECURITY.md`; OS-specific code → `docs/PLATFORM_SUPPORT.md`.
2. Find the task in `docs/ROADMAP.md`. Do only that task. If the docs and the task conflict, stop and ask.
3. Search for existing helpers before writing new ones. Don't duplicate an abstraction.

## Hard rules

- All logic lives in `crates/uvd-core` (no tauri dependency). `src-tauri/src/commands/*` only translate and delegate.
- Only `runner/` spawns processes. Argument vectors only, never a shell. Never hard-code uv directories; ask uv.
- Only `uv/` knows uv CLI syntax and output formats. Prefer JSON output; text parsers need fixtures.
- Never write/delete inside uv's cache, Python or tool dirs, or user projects. Changes go through uv commands.
- Never add `tauri-plugin-shell` or `fs` plugin permissions for the frontend.
- **UI components come from the four libraries in `docs/UI_DESIGN.md`** (GitHub: agmmnn/tauri-ui → shadcn/ui,
  wanghaisheng/tiktoka-studio-app-tauri-ui (reference), palantir/blueprint, ant-design/ant-design). Follow its **component source map**:
  one library per need. Don't hand-roll a component a mapped library provides, and don't use a second library's version of an already-mapped
  component. Add shadcn components with `pnpm dlx shadcn@latest add <name>`. Import `antd` / `@blueprintjs/*` **only** inside
  `src/components/**` adapters. Features import from `@/components`. Icons are Lucide only. Colors/radius/fonts come from the
  tokens in `globals.css`. Never hard-code colors in components.
- No business logic in React components: data via `features/*/queries.ts` (TanStack Query) → `src/bindings.ts`.
- `src/bindings.ts` is generated. Never hand-edit it. Change the Rust types and rebuild.
- Every data view handles loading / empty / error / populated states.
- Every destructive action uses `ConfirmDialog` with a `CommandPreview`.
- New dependencies need a one-line justification in the PR/commit message. Prefer what's already in use.
- Keep cross-platform: any `#[cfg(windows)]` branch needs a `#[cfg(unix)]` counterpart, or a reason why not.

## Commands

- Dev: `pnpm tauri dev`
- Frontend checks: `pnpm format && pnpm check` (Biome, `tsc -b`, Vitest)
- Rust checks: `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
- `cargo test -p orchestrate-uv` regenerates `src/bindings.ts` (commit it). Toolchain lives on A: (`CARGO_HOME=A:\RustCWorkspace\cargo`, `RUSTUP_HOME=A:\RustCWorkspace\rustup`); never put build caches on C: (nearly full).
- Run all checks before saying a task is done. Report failures honestly.

## Tests

- Every core service has unit tests using `FakeRunner` and fixtures in `crates/uvd-core/tests/fixtures/<uv-version>/`.
- Frontend: Vitest + Testing Library with `@tauri-apps/api/mocks` (`mockIPC`).
