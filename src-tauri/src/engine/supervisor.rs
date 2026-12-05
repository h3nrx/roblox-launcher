//! Once a second: reap exited clients, sample CPU/RAM, read client logs and apply the
//! rejoin/restart policy. Also handles user actions on individual sessions.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use tokio::time::MissedTickBehavior;
use uuid::Uuid;

use super::logwatch::{claim_log, LogEvent, LogTail};
use super::session::{Relaunch, SessionEntry, SessionState};
use super::{lock, Engine, SessionAction};
use crate::error::{AppError, AppResult};
use crate::platform::window;
use crate::settings::AppSettings;

const TICK: Duration = Duration::from_secs(1);
const LOG_CLAIM_WINDOW: Duration = Duration::from_secs(120);
const LEAVE_WINDOW: Duration = Duration::from_secs(10);
const TELEPORT_WINDOW: Duration = Duration::from_secs(30);

impl Engine {
    pub(super) async fn supervise(self: Arc<Self>) {
        let mut interval = tokio::time::interval(TICK);
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let (relaunches, changed) = self.tick();
            for (sid, kind, delay) in relaunches {
                self.schedule_relaunch(sid, kind, delay);
            }
            if changed {
                self.emit();
            }
        }
    }

    /// Returns relaunches to schedule and whether anything worth emitting happened.
    fn tick(&self) -> (Vec<(Uuid, Relaunch, Duration)>, bool) {
        let settings = self.settings.get();
        let logs_dir = self.paths.roblox_logs_dir();
        let mut relaunches = Vec::new();
        let mut changed = false;
        let mut paused = Vec::new();

        let mut reg = lock(&self.registry);
        let mut claimed = lock(&self.claimed_logs);

        // Older spawns claim log files first, which keeps log ↔ process pairing in order.
        let mut ids: Vec<(SystemTime, Uuid)> = reg
            .entries
            .values()
            .filter(|(_, e)| e.process.is_some())
            .map(|(_, e)| (e.spawned_at.unwrap_or(SystemTime::UNIX_EPOCH), e.info.id))
            .collect();
        ids.sort();

        for (_, id) in ids {
            let Some((_, e)) = reg.entries.get_mut(&id) else { continue };
            changed = true;

            let exit = e.process.as_ref().and_then(|p| p.exit_code());
            if let Some(code) = exit {
                if let Some(log) = &e.log {
                    claimed.remove(log.path());
                }
                if let Some(r) = on_exit(e, code, &settings) {
                    relaunches.push((id, r, Duration::from_millis(settings.restart_delay_ms)));
                }
                continue;
            }

            let pid = match e.process.as_mut() {
                Some(p) => {
                    e.info.stats = Some(p.sample());
                    p.pid()
                }
                None => continue,
            };

            if e.log.is_none() {
                if let Some(at) = e.spawned_at.filter(|t| t.elapsed().is_ok_and(|d| d < LOG_CLAIM_WINDOW)) {
                    e.log = claim_log(&logs_dir, at, &mut claimed).map(LogTail::new);
                }
            }
            let events = e.log.as_mut().map(LogTail::poll).unwrap_or_default();
            for ev in events {
                apply_log_event(e, ev);
            }

            let was_disconnected = e.disconnected_at.is_some();
            let rejoin = check_rejoin(e, &settings);
            if was_disconnected && rejoin.is_none() && e.disconnected_at.is_none() {
                paused.push(e.info.account_label.clone());
            }
            if let Some(r) = rejoin {
                relaunches.push((id, r, Duration::from_millis(settings.rejoin_delay_ms)));
                continue;
            }

            if settings.label_windows {
                label_window(pid, &e.info.account_label);
            }
        }
        drop(claimed);
        drop(reg);
        for label in paused {
            self.notice("warning", format!("Auto-rejoin paused for {label}: too many disconnects in a short time"));
        }
        (relaunches, changed)
    }

    pub fn session_action(self: &Arc<Self>, sid: Uuid, action: SessionAction) -> AppResult<()> {
        let (pid, state) = self
            .update(sid, |e| (e.info.pid, e.info.state))
            .ok_or_else(|| AppError::NotFound("session".into()))?;
        let not_running = || AppError::Invalid("That client is not running".into());
        let hwnd = || {
            pid.and_then(window::main_window)
                .ok_or_else(|| AppError::Invalid("The client has no window yet".into()))
        };

        match action {
            SessionAction::Focus => window::focus(hwnd()?),
            SessionAction::Minimize => window::minimize(hwnd()?),
            SessionAction::Restore => window::restore(hwnd()?),
            SessionAction::TrimMemory => self
                .update(sid, |e| e.process.as_ref().map(|p| p.trim_working_set()))
                .flatten()
                .ok_or_else(not_running)??,
            // Both end the client and its helper processes right away. Roblox can ignore or
            // stall on WM_CLOSE (leave prompts, hung loading screens), so there is no polite path.
            SessionAction::Close | SessionAction::Kill => {
                if pid.is_none() {
                    return self.session_action(sid, SessionAction::Cancel);
                }
                self.update(sid, |e| {
                    e.user_closing = true;
                    e.pending_relaunch = None;
                    if let Some(p) = &e.process {
                        p.terminate();
                    }
                });
            }
            SessionAction::Rejoin => {
                if state.is_pending() {
                    return Err(AppError::Invalid("That client is already launching".into()));
                }
                let old = self.update(sid, |e| {
                    e.user_closing = false;
                    e.detach_process()
                });
                if let Some(p) = old.flatten() {
                    p.terminate();
                }
                self.schedule_relaunch(sid, Relaunch::Rejoin, Duration::ZERO);
            }
            SessionAction::Cancel => {
                self.update(sid, |e| {
                    e.cancel.cancel();
                    if e.pending_relaunch.take().is_some() || e.info.state == SessionState::Queued {
                        e.info.state = SessionState::Cancelled;
                    }
                });
            }
            SessionAction::Dismiss => {
                if !state.is_terminal() {
                    return Err(AppError::Invalid("Close the client before removing it".into()));
                }
                lock(&self.registry).entries.remove(&sid);
            }
        }
        self.emit();
        Ok(())
    }
}

fn on_exit(e: &mut SessionEntry, code: u32, settings: &AppSettings) -> Option<Relaunch> {
    let user_closing = std::mem::take(&mut e.user_closing);
    e.detach_process();
    if user_closing || code == 0 {
        e.info.state = SessionState::Exited;
        return None;
    }
    e.info.state = SessionState::Crashed;
    e.info.last_error = Some(format!("Client exited with code {code:#x}"));
    (e.info.policy.restart_on_crash && e.info.restarts < settings.restart_max).then_some(Relaunch::Restart)
}

fn apply_log_event(e: &mut SessionEntry, ev: LogEvent) {
    let now = Instant::now();
    match ev {
        LogEvent::Joining { job_id, .. } => {
            e.info.job_id = Some(job_id);
            e.info.state = SessionState::InGame;
            e.info.last_error = None;
            e.disconnected_at = None;
            e.teleport_at = None;
        }
        LogEvent::Joined => {
            e.info.state = SessionState::InGame;
            e.disconnected_at = None;
        }
        LogEvent::Teleporting => e.teleport_at = Some(now),
        LogEvent::Left => {
            e.left_at = Some(now);
            e.info.state = SessionState::Running;
            e.info.job_id = None;
        }
        LogEvent::Disconnected { reason } => {
            let deliberate = e.left_at.is_some_and(|t| t.elapsed() < LEAVE_WINDOW);
            let teleport = e.teleport_at.is_some_and(|t| t.elapsed() < TELEPORT_WINDOW);
            if !deliberate && !teleport {
                e.disconnected_at = Some(now);
                e.info.state = SessionState::Disconnected;
                e.info.last_error = Some(match reason {
                    Some(r) => format!("Disconnected ({r})"),
                    None => "Disconnected".into(),
                });
            }
        }
    }
}

/// Kills and schedules a rejoin once a disconnect has outlasted the grace period.
fn check_rejoin(e: &mut SessionEntry, settings: &AppSettings) -> Option<Relaunch> {
    let since = e.disconnected_at?;
    if !e.info.policy.auto_rejoin || since.elapsed() < Duration::from_millis(settings.rejoin_grace_ms) {
        return None;
    }
    let window = Duration::from_secs(settings.rejoin_window_secs);
    while e.rejoin_times.front().is_some_and(|t| t.elapsed() > window) {
        e.rejoin_times.pop_front();
    }
    if e.rejoin_times.len() >= settings.rejoin_max_attempts as usize {
        e.disconnected_at = None;
        e.info.last_error = Some(format!(
            "Auto-rejoin paused: {} disconnects in {} minutes",
            e.rejoin_times.len(),
            settings.rejoin_window_secs / 60
        ));
        return None;
    }
    e.rejoin_times.push_back(Instant::now());
    if let Some(p) = e.detach_process() {
        p.terminate();
    }
    Some(Relaunch::Rejoin)
}

fn label_window(pid: u32, label: &str) {
    if let Some(h) = window::main_window(pid) {
        let want = format!("Roblox — {label}");
        if window::title(h) != want {
            window::set_title(h, &want);
        }
    }
}
