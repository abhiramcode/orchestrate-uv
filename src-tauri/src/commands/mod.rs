//! IPC commands. Each one translates arguments, calls one `Core` method, and returns its result.
//! Keep them ≤ 15 lines (docs/ARCHITECTURE.md → Layering rules).

use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;
use uvd_core::AppError;
use uvd_core::config::{UvConfigChange, UvConfigKey};
use uvd_core::core::{ShellInfo, UvConfigSaved, UvStatus};
use uvd_core::operations::{OpId, Operation, OutputLine};
use uvd_core::projects::{ProjectDetail, ProjectsOverview};
use uvd_core::settings::{AppSettings, SettingsPatch};
use uvd_core::uv::cache::{CacheBreakdown, CacheSummary};
use uvd_core::uv::dirs::UvDirs;
use uvd_core::uv::project::{DepTarget, EnvPackage, ProjectStatus};
use uvd_core::uv::python::{PythonDownload, PythonInstall};
use uvd_core::uv::self_update::UvUpdateCheck;
use uvd_core::uv::tools::{OutdatedTool, ToolsOverview};

use crate::state::AppState;

type Res<T> = Result<T, AppError>;

/// Health check for the IPC bridge.
#[tauri::command]
#[specta::specta]
pub fn ping() -> String {
    "pong".to_string()
}

/// uv location, version and install method. A missing uv is reported as `found: false`.
#[tauri::command]
#[specta::specta]
pub async fn get_uv_status(state: State<'_, AppState>) -> Res<UvStatus> {
    state.core.uv_status().await
}

/// uv's cache / Python / tool directories, each with where its value comes from.
#[tauri::command]
#[specta::specta]
pub async fn get_uv_dirs(state: State<'_, AppState>) -> Res<UvDirs> {
    state.core.uv_dirs().await
}

#[tauri::command]
#[specta::specta]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.core.settings()
}

#[tauri::command]
#[specta::specta]
pub fn update_settings(state: State<'_, AppState>, patch: SettingsPatch) -> Res<AppSettings> {
    state.core.update_settings(patch)
}

/// Operation history, newest first.
#[tauri::command]
#[specta::specta]
pub fn list_operations(state: State<'_, AppState>) -> Vec<Operation> {
    state.core.list_operations()
}

#[tauri::command]
#[specta::specta]
pub fn get_operation_log(state: State<'_, AppState>, id: OpId) -> Res<Vec<OutputLine>> {
    state.core.operation_log(id)
}

#[tauri::command]
#[specta::specta]
pub fn cancel_operation(state: State<'_, AppState>, id: OpId) -> Res<()> {
    state.core.cancel_operation(id)
}

/// Start `uv self update` (standalone installs only). Progress arrives as `OpEventPayload` events.
#[tauri::command]
#[specta::specta]
pub async fn uv_self_update(state: State<'_, AppState>) -> Res<Operation> {
    state.core.uv_self_update().await
}

/// Run the official uv installer (onboarding, only when uv is missing).
#[tauri::command]
#[specta::specta]
pub async fn uv_install(state: State<'_, AppState>) -> Res<Operation> {
    state.core.uv_install().await
}

// ------------------------------------------------------------------ Python (Phase 2)

/// Installed interpreters, one row per install.
#[tauri::command]
#[specta::specta]
pub async fn list_pythons(state: State<'_, AppState>) -> Res<Vec<PythonInstall>> {
    state.core.list_pythons().await
}

/// Versions uv can download (`all_versions`: every patch release, not just the newest per minor).
#[tauri::command]
#[specta::specta]
pub async fn list_python_downloads(
    state: State<'_, AppState>,
    all_versions: bool,
) -> Res<Vec<PythonDownload>> {
    state.core.list_python_downloads(all_versions).await
}

#[tauri::command]
#[specta::specta]
pub async fn python_install(
    state: State<'_, AppState>,
    request: String,
    set_default: bool,
) -> Res<Operation> {
    state.core.python_install(&request, set_default).await
}

#[tauri::command]
#[specta::specta]
pub async fn python_uninstall(state: State<'_, AppState>, key: String) -> Res<Operation> {
    state.core.python_uninstall(&key).await
}

#[tauri::command]
#[specta::specta]
pub async fn python_pin_global(state: State<'_, AppState>, version: String) -> Res<Operation> {
    state.core.python_pin_global(&version).await
}

/// The exact command `python_install` would run (validates the request; used for the live preview).
#[tauri::command]
#[specta::specta]
pub fn preview_python_install(
    state: State<'_, AppState>,
    request: String,
    set_default: bool,
) -> Res<String> {
    state.core.python_install_preview(&request, set_default)
}

// ------------------------------------------------------------------ Tools (Phase 3)

/// Installed tools and whether uv's tool bin dir is on PATH.
#[tauri::command]
#[specta::specta]
pub async fn list_tools(state: State<'_, AppState>) -> Res<ToolsOverview> {
    state.core.list_tools().await
}

/// Tools with a newer release on the index (network; empty if this uv can't tell).
#[tauri::command]
#[specta::specta]
pub async fn list_outdated_tools(state: State<'_, AppState>) -> Res<Vec<OutdatedTool>> {
    state.core.list_outdated_tools().await
}

#[tauri::command]
#[specta::specta]
pub async fn tool_install(
    state: State<'_, AppState>,
    spec: String,
    python: Option<String>,
) -> Res<Operation> {
    state.core.tool_install(&spec, python.as_deref()).await
}

/// Upgrade one tool, or all of them when `name` is null.
#[tauri::command]
#[specta::specta]
pub async fn tool_upgrade(state: State<'_, AppState>, name: Option<String>) -> Res<Operation> {
    state.core.tool_upgrade(name.as_deref()).await
}

#[tauri::command]
#[specta::specta]
pub async fn tool_uninstall(state: State<'_, AppState>, name: String) -> Res<Operation> {
    state.core.tool_uninstall(&name).await
}

#[tauri::command]
#[specta::specta]
pub async fn tool_update_shell(state: State<'_, AppState>) -> Res<Operation> {
    state.core.tool_update_shell().await
}

/// The exact command `tool_install` would run (validates the input; used for the live preview).
#[tauri::command]
#[specta::specta]
pub fn preview_tool_install(
    state: State<'_, AppState>,
    spec: String,
    python: Option<String>,
) -> Res<String> {
    state.core.tool_install_preview(&spec, python.as_deref())
}

// ------------------------------------------------------------------ Projects preview (Phase 5)

/// The exact command `project_add` would run (validates the input; used for the live preview).
#[tauri::command]
#[specta::specta]
pub fn preview_project_add(
    state: State<'_, AppState>,
    requirement: String,
    target: Option<DepTarget>,
) -> Res<String> {
    state
        .core
        .project_add_preview(&requirement, target.as_ref())
}

// ------------------------------------------------------------------ Cache (Phase 4)

/// Total size (from `uv cache size`; null when this uv can't report it) and the commands offered.
#[tauri::command]
#[specta::specta]
pub async fn get_cache_summary(state: State<'_, AppState>) -> Res<CacheSummary> {
    state.core.cache_summary().await
}

/// Approximate per-package sizes from a read-only walk of the cache.
#[tauri::command]
#[specta::specta]
pub async fn get_cache_breakdown(state: State<'_, AppState>) -> Res<CacheBreakdown> {
    state.core.cache_breakdown().await
}

#[tauri::command]
#[specta::specta]
pub async fn cache_prune(state: State<'_, AppState>) -> Res<Operation> {
    state.core.cache_prune().await
}

/// Remove the given packages from the cache; an empty list clears the whole cache.
#[tauri::command]
#[specta::specta]
pub async fn cache_clean(state: State<'_, AppState>, packages: Vec<String>) -> Res<Operation> {
    state.core.cache_clean(&packages).await
}

/// What saving a user `uv.toml` setting would change (diff, backup, overriding env var). Writes nothing.
#[tauri::command]
#[specta::specta]
pub async fn preview_uv_config_change(
    state: State<'_, AppState>,
    key: UvConfigKey,
    value: String,
) -> Res<UvConfigChange> {
    state.core.preview_uv_config_change(key, &value).await
}

/// Write a previewed setting to the user `uv.toml` (`base` comes from the preview).
#[tauri::command]
#[specta::specta]
pub async fn set_uv_config_value(
    state: State<'_, AppState>,
    key: UvConfigKey,
    value: String,
    base: String,
) -> Res<UvConfigSaved> {
    state.core.set_uv_config_value(key, &value, &base).await
}

/// Clear the cache folder uv used before the last move.
#[tauri::command]
#[specta::specta]
pub async fn cache_clean_previous(state: State<'_, AppState>) -> Res<Operation> {
    state.core.cache_clean_previous().await
}

// ------------------------------------------------------------------ Projects (Phase 5)

/// Watched folders (scanned) and individually added projects, with workspace members grouped.
#[tauri::command]
#[specta::specta]
pub async fn list_projects(state: State<'_, AppState>) -> Res<ProjectsOverview> {
    state.core.list_projects().await
}

/// Dependencies (with locked versions), members and summary. Reads files only.
#[tauri::command]
#[specta::specta]
pub async fn get_project(state: State<'_, AppState>, path: String) -> Res<ProjectDetail> {
    state.core.get_project(&path).await
}

/// Lock and environment status from `uv sync --dry-run` (may contact the index).
#[tauri::command]
#[specta::specta]
pub async fn get_project_status(state: State<'_, AppState>, path: String) -> Res<ProjectStatus> {
    state.core.get_project_status(&path).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_env_packages(state: State<'_, AppState>, path: String) -> Res<Vec<EnvPackage>> {
    state.core.list_env_packages(&path).await
}

#[tauri::command]
#[specta::specta]
pub fn add_watch_root(state: State<'_, AppState>, path: String) -> Res<()> {
    state.core.add_watch_root(&path).map(|_| ())
}

/// Stop watching a folder. Nothing on disk changes.
#[tauri::command]
#[specta::specta]
pub fn remove_watch_root(state: State<'_, AppState>, path: String) -> Res<()> {
    state.core.remove_watch_root(&path).map(|_| ())
}

#[tauri::command]
#[specta::specta]
pub fn add_project(state: State<'_, AppState>, path: String) -> Res<()> {
    state.core.add_project(&path).map(|_| ())
}

/// Forget a project. Nothing on disk changes.
#[tauri::command]
#[specta::specta]
pub fn remove_project(state: State<'_, AppState>, path: String) -> Res<()> {
    state.core.remove_project(&path).map(|_| ())
}

#[tauri::command]
#[specta::specta]
pub async fn project_sync(state: State<'_, AppState>, path: String) -> Res<Operation> {
    state.core.project_sync(&path).await
}

#[tauri::command]
#[specta::specta]
pub async fn project_lock(state: State<'_, AppState>, path: String) -> Res<Operation> {
    state.core.project_lock(&path).await
}

/// `uv add <requirement>`; `target` null = main dependencies.
#[tauri::command]
#[specta::specta]
pub async fn project_add(
    state: State<'_, AppState>,
    path: String,
    requirement: String,
    target: Option<DepTarget>,
) -> Res<Operation> {
    state
        .core
        .project_add(&path, &requirement, target.as_ref())
        .await
}

#[tauri::command]
#[specta::specta]
pub async fn project_remove(
    state: State<'_, AppState>,
    path: String,
    name: String,
    target: Option<DepTarget>,
) -> Res<Operation> {
    state
        .core
        .project_remove(&path, &name, target.as_ref())
        .await
}

/// Open a validated folder in the system file manager.
#[tauri::command]
#[specta::specta]
pub fn open_folder(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> Res<()> {
    let dir = state.core.openable_folder(&path)?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::Io {
            path: Some(dir.display().to_string()),
            message: e.to_string(),
        })
}

#[tauri::command]
#[specta::specta]
pub async fn open_terminal(state: State<'_, AppState>, path: String) -> Res<()> {
    state.core.open_terminal(&path).await
}

// ------------------------------------------------------------------ Polish (Phase 6)

/// Is a newer uv available? (`uv self update --dry-run`; standalone installs only, may contact GitHub.)
#[tauri::command]
#[specta::specta]
pub async fn check_uv_update(state: State<'_, AppState>) -> Res<UvUpdateCheck> {
    state.core.check_uv_update().await
}

/// Plain-text debug report (shown to the user before copying). Env vars are listed by name only.
#[tauri::command]
#[specta::specta]
pub async fn get_diagnostics(app: tauri::AppHandle, state: State<'_, AppState>) -> Res<String> {
    let shell = ShellInfo {
        app_name: app.package_info().name.clone(),
        app_version: app.package_info().version.to_string(),
        log_dir: app
            .path()
            .app_log_dir()
            .ok()
            .map(|d| d.display().to_string()),
    };
    Ok(state.core.diagnostics(&shell).await)
}

/// Re-read environment variables (PATH, UV_*) changed since the app started.
#[tauri::command]
#[specta::specta]
pub async fn reload_environment(state: State<'_, AppState>) -> Res<()> {
    state.core.reload_env().await;
    Ok(())
}

/// Open the app's own log folder in the file manager.
#[tauri::command]
#[specta::specta]
pub fn open_log_folder(app: tauri::AppHandle) -> Res<()> {
    let dir = app.path().app_log_dir().map_err(|e| AppError::Io {
        path: None,
        message: e.to_string(),
    })?;
    // The app's own folder (not uv's, not a project): creating it is fine if nothing was logged yet.
    std::fs::create_dir_all(&dir).map_err(|e| AppError::io(Some(&dir), &e))?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::Io {
            path: Some(dir.display().to_string()),
            message: e.to_string(),
        })
}

// ------------------------------------------------------------------ App updates (Phase 7)

/// Is a newer version of this app published? (`not configured` until the release feed exists.)
#[tauri::command]
#[specta::specta]
pub async fn check_app_update(app: tauri::AppHandle) -> Res<crate::updates::AppUpdateCheck> {
    Ok(crate::updates::check(&app).await)
}

/// Download, verify and install the app update, then restart. Only after the user confirmed.
#[tauri::command]
#[specta::specta]
pub async fn install_app_update(app: tauri::AppHandle) -> Res<()> {
    crate::updates::install(&app).await
}
