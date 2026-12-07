# Product: uv Desktop (working name)

> Working name. "uv" is an Astral project; before any public release, either get permission or pick a
> name that does not imply it is official (e.g. "Ultraviolet", "Venvy", "PyDock"). The app must say
> "Unofficial — not affiliated with Astral" in About, and must not use Astral's logo.

## One-line pitch

A lightweight desktop control center for everything uv manages on your computer: Python versions,
global tools, projects, and the cache, so you don't need to memorize CLI commands.

## Target users

1. **General users / learners**: they installed uv because a tutorial told them to. They don't know
   what's in their cache, which Pythons they have, or why their disk is full.
2. **Working Python developers**: they know uv and want a quick overview, cleanup, and one-click
   routine operations (sync, upgrade tools, prune cache).

The UI is written for group 1. Group 2 gets "Show command" and output panels.

## Goals (v0.1)

- See at a glance: uv version/location, managed Pythons, global tools, cache size, known projects.
- Install / uninstall Python versions. Set a global default Python version.
- Install / upgrade / uninstall global tools.
- See cache location and size, prune it, clean it fully or per package.
- Add project folders. See a project's Python requirement, dependencies, lock/env status. Run sync/lock/add/remove.
- See every operation the app runs (the exact uv command, live output, result) in an Activity panel.
- Behave exactly like the user's terminal `uv`: same executable, same env vars, same config files.

## Non-goals (v0.1)

- Re-implementing any uv functionality (resolution, installs, cache logic). uv stays the authority.
- Editing files inside uv's cache, Python, or tool directories directly. Ever.
- Code editor, notebook, or script runner features.
- Managing non-uv tools (conda, pyenv, pipx, Poetry). We may _display_ non-uv Pythons uv finds, but read-only.
- Accounts, cloud sync, telemetry, plugins, auto-start background daemon.
- Publishing packages, private index authentication UI (later).

## Success criteria for v0.1

- Installer ≤ 15 MB, idle RAM ≤ 150 MB, app shell visible ≤ 1 s after launch on a mid-range laptop.
- Every mutating action shows the uv command it will run, and destructive actions need confirmation.
- Works on clean Windows 11, macOS 14+, and Ubuntu 22.04+/Fedora 40+.
- Nothing in the UI needs terminal knowledge to understand.

## Product principles

1. **uv is the source of truth.** Query, don't cache, system state. Our own storage holds only user prefs and the list of project folders.
2. **Transparent.** Every action maps to a visible uv command.
3. **Safe by default.** Confirm destructive actions, never elevate privileges, never use `--force` silently.
4. **Calm UI.** Tables over cards, few colors, no decorative charts.
