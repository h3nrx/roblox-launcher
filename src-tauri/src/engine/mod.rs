//! The engine owns every client session: launching, supervising and controlling them.

mod launch;
pub mod logwatch;
pub mod session;
mod supervisor;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::launcher::{fflags::FlagOverlay, setup};
use crate::paths::AppPaths;
use crate::platform::singleton::{MutexState, MutexStatus, SingletonHolder};
use crate::roblox::api::RobloxApi;
use crate::settings::SettingsStore;
use crate::vault::VaultHandle;
pub use session::{SessionInfo, SessionPolicy};
use session::SessionEntry;

pub const EVT_SESSIONS: &str = "sessions://changed";
pub const EVT_NOTICE: &str = "app://notice";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LaunchStrategy {
    /// One at a time: launch, optionally wait until in a server, wait `delay_ms`, next.
    Sequential { delay_ms: u64, wait_for_join: bool },
    /// Up to `max_concurrent` clients loading at once, spawns at least `stagger_ms` apart.
    Parallel { max_concurrent: u32, stagger_ms: u64 },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub account_ids: Vec<String>,
    pub target: String,
    /// Overrides each account's own profile when set.
    pub profile_id: Option<String>,
    pub strategy: LaunchStrategy,
    pub policy: SessionPolicy,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchBatch {
    pub batch_id: Uuid,
    pub session_ids: Vec<Uuid>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionAction {
    Focus,
    Minimize,
    Restore,
    /// Ends the client and its helper processes immediately.
    Close,
    /// Same as `Close`; kept for API compatibility.
    Kill,
    TrimMemory,
    /// Rejoin now, or relaunch a session that has ended.
    Rejoin,
    /// Stop a queued or launching session.
    Cancel,
    /// Remove an ended session from the list.
    Dismiss,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub level: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiInstanceStatus {
    pub enabled: bool,
    pub active: bool,
    pub mutexes: Vec<MutexStatus>,
}

pub(crate) struct Registry {
    entries: HashMap<Uuid, (u64, SessionEntry)>,
}

pub struct Engine {
    app: AppHandle,
    vault: Arc<VaultHandle>,
    settings: Arc<SettingsStore>,
    api: RobloxApi,
    paths: AppPaths,
    overlay: FlagOverlay,
    singleton: SingletonHolder,
    singleton_status: Mutex<Vec<MutexStatus>>,
    registry: Mutex<Registry>,
    seq: AtomicU64,
    /// Serialises the spawn critical section; holds the time of the last spawn.
    spawn_gate: tokio::sync::Mutex<Option<Instant>>,
    batches: Mutex<HashMap<Uuid, CancellationToken>>,
    claimed_logs: Mutex<HashSet<PathBuf>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Engine {
    pub fn new(
        app: AppHandle,
        vault: Arc<VaultHandle>,
        settings: Arc<SettingsStore>,
        api: RobloxApi,
        paths: AppPaths,
    ) -> Arc<Self> {
        Arc::new(Self {
            overlay: FlagOverlay::new(paths.fflag_backups.clone()),
            singleton: SingletonHolder::spawn(),
            singleton_status: Mutex::new(Vec::new()),
            registry: Mutex::new(Registry {
                entries: HashMap::new(),
            }),
            seq: AtomicU64::new(0),
            spawn_gate: tokio::sync::Mutex::new(None),
            batches: Mutex::new(HashMap::new()),
            claimed_logs: Mutex::new(HashSet::new()),
            app,
            vault,
            settings,
            api,
            paths,
        })
    }

    pub async fn install_roblox(&self) -> AppResult<()> {
        let _gate = self.spawn_gate.try_lock().map_err(|_| {
            AppError::Invalid("A Roblox launch or installation is already in progress.".into())
        })?;
        if self.sessions().iter().any(|session| !session.state.is_terminal()) {
            return Err(AppError::Invalid("Close Roblox clients and cancel queued launches before opening Setup.".into()));
        }
        setup::install().await
    }

    pub fn start(self: &Arc<Self>) {
        self.overlay.restore_leftovers();
        if self.settings.get().multi_instance {
            self.refresh_singleton();
        }
        let this = self.clone();
        tauri::async_runtime::spawn(async move { this.supervise().await });
    }

    /// Restores FastFlag files and optionally closes clients. Called on app exit.
    pub fn shutdown(&self) {
        if self.settings.get().close_clients_on_exit {
            let mut reg = lock(&self.registry);
            for (_, e) in reg.entries.values_mut() {
                e.user_closing = true;
                if let Some(p) = e.detach_process() {
                    p.terminate();
                }
            }
        }
        self.overlay.restore_all();
        self.singleton.release();
    }

    // ── multi-instance ──────────────────────────────────────────────────────

    pub(crate) fn refresh_singleton(&self) -> Vec<MutexStatus> {
        let names = self.settings.get().singleton_names;
        let status = self.singleton.acquire(&names);
        if !status.is_empty() && !status.iter().any(|s| matches!(s.state, MutexState::Owned)) {
            tracing::warn!("multi-instance inactive: a Roblox client already owns the singleton");
        }
        *lock(&self.singleton_status) = status.clone();
        status
    }

    pub fn multi_instance_status(&self) -> MultiInstanceStatus {
        let enabled = self.settings.get().multi_instance;
        let mutexes = if enabled { self.refresh_singleton() } else { lock(&self.singleton_status).clone() };
        MultiInstanceStatus {
            enabled,
            active: mutexes.iter().any(|m| matches!(m.state, MutexState::Owned)),
            mutexes,
        }
    }

    pub fn set_multi_instance(&self, enabled: bool) -> MultiInstanceStatus {
        if enabled {
            self.refresh_singleton();
        } else {
            self.singleton.release();
            lock(&self.singleton_status).clear();
        }
        self.multi_instance_status()
    }

    // ── session registry ────────────────────────────────────────────────────

    pub(crate) fn insert(&self, entry: SessionEntry) {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        lock(&self.registry).entries.insert(entry.info.id, (seq, entry));
    }

    /// Runs `f` on one session. Never emit or await inside `f`.
    pub(crate) fn update<R>(&self, id: Uuid, f: impl FnOnce(&mut SessionEntry) -> R) -> Option<R> {
        lock(&self.registry).entries.get_mut(&id).map(|(_, e)| f(e))
    }

    pub fn sessions(&self) -> Vec<SessionInfo> {
        let reg = lock(&self.registry);
        let mut list: Vec<_> = reg.entries.values().map(|(seq, e)| (*seq, e.info.clone())).collect();
        list.sort_by_key(|(seq, _)| *seq);
        list.into_iter().map(|(_, i)| i).collect()
    }

    pub(crate) fn emit(&self) {
        let _ = self.app.emit(EVT_SESSIONS, self.sessions());
    }

    pub(crate) fn notice(&self, level: &'static str, message: impl Into<String>) {
        let _ = self.app.emit(
            EVT_NOTICE,
            Notice {
                level,
                message: message.into(),
            },
        );
    }

    pub fn cancel_batch(&self, batch_id: Uuid) {
        if let Some(token) = lock(&self.batches).remove(&batch_id) {
            token.cancel();
        }
    }
}
