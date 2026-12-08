//! Orchestrate uv core: every piece of logic lives here, independent of Tauri (docs/ARCHITECTURE.md).
//!
//! Layering: services (`core`) → `uv` (arg builders + parsers) → `runner` (the only place that
//! spawns processes). `env` provides the user's effective environment for uv; `operations` runs
//! mutating actions; `store`/`settings` hold app-owned preferences.

pub mod config;
pub mod core;
pub mod env;
pub mod error;
pub mod operations;
pub mod platform;
pub mod projects;
pub mod runner;
pub mod settings;
pub mod store;
pub mod uv;

pub use crate::core::Core;
pub use crate::error::{AppError, AppResult};
