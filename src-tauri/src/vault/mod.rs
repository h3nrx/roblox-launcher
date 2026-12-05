pub mod db;
pub mod keystore;
pub mod models;
mod repo;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;

pub use db::Vault;
use keystore::{generate_dek, KeyFile};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
    pub password_protected: bool,
}

/// Owns the (possibly locked) vault. Every DB access goes through [`VaultHandle::with`].
pub struct VaultHandle {
    db_path: PathBuf,
    key_path: PathBuf,
    inner: Mutex<Option<Vault>>,
}

impl VaultHandle {
    pub fn new(db_path: PathBuf, key_path: PathBuf) -> Self {
        Self {
            db_path,
            key_path,
            inner: Mutex::new(None),
        }
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Vault>> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn status(&self) -> VaultStatus {
        let key = KeyFile::read(&self.key_path).ok();
        VaultStatus {
            exists: key.is_some(),
            unlocked: self.slot().is_some(),
            password_protected: key.is_some_and(|k| k.password_protected()),
        }
    }

    pub fn create(&self, password: Option<&str>) -> AppResult<()> {
        if self.key_path.exists() {
            return Err(AppError::VaultExists);
        }
        if self.db_path.exists() {
            return Err(AppError::Invalid(
                "Found vault.db without its vault.key. Move the old database away before creating a new vault.".into(),
            ));
        }
        let dek = generate_dek();
        let key = KeyFile::seal(&dek, password)?;
        let vault = match Vault::open(&self.db_path, &dek) {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_file(&self.db_path);
                return Err(e);
            }
        };
        // Key file last: a crash before this point leaves no half-created vault behind.
        if let Err(e) = key.write(&self.key_path) {
            drop(vault);
            let _ = std::fs::remove_file(&self.db_path);
            return Err(e);
        }
        *self.slot() = Some(vault);
        Ok(())
    }

    pub fn unlock(&self, password: Option<&str>) -> AppResult<()> {
        let key = KeyFile::read(&self.key_path)?;
        let dek = key.open(password)?;
        let vault = Vault::open(&self.db_path, &dek)?;
        *self.slot() = Some(vault);
        Ok(())
    }

    pub fn lock(&self) {
        *self.slot() = None;
    }

    /// Re-wraps the same data key; the database itself is not re-encrypted.
    /// `new_password = None` removes the password layer (DPAPI-only).
    pub fn change_password(&self, current: Option<&str>, new_password: Option<&str>) -> AppResult<()> {
        if self.slot().is_none() {
            return Err(AppError::VaultLocked);
        }
        let key = KeyFile::read(&self.key_path)?;
        let dek = key.open(current)?;
        KeyFile::seal(&dek, new_password)?.write(&self.key_path)
    }

    pub fn with<T>(&self, f: impl FnOnce(&Vault) -> AppResult<T>) -> AppResult<T> {
        let guard = self.slot();
        let vault = guard.as_ref().ok_or(AppError::VaultLocked)?;
        f(vault)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault() -> (PathBuf, VaultHandle) {
        let dir = std::env::temp_dir().join(format!("mpx-vault-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let handle = VaultHandle::new(dir.join("vault.db"), dir.join("vault.key"));
        (dir, handle)
    }

    #[cfg(any(feature = "vendored-openssl", feature = "system-openssl"))]
    #[test]
    fn sqlcipher_vault_roundtrip_is_encrypted() {
        use crate::roblox::api::RobloxUser;

        let (dir, vault) = temp_vault();
        let cookie = format!("_|WARNING:-DO-NOT-SHARE-THIS.--{}", "A".repeat(120));
        let user = RobloxUser {
            id: 123_456,
            name: "plaintext_canary_user".into(),
            display_name: "Canary".into(),
        };

        vault.create(Some("correct horse battery")).unwrap();
        vault.with(|v| v.upsert_account(&user, &cookie)).unwrap();
        vault.lock();
        assert!(matches!(vault.with(|v| v.list_accounts()), Err(AppError::VaultLocked)));

        assert!(matches!(vault.unlock(Some("wrong password")), Err(AppError::BadPassword)));
        assert!(matches!(vault.unlock(None), Err(AppError::PasswordRequired)));
        vault.unlock(Some("correct horse battery")).unwrap();
        let accounts = vault.with(|v| v.list_accounts()).unwrap();
        assert_eq!(accounts.len(), 1);
        let stored = vault.with(|v| v.account_cookie(&accounts[0].id)).unwrap();
        assert_eq!(stored.as_str(), cookie);

        vault.change_password(Some("correct horse battery"), None).unwrap();
        vault.lock();
        vault.unlock(None).unwrap();
        vault.lock();

        // Nothing readable on disk.
        let mut raw = std::fs::read(dir.join("vault.db")).unwrap();
        if let Ok(wal) = std::fs::read(dir.join("vault.db-wal")) {
            raw.extend(wal);
        }
        let hay = String::from_utf8_lossy(&raw);
        assert!(!hay.contains("plaintext_canary_user"));
        assert!(!hay.contains("DO-NOT-SHARE"));
        assert!(!hay.contains("SQLite format 3"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(not(any(feature = "vendored-openssl", feature = "system-openssl")))]
    #[test]
    fn refuses_to_run_without_sqlcipher() {
        let (dir, vault) = temp_vault();
        assert!(matches!(vault.create(None), Err(AppError::Crypto(_))));
        assert!(!dir.join("vault.key").exists());
        assert!(!dir.join("vault.db").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
