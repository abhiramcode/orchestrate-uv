# Platform support

|         | Windows                                                                              | macOS                                                                            | Linux                                                                     |
| ------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| Min OS  | Windows 10 1809+ (WebView2)                                                          | macOS 11+ (target testing on 14+)                                                | glibc distros with webkit2gtk-4.1 (Ubuntu 22.04+, Fedora 38+, Debian 12+) |
| Webview | WebView2 (Evergreen; installer bootstraps it if missing)                             | WKWebView                                                                        | WebKitGTK 4.1                                                             |
| Bundles | NSIS `.exe` (per-user install, no admin) + optional MSI                              | `.dmg` / `.app` (universal or per-arch)                                          | AppImage, `.deb`, `.rpm`                                                  |
| Signing | Azure Trusted Signing or SignPath (free for OSS); unsigned shows SmartScreen warning | Apple Developer ID + notarization (US$99/yr), required to avoid Gatekeeper block | optional (AppImage signature)                                             |

## Environment capture (most important cross-platform issue)

- **macOS/Linux**: apps launched from Finder/Dock/desktop launchers do **not** inherit the shell's `PATH` or
  `UV_*` variables. At startup, run the user's login shell once (`$SHELL -ilc 'env -0'`, 5 s timeout, fall back to
  the process env), parse it, and use it as the base env for uv. The same approach as VS Code (or the `fix-path-env` crate).
- **Windows**: GUI apps *usually* inherit the user env, but not always: launched by the MSI installer's "Launch" checkbox,
  the app gets the elevated installer's env, without the user's `UV_*` variables (uv then reports its default dirs).
  At startup, read `HKLM\...\Session Manager\Environment` + `HKCU\Environment` (read-only; `REG_EXPAND_SZ` expanded;
  PATH = system + user) and fill in what the process lacks: variables it already has keep their value (a terminal
  override wins), missing ones are added, missing PATH entries are appended. Logged by name only.
- **All platforms**: Settings → Diagnostics → "Reload environment" captures the env again (variables changed while the
  app is running); every view refetches.

## Process specifics

- Windows: `CREATE_NO_WINDOW`; kill trees using a Job Object (`win32job` or `windows` crate) assigned at spawn.
- Unix: spawn in a new process group (`process_group(0)`), cancel with `killpg(SIGTERM)` then `SIGKILL` after 3 s.
- Paths: `dunce::canonicalize` on Windows (avoids `\\?\` prefixes in the UI). Compare paths case-insensitively on Windows/macOS.

## Open in file manager / terminal

- File manager: `tauri-plugin-opener` `reveal_item_in_dir` / `open_path`.
- Terminal (user-overridable in settings):
  - Windows: `wt.exe -d <dir>` → fallback `powershell.exe -NoExit -Command Set-Location -LiteralPath '<dir>'` (spawned with a new console).
  - macOS: `open -a Terminal <dir>` (or the configured app, e.g. iTerm, Ghostty).
  - Linux: configured → `$TERMINAL` → `x-terminal-emulator` → `gnome-terminal --working-directory` → `konsole --workdir` → `xterm`.

## Window chrome

v0.1 uses native decorations on all OSes. If we move to a custom title bar later, use `tauri-controls` (native-looking
Windows/macOS/GNOME window buttons), as wired in [tiktoka-studio-app-tauri-ui](https://github.com/wanghaisheng/tiktoka-studio-app-tauri-ui)
and older [tauri-ui](https://github.com/agmmnn/tauri-ui) templates, rather than drawing our own buttons.

## Known gotchas

- Linux AppImage + WebKitGTK can render blank on some NVIDIA/Wayland setups: document `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- macOS: hardened runtime and notarization are needed for a smooth first launch. Spawning `uv` from the app is fine (no entitlements needed).
- Windows long paths in caches: show paths as uv reports them and don't re-derive them.

## Test matrix (each release)

Clean VM per OS: (a) uv missing → install via onboarding; (b) uv standalone; (c) uv via brew/winget/pip;
(d) custom `UV_CACHE_DIR` set in shell profile only (macOS/Linux) / user env (Windows); (e) project with workspace members.
