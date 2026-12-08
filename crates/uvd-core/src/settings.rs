//! `AppSettings` (docs/IPC_CONTRACTS.md → Core models) and partial updates.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct AppSettings {
    pub version: u32,
    pub theme: ThemePref,
    /// Use this uv executable instead of the one found on PATH.
    pub uv_path_override: Option<String>,
    /// Preferred terminal app for "Open in terminal" (Phase 5).
    pub terminal: Option<String>,
    /// Project scanner depth (Phase 5).
    pub scan_max_depth: u8,
    pub scan_exclude: Vec<String>,
    /// Open the Activity panel automatically when an operation starts.
    pub auto_open_activity: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: ThemePref::System,
            uv_path_override: None,
            terminal: None,
            scan_max_depth: 4,
            scan_exclude: [
                "node_modules",
                ".git",
                ".venv",
                "venv",
                "__pycache__",
                "target",
                "dist",
                "build",
            ]
            .map(String::from)
            .to_vec(),
            auto_open_activity: true,
        }
    }
}

/// Partial update from the frontend. `None` = leave unchanged.
/// For `uv_path_override`, `Some("")` clears the override.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SettingsPatch {
    pub theme: Option<ThemePref>,
    pub uv_path_override: Option<String>,
    pub terminal: Option<String>,
    pub scan_max_depth: Option<u8>,
    pub scan_exclude: Option<Vec<String>>,
    pub auto_open_activity: Option<bool>,
}

impl AppSettings {
    /// Validate and apply a patch, returning the new settings. `self` is unchanged on error.
    pub fn apply(&self, patch: SettingsPatch) -> AppResult<AppSettings> {
        let mut next = self.clone();
        if let Some(theme) = patch.theme {
            next.theme = theme;
        }
        if let Some(path) = patch.uv_path_override {
            let path = path.trim().to_string();
            if path.is_empty() {
                next.uv_path_override = None;
            } else {
                let p = Path::new(&path);
                if !p.is_absolute() {
                    return Err(invalid("uvPathOverride", "must be an absolute path"));
                }
                if !p.is_file() {
                    return Err(invalid("uvPathOverride", "file does not exist"));
                }
                next.uv_path_override = Some(path);
            }
        }
        if let Some(terminal) = patch.terminal {
            let terminal = terminal.trim().to_string();
            next.terminal = (!terminal.is_empty()).then_some(terminal);
        }
        if let Some(depth) = patch.scan_max_depth {
            if !(1..=12).contains(&depth) {
                return Err(invalid("scanMaxDepth", "must be between 1 and 12"));
            }
            next.scan_max_depth = depth;
        }
        if let Some(exclude) = patch.scan_exclude {
            next.scan_exclude = exclude
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(auto) = patch.auto_open_activity {
            next.auto_open_activity = auto;
        }
        next.version = SETTINGS_VERSION;
        Ok(next)
    }
}

fn invalid(field: &str, reason: &str) -> AppError {
    AppError::InvalidInput {
        field: field.into(),
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_partial_updates() {
        let s = AppSettings::default();
        let next = s
            .apply(SettingsPatch {
                theme: Some(ThemePref::Dark),
                scan_max_depth: Some(6),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(next.theme, ThemePref::Dark);
        assert_eq!(next.scan_max_depth, 6);
        assert_eq!(next.scan_exclude, s.scan_exclude);
    }

    #[test]
    fn rejects_bad_values_without_changing_anything() {
        let s = AppSettings::default();
        let err = s
            .apply(SettingsPatch {
                scan_max_depth: Some(0),
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidInput { .. }));
        let err = s
            .apply(SettingsPatch {
                uv_path_override: Some("relative/uv".into()),
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidInput { .. }));
    }

    #[test]
    fn empty_override_clears_it() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("uv-custom");
        std::fs::write(&exe, b"").unwrap();
        let s = AppSettings::default()
            .apply(SettingsPatch {
                uv_path_override: Some(exe.display().to_string()),
                ..Default::default()
            })
            .unwrap();
        assert!(s.uv_path_override.is_some());
        let cleared = s
            .apply(SettingsPatch {
                uv_path_override: Some("  ".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(cleared.uv_path_override, None);
    }

    #[test]
    fn old_files_get_new_defaults() {
        let parsed: AppSettings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(parsed.theme, ThemePref::Light);
        assert_eq!(parsed.scan_max_depth, 4);
        assert!(parsed.auto_open_activity);
    }
}
