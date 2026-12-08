//! Tools manager service (docs/ROADMAP.md → Phase 3; docs/IPC_CONTRACTS.md).

use std::path::Path;

use super::Core;
use crate::env;
use crate::error::{AppError, AppResult};
use crate::operations::{OpKind, OpRequest, Operation};
use crate::uv::capabilities::Capabilities;
use crate::uv::tools::{self, OutdatedTool, ToolDir, ToolsOverview};
use crate::uv::{NETWORK_TIMEOUT, Uv, dirs, python, user_command, version};

/// Every tool operation queues on this resource key (one at a time).
const RESOURCE: &str = "tools";

impl Core {
    /// Installed tools (receipts + `uv tool list` + each env's Python) and whether their bin dir is on PATH.
    pub async fn list_tools(&self) -> AppResult<ToolsOverview> {
        let uv = self.uv().await?;
        let env = self.env().await;
        let runner = self.runner.as_ref();
        let (list, tool_dir, bin_dir) = tokio::try_join!(
            uv.query(runner, tools::LIST_ARGS),
            uv.query_path(runner, dirs::TOOL.args),
            uv.query_path(runner, dirs::TOOL_BIN.args),
        )?;
        let tool_dirs = match tool_dir {
            Some(dir) => read_tool_dirs(&dir),
            None => Vec::new(),
        };
        Ok(ToolsOverview {
            tools: tools::assemble(tools::parse_list(&list.stdout), tool_dirs),
            // Unknown bin dir: don't nag about PATH.
            bin_on_path: bin_dir
                .as_deref()
                .is_none_or(|d| env::path_contains(&env, d)),
            bin_dir: bin_dir.map(|d| d.display().to_string()),
            update_shell_command: user_command(&tools::UPDATE_SHELL_ARGS),
            upgrade_all_command: user_command(&tools::upgrade_args(None)),
        })
    }

    /// Tools with a newer release on the index. Contacts the network; empty if this uv can't tell.
    /// Note: uv reports the newest release even when the tool's constraint excludes it.
    pub async fn list_outdated_tools(&self) -> AppResult<Vec<OutdatedTool>> {
        let uv = self.uv().await?;
        if !self.capabilities_of(&uv).await?.tool_outdated {
            return Ok(Vec::new());
        }
        let out = uv
            .query_with_timeout(self.runner.as_ref(), tools::OUTDATED_ARGS, NETWORK_TIMEOUT)
            .await?;
        Ok(tools::outdated(tools::parse_list(&out.stdout)))
    }

    /// `uv tool install <spec> [--python <python>]`.
    pub async fn tool_install(&self, spec: &str, python: Option<&str>) -> AppResult<Operation> {
        let args = install_args(spec, python)?;
        let uv = self.uv().await?;
        Ok(self.ops.start(OpRequest {
            kind: OpKind::ToolInstall,
            title: format!("Install tool {}", args[2]),
            resource: RESOURCE.into(),
            steps: vec![uv.command(args)],
            cancellable: true,
        }))
    }

    /// The exact command `tool_install` would run (validates; used for the live preview).
    pub fn tool_install_preview(&self, spec: &str, python: Option<&str>) -> AppResult<String> {
        Ok(user_command(&install_args(spec, python)?))
    }

    /// `uv tool upgrade <name>` (or `--all` when `name` is `None`). Respects each tool's constraints.
    pub async fn tool_upgrade(&self, name: Option<&str>) -> AppResult<Operation> {
        let uv = self.uv().await?;
        let name = match name {
            Some(n) => Some(self.installed_tool_name(&uv, n).await?),
            None => None,
        };
        Ok(self.ops.start(OpRequest {
            kind: OpKind::ToolUpgrade,
            title: match &name {
                Some(n) => format!("Upgrade {n}"),
                None => "Upgrade all tools".into(),
            },
            resource: RESOURCE.into(),
            steps: vec![uv.command(tools::upgrade_args(name.as_deref()))],
            cancellable: true,
        }))
    }

    /// `uv tool uninstall <name>`.
    pub async fn tool_uninstall(&self, name: &str) -> AppResult<Operation> {
        let uv = self.uv().await?;
        let name = self.installed_tool_name(&uv, name).await?;
        Ok(self.ops.start(OpRequest {
            kind: OpKind::ToolUninstall,
            title: format!("Uninstall {name}"),
            resource: RESOURCE.into(),
            steps: vec![uv.command(tools::uninstall_args(&name))],
            // Stopping halfway could leave a partly removed environment.
            cancellable: false,
        }))
    }

    /// `uv tool update-shell`: adds uv's tool bin dir to PATH (edits the shell profile / user registry).
    pub async fn tool_update_shell(&self) -> AppResult<Operation> {
        let uv = self.uv().await?;
        Ok(self.ops.start(OpRequest {
            kind: OpKind::ToolUpdateShell,
            title: "Add the tools folder to PATH".into(),
            resource: RESOURCE.into(),
            steps: vec![uv.command(tools::UPDATE_SHELL_ARGS)],
            cancellable: false,
        }))
    }

    /// Validate a tool name and check it's actually installed (as uv lists it).
    async fn installed_tool_name(&self, uv: &Uv, name: &str) -> AppResult<String> {
        let name = tools::validate_name(name)?;
        let out = uv.query(self.runner.as_ref(), tools::LIST_ARGS).await?;
        tools::parse_list(&out.stdout)
            .into_iter()
            .find(|t| t.name.eq_ignore_ascii_case(&name))
            .map(|t| t.name)
            .ok_or_else(|| AppError::InvalidInput {
                field: "name".into(),
                reason: format!("{name} isn't installed"),
            })
    }

    /// Feature gates for the located uv (one version query).
    pub(crate) async fn capabilities_of(&self, uv: &Uv) -> AppResult<Capabilities> {
        let out = uv.query(self.runner.as_ref(), version::ARGS).await?;
        Ok(version::parse(&out.stdout)?
            .semver
            .as_ref()
            .map(Capabilities::for_version)
            .unwrap_or_default())
    }
}

/// Validated `tool install` arguments (`args[2]` is the trimmed spec).
fn install_args(spec: &str, python: Option<&str>) -> AppResult<Vec<String>> {
    let spec = tools::validate_spec(spec)?;
    let python = python
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| python::validate_request("python", p))
        .transpose()?;
    Ok(tools::install_args(&spec, python.as_deref()))
}

/// Read-only scan of `<tool dir>/*/` for receipts and `pyvenv.cfg` (docs/UV_INTEGRATION.md → Files we READ).
fn read_tool_dirs(tool_dir: &Path) -> Vec<ToolDir> {
    let Ok(entries) = std::fs::read_dir(tool_dir) else {
        return Vec::new();
    };
    let mut out: Vec<ToolDir> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = e.path();
            Some(ToolDir {
                receipt: std::fs::read_to_string(path.join("uv-receipt.toml")).ok(),
                pyvenv: std::fs::read_to_string(path.join("pyvenv.cfg")).ok(),
                env_path: path.display().to_string(),
                name,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::env::EnvMap;
    use crate::operations::OpKind;
    use crate::runner::{FakeResponse, FakeRunner};
    use std::path::Path;

    const FIX: &str = "../tests/fixtures/0.13.13";

    /// A real tool dir on disk, copied from the fixtures (black + ruff), plus a stray file.
    fn tool_dir(root: &Path) -> std::path::PathBuf {
        let dir = root.join("tools");
        for t in ["black", "ruff"] {
            let d = dir.join(t);
            std::fs::create_dir_all(&d).unwrap();
            for f in ["uv-receipt.toml", "pyvenv.cfg"] {
                let src = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("src")
                    .join(FIX)
                    .join("tools")
                    .join(t)
                    .join(f);
                std::fs::copy(src, d.join(f)).unwrap();
            }
        }
        std::fs::write(dir.join(".lock"), b"").unwrap();
        dir
    }

    fn runner(tool_dir: &Path, bin_dir: &Path) -> FakeRunner {
        FakeRunner::new()
            .on(
                &["tool", "list", "--outdated"],
                FakeResponse::ok(include_str!(
                    "../../tests/fixtures/0.13.13/tool_list_outdated.txt"
                )),
            )
            .on(
                &["tool", "dir", "--bin"],
                FakeResponse::ok(format!("{}\n", bin_dir.display())),
            )
            .on(
                &["tool", "dir"],
                FakeResponse::ok(format!("{}\n", tool_dir.display())),
            )
            .on(
                &["tool", "list"],
                FakeResponse::ok(include_str!("../../tests/fixtures/0.13.13/tool_list.txt")),
            )
            .on(
                &["self", "version"],
                FakeResponse::ok(include_str!(
                    "../../tests/fixtures/0.13.13/self_version.json"
                )),
            )
    }

    fn env_with_path(entries: &[&Path]) -> EnvMap {
        let joined = std::env::join_paths(entries).unwrap();
        EnvMap::from([("PATH".into(), joined)])
    }

    #[tokio::test]
    async fn lists_tools_from_receipts_list_and_pyvenv() {
        let tmp = tempfile::tempdir().unwrap();
        let tools = tool_dir(tmp.path());
        let bin = tmp.path().join("bin");
        let core = core_with(runner(&tools, &bin), env_with_path(&[&bin]), None);
        with_override(&core, &fake_uv(tmp.path()));

        let overview = core.list_tools().await.unwrap();
        assert!(overview.bin_on_path);
        assert_eq!(overview.update_shell_command, "uv tool update-shell");
        assert_eq!(overview.upgrade_all_command, "uv tool upgrade --all");
        let names: Vec<&str> = overview.tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["black", "ruff"]);
        let black = &overview.tools[0];
        assert_eq!(black.python_version.as_deref(), Some("3.12.13"));
        assert_eq!(black.with, ["rich"]);
        assert!(black.problem.is_none());
    }

    #[tokio::test]
    async fn detects_bin_dir_missing_from_path() {
        let tmp = tempfile::tempdir().unwrap();
        let tools = tool_dir(tmp.path());
        let bin = tmp.path().join("bin");
        let core = core_with(
            runner(&tools, &bin),
            env_with_path(&[Path::new("/elsewhere")]),
            None,
        );
        with_override(&core, &fake_uv(tmp.path()));
        assert!(!core.list_tools().await.unwrap().bin_on_path);
    }

    #[tokio::test]
    async fn outdated_is_gated_and_parsed() {
        let tmp = tempfile::tempdir().unwrap();
        let core = core_with(runner(tmp.path(), tmp.path()), EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        let outdated = core.list_outdated_tools().await.unwrap();
        assert_eq!(outdated.len(), 2);

        // uv older than the verified version: no network call, just "unknown".
        let old = FakeRunner::new().on(
            &["self", "version"],
            FakeResponse::ok(include_str!(
                "../../tests/fixtures/0.11.26/self_version.json"
            )),
        );
        let core = core_with(old, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));
        assert!(core.list_outdated_tools().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn operations_validate_and_check_installed_names() {
        let tmp = tempfile::tempdir().unwrap();
        let r = runner(tmp.path(), tmp.path())
            .on(&["tool", "install"], FakeResponse::ok("Installed"))
            .on(&["tool", "upgrade"], FakeResponse::ok("Nothing to upgrade"))
            .on(&["tool", "uninstall"], FakeResponse::ok("Uninstalled"));
        let core = core_with(r, EnvMap::new(), None);
        with_override(&core, &fake_uv(tmp.path()));

        let op = core.tool_install(" ruff ", Some("3.12")).await.unwrap();
        assert_eq!(op.kind, OpKind::ToolInstall);
        assert_eq!(op.resource, "tools");
        assert!(op.command.ends_with("tool install ruff --python 3.12"));
        assert!(core.tool_install("--force", None).await.is_err());
        assert!(core.tool_install("ruff", Some("-x")).await.is_err());
        assert_eq!(
            core.tool_install_preview("ruff", Some(" ")).unwrap(),
            "uv tool install ruff"
        );
        assert_eq!(
            core.tool_install_preview("black[d]>=24", Some("3.12"))
                .unwrap(),
            "uv tool install \"black[d]>=24\" --python 3.12"
        );
        assert!(core.tool_install_preview("", None).is_err());

        let op = core.tool_upgrade(None).await.unwrap();
        assert!(op.command.ends_with("tool upgrade --all"));
        let op = core.tool_upgrade(Some("Black")).await.unwrap();
        assert!(
            op.command.ends_with("tool upgrade black"),
            "uses uv's spelling"
        );
        assert!(core.tool_upgrade(Some("nosuchtool")).await.is_err());

        let op = core.tool_uninstall("ruff").await.unwrap();
        assert!(!op.cancellable);
        assert!(core.tool_uninstall("nosuchtool").await.is_err());
    }
}
