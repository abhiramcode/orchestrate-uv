# Orchestrate uv

A desktop app for managing [uv](https://docs.astral.sh/uv/), the Python package and project manager: your
Python versions, command-line tools, cache and projects, in one window.

> **Unofficial.** Orchestrate uv is a community project. It is not made, affiliated with or endorsed by
> [Astral](https://astral.sh), the makers of uv.

Every change goes through uv itself. Before anything runs, the app shows you the exact `uv …` command, and the
Activity panel keeps its full output.

## What it does

| Page         | What you can do                                                                                                                                                |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Overview** | See uv's version and where it keeps everything (and which setting decided that). Update uv, or install it if it's missing.                                     |
| **Python**   | List installed Python versions, install new ones, make one the default, uninstall the ones uv installed.                                                       |
| **Tools**    | List tools installed with `uv tool`, see which have newer versions, install, upgrade or uninstall them, fix "command not found" (PATH).                        |
| **Cache**    | See how big uv's cache is and what takes the space, clean up leftovers from older uv versions, remove single packages, move the cache.                         |
| **Projects** | Add folders and see every uv project in them (workspaces included): lock and environment status, dependencies, installed packages, sync / lock / add / remove. |
| **Activity** | Every command the app ran, with its output, exit code and duration.                                                                                            |

Also: a command palette (<kbd>Ctrl</kbd>/<kbd>⌘</kbd>+<kbd>K</kbd>), keyboard shortcuts (<kbd>?</kbd> lists them),
light and dark themes, and a copyable debug report for bug reports.

## Screenshots

Coming with the first release.

## Install

Download the installer for your system from the [Releases page](https://github.com/abhiramcode/orchestrate-uv/releases):

| System  | File                                                   | Notes                                                        |
| ------- | ------------------------------------------------------ | ------------------------------------------------------------ |
| Windows | `Orchestrate uv_<version>_x64-setup.exe` (recommended) | Installs for your user only; no administrator rights needed. |
|         | `Orchestrate uv_<version>_x64_en-US.msi`               | For managed / all-users installs.                            |
| macOS   | `Orchestrate uv_<version>_universal.dmg`               | Apple silicon and Intel. macOS 11 or newer.                  |
| Linux   | `.AppImage`, `.deb` or `.rpm`                          | Needs WebKitGTK 4.1 (Ubuntu 22.04+, Fedora 38+, …).          |

**First launch of an unsigned build.** Early releases are not code-signed yet, so your system warns you once:

- **Windows:** SmartScreen says "Windows protected your PC". Choose **More info → Run anyway**.
- **macOS:** the app "can't be opened because Apple cannot check it". Open **System Settings → Privacy & Security**,
  scroll down and choose **Open Anyway** (or right-click the app → **Open**).
- **Linux (AppImage):** make it executable first: `chmod +x orchestrate-uv_*.AppImage`.

You don't need uv installed first: if it's missing, the Overview page offers to install it with Astral's official installer.

## How it treats your system

- **uv does the work.** The app never edits uv's cache, Python or tool folders, or your projects directly. Every
  change is a uv command, shown to you before it runs. The one exception is uv's own settings file (`uv.toml`),
  used to move the cache: the app shows a diff and keeps a backup.
- **Confirmation for anything that removes things** (uninstalling, cleaning the cache, removing a dependency).
- **No telemetry.** The app only contacts the internet through uv (installing, checking for updates) and, when you
  click "Check for updates" in Settings, GitHub Releases. Logs stay on your computer.

## Development

Requirements: [Rust](https://rustup.rs) (stable, see `rust-version` in `Cargo.toml`), [Node.js](https://nodejs.org) 22,
[pnpm](https://pnpm.io), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```sh
pnpm install
pnpm tauri dev          # run the app with hot reload

# checks (CI runs the same)
pnpm format && pnpm check                                   # Biome, TypeScript, Vitest
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

`cargo test -p orchestrate-uv` regenerates `src/bindings.ts` (the typed frontend ↔ backend contract); commit it.

Layout:

- `crates/uvd-core`: all logic (no Tauri dependency): finding and running uv, parsing its output, operations.
- `src-tauri`: the desktop shell; IPC commands only translate and delegate to `uvd-core`.
- `src`: the React frontend (shadcn/ui, Ant Design tables, Blueprint tree and hotkeys).
- `docs/`: architecture, uv integration, IPC contracts, UI design, security, platform notes, roadmap,
  and [releasing](docs/RELEASING.md).

Before contributing, read [`CLAUDE.md`](CLAUDE.md) and [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): they hold
the rules every change follows (for example, only `runner/` starts processes, and only `uv/` knows uv's command syntax).

## License

[MIT](LICENSE)
