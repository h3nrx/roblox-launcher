//! Reads each client's own Roblox log to learn when it joins, teleports, leaves or
//! disconnects. Roblox writes one log file per process to `%LOCALAPPDATA%\Roblox\logs`.
//!
//! Patterns follow the client's log format and may need updating when Roblox changes it.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAX_READ_PER_POLL: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEvent {
    Joining { job_id: String, place_id: Option<u64> },
    Joined,
    Teleporting,
    Left,
    Disconnected { reason: Option<String> },
}

pub struct LogTail {
    path: PathBuf,
    offset: u64,
    partial: String,
    pending_reason: Option<String>,
}

impl LogTail {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            offset: 0,
            partial: String::new(),
            pending_reason: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn poll(&mut self) -> Vec<LogEvent> {
        let Ok(mut file) = File::open(&self.path) else { return Vec::new() };
        let Ok(len) = file.metadata().map(|m| m.len()) else { return Vec::new() };
        if len < self.offset {
            self.offset = 0; // truncated/rotated
        }
        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut buf = Vec::new();
        let read = file.take(MAX_READ_PER_POLL).read_to_end(&mut buf).unwrap_or(0);
        self.offset += read as u64;

        self.partial.push_str(&String::from_utf8_lossy(&buf));
        let complete = match self.partial.rfind('\n') {
            Some(i) => {
                let rest = self.partial.split_off(i + 1);
                std::mem::replace(&mut self.partial, rest)
            }
            None => return Vec::new(),
        };
        complete.lines().filter_map(|l| self.parse_line(l)).collect()
    }

    fn parse_line(&mut self, line: &str) -> Option<LogEvent> {
        if let Some(rest) = line.split_once("! Joining game '").map(|(_, r)| r) {
            let job_id = rest.split('\'').next()?.to_string();
            let place_id = rest
                .split_once(" place ")
                .and_then(|(_, r)| r.split_whitespace().next())
                .and_then(|n| n.parse().ok());
            return Some(LogEvent::Joining { job_id, place_id });
        }
        if line.contains("[FLog::Network] serverId:") {
            return Some(LogEvent::Joined);
        }
        if line.contains("[FLog::SingleSurfaceApp] initiateTeleport")
            || line.contains("GameJoinUtil::initiateTeleportToPlace")
        {
            return Some(LogEvent::Teleporting);
        }
        if line.contains("[FLog::SingleSurfaceApp] leaveUGCGameInternal") {
            return Some(LogEvent::Left);
        }
        for marker in ["Sending disconnect with reason", "Lost connection with reason"] {
            if let Some((_, r)) = line.split_once(marker) {
                let reason = r.trim_start_matches([':', ' ']).trim();
                if !reason.is_empty() {
                    self.pending_reason = Some(reason.chars().take(160).collect());
                }
                return None;
            }
        }
        if line.contains("[FLog::Network] Time to disconnect replication data") {
            return Some(LogEvent::Disconnected {
                reason: self.pending_reason.take(),
            });
        }
        None
    }
}

/// Picks the oldest unclaimed client log created after `spawned_at`.
pub fn claim_log(dir: &Path, spawned_at: SystemTime, claimed: &mut HashSet<PathBuf>) -> Option<PathBuf> {
    let since = spawned_at.checked_sub(Duration::from_secs(2)).unwrap_or(spawned_at);
    let best = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".log") || !name.contains("Player") {
                return None;
            }
            let path = e.path();
            if claimed.contains(&path) {
                return None;
            }
            let meta = e.metadata().ok()?;
            let created = meta.created().or_else(|_| meta.modified()).ok()?;
            (created >= since).then_some((created, path))
        })
        .min_by_key(|(created, _)| *created)
        .map(|(_, p)| p)?;
    claimed.insert(best.clone());
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail() -> LogTail {
        LogTail::new(PathBuf::new())
    }

    #[test]
    fn parses_join() {
        let ev = tail().parse_line(
            "2024-12-01T10:00:00.000Z,1.0,abcd,6 [FLog::Output] ! Joining game 'aaaa-bbbb' place 1818 at 10.0.0.1",
        );
        assert_eq!(
            ev,
            Some(LogEvent::Joining {
                job_id: "aaaa-bbbb".into(),
                place_id: Some(1818)
            })
        );
    }

    #[test]
    fn disconnect_carries_reason() {
        let mut t = tail();
        assert_eq!(t.parse_line("x [FLog::Network] Sending disconnect with reason: 277"), None);
        assert_eq!(
            t.parse_line("x [FLog::Network] Time to disconnect replication data: 0.1"),
            Some(LogEvent::Disconnected {
                reason: Some("277".into())
            })
        );
    }
}
