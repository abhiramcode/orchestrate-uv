use std::sync::Arc;

use uvd_core::Core;

/// Shared state for commands. Cheap to clone.
pub struct AppState {
    pub core: Arc<Core>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            core: Arc::new(Core::new()),
        }
    }
}
