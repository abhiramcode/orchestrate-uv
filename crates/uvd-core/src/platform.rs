//! OS integration: which terminal to open in a folder (docs/PLATFORM_SUPPORT.md → Open in file manager / terminal).
//! Only builds command specs; `runner` launches them. Opening a folder in the file manager is done by the Tauri
//! layer with `tauri-plugin-opener` after `Core` has validated the path.

use std::path::Path;

use crate::env::EnvMap;
use crate::runner::CommandSpec;

/// Terminal launch candidates for `dir`, best first. The first one that starts wins.
/// `configured`: the user's choice from Settings (a program name or path).
pub fn terminal_candidates(dir: &Path, configured: Option<&str>, env: &EnvMap) -> Vec<CommandSpec> {
    let configured = configured.map(str::trim).filter(|c| !c.is_empty());
    let d = dir.as_os_str();
    let mut out = Vec::new();

    #[cfg(windows)]
    {
        if let Some(program) = configured {
            out.push(CommandSpec::new(program));
        }
        out.push(CommandSpec::new("wt.exe").arg("-d").arg(d));
        // PowerShell parses the -Command string: quote the path as a single-quoted literal.
        let literal = dir.display().to_string().replace('\'', "''");
        out.push(CommandSpec::new("powershell.exe").args([
            "-NoExit".to_string(),
            "-Command".to_string(),
            format!("Set-Location -LiteralPath '{literal}'"),
        ]));
    }
    #[cfg(target_os = "macos")]
    {
        let app = configured.unwrap_or("Terminal");
        out.push(CommandSpec::new("open").args(["-a", app]).arg(d));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(program) = configured {
            out.push(CommandSpec::new(program));
        }
        if let Some(t) = crate::env::get(env, "TERMINAL").filter(|t| !t.is_empty()) {
            out.push(CommandSpec::new(t));
        }
        out.push(CommandSpec::new("x-terminal-emulator"));
        out.push(
            CommandSpec::new("gnome-terminal")
                .arg(format!("--working-directory={}", dir.display())),
        );
        out.push(CommandSpec::new("konsole").arg("--workdir").arg(d));
        out.push(CommandSpec::new("xterm"));
    }
    let env = std::sync::Arc::new(env.clone());
    out.into_iter()
        .map(|spec| spec.cwd(dir).env(env.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_terminal_comes_first_and_everything_starts_in_the_folder() {
        let dir = std::env::temp_dir();
        let specs = terminal_candidates(&dir, Some("my-term"), &EnvMap::new());
        assert!(!specs.is_empty());
        assert!(
            specs
                .iter()
                .all(|s| s.cwd.as_deref() == Some(dir.as_path()))
        );
        if cfg!(target_os = "macos") {
            assert_eq!(specs[0].args_lossy()[1], "my-term");
        } else {
            assert_eq!(specs[0].program, Path::new("my-term"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn powershell_fallback_quotes_the_path() {
        let specs = terminal_candidates(Path::new(r"C:\it's here"), None, &EnvMap::new());
        assert_eq!(specs[0].program, Path::new("wt.exe"));
        let ps = specs.last().unwrap().args_lossy();
        assert_eq!(ps[2], r"Set-Location -LiteralPath 'C:\it''s here'");
    }
}
