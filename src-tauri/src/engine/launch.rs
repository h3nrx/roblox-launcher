//! Batch orchestration and the per-session launch pipeline.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::session::{Relaunch, SessionEntry, SessionInfo, SessionSpec, SessionState};
use super::{lock, Engine, LaunchBatch, LaunchRequest, LaunchStrategy};
use crate::error::{AppError, AppResult};
use crate::launcher::target::{self, JoinTarget};
use crate::launcher::{install, spawn};
use crate::platform::process::ProcessHandle;
use crate::platform::singleton::MutexState;
use crate::roblox::launch_args::LaunchArgs;
use crate::settings::AppSettings;
use crate::util::now_ms;

const POLL: Duration = Duration::from_millis(500);

impl Engine {
    pub fn launch(self: &Arc<Self>, req: LaunchRequest) -> AppResult<LaunchBatch> {
        let target = target::parse(&req.target)?;
        if req.account_ids.is_empty() {
            return Err(AppError::Invalid("Select at least one account".into()));
        }
        let settings = self.settings.get();

        let active: HashSet<String> = lock(&self.registry)
            .entries
            .values()
            .filter(|(_, e)| !e.info.state.is_terminal())
            .map(|(_, e)| e.info.account_id.clone())
            .collect();

        let (accounts, profiles) = self.vault.with(|v| {
            let accounts = req
                .account_ids
                .iter()
                .map(|id| v.get_account(id))
                .collect::<AppResult<Vec<_>>>()?;
            Ok((accounts, v.list_profiles()?))
        })?;
        let find_profile =
            |id: Option<&str>| id.and_then(|id| profiles.iter().find(|p| p.id == id)).cloned();

        let gap = match req.strategy {
            LaunchStrategy::Parallel { stagger_ms, .. } => Duration::from_millis(stagger_ms),
            LaunchStrategy::Sequential { .. } => Duration::ZERO,
        };
        let batch_id = Uuid::new_v4();
        let batch_token = CancellationToken::new();
        let mut session_ids = Vec::new();
        let mut skipped = Vec::new();

        for acc in accounts {
            if active.contains(&acc.id) {
                skipped.push(format!("{} is already running", acc.label()));
                continue;
            }
            if !acc.cookie_valid {
                skipped.push(format!("{} needs to sign in again", acc.label()));
                continue;
            }
            let profile = find_profile(req.profile_id.as_deref())
                .or_else(|| find_profile(acc.profile_id.as_deref()))
                .or_else(|| find_profile(settings.default_profile_id.as_deref()));
            let id = Uuid::new_v4();
            let info = SessionInfo {
                id,
                batch_id,
                account_id: acc.id.clone(),
                account_label: acc.label().to_string(),
                target: target.clone(),
                target_label: target.label(),
                profile_name: profile.as_ref().map(|p| p.name.clone()),
                policy: req.policy,
                state: SessionState::Queued,
                pid: None,
                started_at: None,
                job_id: None,
                restarts: 0,
                rejoins: 0,
                last_error: None,
                warnings: Vec::new(),
                stats: None,
            };
            let spec = SessionSpec {
                account_id: acc.id.clone(),
                target: target.clone(),
                profile,
                min_spawn_gap: gap,
            };
            self.insert(SessionEntry::new(info, spec, batch_token.child_token()));
            session_ids.push(id);
        }

        if session_ids.is_empty() {
            return Err(AppError::Invalid(skipped.join("; ")));
        }
        lock(&self.batches).insert(batch_id, batch_token.clone());
        self.emit();

        let this = self.clone();
        let ids = session_ids.clone();
        let strategy = req.strategy;
        tauri::async_runtime::spawn(async move {
            this.run_batch(batch_id, ids, strategy, batch_token).await;
        });

        Ok(LaunchBatch {
            batch_id,
            session_ids,
            skipped,
        })
    }

    async fn run_batch(self: Arc<Self>, batch_id: Uuid, ids: Vec<Uuid>, strategy: LaunchStrategy, cancel: CancellationToken) {
        let join_timeout = Duration::from_millis(self.settings.get().join_timeout_ms);
        match strategy {
            LaunchStrategy::Sequential { delay_ms, wait_for_join } => {
                for (i, sid) in ids.iter().enumerate() {
                    if cancel.is_cancelled() {
                        self.cancel_queued(&ids[i..]);
                        break;
                    }
                    let launched = self.run_session(*sid).await;
                    if launched && wait_for_join {
                        self.wait_until_settled(*sid, join_timeout, &cancel).await;
                    }
                    if i + 1 < ids.len() && delay_ms > 0 {
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                            _ = cancel.cancelled() => {}
                        }
                    }
                }
            }
            LaunchStrategy::Parallel { max_concurrent, .. } => {
                let permits = Arc::new(Semaphore::new(max_concurrent.max(1) as usize));
                let mut tasks = JoinSet::new();
                for (i, sid) in ids.iter().copied().enumerate() {
                    let permit = tokio::select! {
                        p = permits.clone().acquire_owned() => p.expect("semaphore open"),
                        _ = cancel.cancelled() => {
                            self.cancel_queued(&ids[i..]);
                            break;
                        }
                    };
                    let this = self.clone();
                    let token = cancel.clone();
                    tasks.spawn(async move {
                        if this.run_session(sid).await {
                            this.wait_until_settled(sid, join_timeout, &token).await;
                        }
                        drop(permit);
                    });
                }
                while tasks.join_next().await.is_some() {}
            }
        }
        lock(&self.batches).remove(&batch_id);
    }

    fn cancel_queued(&self, ids: &[Uuid]) {
        for id in ids {
            self.update(*id, |e| {
                if e.info.state == SessionState::Queued {
                    e.info.state = SessionState::Cancelled;
                }
            });
        }
        self.emit();
    }

    /// Waits until a session is in a server, has ended, or `timeout` passes.
    async fn wait_until_settled(&self, sid: Uuid, timeout: Duration, cancel: &CancellationToken) {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline && !cancel.is_cancelled() {
            let state = self.update(sid, |e| e.info.state);
            match state {
                None => return,
                Some(s) if s == SessionState::InGame || s == SessionState::Disconnected || s.is_terminal() => return,
                _ => tokio::time::sleep(POLL).await,
            }
        }
    }

    /// Launches (or relaunches) one session. Returns `true` once a client process is tracked.
    pub(crate) async fn run_session(self: &Arc<Self>, sid: Uuid) -> bool {
        let settings = self.settings.get();
        let Some((spec, cancel, target)) = self.update(sid, |e| {
            e.info.state = SessionState::Authenticating;
            e.info.last_error = None;
            (e.spec.clone(), e.cancel.clone(), e.next_target(settings.rejoin_same_server))
        }) else {
            return false;
        };
        self.emit();

        match self.launch_pipeline(sid, &spec, target, &settings, &cancel).await {
            Ok(()) => {
                let _ = self.vault.with(|v| v.touch_launched(&spec.account_id));
                true
            }
            Err(err) => {
                if matches!(err, AppError::CookieInvalid) {
                    let _ = self.vault.with(|v| v.mark_validated(&spec.account_id, None, false));
                }
                let cancelled = matches!(err, AppError::Cancelled);
                self.update(sid, |e| {
                    e.pending_relaunch = None;
                    e.info.state = if cancelled { SessionState::Cancelled } else { SessionState::Failed };
                    e.info.last_error = (!cancelled).then(|| err.to_string());
                });
                if !cancelled {
                    tracing::warn!(%sid, "launch failed: {err}");
                }
                self.emit();
                false
            }
        }
    }

    async fn launch_pipeline(
        &self,
        sid: Uuid,
        spec: &SessionSpec,
        mut target: JoinTarget,
        settings: &AppSettings,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let cookie = self.vault.with(|v| v.account_cookie(&spec.account_id))?;

        if let JoinTarget::ShareLink { code } = &target {
            let (place_id, link_code) = self.api.resolve_share_link(&cookie, code).await?;
            target = JoinTarget::PrivateServer { place_id, link_code };
            let resolved = target.clone();
            self.update(sid, |e| {
                e.info.target_label = resolved.label();
                e.info.target = resolved.clone();
                e.spec.target = resolved;
            });
        }

        // ── critical section: one spawn at a time ──
        let mut gate = tokio::select! {
            g = self.spawn_gate.lock() => g,
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
        };
        if let Some(wait) = (*gate).and_then(|last| spec.min_spawn_gap.checked_sub(last.elapsed())) {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = cancel.cancelled() => return Err(AppError::Cancelled),
            }
        }
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        self.update(sid, |e| e.info.state = SessionState::Launching);
        self.emit();

        let mut warnings = Vec::new();
        if settings.multi_instance {
            let status = self.refresh_singleton();
            if !status.iter().any(|s| matches!(s.state, MutexState::Owned)) {
                warnings.push(
                    "Multi-instance is not active because a Roblox client was already open when Roblox Launcher took over. Close every Roblox window once to enable it."
                        .to_string(),
                );
            }
        }

        let route = install::resolve_route(settings, &self.paths.local_appdata)?;
        let flags = spec.profile.as_ref().map(|p| p.fast_flags()).filter(|f| !f.is_empty());
        let overlay = match (&flags, route.flags_dir()) {
            (Some(f), Some(dir)) => Some(self.overlay.apply(dir, f)?),
            (Some(_), None) => {
                warnings.push(
                    "FastFlags skipped: the registered bootstrapper manages ClientAppSettings.json. Use Direct mode or the bootstrapper's own flag editor."
                        .to_string(),
                );
                None
            }
            (None, _) => None,
        };

        // Tickets are single-use and short-lived, so mint one right before spawning.
        let ticket = self.api.auth_ticket(&cookie).await?;
        drop(cookie);
        let args = LaunchArgs::new(ticket, &target);
        let spawned_at = SystemTime::now();
        let pid = spawn::spawn_client(&route, &args, Duration::from_millis(settings.protocol_timeout_ms)).await?;
        drop(args);

        let mut process = ProcessHandle::open(pid)?;
        if let Some(profile) = spec.profile.as_ref().filter(|p| !p.limits.is_empty()) {
            warnings.extend(process.apply_limits(&profile.limits));
        }
        if overlay.is_some() {
            // Keep the flags file as-is until this client has read it.
            spawn::settle(pid, Duration::from_millis(settings.settle_ms)).await;
        }
        *gate = Some(Instant::now());
        drop(gate);
        // ── end critical section ──

        for w in &warnings {
            tracing::warn!(%sid, "{w}");
            self.notice("warning", w.clone());
        }
        let attached = self.update(sid, move |e| {
            e.process = Some(process);
            e.overlay = overlay;
            e.spawned_at = Some(spawned_at);
            e.user_closing = false;
            e.info.pid = Some(pid);
            e.info.started_at = Some(now_ms());
            e.info.state = SessionState::Running;
            e.info.warnings = warnings;
            match e.pending_relaunch.take() {
                Some(Relaunch::Rejoin) => e.info.rejoins += 1,
                Some(Relaunch::Restart) => e.info.restarts += 1,
                None => {}
            }
        });
        if attached.is_none() {
            return Err(AppError::Cancelled);
        }
        self.emit();
        Ok(())
    }

    pub(crate) fn schedule_relaunch(self: &Arc<Self>, sid: Uuid, kind: Relaunch, delay: Duration) {
        let state = match kind {
            Relaunch::Rejoin => SessionState::Rejoining,
            Relaunch::Restart => SessionState::Restarting,
        };
        self.update(sid, |e| {
            e.pending_relaunch = Some(kind);
            e.info.state = state;
            if e.cancel.is_cancelled() {
                e.cancel = CancellationToken::new();
            }
        });
        self.emit();

        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(delay).await;
            let wanted = this
                .update(sid, |e| e.pending_relaunch == Some(kind) && !e.user_closing)
                .unwrap_or(false);
            if wanted {
                this.run_session(sid).await;
            }
        });
    }
}
