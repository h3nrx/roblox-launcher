use std::sync::Arc;

use tauri::AppHandle;

use crate::engine::Engine;
use crate::error::AppResult;
use crate::paths::AppPaths;
use crate::roblox::api::RobloxApi;
use crate::settings::SettingsStore;
use crate::vault::VaultHandle;

pub struct AppState {
    pub paths: AppPaths,
    pub vault: Arc<VaultHandle>,
    pub settings: Arc<SettingsStore>,
    pub api: RobloxApi,
    pub engine: Arc<Engine>,
}

impl AppState {
    pub fn init(app: &AppHandle) -> AppResult<Self> {
        let paths = AppPaths::resolve(app)?;
        let vault = Arc::new(VaultHandle::new(paths.vault_db.clone(), paths.vault_key.clone()));
        let settings = Arc::new(SettingsStore::load(paths.settings.clone()));
        let api = RobloxApi::new()?;
        let engine = Engine::new(app.clone(), vault.clone(), settings.clone(), api.clone(), paths.clone());
        Ok(Self {
            paths,
            vault,
            settings,
            api,
            engine,
        })
    }
}
