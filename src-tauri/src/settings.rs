use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::util::write_atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchMode {
    /// Spawn `RobloxPlayerBeta.exe` from a detected or configured install.
    Direct,
    /// Hand a `roblox-player:` URI to the registered handler (official launcher or a bootstrapper).
    Protocol,
}

/// Non-secret settings, stored as plain JSON next to the vault.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub launch_mode: LaunchMode,
    /// Explicit `RobloxPlayerBeta.exe` for Direct mode. `None` picks the best detected install.
    pub client_path: Option<PathBuf>,
    pub multi_instance: bool,
    pub singleton_names: Vec<String>,
    pub default_profile_id: Option<String>,
    /// Retitle each client window with its account name.
    pub label_windows: bool,
    /// How long the spawn lock is held after start-up while a FastFlag overlay is active,
    /// so the client reads its own flags before the next launch rewrites the file.
    pub settle_ms: u64,
    pub protocol_timeout_ms: u64,
    pub join_timeout_ms: u64,
    pub rejoin_delay_ms: u64,
    /// A disconnect only counts if no new join follows within this window (teleports).
    pub rejoin_grace_ms: u64,
    pub rejoin_max_attempts: u32,
    pub rejoin_window_secs: u64,
    pub rejoin_same_server: bool,
    pub restart_delay_ms: u64,
    pub restart_max: u32,
    pub close_clients_on_exit: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            launch_mode: LaunchMode::Direct,
            client_path: None,
            multi_instance: true,
            singleton_names: vec![
                "ROBLOX_singletonMutex".into(),
                "ROBLOX_singletonEvent".into(),
            ],
            default_profile_id: None,
            label_windows: true,
            settle_ms: 6_000,
            protocol_timeout_ms: 180_000,
            join_timeout_ms: 90_000,
            rejoin_delay_ms: 5_000,
            rejoin_grace_ms: 12_000,
            rejoin_max_attempts: 5,
            rejoin_window_secs: 600,
            rejoin_same_server: true,
            restart_delay_ms: 5_000,
            restart_max: 3,
            close_clients_on_exit: false,
        }
    }
}

pub struct SettingsStore {
    path: PathBuf,
    inner: RwLock<AppSettings>,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let settings = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            inner: RwLock::new(settings),
        }
    }

    pub fn get(&self) -> AppSettings {
        self.inner.read().expect("settings lock").clone()
    }

    pub fn save(&self, settings: AppSettings) -> AppResult<AppSettings> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(&settings)?)?;
        *self.inner.write().expect("settings lock") = settings.clone();
        Ok(settings)
    }
}
