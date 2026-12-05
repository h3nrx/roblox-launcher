use tauri::State;

use crate::error::AppResult;
use crate::launcher::profile::PerformanceProfile;
use crate::state::AppState;

#[tauri::command]
pub async fn list_profiles(state: State<'_, AppState>) -> AppResult<Vec<PerformanceProfile>> {
    state.vault.with(|v| v.list_profiles())
}

#[tauri::command]
pub async fn save_profile(state: State<'_, AppState>, profile: PerformanceProfile) -> AppResult<PerformanceProfile> {
    state.vault.with(|v| v.save_profile(profile))
}

#[tauri::command]
pub async fn delete_profile(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.vault.with(|v| v.delete_profile(&id))
}
