# Releasing

How to build and publish a release, set up auto-updates and code signing later, and rename the app.
CI does the building (`.github/workflows/release.yml`); this page is the maintainer's checklist.

Current state (v0.1): repository **github.com/abhiramcode/orchestrate-uv** (not pushed yet), **unsigned builds**,
name **Orchestrate uv** (identifier `io.github.abhiramcode.orchestrate-uv`). The updater endpoint points at the
repository's releases, but the public key is still a placeholder, so the app shows "Automatic updates aren't set up
in this build" until §1 step 3 is done.

## 1. One-time setup

1. Create `github.com/abhiramcode/orchestrate-uv` and push `main`. CI (`.github/workflows/ci.yml`) runs on every push.
2. **Updater signing key** (it proves updates come from you). On your own machine:

   ```sh
   pnpm tauri signer generate -w ~/.tauri/orchestrate-uv.key
   ```

   - Choose a password. Keep the private key file **out of the repository** and back it up: if it's lost, installed
     copies can never auto-update again (users would have to download the next version by hand).
   - Repository → Settings → Secrets and variables → Actions → add `TAURI_SIGNING_PRIVATE_KEY` (the content of
     the private key file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. In `src-tauri/tauri.conf.json` → `plugins.updater`:
   - `pubkey`: the content of `~/.tauri/orchestrate-uv.key.pub` (replaces `UPDATER_PUBKEY_NOT_SET`).
   - `endpoints`: already `https://github.com/abhiramcode/orchestrate-uv/releases/latest/download/latest.json`;
     change it only if the repository moves.

   `node scripts/check-release.mjs` stops warning about placeholders once the key is set.

The app checks for updates only when the user clicks **Settings → About → Check for updates**. `requireSignedVersion`
is on, so a crafted `latest.json` can't push an older (validly signed) build.

## 2. Cutting a release

1. Bump the version in **three** places (CI fails if they differ): `package.json`, `Cargo.toml`
   (`[workspace.package] version`), `src-tauri/tauri.conf.json` (`version`). Then `cargo check` (updates `Cargo.lock`).
2. `node scripts/check-release.mjs v<version>` and the usual checks (`pnpm check`, cargo fmt / clippy / test).
3. Commit, then tag and push: `git tag v<version> && git push origin v<version>`.
4. The **Release** workflow builds Windows, macOS (universal) and Linux and creates a **draft** release with:
   - Windows: `…_x64-setup.exe` (NSIS, per-user) and `…_x64_en-US.msi`
   - macOS: `…_universal.dmg` (+ `.app.tar.gz` for the updater)
   - Linux: `.AppImage`, `.deb`, `.rpm`
   - `latest.json` + `.sig` files, only when the signing key secret exists (otherwise a warning in the run).
5. Run the test matrix (§3) on the draft's files.
6. Edit the release notes, then **Publish**. The updater endpoint points at `releases/latest`, so installed apps
   see the update only after publishing (drafts and pre-releases are invisible to them).

## 3. Test matrix (before publishing)

From `PLATFORM_SUPPORT.md`. One clean VM (or fresh user account) per OS:

| Case                                                                                                                     | Windows | macOS | Linux |
| ------------------------------------------------------------------------------------------------------------------------ | ------- | ----- | ----- |
| (a) uv missing → Overview → Install uv → app finds it                                                                    | ☐       | ☐     | ☐     |
| (b) uv standalone: Overview versions + Locations, update check, Python install/uninstall                                 | ☐       | ☐     | ☐     |
| (c) uv from a package manager (winget / brew / pip): "Update uv" explains to use that tool                               | ☐       | ☐     | ☐     |
| (d) `UV_CACHE_DIR` set only in the shell profile (macOS/Linux) or user env (Windows): Locations shows it with provenance | ☐       | ☐     | ☐     |
| (e) project folder with a workspace: statuses, add/remove dependency, sync                                               | ☐       | ☐     | ☐     |
| (f) Windows MSI: launch from the installer's last page → Python page / Locations match a Start-menu launch (user `UV_*`) | ☐       | —     | —     |
| Installer: install, first launch (unsigned warning as described in README), uninstall leaves no app files                | ☐       | ☐     | ☐     |
| Updater (from the previous release): Check for updates → Install and restart → new version shown in About                | ☐       | ☐     | ☐     |

App data (settings, watched folders, history) lives in the OS app-data folder for the bundle identifier and is
kept on uninstall (so reinstalling keeps settings).

## 4. Code signing (later)

Unsigned builds work but warn on first launch (README → Install). To sign:

- **Windows**: [SignPath](https://signpath.org) (free for open source) or Azure Trusted Signing. Both sign through
  a command: set `bundle.windows.signCommand` in `tauri.conf.json` (see Tauri's "Windows code signing" guide) and add
  the provider's credentials as repository secrets used by that command.
- **macOS**: Apple Developer Program (US$99/yr). Add secrets `APPLE_CERTIFICATE` (base64 .p12),
  `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific password)
  and `APPLE_TEAM_ID`, and pass them as `env:` to the `tauri-action` step. tauri-action then signs and notarizes.
- **Linux**: optional; AppImage signing via `SIGN` / `SIGN_KEY` env if wanted.

Then update README → Install (the first-launch notes) and `PLATFORM_SUPPORT.md`.

## 5. Renaming the app

The current name is **Orchestrate uv** (`orchestrate-uv` where spaces aren't allowed). To rename again, everything
user-visible comes from `productName`; the rest is cosmetic. Change, in this order:

| Where                                                                                                                          | What                                                                                                                         |
| ------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------- |
| `src-tauri/tauri.conf.json`                                                                                                    | `productName`, `app.windows[0].title`, `bundle.publisher`, `bundle.copyright`, `bundle.shortDescription` / `longDescription` |
| `index.html`                                                                                                                   | `<title>` (shown briefly before the window title is set)                                                                     |
| `.github/workflows/release.yml`                                                                                                | `releaseName`                                                                                                                |
| `README.md`, `LICENSE`                                                                                                         | title, text, copyright holder                                                                                                |
| `package.json` `name`, `src-tauri/Cargo.toml` `name` / `[lib] name` (+ `src-tauri/src/main.rs`), `crates/uvd-core` description | optional: internal names, never shown to users                                                                               |

**`identifier` (`io.github.abhiramcode.orchestrate-uv`) is special.** It names the app-data folder and is how the OS and the updater
recognise the app. Change it only **before the first public release**: afterwards a new identifier means existing
users lose their settings, watched folders and history, and their installed copy can't update to the renamed app.
Changing it moves your own dev settings too (they live in the folder named after the identifier).

The app's own text doesn't hard-code the name: diagnostics, the log file name and installer names all come from `productName`.
