use tauri::State;

use super::blocking;
use crate::error::AppResult;
use crate::state::AppState;
use crate::vault::VaultStatus;

fn non_empty(p: Option<String>) -> Option<String> {
    p.filter(|s| !s.is_empty())
}

#[tauri::command]
pub async fn vault_status(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    Ok(state.vault.status())
}

#[tauri::command]
pub async fn vault_create(state: State<'_, AppState>, password: Option<String>) -> AppResult<VaultStatus> {
    let vault = state.vault.clone();
    blocking(move || vault.create(non_empty(password).as_deref())).await?;
    Ok(state.vault.status())
}

#[tauri::command]
pub async fn vault_unlock(state: State<'_, AppState>, password: Option<String>) -> AppResult<VaultStatus> {
    let vault = state.vault.clone();
    blocking(move || vault.unlock(non_empty(password).as_deref())).await?;
    Ok(state.vault.status())
}

#[tauri::command]
pub async fn vault_lock(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    state.vault.lock();
    Ok(state.vault.status())
}

#[tauri::command]
pub async fn vault_change_password(
    state: State<'_, AppState>,
    current: Option<String>,
    new_password: Option<String>,
) -> AppResult<VaultStatus> {
    let vault = state.vault.clone();
    blocking(move || vault.change_password(non_empty(current).as_deref(), non_empty(new_password).as_deref())).await?;
    Ok(state.vault.status())
}
