//! Python manager service (docs/ROADMAP.md → Phase 2; docs/IPC_CONTRACTS.md).

use super::Core;
use crate::error::{AppError, AppResult};
use crate::operations::{OpKind, OpRequest, Operation};
use crate::uv::python::{self, ListContext, PythonDownload, PythonInstall};
use crate::uv::{Uv, dirs, user_command};

/// Every Python operation queues on this resource key (one at a time).
const RESOURCE: &str = "python";

impl Core {
    /// Installed interpreters, one row per install, with managed/default flags.
    pub async fn list_pythons(&self) -> AppResult<Vec<PythonInstall>> {
        let uv = self.uv().await?;
        self.list_pythons_with(&uv).await
    }

    async fn list_pythons_with(&self, uv: &Uv) -> AppResult<Vec<PythonInstall>> {
        let runner = self.runner.as_ref();
        let cwd = uv.cwd();
        // Optional context (query_path): a failing helper query only loses a flag, never the list.
        let (list, python_dir, python_bin_dir, default_exe) = tokio::try_join!(
            uv.query(runner, python::LIST_INSTALLED_ARGS),
            uv.query_path(runner, dirs::PYTHON.args),
            uv.query_path(runner, dirs::PYTHON_BIN.args),
            uv.query_path(runner, &python::FIND_DEFAULT_ARGS),
        )?;
        python::parse_installed(
            &list.stdout,
            &ListContext {
                cwd,
                python_dir,
                python_bin_dir,
                default_exe,
            },
        )
    }

    /// Versions uv can download (newest patch per minor, or every patch with `all_versions`).
    pub async fn list_python_downloads(
        &self,
        all_versions: bool,
    ) -> AppResult<Vec<PythonDownload>> {
        let uv = self.uv().await?;
        let runner = self.runner.as_ref();
        let (downloads, installed) = tokio::try_join!(
            uv.query(runner, python::list_downloads_args(all_versions)),
            self.list_pythons_with(&uv),
        )?;
        let keys: Vec<&str> = installed
            .iter()
            .filter(|p| p.managed)
            .map(|p| p.key.as_str())
            .collect();
        python::parse_downloads(&downloads.stdout, &keys)
    }

    /// The exact command `python_install` would run, for the dialog preview. Validates the request.
    pub fn python_install_preview(&self, request: &str, set_default: bool) -> AppResult<String> {
        let request = python::validate_request("request", request)?;
        let mut cmd = user_command(&python::install_args(&request));
        if set_default {
            cmd.push_str(" && ");
            cmd.push_str(&user_command(&python::pin_global_args(&request)));
        }
        Ok(cmd)
    }

    /// `uv python install <request>`, then `uv python pin --global <request>` if `set_default`.
    pub async fn python_install(&self, request: &str, set_default: bool) -> AppResult<Operation> {
        let request = python::validate_request("request", request)?;
        let uv = self.uv().await?;
        let mut steps = vec![uv.command(python::install_args(&request))];
        if set_default {
            steps.push(uv.command(python::pin_global_args(&request)));
        }
        Ok(self.ops.start(OpRequest {
            kind: OpKind::PythonInstall,
            title: if set_default {
                format!("Install Python {request} and make it the default")
            } else {
                format!("Install Python {request}")
            },
            resource: RESOURCE.into(),
            steps,
            // uv downloads to a temporary location first, so stopping mid-install is safe.
            cancellable: true,
        }))
    }

    /// `uv python uninstall <key>`. Only for installs uv manages (never system interpreters).
    pub async fn python_uninstall(&self, key: &str) -> AppResult<Operation> {
        let uv = self.uv().await?;
        let installed = self.list_pythons_with(&uv).await?;
        let target =
            installed
                .iter()
                .find(|p| p.key == key)
                .ok_or_else(|| AppError::InvalidInput {
                    field: "key".into(),
                    reason: format!("{key} isn't installed"),
                })?;
        if !target.managed {
            return Err(AppError::InvalidInput {
                field: "key".into(),
                reason: "this Python wasn't installed by uv, so uv can't uninstall it".into(),
            });
        }
        Ok(self.ops.start(OpRequest {
            kind: OpKind::PythonUninstall,
            title: format!("Uninstall Python {}", target.version),
            resource: RESOURCE.into(),
            steps: vec![uv.command(python::uninstall_args(&target.key))],
            // Stopping halfway could leave a partly deleted install.
            cancellable: false,
        }))
    }

    /// `uv python pin --global <version>`: the default Python outside projects.
    pub async fn python_pin_global(&self, version: &str) -> AppResult<Operation> {
        let version = python::validate_request("version", version)?;
        let uv = self.uv().await?;
        Ok(self.ops.start(OpRequest {
            kind: OpKind::PythonPin,
            title: format!("Make Python {version} the default"),
            resource: RESOURCE.into(),
            steps: vec![uv.command(python::pin_global_args(&version))],
            cancellable: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::env::EnvMap;
    use crate::operations::{OpKind, OpStatus};
    use crate::runner::{FakeResponse, FakeRunner};
    use std::time::Duration;

    const INSTALLED: &str = include_str!("../../tests/fixtures/0.13.13/python_list_installed.json");

    /// The home dir as uv sees it: uv runs there and prints some paths relative to it.
    // Only the Windows-path fixture tests use it (the fixtures were recorded on Windows).
    #[cfg(windows)]
    fn home_env(home: &std::path::Path) -> EnvMap {
        let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        EnvMap::from([(key.into(), home.as_os_str().to_owned())])
    }

    fn runner(home: &std::path::Path) -> FakeRunner {
        let bin = format!(
            "{}
",
            home.join(".local").join("bin").display()
        );
        FakeRunner::new()
            .on(
                &["python", "list", "--only-installed"],
                FakeResponse::ok(INSTALLED),
            )
            .on(
                &["python", "list", "--only-downloads"],
                FakeResponse::ok(include_str!(
                    "../../tests/fixtures/0.13.13/python_list_downloads.json"
                )),
            )
            // `--bin` first: rules match any run of arguments and the first match wins.
            .on(&["python", "dir", "--bin"], FakeResponse::ok(bin))
            .on(
                &["python", "dir"],
                FakeResponse::ok("A:\\PythonWorkspace\\python_versions\n"),
            )
            .on(
                &["python", "find"],
                FakeResponse::ok(include_str!("../../tests/fixtures/0.13.13/python_find.txt")),
            )
    }

    async fn wait(core: &super::Core, id: u32) -> crate::operations::Operation {
        for _ in 0..200 {
            if let Some(op) = core
                .list_operations()
                .into_iter()
                .find(|o| o.id == id && o.status.is_finished())
            {
                return op;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("op {id} did not finish");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn lists_installed_with_flags() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(runner(tmp.path()), home_env(tmp.path()), None);
        with_override(&core, &fake_uv(tmp.path()));
        let list = core.list_pythons().await.unwrap();
        assert_eq!(list.len(), 3);
        assert!(list.iter().all(|p| p.managed));
        assert_eq!(list.iter().filter(|p| p.is_default).count(), 1);
    }

    #[tokio::test]
    async fn find_failure_only_loses_the_default_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let r = FakeRunner::new()
            .on(
                &["python", "find"],
                FakeResponse::fail(2, "error: No interpreter found"),
            )
            .on(
                &["python", "list", "--only-installed"],
                FakeResponse::ok(INSTALLED),
            )
            .on(&["python", "dir"], FakeResponse::ok("/nowhere\n"));
        let core = core_with(r, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let list = core.list_pythons().await.unwrap();
        assert!(!list.is_empty());
        assert!(list.iter().all(|p| !p.is_default));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn downloads_mark_installed_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(runner(tmp.path()), home_env(tmp.path()), None);
        with_override(&core, &fake_uv(tmp.path()));
        let downloads = core.list_python_downloads(false).await.unwrap();
        assert_eq!(downloads.len(), 22);
    }

    #[tokio::test]
    async fn install_with_default_runs_install_then_pin() {
        let tmp = tempfile::tempdir().unwrap();
        let r = runner(tmp.path())
            .on(
                &["python", "install"],
                FakeResponse::ok("Installed Python 3.13.9"),
            )
            .on(&["python", "pin"], FakeResponse::ok("Pinned `3.13`"));
        let core = core_with(r, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));

        let op = core.python_install(" 3.13 ", true).await.unwrap();
        assert_eq!(op.kind, OpKind::PythonInstall);
        assert_eq!(op.resource, "python");
        assert!(op.command.contains("python install 3.13 && uv"));
        assert!(op.command.ends_with("python pin --global 3.13"));
        assert_eq!(wait(&core, op.id).await.status, OpStatus::Succeeded);
    }

    #[tokio::test]
    async fn install_rejects_flag_like_requests_before_running_anything() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let err = core.python_install("--reinstall", false).await.unwrap_err();
        assert!(matches!(err, crate::AppError::InvalidInput { .. }));
        assert!(core.list_operations().is_empty());
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn uninstall_only_known_managed_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(
            runner(tmp.path()).on(&["python", "uninstall"], FakeResponse::ok("Uninstalled")),
            home_env(tmp.path()),
            None,
        );
        with_override(&core, &fake_uv(tmp.path()));

        assert!(matches!(
            core.python_uninstall("cpython-9.9.9-windows-x86_64-none")
                .await,
            Err(crate::AppError::InvalidInput { .. })
        ));
        let op = core
            .python_uninstall("cpython-3.12.13-windows-x86_64-none")
            .await
            .unwrap();
        assert_eq!(op.title, "Uninstall Python 3.12.13");
        assert!(!op.cancellable);
        assert!(
            op.command
                .ends_with("python uninstall cpython-3.12.13-windows-x86_64-none")
        );
    }

    #[test]
    fn install_preview_matches_what_runs() {
        let core = core_with(FakeRunner::new(), EnvMap::new(), None);
        assert_eq!(
            core.python_install_preview("3.13", true).unwrap(),
            "uv python install 3.13 && uv python pin --global 3.13"
        );
        assert_eq!(
            core.python_install_preview("pypy@3.10", false).unwrap(),
            "uv python install pypy@3.10"
        );
        assert!(core.python_install_preview("", false).is_err());
    }

    #[tokio::test]
    async fn pin_global_is_an_operation() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(
            FakeRunner::new().on(&["python", "pin"], FakeResponse::ok("Pinned")),
            EnvMap::new(),
            None,
        );
        with_override(&core, &fake_uv(tmp.path()));
        let op = core.python_pin_global("3.12").await.unwrap();
        assert_eq!(op.kind, OpKind::PythonPin);
        assert!(op.command.ends_with("python pin --global 3.12"));
    }
}
