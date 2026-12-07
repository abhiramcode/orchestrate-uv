//! Find the uv executable (docs/UV_INTEGRATION.md → Locating uv).
//!
//! Order: user override → PATH from the effective environment → well-known install locations.

use std::path::{Path, PathBuf};

use crate::env::{self, EnvMap};

const EXE_NAME: &str = if cfg!(windows) { "uv.exe" } else { "uv" };

pub fn locate(override_path: Option<&Path>, env: &EnvMap) -> Option<PathBuf> {
    if let Some(path) = override_path {
        return is_file(path).then(|| canonical(path));
    }

    if let Some(path_var) = env::get(env, "PATH") {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Ok(found) = which::which_in("uv", Some(path_var), cwd) {
            return Some(canonical(&found));
        }
    }

    known_locations(env)
        .into_iter()
        .find(|p| is_file(p))
        .map(|p| canonical(&p))
}

/// Install locations used by the official installer and common package managers.
pub fn known_locations(env: &EnvMap) -> Vec<PathBuf> {
    let get = |k: &str| env::get(env, k).map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = Vec::new();

    if let Some(dir) = get("UV_INSTALL_DIR") {
        dirs.push(dir.join("bin"));
        dirs.push(dir);
    }
    if let Some(dir) = get("XDG_BIN_HOME") {
        dirs.push(dir);
    }
    let home = get(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = &home {
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".cargo").join("bin"));
    }
    if let Some(cargo_home) = get("CARGO_HOME") {
        dirs.push(cargo_home.join("bin"));
    }

    if cfg!(windows) {
        if let Some(local) = get("LOCALAPPDATA") {
            dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
        }
    } else {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));
        dirs.push(PathBuf::from("/usr/bin"));
    }

    dirs.into_iter().map(|d| d.join(EXE_NAME)).collect()
}

fn is_file(path: &Path) -> bool {
    path.metadata().map(|m| m.is_file()).unwrap_or(false)
}

fn canonical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_uv(dir: &Path) -> PathBuf {
        let exe = dir.join(EXE_NAME);
        std::fs::write(&exe, b"").unwrap();
        exe
    }

    #[test]
    fn override_wins_when_it_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        assert_eq!(locate(Some(&exe), &EnvMap::new()), Some(canonical(&exe)));
    }

    #[test]
    fn missing_override_is_not_silently_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = EnvMap::new();
        env.insert("PATH".into(), tmp.path().as_os_str().to_owned());
        fake_uv(tmp.path());
        assert_eq!(locate(Some(&tmp.path().join("nope.exe")), &env), None);
    }

    #[test]
    fn finds_uv_on_effective_path() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_uv(tmp.path());
        let mut env = EnvMap::new();
        env.insert("PATH".into(), tmp.path().as_os_str().to_owned());
        // which::which_in requires the executable bit on Unix.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(locate(None, &env), Some(canonical(&exe)));
    }

    #[test]
    fn falls_back_to_known_locations() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = fake_uv(&bin);
        let mut env = EnvMap::new();
        env.insert(
            if cfg!(windows) { "USERPROFILE" } else { "HOME" }.into(),
            tmp.path().as_os_str().to_owned(),
        );
        assert_eq!(locate(None, &env), Some(canonical(&exe)));
    }
}
