//! Starts a client and works out which PID is the real game client.
//!
//! Callers hold the engine's spawn lock around this, so "the new RobloxPlayerBeta.exe
//! that appeared after we launched" is unambiguous.

use std::collections::HashSet;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};
use crate::launcher::install::LaunchRoute;
use crate::platform::process::{pids_by_name, ROBLOX_PLAYER_EXE};
use crate::platform::{shell, window};
use crate::roblox::launch_args::LaunchArgs;

const POLL: Duration = Duration::from_millis(250);
/// A directly spawned client that is still alive after this long is the real one.
const DIRECT_CONFIRM: Duration = Duration::from_millis(1500);
const DIRECT_HANDOFF_TIMEOUT: Duration = Duration::from_secs(30);

pub async fn spawn_client(route: &LaunchRoute, args: &LaunchArgs, protocol_timeout: Duration) -> AppResult<u32> {
    let before = pids_by_name(ROBLOX_PLAYER_EXE);
    match route {
        LaunchRoute::Direct(install) => {
            let child = Command::new(&install.exe)
                .args(args.direct_args())
                .current_dir(&install.version_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| AppError::Launch(format!("could not start {}: {e}", install.exe.display())))?;
            let pid = child.id();
            // Dropping `Child` does not kill the process; we track it by handle instead.
            drop(child);

            tokio::time::sleep(DIRECT_CONFIRM).await;
            if pids_by_name(ROBLOX_PLAYER_EXE).contains(&pid) {
                return Ok(pid);
            }
            // The client re-launched itself (e.g. after a self-update): adopt the successor.
            wait_for_new_pid(&before, DIRECT_HANDOFF_TIMEOUT)
                .await
                .ok_or_else(|| AppError::Launch("the client exited right after starting (it may need an update: run Roblox or your bootstrapper once, or switch to Protocol mode)".into()))
        }
        LaunchRoute::Protocol { handler, .. } => {
            tracing::info!(handler = %handler.command, "launching through protocol handler");
            shell::open_uri(&args.protocol_uri())?;
            wait_for_new_pid(&before, protocol_timeout).await.ok_or_else(|| {
                AppError::Launch("no Roblox client appeared after opening the roblox-player: link".into())
            })
        }
    }
}

async fn wait_for_new_pid(before: &HashSet<u32>, timeout: Duration) -> Option<u32> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(pid) = pids_by_name(ROBLOX_PLAYER_EXE).difference(before).min().copied() {
            return Some(pid);
        }
        tokio::time::sleep(POLL).await;
    }
    None
}

/// Waits until the client shows its window (it has read its settings by then), the
/// process dies, or `max` elapses.
pub async fn settle(pid: u32, max: Duration) {
    let deadline = Instant::now() + max;
    while Instant::now() < deadline {
        if window::main_window(pid).is_some() || !pids_by_name(ROBLOX_PLAYER_EXE).contains(&pid) {
            return;
        }
        tokio::time::sleep(POLL).await;
    }
}
