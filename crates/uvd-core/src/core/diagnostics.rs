//! "Is there a newer uv?" and the Settings → Diagnostics report (ROADMAP 6.4, 6.5).

use std::fmt::Write as _;

use super::Core;
use crate::error::{AppError, AppResult};
use crate::uv::NETWORK_TIMEOUT;
use crate::uv::dirs::Location;
use crate::uv::install_method;
use crate::uv::self_update::{self, UvUpdateCheck};

/// Facts only the shell knows (Tauri's package info and log folder).
#[derive(Debug, Clone, Default)]
pub struct ShellInfo {
    /// The product name (`tauri.conf.json` → productName), so a rename needs no code change.
    pub app_name: String,
    pub app_version: String,
    pub log_dir: Option<String>,
}

impl Core {
    /// `uv self update --dry-run`. Package-manager installs can't self-update, so they report `unknown`
    /// with a reason instead of running anything. Network failures are `unknown` too, never errors.
    pub async fn check_uv_update(&self) -> AppResult<UvUpdateCheck> {
        let uv = self.uv().await?;
        let method = install_method::detect(uv.exe());
        if !method.supports_self_update() {
            return Ok(UvUpdateCheck::unknown(format!(
                "uv was installed with {method:?}; that tool checks for updates."
            )));
        }
        match uv
            .query_with_timeout(self.runner(), self_update::CHECK_ARGS, NETWORK_TIMEOUT)
            .await
        {
            // The answer is on stderr; stdout is empty.
            Ok(out) => Ok(self_update::parse_check(&format!(
                "{}\n{}",
                out.stderr, out.stdout
            ))),
            Err(AppError::UvFailed { stderr_tail, .. }) => Ok(UvUpdateCheck::unknown(stderr_tail)),
            Err(AppError::Timeout { .. }) => {
                Ok(UvUpdateCheck::unknown("The update check timed out."))
            }
            Err(e) => Err(e),
        }
    }

    /// Plain-text report for bug reports. Shown in full before it is copied (docs/SECURITY.md → Privacy).
    /// Environment variables are listed by name only: their values can hold index credentials.
    pub async fn diagnostics(&self, shell: &ShellInfo) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{} {}", shell.app_name, shell.app_version);
        let _ = writeln!(
            out,
            "OS: {} ({}, {})",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::consts::FAMILY
        );
        if let Some(dir) = &shell.log_dir {
            let _ = writeln!(out, "Logs: {dir}");
        }

        let _ = writeln!(out, "\n[uv]");
        match self.uv_status().await {
            Ok(s) if s.found => {
                let _ = writeln!(out, "path: {}", s.path.unwrap_or_default());
                let _ = writeln!(out, "version: {}", s.version.unwrap_or_default());
                let _ = writeln!(out, "install method: {:?}", s.install_method);
                let _ = writeln!(
                    out,
                    "meets minimum ({}): {}",
                    s.minimum_version, s.meets_minimum
                );
                let c = s.capabilities;
                let _ = writeln!(
                    out,
                    "capabilities: cacheSize={} cacheBreakdown={} toolOutdated={}",
                    c.cache_size, c.cache_breakdown, c.tool_outdated
                );
            }
            Ok(_) => {
                let _ = writeln!(out, "not found");
            }
            Err(e) => {
                let _ = writeln!(out, "error: {e}");
            }
        }

        let _ = writeln!(out, "\n[locations]");
        match self.uv_dirs().await {
            Ok(d) => {
                for (label, loc) in [
                    ("cache", d.cache),
                    ("python", d.python),
                    ("python bin", d.python_bin),
                    ("tools", d.tool),
                    ("tool bin", d.tool_bin),
                ] {
                    let _ = writeln!(out, "{label}: {}", location(loc.as_ref()));
                }
            }
            Err(e) => {
                let _ = writeln!(out, "error: {e}");
            }
        }

        let env = self.env().await;
        let mut names: Vec<String> = env
            .keys()
            .map(|k| k.to_string_lossy().into_owned())
            .filter(|k| k.to_ascii_uppercase().starts_with("UV_"))
            .collect();
        names.sort();
        let _ = writeln!(out, "\n[environment]");
        let _ = writeln!(
            out,
            "UV_* variables set (names only): {}",
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        );

        let settings = self.settings();
        let store = self.projects_store();
        let _ = writeln!(out, "\n[app]");
        let _ = writeln!(out, "theme: {:?}", settings.theme);
        let _ = writeln!(
            out,
            "uv path override: {}",
            if settings.uv_path_override.is_some() {
                "set"
            } else {
                "none"
            }
        );
        let _ = writeln!(
            out,
            "terminal: {}",
            settings.terminal.as_deref().unwrap_or("default")
        );
        let _ = writeln!(
            out,
            "project scan: depth {}, {} excluded names",
            settings.scan_max_depth,
            settings.scan_exclude.len()
        );
        let _ = writeln!(
            out,
            "watched folders: {}, added projects: {}",
            store.roots.len(),
            store.projects.len()
        );
        let ops = self.list_operations();
        let failed = ops
            .iter()
            .filter(|o| o.status == crate::operations::OpStatus::Failed)
            .count();
        let _ = writeln!(
            out,
            "operations in history: {} ({failed} failed)",
            ops.len()
        );
        out
    }
}

fn location(loc: Option<&Location>) -> String {
    match loc {
        None => "unknown".into(),
        Some(l) => match &l.set_by {
            Some(by) => format!("{} ({:?}, {by})", l.path, l.source),
            None => format!("{} ({:?})", l.path, l.source),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::core::test_support::{core_with, fake_uv, with_override};
    use crate::env::EnvMap;
    use crate::runner::{FakeResponse, FakeRunner};
    use crate::uv::self_update::UvUpdateState;

    use super::ShellInfo;

    const CHECK: [&str; 3] = ["self", "update", "--dry-run"];

    #[tokio::test]
    async fn diagnostics_lists_uv_variable_names_but_never_values() {
        let mut env = EnvMap::new();
        env.insert("UV_INDEX_PRIVATE_PASSWORD".into(), "hunter2".into());
        env.insert("PATH".into(), "x".into());
        let core = core_with(FakeRunner::new(), env, None);
        let text = core
            .diagnostics(&ShellInfo {
                app_name: "Orchestrate uv".into(),
                app_version: "0.1.0".into(),
                log_dir: None,
            })
            .await;
        assert!(text.starts_with("Orchestrate uv 0.1.0"), "{text}");
        assert!(text.contains("UV_INDEX_PRIVATE_PASSWORD"), "{text}");
        assert!(!text.contains("hunter2"), "{text}");
        assert!(
            text.contains(
                "[uv]
not found"
            ),
            "{text}"
        );
    }

    #[tokio::test]
    async fn update_check_reports_a_newer_version() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let runner = FakeRunner::new().on(
            &CHECK,
            FakeResponse::ok(include_str!(
                "../../tests/fixtures/0.13.13/self_update_dry_run_available.txt"
            )),
        );
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &exe);
        let c = core.check_uv_update().await.unwrap();
        assert_eq!(c.state, UvUpdateState::Available);
        assert_eq!(c.latest.as_deref(), Some("0.14.0"));
    }

    #[tokio::test]
    async fn update_check_failure_is_unknown_not_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let runner = FakeRunner::new().on(
            &CHECK,
            FakeResponse::fail(2, "error: Failed to resolve the latest uv version"),
        );
        let core = core_with(runner, EnvMap::new(), None);
        with_override(&core, &exe);
        let c = core.check_uv_update().await.unwrap();
        assert_eq!(c.state, UvUpdateState::Unknown);
        assert!(c.error.unwrap().contains("Failed to resolve"));
    }

    #[tokio::test]
    async fn package_manager_installs_are_not_checked() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("Cellar").join("uv").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join(if cfg!(windows) { "uv.exe" } else { "uv" });
        std::fs::write(&exe, b"").unwrap();
        // No response registered: running anything would fail the test.
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        with_override(&core, &exe);
        let c = core.check_uv_update().await.unwrap();
        assert_eq!(c.state, UvUpdateState::Unknown);
        assert!(c.error.unwrap().contains("Homebrew"));
    }
}
