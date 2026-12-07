# uv integration spec

Verified against **uv 0.11.26** (Windows, 2026-12). Re-verify every row when the minimum supported uv
version changes. Save real outputs as fixtures in `crates/uvd-core/tests/fixtures/<version>/`.

## Golden rules

1. Spawn `uv` directly with an argument vector. **Never** go through a shell, and never build command strings.
2. Always ask uv for its directories (`uv cache dir`, `uv python dir`, `uv tool dir`). **Never hard-code** default paths.
3. Prefer `--output-format json` / `--format json` wherever it exists. Parse text only where no JSON exists, and isolate each text parser in a single function with fixtures.
4. Global flags on every invocation: `--color never --no-progress`. Env: `NO_COLOR=1`. Don't add other env vars.
5. Pass the **user's effective environment** (see `env/`) so `UV_CACHE_DIR`, `UV_PYTHON_INSTALL_DIR`,
   `UV_TOOL_DIR`, index settings, etc. match the user's terminal. (The dev machine has
   `UV_CACHE_DIR=A:\PythonWorkspace\uv_cache`, so getting this wrong means showing the wrong cache.)
6. Set an explicit working directory: the project dir for project commands, the user's home dir otherwise.
7. Windows: spawn with `CREATE_NO_WINDOW` (0x08000000), or a console window will flash.
8. Capture stdout and stderr separately. uv writes human progress/info to **stderr** and data to **stdout**.
9. Never pass `--force` unless the user explicitly chose a "force" option in a second confirmation.
10. Exit code ≠ 0 → `AppError::UvFailed { code, stderr_tail }`. Show stderr in the UI as-is.

## Locating uv (`UvLocator`)

Order: (1) user override in settings → (2) `PATH` from the effective env (`which` crate) →
(3) known install locations: `~/.local/bin/uv[.exe]`, `~/.cargo/bin`, `/opt/homebrew/bin`,
`/usr/local/bin`, `%LOCALAPPDATA%\Microsoft\WinGet\Links`.
Then run `uv self version --output-format json` → `{package_name, version, commit_info, target_triple}`.

**Install method** (decides whether `uv self update` works), guessed from the canonical exe path:
`~/.local/bin` or `~/.cargo/bin` with an installer receipt → standalone (self update OK); `homebrew`/`Cellar`
→ brew; `WinGet` → winget; inside `site-packages`/`Scripts`/`pipx` → pip/pipx; else unknown.
For non-standalone installs, show the right upgrade instruction instead of a self-update button.

**Missing uv**: onboarding screen. Shows the official install command for the OS and a button that runs
it _after_ the user sees the exact command (PowerShell `irm https://astral.sh/uv/install.ps1 | iex`
on Windows, `curl -LsSf https://astral.sh/uv/install.sh | sh` otherwise; this is the one sanctioned shell
invocation), plus alternatives (winget/brew). Re-detect afterwards.

**Minimum supported version**: set in Phase 1 to the oldest minor that has every JSON output in the table below
(start with `0.9.0` and verify). Older → "please upgrade uv" screen. Feature-level gates live in `uv/capabilities.rs`.

## Command map

| Feature                            | Command                                                                                                                                      | Output                             | Parse                                                     |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- | --------------------------------------------------------- |
| Version                            | `uv self version --output-format json`                                                                                                       | JSON                               | serde                                                     |
| Update uv                          | `uv self update`                                                                                                                             | text (stderr)                      | exit code                                                 |
| Cache dir                          | `uv cache dir`                                                                                                                               | path on stdout                     | trim                                                      |
| Cache size                         | `uv cache size`                                                                                                                              | raw bytes on stdout                | u64                                                       |
| Prune cache                        | `uv cache prune`                                                                                                                             | text                               | exit code; show stderr summary                            |
| Clean cache (all / pkgs)           | `uv cache clean [PKG...]`                                                                                                                    | text                               | exit code                                                 |
| Python dir                         | `uv python dir` (+ `--bin`)                                                                                                                  | path                               | trim                                                      |
| List installed Pythons             | `uv python list --only-installed --output-format json`                                                                                       | JSON array                         | serde                                                     |
| List downloadable                  | `uv python list --only-downloads --output-format json` (`--all-versions` optional)                                                           | JSON                               | serde                                                     |
| Install Python                     | `uv python install <req> [--default]`                                                                                                        | text                               | exit code + stream                                        |
| Uninstall Python                   | `uv python uninstall <req>`                                                                                                                  | text                               | exit code                                                 |
| Global pin                         | `uv python pin --global <ver>`                                                                                                               | text                               | exit code                                                 |
| Tool dir                           | `uv tool dir` (+ `--bin`)                                                                                                                    | path                               | trim                                                      |
| List tools                         | read `<tool dir>/*/uv-receipt.toml` (TOML) **plus** `uv tool list --show-paths --show-version-specifiers --show-python` (text, **no JSON**)  | mixed                              | receipt = primary, text parser for version                |
| Outdated tools                     | `uv tool list --outdated`                                                                                                                    | text                               | dedicated parser                                          |
| Install / upgrade / uninstall tool | `uv tool install <pkg>` / `uv tool upgrade <name>\|--all` / `uv tool uninstall <name>`                                                       | text                               | exit code + stream                                        |
| Ensure bin on PATH                 | `uv tool update-shell`, `uv python update-shell`                                                                                             | text                               | exit code (confirm first: edits shell profile / registry) |
| Project sync status                | `uv sync --dry-run --output-format json` (cwd = project)                                                                                     | JSON, `schema.version = "preview"` | serde, tolerant (`#[serde(default)]`)                     |
| Lock check                         | `uv lock --check`                                                                                                                            | exit code                          | 0 = up to date                                            |
| Sync / lock                        | `uv sync`, `uv lock`                                                                                                                         | text / JSON                        | stream                                                    |
| Add / remove dep                   | `uv add <req> [--dev\|--group G]`, `uv remove <name>`                                                                                        | text                               | stream                                                    |
| Dependency tree                    | `uv tree [--outdated] [--depth N]`                                                                                                           | text                               | parser (Phase 5+)                                         |
| Installed packages in env          | `uv pip list --format json --python <project>/.venv`                                                                                         | JSON                               | serde                                                     |
| Workspace members                  | parse `[tool.uv.workspace]` in pyproject.toml. (`uv workspace metadata`/`list` are **experimental**; use them only behind a capability flag) |                                    |                                                           |

## Files we READ directly (read-only, never written)

- `pyproject.toml` (project name, version, requires-python, dependencies, groups, `[tool.uv]`) via the `toml` crate.
- `uv.lock` (TOML; package list and versions) for showing resolved deps without spawning uv.
- `.python-version`, `.venv/pyvenv.cfg` (Python version of the env).
- `<tool dir>/<name>/uv-receipt.toml` (requirements, python, entrypoints).
- uv config files to show **where each setting comes from**: user `%APPDATA%\uv\uv.toml` (Windows) /
  `$XDG_CONFIG_HOME/uv/uv.toml` or `~/.config/uv/uv.toml`; system `%PROGRAMDATA%\uv\uv.toml` / `/etc/uv/uv.toml`.
- Cache directory **read-only walk** for the per-package size breakdown (see Cache).

## Files we WRITE

- Only the **user-level `uv.toml`**, and only for settings the user changes in Settings (e.g. `cache-dir`,
  `python-install-dir`). Use `toml_edit` to keep comments and formatting, back up to `uv.toml.bak` first,
  and show a diff before saving. If an env var (e.g. `UV_CACHE_DIR`) overrides the file, warn that the env var wins.

## Cache specifics

- Total size: `uv cache size` (raw bytes; accounts for uv's own layout). **Experimental in 0.11.x**: it prints a preview warning on stderr (silence with `--preview-features cache-size`). Gate it behind a capability check and fall back to "size unavailable".
- Per-package breakdown: **approximate**, from a read-only walk of the cache bucket dirs (e.g. `wheels-*`,
  `archive-*`, `sdists-*`), grouping by package name. The layout is **internal and may change between uv versions**,
  so the feature is behind a capability flag, labelled "approximate", and must degrade to "unavailable" when the layout isn't recognised.
  Note: uv hardlinks from the cache into venvs, so freeing cache space may free less disk than shown. Say so in the UI.
- Deleting is **only** via `uv cache clean <pkg>` / `uv cache prune` / `uv cache clean`. Never `fs::remove_*` inside the cache.
- **Changing the cache location** = set `cache-dir` in user uv.toml (or tell the user to change `UV_CACHE_DIR` if that's what's set).
  We never move cache contents. We offer "clean old cache" afterwards. Warn that cache and venvs on different drives lose hardlink speed.

## Progress

uv shows progress bars only on a TTY, so with `--no-progress` we get line-based stderr messages. The UI shows an
indeterminate spinner plus the latest line, and the full log in the Activity panel. No fake percentage bars.

## Fixture workflow

`pnpm fixtures:capture` (later script) runs each read command against the local uv and saves its output under
`fixtures/<uv version>/`. Parser tests iterate over all fixture versions. When adding support for a new uv version, capture and run the tests.
