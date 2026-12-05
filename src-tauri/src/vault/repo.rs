use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::db::Vault;
use super::models::{Account, AccountUpdate, Group, GroupInput};
use crate::error::{AppError, AppResult};
use crate::launcher::profile::PerformanceProfile;
use crate::roblox::api::RobloxUser;
use crate::util::now_ms;

const ACCOUNT_COLS: &str = "id, user_id, username, display_name, alias, notes, favourite, group_id,
     profile_id, cookie_valid, last_validated_at, last_launched_at, created_at, updated_at";

fn account_from_row(r: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: r.get(0)?,
        user_id: r.get(1)?,
        username: r.get(2)?,
        display_name: r.get(3)?,
        alias: r.get(4)?,
        notes: r.get(5)?,
        favourite: r.get(6)?,
        group_id: r.get(7)?,
        profile_id: r.get(8)?,
        cookie_valid: r.get(9)?,
        last_validated_at: r.get(10)?,
        last_launched_at: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
    })
}

fn empty_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Vault {
    // ── accounts ────────────────────────────────────────────────────────────

    pub fn list_accounts(&self) -> AppResult<Vec<Account>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ACCOUNT_COLS} FROM accounts ORDER BY favourite DESC, lower(coalesce(alias, username))"
        ))?;
        let rows = stmt.query_map([], account_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn get_account(&self, id: &str) -> AppResult<Account> {
        self.conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE id = ?1"),
                [id],
                account_from_row,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("account {id}")))
    }

    /// Inserts a new account or refreshes the cookie and identity of an existing one
    /// (matched by Roblox user ID), keeping its notes, group and other metadata.
    pub fn upsert_account(&self, user: &RobloxUser, cookie: &str) -> AppResult<Account> {
        let now = now_ms();
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO accounts (id, user_id, username, display_name, cookie, cookie_valid,
                                   last_validated_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6, ?6)
             ON CONFLICT(user_id) DO UPDATE SET
                username = excluded.username,
                display_name = excluded.display_name,
                cookie = excluded.cookie,
                cookie_valid = 1,
                last_validated_at = excluded.last_validated_at,
                updated_at = excluded.updated_at",
            params![id, user.id, user.name, user.display_name, cookie, now],
        )?;
        let id: String = self.conn.query_row(
            "SELECT id FROM accounts WHERE user_id = ?1",
            [user.id],
            |r| r.get(0),
        )?;
        self.get_account(&id)
    }

    pub fn update_account(&self, id: &str, upd: &AccountUpdate) -> AppResult<Account> {
        let changed = self.conn.execute(
            "UPDATE accounts SET alias = ?2, notes = ?3, favourite = ?4, group_id = ?5,
                                 profile_id = ?6, updated_at = ?7
             WHERE id = ?1",
            params![
                id,
                empty_to_none(upd.alias.clone()),
                upd.notes,
                upd.favourite,
                empty_to_none(upd.group_id.clone()),
                empty_to_none(upd.profile_id.clone()),
                now_ms()
            ],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("account {id}")));
        }
        self.get_account(id)
    }

    pub fn set_favourite(&self, id: &str, favourite: bool) -> AppResult<()> {
        self.conn.execute(
            "UPDATE accounts SET favourite = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, favourite, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> AppResult<()> {
        self.conn.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn account_cookie(&self, id: &str) -> AppResult<Zeroizing<String>> {
        let cookie: String = self
            .conn
            .query_row("SELECT cookie FROM accounts WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("account {id}")))?;
        Ok(Zeroizing::new(cookie))
    }

    pub fn mark_validated(&self, id: &str, user: Option<&RobloxUser>, valid: bool) -> AppResult<()> {
        let now = now_ms();
        match user {
            Some(u) => self.conn.execute(
                "UPDATE accounts SET username = ?2, display_name = ?3, cookie_valid = ?4,
                                     last_validated_at = ?5 WHERE id = ?1",
                params![id, u.name, u.display_name, valid, now],
            )?,
            None => self.conn.execute(
                "UPDATE accounts SET cookie_valid = ?2, last_validated_at = ?3 WHERE id = ?1",
                params![id, valid, now],
            )?,
        };
        Ok(())
    }

    pub fn touch_launched(&self, id: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE accounts SET last_launched_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    // ── groups ──────────────────────────────────────────────────────────────

    pub fn list_groups(&self) -> AppResult<Vec<Group>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color, sort_order FROM groups ORDER BY sort_order, name")?;
        let rows = stmt.query_map([], |r| {
            Ok(Group {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                sort_order: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn create_group(&self, input: &GroupInput) -> AppResult<Group> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::Invalid("Group name cannot be empty".into()));
        }
        let id = Uuid::new_v4().to_string();
        let order: i64 = self
            .conn
            .query_row("SELECT coalesce(max(sort_order), -1) + 1 FROM groups", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO groups (id, name, color, sort_order, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, input.color, order, now_ms()],
        )?;
        Ok(Group {
            id,
            name: name.to_string(),
            color: input.color.clone(),
            sort_order: order,
        })
    }

    pub fn update_group(&self, id: &str, input: &GroupInput) -> AppResult<()> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::Invalid("Group name cannot be empty".into()));
        }
        self.conn.execute(
            "UPDATE groups SET name = ?2, color = ?3 WHERE id = ?1",
            params![id, name, input.color],
        )?;
        Ok(())
    }

    pub fn delete_group(&self, id: &str) -> AppResult<()> {
        self.conn.execute("DELETE FROM groups WHERE id = ?1", [id])?;
        Ok(())
    }

    // ── performance profiles ────────────────────────────────────────────────

    pub fn list_profiles(&self) -> AppResult<Vec<PerformanceProfile>> {
        let mut stmt = self.conn.prepare("SELECT data FROM profiles ORDER BY name")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }

    pub fn save_profile(&self, mut profile: PerformanceProfile) -> AppResult<PerformanceProfile> {
        profile.validate()?;
        if profile.id.is_empty() {
            profile.id = Uuid::new_v4().to_string();
        }
        let now = now_ms();
        self.conn.execute(
            "INSERT INTO profiles (id, name, data, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, data = excluded.data,
                                           updated_at = excluded.updated_at",
            params![profile.id, profile.name.trim(), serde_json::to_string(&profile)?, now],
        )?;
        Ok(profile)
    }

    pub fn delete_profile(&self, id: &str) -> AppResult<()> {
        self.conn.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
        Ok(())
    }
}
