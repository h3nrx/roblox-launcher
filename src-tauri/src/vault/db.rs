use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use zeroize::Zeroizing;

use super::keystore::Dek;
use crate::error::{AppError, AppResult};

/// Ordered schema migrations; `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE groups (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    color       TEXT,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

CREATE TABLE profiles (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    data        TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE accounts (
    id                 TEXT PRIMARY KEY,
    user_id            INTEGER NOT NULL UNIQUE,
    username           TEXT NOT NULL,
    display_name       TEXT NOT NULL,
    cookie             TEXT NOT NULL,
    alias              TEXT,
    notes              TEXT NOT NULL DEFAULT '',
    favourite          INTEGER NOT NULL DEFAULT 0,
    group_id           TEXT REFERENCES groups(id) ON DELETE SET NULL,
    profile_id         TEXT REFERENCES profiles(id) ON DELETE SET NULL,
    cookie_valid       INTEGER NOT NULL DEFAULT 1,
    last_validated_at  INTEGER,
    last_launched_at   INTEGER,
    created_at         INTEGER NOT NULL,
    updated_at         INTEGER NOT NULL
);

CREATE INDEX accounts_group ON accounts(group_id);
"#];

pub struct Vault {
    pub(super) conn: Connection,
}

impl Vault {
    pub fn open(path: &Path, dek: &Dek) -> AppResult<Self> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;

        // Fail closed: refuse to run on a SQLite build without SQLCipher, which would
        // silently ignore the key and store everything in plaintext.
        let cipher: Option<String> = conn
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .ok();
        if cipher.as_deref().is_none_or(str::is_empty) {
            return Err(AppError::Crypto(
                "this build has no SQLCipher support; refusing to store secrets unencrypted".into(),
            ));
        }

        let key_sql = Zeroizing::new(format!("PRAGMA key = \"x'{}'\";", hex::encode(dek.as_ref())));
        conn.execute_batch(&key_sql)?;

        // First real read proves the key matches the file.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
            .map_err(|_| AppError::Crypto("the vault key does not match the vault database".into()))?;

        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA secure_delete = ON;",
        )?;

        let vault = Self { conn };
        vault.migrate()?;
        Ok(vault)
    }

    fn migrate(&self) -> AppResult<()> {
        let current: usize = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }
}
