//! Temporary FastFlag overlay.
//!
//! The client reads `<version dir>/ClientSettings/ClientAppSettings.json` once, at start-up.
//! For each launch, we write `original ∪ profile flags`, keep a lease while the process
//! lives, and restore the original bytes exactly when the last lease for that folder ends.
//! A copy of the original is also kept on disk so a crash of this app can be undone on the
//! next start.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::AppResult;
use crate::util::{fnv1a, write_atomic};

const SETTINGS_REL: [&str; 2] = ["ClientSettings", "ClientAppSettings.json"];

#[derive(Serialize, Deserialize)]
struct BackupRecord {
    path: PathBuf,
    /// base64 of the original file, or `None` if there was no file.
    original: Option<String>,
}

struct Slot {
    original: Option<Vec<u8>>,
    holders: usize,
}

struct Inner {
    backups_dir: PathBuf,
    slots: Mutex<HashMap<PathBuf, Slot>>,
}

#[derive(Clone)]
pub struct FlagOverlay(Arc<Inner>);

/// Keeps an overlay alive. Dropping the last lease for a folder restores its file.
pub struct OverlayLease {
    inner: Arc<Inner>,
    file: PathBuf,
}

impl Drop for OverlayLease {
    fn drop(&mut self) {
        self.inner.release(&self.file);
    }
}

pub fn settings_file(version_dir: &Path) -> PathBuf {
    SETTINGS_REL.iter().fold(version_dir.to_path_buf(), |p, s| p.join(s))
}

impl FlagOverlay {
    pub fn new(backups_dir: PathBuf) -> Self {
        Self(Arc::new(Inner {
            backups_dir,
            slots: Mutex::new(HashMap::new()),
        }))
    }

    /// Writes `flags` over the folder's original settings and returns a lease.
    pub fn apply(&self, version_dir: &Path, flags: &Map<String, Value>) -> AppResult<OverlayLease> {
        let file = settings_file(version_dir);
        let mut slots = self.0.slots.lock().unwrap_or_else(|p| p.into_inner());

        if !slots.contains_key(&file) {
            let original = std::fs::read(&file).ok();
            self.0.write_backup(&file, original.as_deref())?;
            slots.insert(file.clone(), Slot { original, holders: 0 });
        }
        let slot = slots.get_mut(&file).expect("slot just inserted");

        let mut merged: Map<String, Value> = slot
            .original
            .as_deref()
            .and_then(|b| serde_json::from_slice(b).ok())
            .unwrap_or_default();
        for (k, v) in flags {
            merged.insert(k.clone(), v.clone());
        }
        write_atomic(&file, &serde_json::to_vec_pretty(&Value::Object(merged))?)?;

        slot.holders += 1;
        Ok(OverlayLease {
            inner: self.0.clone(),
            file,
        })
    }

    /// Restores files left modified by a previous run that did not shut down cleanly.
    pub fn restore_leftovers(&self) {
        let Ok(entries) = std::fs::read_dir(&self.0.backups_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let record: Option<BackupRecord> = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            if let Some(rec) = record {
                let original = rec.original.and_then(|s| B64.decode(s).ok());
                restore_file(&rec.path, original.as_deref());
                tracing::info!(file = %rec.path.display(), "restored FastFlag settings from a previous run");
            }
            let _ = std::fs::remove_file(&path);
        }
    }

    /// Restores every active overlay immediately (app shutdown).
    pub fn restore_all(&self) {
        let mut slots = self.0.slots.lock().unwrap_or_else(|p| p.into_inner());
        for (file, slot) in slots.drain() {
            restore_file(&file, slot.original.as_deref());
            let _ = std::fs::remove_file(self.0.backup_path(&file));
        }
    }
}

impl Inner {
    fn backup_path(&self, file: &Path) -> PathBuf {
        let key = file.to_string_lossy().to_lowercase();
        self.backups_dir.join(format!("{:016x}.json", fnv1a(key.as_bytes())))
    }

    fn write_backup(&self, file: &Path, original: Option<&[u8]>) -> AppResult<()> {
        let rec = BackupRecord {
            path: file.to_path_buf(),
            original: original.map(|b| B64.encode(b)),
        };
        write_atomic(&self.backup_path(file), &serde_json::to_vec(&rec)?)?;
        Ok(())
    }

    fn release(&self, file: &Path) {
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        let Some(slot) = slots.get_mut(file) else { return };
        slot.holders = slot.holders.saturating_sub(1);
        if slot.holders == 0 {
            let slot = slots.remove(file).expect("present");
            restore_file(file, slot.original.as_deref());
            let _ = std::fs::remove_file(self.backup_path(file));
        }
    }
}

fn restore_file(file: &Path, original: Option<&[u8]>) {
    let result = match original {
        Some(bytes) => write_atomic(file, bytes),
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        },
    };
    if let Err(e) = result {
        tracing::warn!(file = %file.display(), "could not restore FastFlag settings: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mpx-fflags-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn overlay_restores_original_after_last_lease() {
        let root = tmp();
        let version = root.join("version-abc");
        let file = settings_file(&version);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, br#"{"FFlagUserSetting":true}"#).unwrap();

        let overlay = FlagOverlay::new(root.join("backups"));
        let flags = json!({"DFIntTaskSchedulerTargetFps": 240}).as_object().unwrap().clone();
        let a = overlay.apply(&version, &flags).unwrap();
        let b = overlay.apply(&version, &flags).unwrap();

        let live: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(live["DFIntTaskSchedulerTargetFps"], 240);
        assert_eq!(live["FFlagUserSetting"], true);

        drop(a);
        assert!(std::fs::read_to_string(&file).unwrap().contains("240"));
        drop(b);
        assert_eq!(std::fs::read(&file).unwrap(), br#"{"FFlagUserSetting":true}"#);
        assert_eq!(std::fs::read_dir(root.join("backups")).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn overlay_removes_file_it_created() {
        let root = tmp();
        let version = root.join("version-new");
        let overlay = FlagOverlay::new(root.join("backups"));
        let flags = json!({"DFIntTaskSchedulerTargetFps": 30}).as_object().unwrap().clone();
        let lease = overlay.apply(&version, &flags).unwrap();
        assert!(settings_file(&version).exists());
        drop(lease);
        assert!(!settings_file(&version).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn leftovers_are_restored() {
        let root = tmp();
        let version = root.join("version-crash");
        let file = settings_file(&version);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"{}").unwrap();

        let overlay = FlagOverlay::new(root.join("backups"));
        let flags = json!({"FIntX": 1}).as_object().unwrap().clone();
        let lease = overlay.apply(&version, &flags).unwrap();
        std::mem::forget(lease); // simulate a crash: no release

        FlagOverlay::new(root.join("backups")).restore_leftovers();
        assert_eq!(std::fs::read(&file).unwrap(), b"{}");
        let _ = std::fs::remove_dir_all(root);
    }
}
