//! uv's storage directories, always asked from uv (never hard-coded), plus where each one comes from.
//! docs/IPC_CONTRACTS.md → `get_uv_dirs`.

use serde::Serialize;

use crate::config::{self, ConfigFile};
use crate::env::{self, EnvMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Provenance {
    /// uv's built-in default.
    Default,
    /// Set by an environment variable (wins over config files).
    Env,
    /// Set in the user-level uv.toml.
    UserConfig,
    /// Set in the system-level uv.toml.
    SystemConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Location {
    pub path: String,
    pub source: Provenance,
    /// The env var or config key responsible, e.g. `UV_CACHE_DIR` or `cache-dir`.
    pub set_by: Option<String>,
    /// The config file responsible (for `userConfig` / `systemConfig`).
    pub config_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UvDirs {
    pub cache: Option<Location>,
    pub python: Option<Location>,
    pub python_bin: Option<Location>,
    pub tool: Option<Location>,
    pub tool_bin: Option<Location>,
}

/// One directory query: uv args + the env var / config key that can override it.
pub struct DirSpec {
    pub args: &'static [&'static str],
    pub env_var: &'static str,
    pub config_key: Option<&'static str>,
}

pub const CACHE: DirSpec = DirSpec {
    args: &["cache", "dir"],
    env_var: "UV_CACHE_DIR",
    config_key: Some("cache-dir"),
};
pub const PYTHON: DirSpec = DirSpec {
    args: &["python", "dir"],
    env_var: "UV_PYTHON_INSTALL_DIR",
    config_key: Some("python-install-dir"),
};
pub const PYTHON_BIN: DirSpec = DirSpec {
    args: &["python", "dir", "--bin"],
    env_var: "UV_PYTHON_BIN_DIR",
    config_key: None,
};
pub const TOOL: DirSpec = DirSpec {
    args: &["tool", "dir"],
    env_var: "UV_TOOL_DIR",
    config_key: None,
};
pub const TOOL_BIN: DirSpec = DirSpec {
    args: &["tool", "dir", "--bin"],
    env_var: "UV_TOOL_BIN_DIR",
    config_key: None,
};

/// Config files as uv would see them.
pub struct ConfigView {
    user: ConfigFile,
    system: ConfigFile,
}

impl ConfigView {
    pub fn load(env: &EnvMap) -> Self {
        if config::config_disabled(env) {
            return Self {
                user: ConfigFile::default(),
                system: ConfigFile::default(),
            };
        }
        Self {
            user: ConfigFile::load(config::user_config_path(env)),
            system: ConfigFile::load(config::system_config_path(env)),
        }
    }
}

/// Turn uv's answer (stdout of the dir command) into a `Location` with provenance.
pub fn locate(spec: &DirSpec, stdout: &str, env: &EnvMap, cfg: &ConfigView) -> Option<Location> {
    let path = stdout
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .to_string();

    let (source, set_by, config_file) =
        if env::get(env, spec.env_var).is_some_and(|v| !v.is_empty()) {
            (Provenance::Env, Some(spec.env_var.to_string()), None)
        } else if let Some(key) = spec.config_key {
            if cfg.user.get_str(key).is_some() {
                (
                    Provenance::UserConfig,
                    Some(key.to_string()),
                    file_of(&cfg.user),
                )
            } else if cfg.system.get_str(key).is_some() {
                (
                    Provenance::SystemConfig,
                    Some(key.to_string()),
                    file_of(&cfg.system),
                )
            } else {
                (Provenance::Default, None, None)
            }
        } else {
            (Provenance::Default, None, None)
        };

    Some(Location {
        path,
        source,
        set_by,
        config_file,
    })
}

fn file_of(cfg: &ConfigFile) -> Option<String> {
    cfg.path.as_ref().map(|p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_cfg() -> ConfigView {
        ConfigView {
            user: ConfigFile::default(),
            system: ConfigFile::default(),
        }
    }

    #[test]
    fn env_var_wins() {
        // Mirrors the dev machine: UV_CACHE_DIR=A:\PythonWorkspace\uv_cache
        let mut env = EnvMap::new();
        env.insert("UV_CACHE_DIR".into(), r"A:\PythonWorkspace\uv_cache".into());
        let loc = locate(
            &CACHE,
            "A:\\PythonWorkspace\\uv_cache\r\n",
            &env,
            &empty_cfg(),
        )
        .unwrap();
        assert_eq!(loc.path, r"A:\PythonWorkspace\uv_cache");
        assert_eq!(loc.source, Provenance::Env);
        assert_eq!(loc.set_by.as_deref(), Some("UV_CACHE_DIR"));
    }

    #[test]
    fn user_config_then_default() {
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("uv.toml");
        std::fs::write(&user, "cache-dir = \"/data/cache\"\n").unwrap();
        let cfg = ConfigView {
            user: ConfigFile::load(Some(user.clone())),
            system: ConfigFile::default(),
        };
        let loc = locate(&CACHE, "/data/cache\n", &EnvMap::new(), &cfg).unwrap();
        assert_eq!(loc.source, Provenance::UserConfig);
        assert_eq!(loc.config_file, Some(user.display().to_string()));

        let tool = locate(
            &TOOL,
            "/home/me/.local/share/uv/tools\n",
            &EnvMap::new(),
            &cfg,
        )
        .unwrap();
        assert_eq!(tool.source, Provenance::Default);
    }

    #[test]
    fn empty_output_is_none() {
        assert!(locate(&CACHE, "\n", &EnvMap::new(), &empty_cfg()).is_none());
    }
}
