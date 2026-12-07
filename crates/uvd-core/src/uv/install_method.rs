//! How uv was installed, which decides whether `uv self update` can work
//! (docs/UV_INTEGRATION.md → Locating uv).

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum InstallMethod {
    /// Official installer script (`~/.local/bin`, or legacy `~/.cargo/bin` with a receipt).
    Standalone,
    Homebrew,
    Winget,
    /// pip / pipx / any Python environment.
    Pip,
    /// `cargo install`
    Cargo,
    Unknown,
}

impl InstallMethod {
    /// Only standalone installs support `uv self update`.
    pub fn supports_self_update(self) -> bool {
        matches!(self, InstallMethod::Standalone)
    }
}

/// Guess the install method from the canonical executable path (case-insensitive, separator-agnostic).
pub fn detect(exe: &Path) -> InstallMethod {
    let p = exe
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();

    if p.contains("/cellar/") || p.contains("/homebrew/") || p.contains("/linuxbrew/") {
        InstallMethod::Homebrew
    } else if p.contains("/winget/") {
        InstallMethod::Winget
    } else if p.contains("/site-packages/")
        || p.contains("/pipx/")
        || p.contains("/scripts/uv")
        || p.contains("/venv/")
        || p.contains("/.venv/")
    {
        InstallMethod::Pip
    } else if p.contains("/.cargo/bin/") {
        // The old installer used ~/.cargo/bin too; without a receipt we can't tell, so assume cargo.
        InstallMethod::Cargo
    } else if p.contains("/.local/bin/") || p.contains("/uv/bin/") {
        InstallMethod::Standalone
    } else {
        InstallMethod::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_layouts() {
        let cases = [
            (r"C:\Users\me\.local\bin\uv.exe", InstallMethod::Standalone),
            ("/home/me/.local/bin/uv", InstallMethod::Standalone),
            (
                "/opt/homebrew/Cellar/uv/0.11.26/bin/uv",
                InstallMethod::Homebrew,
            ),
            ("/home/linuxbrew/.linuxbrew/bin/uv", InstallMethod::Homebrew),
            (
                r"C:\Users\me\AppData\Local\Microsoft\WinGet\Packages\astral-sh.uv_x\uv.exe",
                InstallMethod::Winget,
            ),
            (r"C:\Python312\Scripts\uv.exe", InstallMethod::Pip),
            (
                "/home/me/.local/share/pipx/venvs/uv/bin/uv",
                InstallMethod::Pip,
            ),
            ("/home/me/.cargo/bin/uv", InstallMethod::Cargo),
            ("/usr/bin/uv", InstallMethod::Unknown),
        ];
        for (path, expected) in cases {
            assert_eq!(detect(Path::new(path)), expected, "{path}");
        }
    }

    #[test]
    fn only_standalone_self_updates() {
        assert!(InstallMethod::Standalone.supports_self_update());
        assert!(!InstallMethod::Homebrew.supports_self_update());
    }
}
