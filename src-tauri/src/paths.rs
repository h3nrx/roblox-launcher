use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub vault_db: PathBuf,
    pub vault_key: PathBuf,
    pub settings: PathBuf,
    pub fflag_backups: PathBuf,
    /// `%LOCALAPPDATA%`, where Roblox and the bootstrappers install.
    pub local_appdata: PathBuf,
}

impl AppPaths {
    pub fn resolve(app: &AppHandle) -> AppResult<Self> {
        let data_dir = app.path().app_local_data_dir()?;
        std::fs::create_dir_all(&data_dir)?;
        let local_appdata = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| AppError::Invalid("LOCALAPPDATA is not set".into()))?;
        Ok(Self {
            vault_db: data_dir.join("vault.db"),
            vault_key: data_dir.join("vault.key"),
            settings: data_dir.join("settings.json"),
            fflag_backups: data_dir.join("fflag-backups"),
            local_appdata,
        })
    }

    pub fn roblox_logs_dir(&self) -> PathBuf {
        self.local_appdata.join("Roblox").join("logs")
    }
}
