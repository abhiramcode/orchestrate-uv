# Security & safety

## Process execution

- Only `CommandRunner` spawns processes. Allowed programs: the located `uv` executable, the OS file-manager/terminal
  launchers in `platform/`, and (onboarding only) the official uv installer command.
- Arguments are always a vector. User input (package names, version requests, paths) is validated before use:
  - package / requirement: PEP 508-ish allowlist regex. Reject leading `-` (no flag injection). Pass after `--` where uv supports it.
  - Python request: `^[a-zA-Z0-9.+\-@_]+$`.
  - paths: must be absolute, must exist, canonicalized; project paths must contain `pyproject.toml`.
- No privilege elevation, ever. If uv fails with a permission error, explain it and stop.
- Timeouts: reads 30 s; mutating ops have no hard timeout but are cancellable.

## Filesystem

- Never write inside uv's cache, Python, or tool directories, or inside user projects. All changes go through uv.
  The one exception: user-level `uv.toml` (backup + diff + confirm).
- "Remove project" in the app only forgets the path. It never deletes files.
- App data is written atomically (temp + rename).
- The scanner never follows symlinks (avoids loops), respects max depth, skips excluded dirs, and treats permission errors as skips.

## Tauri hardening

- Capabilities: only the custom commands, plus `dialog:allow-open` (folder picker), `opener` for http(s) URLs
  in About, `log`, and `updater` (Phase 7). `tauri-plugin-log` and `tauri-plugin-window-state` are used from Rust only
  and grant the frontend nothing. **Do not enable `tauri-plugin-shell`** or `fs` plugin scopes for the frontend.
- Strict CSP: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:`. No remote content loaded.
- No `dangerousRemoteDomainIpcAccess`, no remote URLs in the webview. Keep tauri-ui's `external-link-guard` battery so every
  external link opens in the system browser, never inside the app window.
- UI libraries (shadcn/ui, antd, Blueprint) are bundled locally. Nothing loads from a CDN. Pin versions in `pnpm-lock.yaml` and review major upgrades.
- Updates: Tauri updater with signature verification (minisign key kept in CI secrets).

## Destructive operations needing confirmation

Python uninstall, tool uninstall, cache clean (any), uv.toml write, `update-shell` (modifies shell profile/registry),
uv install script. `--force` variants need a second explicit checkbox.

## Privacy

No telemetry. Logs stay local and record commands and exit codes, not package contents. The "Copy debug info" output is shown before copying.
