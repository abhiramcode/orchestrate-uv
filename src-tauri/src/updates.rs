//! The app's own updates (ROADMAP Phase 7): `tauri-plugin-updater`, a signed `latest.json` on GitHub Releases.
//! Tauri-only, so it lives in the shell instead of `uvd-core`. The frontend gets no updater permissions:
//! it calls these two commands.
//!
//! Until the release repository and signing key exist, `tauri.conf.json` carries placeholders
//! (docs/RELEASING.md → Updater). They are recognised here and reported as "not configured" without any
//! network request.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;
use uvd_core::AppError;

/// Marker values in `plugins.updater` that mean "not set up yet".
const PLACEHOLDER_PUBKEY: &str = "UPDATER_PUBKEY_NOT_SET";
const PLACEHOLDER_REPO: &str = "OWNER/REPO";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AppUpdateState {
    UpToDate,
    Available,
    /// This build has no release feed / signing key configured.
    NotConfigured,
    /// The check failed (offline, GitHub error, bad signature metadata …).
    Unknown,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateCheck {
    pub state: AppUpdateState,
    pub current_version: String,
    pub version: Option<String>,
    /// Release notes from `latest.json`.
    pub notes: Option<String>,
    pub error: Option<String>,
}

/// Whether `plugins.updater` in the app config still holds the placeholders.
fn configured(app: &AppHandle) -> bool {
    let Some(cfg) = app.config().plugins.0.get("updater") else {
        return false;
    };
    let pubkey = cfg
        .get("pubkey")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let endpoints = cfg
        .get("endpoints")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    !pubkey.is_empty()
        && pubkey != PLACEHOLDER_PUBKEY
        && !endpoints.is_empty()
        && !endpoints
            .iter()
            .any(|e| e.as_str().is_some_and(|s| s.contains(PLACEHOLDER_REPO)))
}

fn failed(message: impl ToString) -> AppError {
    AppError::Io {
        path: None,
        message: message.to_string(),
    }
}

pub async fn check(app: &AppHandle) -> AppUpdateCheck {
    let current_version = app.package_info().version.to_string();
    let result = |state, version: Option<String>, notes, error| AppUpdateCheck {
        state,
        current_version: current_version.clone(),
        version,
        notes,
        error,
    };
    if !configured(app) {
        return result(AppUpdateState::NotConfigured, None, None, None);
    }
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => return result(AppUpdateState::Unknown, None, None, Some(e.to_string())),
    };
    match updater.check().await {
        Ok(Some(update)) => result(
            AppUpdateState::Available,
            Some(update.version.clone()),
            update.body.clone(),
            None,
        ),
        Ok(None) => result(AppUpdateState::UpToDate, None, None, None),
        Err(e) => result(AppUpdateState::Unknown, None, None, Some(e.to_string())),
    }
}

/// Download, verify (signature + signed version) and install the update, then restart into it.
/// On Windows the installer takes over and the app exits.
pub async fn install(app: &AppHandle) -> Result<(), AppError> {
    if !configured(app) {
        return Err(AppError::InvalidInput {
            field: "update".into(),
            reason: "updates aren't set up in this build".into(),
        });
    }
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?
        .ok_or_else(|| failed("no update is available any more"))?;
    tracing::info!(version = %update.version, "installing app update");
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
    app.restart();
}
