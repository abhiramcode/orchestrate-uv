//! uv's configuration files: a read-only view used to explain *where* a setting comes from
//! (docs/UV_INTEGRATION.md → Files we READ directly), and the app's **only** file write outside its own data:
//! changing a setting in the user-level `uv.toml` (docs/UV_INTEGRATION.md → Files we WRITE; docs/SECURITY.md).
//! Writes keep comments and formatting (`toml_edit`), back up the old file to `uv.toml.bak`, and only happen
//! after the user has seen the diff: the write is refused if the file changed since that preview.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::env::{self, EnvMap};
use crate::error::{AppError, AppResult};
use crate::store::write_atomic;

/// User-level `uv.toml`, honouring `UV_CONFIG_FILE`.
pub fn user_config_path(env: &EnvMap) -> Option<PathBuf> {
    if let Some(file) = env::get(env, "UV_CONFIG_FILE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(file));
    }
    if cfg!(windows) {
        env::get(env, "APPDATA").map(|d| PathBuf::from(d).join("uv").join("uv.toml"))
    } else {
        env::get(env, "XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::get(env, "HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join("uv").join("uv.toml"))
    }
}

/// System-level `uv.toml`.
pub fn system_config_path(env: &EnvMap) -> Option<PathBuf> {
    if cfg!(windows) {
        env::get(env, "PROGRAMDATA").map(|d| PathBuf::from(d).join("uv").join("uv.toml"))
    } else {
        let xdg_dirs = env::get(env, "XDG_CONFIG_DIRS")
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default();
        xdg_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("uv").join("uv.toml"))
            .find(|p| p.is_file())
            .or_else(|| Some(PathBuf::from("/etc/uv/uv.toml")))
    }
}

/// Whether uv is told to ignore config files entirely.
pub fn config_disabled(env: &EnvMap) -> bool {
    env::get(env, "UV_NO_CONFIG")
        .map(|v| {
            let v = v.to_string_lossy().to_ascii_lowercase();
            !v.is_empty() && v != "0" && v != "false"
        })
        .unwrap_or(false)
}

/// A parsed config file (top-level string keys only, which is all we need for provenance).
#[derive(Debug, Default, Clone)]
pub struct ConfigFile {
    pub path: Option<PathBuf>,
    table: Option<toml::Table>,
}

impl ConfigFile {
    pub fn load(path: Option<PathBuf>) -> Self {
        let table = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| match text.parse::<toml::Table>() {
                Ok(t) => Some(t),
                Err(e) => {
                    tracing::warn!(error = %e, "could not parse uv config file");
                    None
                }
            });
        Self { path, table }
    }

    pub fn exists(&self) -> bool {
        self.table.is_some()
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.table.as_ref()?.get(key)?.as_str()
    }
}

// ------------------------------------------------------------------ writing user uv.toml

/// Settings the app may change in the user `uv.toml`. Add keys here deliberately, one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum UvConfigKey {
    CacheDir,
}

impl UvConfigKey {
    pub fn toml_key(self) -> &'static str {
        match self {
            Self::CacheDir => "cache-dir",
        }
    }

    /// The environment variable that overrides the file for this key.
    pub fn env_var(self) -> &'static str {
        match self {
            Self::CacheDir => "UV_CACHE_DIR",
        }
    }
}

/// One line of a before/after diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum DiffKind {
    Same,
    Added,
    Removed,
}

/// What saving would do. Shown in the confirmation before `set_uv_config_value`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UvConfigChange {
    pub path: String,
    /// The file doesn't exist yet and will be created.
    pub creates_file: bool,
    /// The value that will be written (validated, normalized).
    pub value: String,
    pub diff: Vec<DiffLine>,
    /// Where the old file is copied first (`None` when creating it).
    pub backup_path: Option<String>,
    /// Set when an environment variable wins over the file, so saving won't change what uv uses.
    pub overridden_by: Option<String>,
    /// `UV_NO_CONFIG` is set: uv ignores config files entirely.
    pub config_disabled: bool,
    /// Identifies the file content this preview was made from; saving is refused if it changed.
    pub base: String,
}

fn content_id(text: Option<&str>) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Validate a value for `key`. Paths must be absolute existing directories (docs/SECURITY.md → paths).
pub fn validate_value(key: UvConfigKey, input: &str) -> AppResult<String> {
    let value = input.trim();
    let invalid = |reason: &str| AppError::InvalidInput {
        field: "value".into(),
        reason: reason.into(),
    };
    match key {
        UvConfigKey::CacheDir => {
            if value.is_empty() || value.chars().any(char::is_control) {
                return Err(invalid("Enter a folder path."));
            }
            let path = Path::new(value);
            if !path.is_absolute() {
                return Err(invalid(
                    "Use a full path, e.g. D:\\uv-cache or /data/uv-cache.",
                ));
            }
            if !path.is_dir() {
                return Err(invalid("That folder doesn't exist. Create it first."));
            }
            let canonical = dunce::canonicalize(path).map_err(|e| AppError::io(Some(path), &e))?;
            Ok(canonical.display().to_string())
        }
    }
}

/// Plan setting `key = value` in the user `uv.toml`. Returns the preview and the new file content.
pub fn plan_change(
    env: &EnvMap,
    key: UvConfigKey,
    value: &str,
) -> AppResult<(UvConfigChange, String)> {
    let value = validate_value(key, value)?;
    let path = user_config_path(env).ok_or_else(|| AppError::NotFound {
        path: "user uv.toml (no config folder found)".into(),
    })?;
    let before = match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(AppError::io(Some(&path), &e)),
    };
    let mut doc: toml_edit::DocumentMut =
        before
            .as_deref()
            .unwrap_or("")
            .parse()
            .map_err(|e: toml_edit::TomlError| AppError::ParseFailed {
                what: path.display().to_string(),
                detail: format!(
                    "uv.toml isn't valid TOML; fix it by hand first ({})",
                    e.message()
                ),
            })?;
    doc[key.toml_key()] = toml_edit::value(value.clone());
    let after = doc.to_string();

    let overridden_by = env::get(env, key.env_var())
        .filter(|v| !v.is_empty())
        .map(|_| key.env_var().to_string());
    let change = UvConfigChange {
        path: path.display().to_string(),
        creates_file: before.is_none(),
        value,
        diff: line_diff(before.as_deref().unwrap_or(""), &after),
        backup_path: before
            .as_ref()
            .map(|_| backup_path(&path).display().to_string()),
        overridden_by,
        config_disabled: config_disabled(env),
        base: content_id(before.as_deref()),
    };
    Ok((change, after))
}

/// Write the change previewed with `base`: back up, then replace atomically.
pub fn apply_change(
    env: &EnvMap,
    key: UvConfigKey,
    value: &str,
    base: &str,
) -> AppResult<UvConfigChange> {
    let (change, after) = plan_change(env, key, value)?;
    if change.base != base {
        return Err(AppError::InvalidInput {
            field: "base".into(),
            reason: "uv.toml changed since the preview. Review the change again.".into(),
        });
    }
    let path = PathBuf::from(&change.path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AppError::io(Some(dir), &e))?;
    }
    if !change.creates_file {
        let backup = backup_path(&path);
        std::fs::copy(&path, &backup).map_err(|e| AppError::io(Some(&backup), &e))?;
    }
    write_atomic(&path, after.as_bytes())?;
    Ok(change)
}

fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "uv.toml".into());
    path.with_file_name(format!("{name}.bak"))
}

/// Line diff (LCS). Config files are small, so the quadratic table is fine.
pub fn line_diff(before: &str, after: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.to_string(),
    };
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push(line(DiffKind::Same, a[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            out.push(line(DiffKind::Removed, a[i]));
            i += 1;
        } else {
            out.push(line(DiffKind::Added, b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|t| line(DiffKind::Removed, t)));
    out.extend(b[j..].iter().map(|t| line(DiffKind::Added, t)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_config_respects_uv_config_file() {
        let mut env = EnvMap::new();
        env.insert("UV_CONFIG_FILE".into(), "/custom/uv.toml".into());
        env.insert("APPDATA".into(), "C:\\Users\\me\\AppData\\Roaming".into());
        env.insert("HOME".into(), "/home/me".into());
        assert_eq!(
            user_config_path(&env),
            Some(PathBuf::from("/custom/uv.toml"))
        );
    }

    #[test]
    fn user_config_default_location() {
        let mut env = EnvMap::new();
        env.insert("APPDATA".into(), "C:\\Users\\me\\AppData\\Roaming".into());
        env.insert("HOME".into(), "/home/me".into());
        let expected = if cfg!(windows) {
            PathBuf::from("C:\\Users\\me\\AppData\\Roaming")
                .join("uv")
                .join("uv.toml")
        } else {
            PathBuf::from("/home/me/.config/uv/uv.toml")
        };
        assert_eq!(user_config_path(&env), Some(expected));
    }

    #[test]
    fn reads_top_level_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("uv.toml");
        std::fs::write(
            &path,
            "cache-dir = \"/data/uv-cache\"\n[pip]\nindex-url = \"x\"\n",
        )
        .unwrap();
        let cfg = ConfigFile::load(Some(path));
        assert!(cfg.exists());
        assert_eq!(cfg.get_str("cache-dir"), Some("/data/uv-cache"));
        assert_eq!(cfg.get_str("python-install-dir"), None);
    }

    #[test]
    fn missing_or_broken_files_are_empty() {
        assert!(!ConfigFile::load(None).exists());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("uv.toml");
        std::fs::write(&path, "not = = toml").unwrap();
        assert!(!ConfigFile::load(Some(path)).exists());
    }

    #[test]
    fn no_config_flag() {
        let mut env = EnvMap::new();
        assert!(!config_disabled(&env));
        env.insert("UV_NO_CONFIG".into(), "1".into());
        assert!(config_disabled(&env));
        env.insert("UV_NO_CONFIG".into(), "false".into());
        assert!(!config_disabled(&env));
    }

    fn env_with_config(dir: &Path) -> EnvMap {
        EnvMap::from([(
            "UV_CONFIG_FILE".into(),
            dir.join("uv.toml").into_os_string(),
        )])
    }

    #[test]
    fn creates_the_file_when_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_config(tmp.path());
        let target = tmp.path().join("cache");
        std::fs::create_dir(&target).unwrap();
        let (change, _) =
            plan_change(&env, UvConfigKey::CacheDir, target.to_str().unwrap()).unwrap();
        assert!(change.creates_file);
        assert!(change.backup_path.is_none());
        let saved = apply_change(
            &env,
            UvConfigKey::CacheDir,
            target.to_str().unwrap(),
            &change.base,
        )
        .unwrap();
        let text = std::fs::read_to_string(tmp.path().join("uv.toml")).unwrap();
        assert_eq!(
            text.trim(),
            format!("cache-dir = {}", toml_edit::value(saved.value.clone())).trim()
        );
        assert_eq!(
            ConfigFile::load(Some(tmp.path().join("uv.toml"))).get_str("cache-dir"),
            Some(saved.value.as_str())
        );
    }

    #[test]
    fn keeps_comments_backs_up_and_shows_a_diff() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_config(tmp.path());
        let file = tmp.path().join("uv.toml");
        let original = "# my settings\ncache-dir = \"/old\"\n\n[pip]\nindex-url = \"https://example.org/simple\" # mirror\n";
        std::fs::write(&file, original).unwrap();
        let target = tmp.path().join("new-cache");
        std::fs::create_dir(&target).unwrap();

        let (change, _) =
            plan_change(&env, UvConfigKey::CacheDir, target.to_str().unwrap()).unwrap();
        let kinds: Vec<_> = change
            .diff
            .iter()
            .filter(|l| l.kind != DiffKind::Same)
            .map(|l| (l.kind, l.text.as_str()))
            .collect();
        assert_eq!(kinds.len(), 2, "{kinds:?}");
        assert_eq!(kinds[0], (DiffKind::Removed, "cache-dir = \"/old\""));
        assert_eq!(kinds[1].0, DiffKind::Added);

        apply_change(
            &env,
            UvConfigKey::CacheDir,
            target.to_str().unwrap(),
            &change.base,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(tmp.path().join("uv.toml.bak")).unwrap(),
            original
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# my settings\n"));
        assert!(text.contains("# mirror"));
    }

    #[test]
    fn refuses_stale_previews_bad_values_and_broken_files() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_with_config(tmp.path());
        let target = tmp.path().to_str().unwrap().to_string();
        let (change, _) = plan_change(&env, UvConfigKey::CacheDir, &target).unwrap();
        std::fs::write(tmp.path().join("uv.toml"), "# edited meanwhile\n").unwrap();
        assert!(apply_change(&env, UvConfigKey::CacheDir, &target, &change.base).is_err());

        assert!(validate_value(UvConfigKey::CacheDir, "relative/path").is_err());
        assert!(
            validate_value(
                UvConfigKey::CacheDir,
                tmp.path().join("missing").to_str().unwrap()
            )
            .is_err()
        );
        assert!(validate_value(UvConfigKey::CacheDir, "").is_err());

        std::fs::write(tmp.path().join("uv.toml"), "not = = toml").unwrap();
        assert!(matches!(
            plan_change(&env, UvConfigKey::CacheDir, &target),
            Err(AppError::ParseFailed { .. })
        ));
    }

    #[test]
    fn reports_env_overrides_and_disabled_config() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = env_with_config(tmp.path());
        env.insert("UV_CACHE_DIR".into(), "/elsewhere".into());
        env.insert("UV_NO_CONFIG".into(), "1".into());
        let (change, _) =
            plan_change(&env, UvConfigKey::CacheDir, tmp.path().to_str().unwrap()).unwrap();
        assert_eq!(change.overridden_by.as_deref(), Some("UV_CACHE_DIR"));
        assert!(change.config_disabled);
    }

    #[test]
    fn diff_marks_additions_and_removals() {
        let d = line_diff("a\nb\nc", "a\nx\nc\nd");
        let k: Vec<_> = d.iter().map(|l| (l.kind, l.text.as_str())).collect();
        assert_eq!(
            k,
            [
                (DiffKind::Same, "a"),
                (DiffKind::Removed, "b"),
                (DiffKind::Added, "x"),
                (DiffKind::Same, "c"),
                (DiffKind::Added, "d"),
            ]
        );
    }
}
