//! Thin `#[tauri::command]` wrappers. Business logic lives in the domain modules.

pub mod accounts;
pub mod launch;
pub mod profiles;
pub mod system;
pub mod vault;

use crate::error::{AppError, AppResult};

/// Runs CPU-heavy or blocking work (Argon2, SQLCipher key derivation) off the async workers.
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Invalid(format!("background task failed: {e}")))?
}
