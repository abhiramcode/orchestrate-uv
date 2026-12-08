//! Installing uv when it is missing (docs/UV_INTEGRATION.md → Missing uv).
//!
//! This is the **one sanctioned shell invocation** in the app (docs/SECURITY.md): the official
//! installer is a script piped into a shell. The command is fixed (no user input), it is shown to the
//! user in full before it runs, and it never asks for elevated privileges.

use crate::runner::CommandSpec;

pub const INSTALL_URL_WINDOWS: &str = "https://astral.sh/uv/install.ps1";
pub const INSTALL_URL_UNIX: &str = "https://astral.sh/uv/install.sh";

/// The command line shown to the user (exactly what `install_spec` runs).
pub fn install_command_display() -> String {
    install_spec().display()
}

pub fn install_spec() -> CommandSpec {
    if cfg!(windows) {
        CommandSpec::new("powershell.exe").args([
            "-NoProfile".to_string(),
            "-ExecutionPolicy".to_string(),
            "ByPass".to_string(),
            "-Command".to_string(),
            format!("irm {INSTALL_URL_WINDOWS} | iex"),
        ])
    } else {
        CommandSpec::new("/bin/sh").args([
            "-c".to_string(),
            format!("curl -LsSf {INSTALL_URL_UNIX} | sh"),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_official_installer_without_elevation() {
        let spec = install_spec();
        let args = spec.args_lossy().join(" ");
        if cfg!(windows) {
            assert!(args.contains("https://astral.sh/uv/install.ps1"));
        } else {
            assert!(args.contains("https://astral.sh/uv/install.sh"));
        }
        assert!(!args.to_lowercase().contains("sudo"));
        assert!(!args.to_lowercase().contains("runas"));
    }
}
