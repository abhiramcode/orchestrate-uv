//! IPC commands. Each one translates arguments, calls one `Core` method, and returns its result.
//! Keep them ≤ 15 lines (docs/ARCHITECTURE.md → Layering rules).

use tauri::State;
use uvd_core::AppError;
use uvd_core::core::UvStatus;

use crate::state::AppState;

/// Health check for the IPC bridge.
#[tauri::command]
#[specta::specta]
pub fn ping() -> String {
    "pong".to_string()
}

/// uv location, version and install method. A missing uv is reported as `found: false`.
#[tauri::command]
#[specta::specta]
pub async fn get_uv_status(state: State<'_, AppState>) -> Result<UvStatus, AppError> {
    state.core.uv_status().await
}
