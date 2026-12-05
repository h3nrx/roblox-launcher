use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::logwatch::LogTail;
use crate::launcher::fflags::OverlayLease;
use crate::launcher::profile::PerformanceProfile;
use crate::launcher::target::JoinTarget;
use crate::platform::process::{ProcStats, ProcessHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Queued,
    Authenticating,
    Launching,
    /// Process is up; not (yet) in a server.
    Running,
    InGame,
    Disconnected,
    Rejoining,
    Restarting,
    Exited,
    Crashed,
    Failed,
    Cancelled,
}

impl SessionState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Exited | Self::Crashed | Self::Failed | Self::Cancelled)
    }

    /// Waiting to be launched or in the middle of launching.
    pub fn is_pending(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Authenticating | Self::Launching | Self::Rejoining | Self::Restarting
        )
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPolicy {
    pub auto_rejoin: bool,
    pub restart_on_crash: bool,
}

/// What the UI sees for one client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub account_id: String,
    pub account_label: String,
    pub target: JoinTarget,
    pub target_label: String,
    pub profile_name: Option<String>,
    pub policy: SessionPolicy,
    pub state: SessionState,
    pub pid: Option<u32>,
    pub started_at: Option<i64>,
    pub job_id: Option<String>,
    pub restarts: u32,
    pub rejoins: u32,
    pub last_error: Option<String>,
    pub warnings: Vec<String>,
    pub stats: Option<ProcStats>,
}

#[derive(Clone)]
pub struct SessionSpec {
    pub account_id: String,
    pub target: JoinTarget,
    pub profile: Option<PerformanceProfile>,
    /// Minimum time since the previous spawn (parallel stagger).
    pub min_spawn_gap: Duration,
}

/// Why the next launch of a session happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relaunch {
    Rejoin,
    Restart,
}

pub struct SessionEntry {
    pub info: SessionInfo,
    pub spec: SessionSpec,
    pub cancel: CancellationToken,
    pub process: Option<ProcessHandle>,
    pub overlay: Option<OverlayLease>,
    pub log: Option<LogTail>,
    pub spawned_at: Option<SystemTime>,
    pub user_closing: bool,
    pub disconnected_at: Option<Instant>,
    pub teleport_at: Option<Instant>,
    pub left_at: Option<Instant>,
    pub rejoin_times: VecDeque<Instant>,
    pub pending_relaunch: Option<Relaunch>,
    pub window_labeled: bool,
}

impl SessionEntry {
    pub fn new(info: SessionInfo, spec: SessionSpec, cancel: CancellationToken) -> Self {
        Self {
            info,
            spec,
            cancel,
            process: None,
            overlay: None,
            log: None,
            spawned_at: None,
            user_closing: false,
            disconnected_at: None,
            teleport_at: None,
            left_at: None,
            rejoin_times: VecDeque::new(),
            pending_relaunch: None,
            window_labeled: false,
        }
    }

    /// Drops everything tied to the current process (handle, FastFlag lease, log tail).
    pub fn detach_process(&mut self) -> Option<ProcessHandle> {
        self.overlay = None;
        self.log = None;
        self.info.pid = None;
        self.info.stats = None;
        self.disconnected_at = None;
        self.teleport_at = None;
        self.left_at = None;
        self.window_labeled = false;
        self.process.take()
    }

    /// Target for the next launch: the same server after a disconnect when possible.
    pub fn next_target(&self, prefer_same_server: bool) -> JoinTarget {
        if self.pending_relaunch.is_some() && prefer_same_server {
            if let (Some(job), JoinTarget::Place { place_id } | JoinTarget::Server { place_id, .. }) =
                (&self.info.job_id, &self.spec.target)
            {
                return JoinTarget::Server {
                    place_id: *place_id,
                    job_id: job.clone(),
                };
            }
        }
        self.spec.target.clone()
    }
}
