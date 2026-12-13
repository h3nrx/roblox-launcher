use tauri::State;

use crate::engine::MultiInstanceStatus;
use crate::error::AppResult;
use crate::launcher::install::{self, InstallReport};
use crate::launcher::setup::{self, RobloxVersion};
use crate::settings::AppSettings;
use crate::state::AppState;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    Ok(state.settings.get())
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> AppResult<AppSettings> {
    let previous = state.settings.get();
    let saved = state.settings.save(settings)?;
    if previous.multi_instance != saved.multi_instance || previous.singleton_names != saved.singleton_names {
        state.engine.set_multi_instance(saved.multi_instance);
    }
    Ok(saved)
}

#[tauri::command]
pub async fn detect_clients(state: State<'_, AppState>) -> AppResult<InstallReport> {
    Ok(install::report(&state.settings.get(), &state.paths.local_appdata))
}

#[tauri::command]
pub async fn latest_roblox_version() -> AppResult<RobloxVersion> {
    setup::latest_version().await
}

#[tauri::command]
pub async fn install_roblox(state: State<'_, AppState>) -> AppResult<InstallReport> {
    state.engine.install_roblox().await?;
    detect_clients(state).await
}

#[tauri::command]
pub async fn multi_instance_status(state: State<'_, AppState>) -> AppResult<MultiInstanceStatus> {
    Ok(state.engine.multi_instance_status())
}
