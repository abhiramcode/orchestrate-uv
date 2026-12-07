//! uv Desktop core: every piece of logic lives here, independent of Tauri (docs/ARCHITECTURE.md).
//!
//! Layering: services (`core`) → `uv` (arg builders + parsers) → `runner` (the only place that
//! spawns processes). `env` provides the user's effective environment for uv.

pub mod core;
pub mod env;
pub mod error;
pub mod runner;
pub mod uv;

pub use crate::core::Core;
pub use crate::error::{AppError, AppResult};
