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
(start with `0.9.0` and verify). Older → "please upgrade uv" screen. Feature-level gates live in `uv/capabilities.rs`:
each gate's `since` is the **oldest version we verified it on** (fixture or manual check), not a changelog guess, so
unverified versions degrade to "unavailable" instead of failing. Fixtures exist for 0.11.26 and 0.13.13.

## Command map

| Feature                            | Command                                                                                                                                      | Output                             | Parse                                                     |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- | --------------------------------------------------------- |
| Version                            | `uv self version --output-format json`                                                                                                       | JSON                               | serde                                                     |
| Update uv                          | `uv self update`                                                                                                                             | text (stderr)                      | exit code                                                 |
| Is a newer uv available?           | `uv self update --dry-run` (standalone only; contacts GitHub; changes nothing)                                                               | text (stderr)                      | `uv/self_update.rs` (fixtures)                            |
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
| List tools                         | read `<tool dir>/*/uv-receipt.toml` + `pyvenv.cfg` **plus** plain `uv tool list` (text, **no JSON**; the plain format is the most stable)    | mixed                              | receipt = primary, text parser for version                |
| Outdated tools                     | `uv tool list --outdated`                                                                                                                    | text                               | dedicated parser                                          |
| Install / upgrade / uninstall tool | `uv tool install <pkg>` / `uv tool upgrade <name>\|--all` / `uv tool uninstall <name>`                                                       | text                               | exit code + stream                                        |
| Ensure bin on PATH                 | `uv tool update-shell`, `uv python update-shell`                                                                                             | text                               | exit code (confirm first: edits shell profile / registry) |
| Project sync status                | `uv sync --dry-run --output-format json` (cwd = project)                                                                                     | JSON, `schema.version = "preview"` | serde, tolerant (`#[serde(default)]`)                     |
| Sync / lock                        | `uv sync`, `uv lock`                                                                                                                         | text / JSON                        | stream                                                    |
| Add / remove dep                   | `uv add <req> [--dev\|--group G]`, `uv remove <name>`                                                                                        | text                               | stream                                                    |
| Dependency tree                    | `uv tree [--outdated] [--depth N]`                                                                                                           | text                               | parser (Phase 5+)                                         |
| Installed packages in env          | `uv pip list --format json --python <project>/.venv`                                                                                         | JSON                               | serde                                                     |
| Workspace members                  | parse `[tool.uv.workspace]` in pyproject.toml. (`uv workspace metadata`/`list` are **experimental**; use them only behind a capability flag) |                                    |                                                           |

## Python list quirks (verified on 0.11.26 and 0.13.13)

- One managed install can appear **several times under the same key**: its own directory
  (`cpython-3.11.15-…`), the minor-version link directory (`cpython-3.11-…`), and the executable in uv's bin dir
  (`python3.11.exe`). The parser merges uv-owned entries into one row per key (`aliases` holds the extra paths).
  System interpreters are never merged.
- 0.13 prints the bin-dir executable **relative to uv's working directory** (`.local\bin\python3.11.exe`); 0.11 printed it
  absolute. Paths are resolved against the cwd uv ran in (the user's home).
- "Default" = `uv python find --no-project` (ignores project pins, respects the global pin). "Make default" =
  `uv python pin --global <request>`, so the two always agree. If `find` fails, no row is marked default.
- `find` and `list` can name the **same install by different paths**: after `pin --global 3.14.6`, `find` returns
  `cpython-3.14.6-…python.exe` while `list` only shows the minor link `cpython-3.14-…python.exe`. The default row is
  matched by identity: same path → inside the directory named like the row's key → same file after resolving links.
- Install requests typed by the user are validated (no leading `-`, uv request characters only) and passed as one argv entry.

## Tools quirks (verified on 0.13.13)

- `uv tool list` has no JSON. Header lines are `<name> v<version>`, followed by `- <exe>` lines. Receipts are the
  primary source; the list only adds the installed version; `pyvenv.cfg` gives the Python the env runs on.
- `--outdated` (gated by the `toolOutdated` capability) prints `[latest: X]` and **ignores the tool's constraint**, while
  `uv tool upgrade` respects it (and prints "Nothing to upgrade", exit 0, plus a hint for `==` pins). The UI says
  "X available" with a constraint note instead of promising an upgrade.
- Upgrading or uninstalling a tool uv doesn't list fails (exit 1/2), so the backend checks the name against the list first.
- "Not on PATH" compares `uv tool dir --bin` with the **effective** PATH (docs/PLATFORM_SUPPORT.md). After
  `uv tool update-shell` the captured environment is stale until the app restarts; the UI says so.
- Displayed commands quote arguments with shell metacharacters (`"black[d]>=24"`) so they can be pasted into a terminal;
  the real call always passes one argv entry.

## Project status (verified on 0.13.13)

One call: `uv sync --dry-run --output-format json --no-python-downloads --quiet`, cwd = the project.

- `lock.action`: `check` → lock up to date; `update` → outdated; `create` → no `uv.lock`.
- `sync.action`: `create` → no `.venv`; otherwise `sync.changes[]` (`{ name, version, action }`) empty → in sync,
  non-empty → out of sync. `sync.environment.python.version` is the env's Python.
- Workspace members resolve to the root's lock and `.venv`; ops on them take the root's resource lock.
- Fixtures: `tests/fixtures/0.13.13/project/sync_dry_run_*.json`. A non-zero exit or unparseable output is shown as
  "unknown" with uv's message, never as an error page.

## Update check (verified on 0.13.13; same text in 0.9.0's source)

`uv self update --dry-run` prints on stderr: `success: You're already on version vX of uv (the latest version).`,
`Would update uv from vX to vY`, or for custom mirrors `You're on the latest version of uv (vX)` /
`Would update uv from vX to the latest version`. Anything else, a non-zero exit or a timeout is "unknown" (the
"Update uv" button still works). Package-manager installs exit with an error, so the app doesn't run it for them.
The "available" fixture is built from uv's source text (no newer uv existed when it was written).

## Files we READ directly (read-only, never written)

- `pyproject.toml` (project name, version, requires-python, dependencies, groups, `[tool.uv]`) via the `toml` crate.
- `uv.lock` (TOML; package list and versions) for showing resolved deps without spawning uv.
- `.python-version`, `.venv/pyvenv.cfg` (Python version of the env).
- `<tool dir>/<name>/uv-receipt.toml` (requirements, python, entrypoints) and `<tool dir>/<name>/pyvenv.cfg` (Python version).
- uv config files to show **where each setting comes from**: user `%APPDATA%\uv\uv.toml` (Windows) /
  `$XDG_CONFIG_HOME/uv/uv.toml` or `~/.config/uv/uv.toml`; system `%PROGRAMDATA%\uv\uv.toml` / `/etc/uv/uv.toml`.
- Cache directory **read-only walk** for the per-package size breakdown (see Cache).

## Files we WRITE

- Only the **user-level `uv.toml`**, and only for settings the user changes in Settings (e.g. `cache-dir`,
  `python-install-dir`). Use `toml_edit` to keep comments and formatting, back up to `uv.toml.bak` first,
  and show a diff before saving. If an env var (e.g. `UV_CACHE_DIR`) overrides the file, warn that the env var wins.

## Cache specifics

- Total size: `uv cache size` (raw bytes; accounts for uv's own layout). **Still experimental in 0.13.13**: it prints a preview warning on stderr unless `--preview-features cache-size` is passed (~5 s on a 7.9 GB cache, hence a 180 s timeout). Gated by the `cacheSize` capability; any failure shows "size unavailable".
- Per-package breakdown: **approximate**, from a read-only walk of the cache bucket dirs (e.g. `wheels-*`,
  `archive-*`, `sdists-*`), grouping by package name. The layout is **internal and may change between uv versions**,
  so the feature is behind a capability flag, labelled "approximate", and must degrade to "unavailable" when the layout isn't recognised.
  Note: uv hardlinks from the cache into venvs, so freeing cache space may free less disk than shown. Say so in the UI.
- Layout verified on 0.11.26 and 0.13.13 (`uv/cache.rs`): unpacked wheels live in `archive-v0/<id>/`; each
  `wheels-v*/pypi/<pkg>/<version>-<tags>` (or `wheels-v*/index/<hash>/<pkg>/…`) points at one: a **text file containing
  `archive-v0/<id>` on Windows**, a symlink on Unix. `sdists-v*/pypi/<pkg>/<version>/` holds source builds. Other buckets
  (`simple-*`, `environments-*`, `interpreter-*`, `builds-*`, `.tmp*`) are shown as categories. An unpacked wheel that two
  packages point at counts once. Walk with directory-listing metadata (opening each file is 10× slower on Windows).
- **Old bucket versions survive uv upgrades** (e.g. `wheels-v6`, `sdists-v9`, `simple-v21` next to `wheels-v8`,
  `sdists-v11`, `simple-v28` after 0.11 → 0.13). `uv cache clean <pkg>` only touches the current buckets ("No cache
  entries found" for a package that is only in old ones); `uv cache prune` removes the old buckets and the unpacked wheels
  only they point to (verified with 0.13.13 on a throwaway cache). So the breakdown attributes only the **newest version of
  each bucket kind** to packages and reports the rest as `staleBytes` ("Clean up" frees it). On the dev machine that was
  6.9 GB of 7.9 GB.
- `uv cache clean` waits while another uv process holds the cache ("in use"); the wait shows in the Activity log.
  The app never passes `--force`.
- Deleting is **only** via `uv cache clean <pkg>` / `uv cache prune` / `uv cache clean`. Never `fs::remove_*` inside the cache.
- **Changing the cache location** = set `cache-dir` in user uv.toml (or tell the user to change `UV_CACHE_DIR` if that's what's set).
  We never move cache contents. We offer "clean old cache" afterwards. Warn that cache and venvs on different drives lose hardlink speed.

## Progress

uv shows progress bars only on a TTY, so with `--no-progress` we get line-based stderr messages. The UI shows an
indeterminate spinner plus the latest line, and the full log in the Activity panel. No fake percentage bars.

## Fixture workflow

`pnpm fixtures:capture` (later script) runs each read command against the local uv and saves its output under
`fixtures/<uv version>/`. Parser tests iterate over all fixture versions. When adding support for a new uv version, capture and run the tests.
