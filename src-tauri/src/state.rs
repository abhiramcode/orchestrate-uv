use std::sync::Arc;

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uvd_core::Core;
use uvd_core::core::CorePaths;
use uvd_core::operations::{EventSink, OpEvent};

/// Typed event for operation progress (`events.opEventPayload` in `src/bindings.ts`).
#[derive(Debug, Clone, serde::Serialize, specta::Type, tauri_specta::Event)]
pub struct OpEventPayload(pub OpEvent);

/// Shared state for commands.
pub struct AppState {
    pub core: Arc<Core>,
}

impl AppState {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        let paths = CorePaths {
            config_dir: app.path().app_config_dir()?,
            data_dir: app.path().app_data_dir()?,
        };
        let handle = app.clone();
        let sink: EventSink = Arc::new(move |event| {
            if let Err(e) = OpEventPayload(event).emit(&handle) {
                tracing::warn!(error = %e, "failed to emit operation event");
            }
        });
        Ok(Self {
            core: Arc::new(Core::new(paths, sink)),
        })
    }
}
