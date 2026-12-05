use std::collections::HashMap;
use std::time::Duration;

use tauri::{AppHandle, State};

use crate::auth;
use crate::error::{AppError, AppResult};
use crate::roblox::api::normalize_cookie;
use crate::state::AppState;
use crate::vault::models::{Account, AccountUpdate, Group, GroupInput};

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<Account>> {
    state.vault.with(|v| v.list_accounts())
}

/// Headshot URLs by Roblox user ID (public data, fetched without any cookie).
#[tauri::command]
pub async fn account_avatars(state: State<'_, AppState>, user_ids: Vec<i64>) -> AppResult<HashMap<i64, String>> {
    state.api.headshots(&user_ids).await
}

/// Opens the official Roblox sign-in page; the result arrives as an `auth://login` event.
#[tauri::command]
pub async fn begin_login(app: AppHandle, state: State<'_, AppState>) -> AppResult<String> {
    auth::begin_login(&app, state.vault.clone(), state.api.clone())
}

/// Adds an account from a pasted `.ROBLOSECURITY` value.
#[tauri::command]
pub async fn import_cookie(state: State<'_, AppState>, cookie: String) -> AppResult<Account> {
    let cookie = normalize_cookie(&zeroize::Zeroizing::new(cookie))?;
    let user = state.api.authenticated_user(&cookie).await?;
    state.vault.with(|v| v.upsert_account(&user, &cookie))
}

#[tauri::command]
pub async fn update_account(state: State<'_, AppState>, id: String, update: AccountUpdate) -> AppResult<Account> {
    state.vault.with(|v| v.update_account(&id, &update))
}

#[tauri::command]
pub async fn set_favourite(state: State<'_, AppState>, id: String, favourite: bool) -> AppResult<()> {
    state.vault.with(|v| v.set_favourite(&id, favourite))
}

#[tauri::command]
pub async fn delete_account(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.vault.with(|v| v.delete_account(&id))
}

/// Checks each account's saved session against Roblox and refreshes its name.
#[tauri::command]
pub async fn validate_accounts(state: State<'_, AppState>, ids: Vec<String>) -> AppResult<Vec<Account>> {
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        let cookie = state.vault.with(|v| v.account_cookie(id))?;
        match state.api.authenticated_user(&cookie).await {
            Ok(user) => state.vault.with(|v| v.mark_validated(id, Some(&user), true))?,
            Err(AppError::CookieInvalid) => state.vault.with(|v| v.mark_validated(id, None, false))?,
            Err(e) => return Err(e),
        }
    }
    state.vault.with(|v| v.list_accounts())
}

#[tauri::command]
pub async fn list_groups(state: State<'_, AppState>) -> AppResult<Vec<Group>> {
    state.vault.with(|v| v.list_groups())
}

#[tauri::command]
pub async fn create_group(state: State<'_, AppState>, input: GroupInput) -> AppResult<Group> {
    state.vault.with(|v| v.create_group(&input))
}

#[tauri::command]
pub async fn update_group(state: State<'_, AppState>, id: String, input: GroupInput) -> AppResult<()> {
    state.vault.with(|v| v.update_group(&id, &input))
}

#[tauri::command]
pub async fn delete_group(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.vault.with(|v| v.delete_group(&id))
}
