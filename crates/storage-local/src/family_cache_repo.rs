use std::collections::HashMap;
use std::str::FromStr;

use chrono::Utc;
use rusqlite::{Result, params};
use umuryango_core_domain::models::{
    FamilyJoinRequestView, FamilyMemberView, FamilyWithRole, UserNotificationView,
};
use umuryango_core_domain::scope::LedgerScope;
use uuid::Uuid;

use crate::db::LocalDatabase;

pub struct FamilyCacheRepository<'a> {
    db: &'a LocalDatabase,
}

impl<'a> FamilyCacheRepository<'a> {
    pub fn new(db: &'a LocalDatabase) -> Self {
        Self { db }
    }

    pub fn replace_families_for_user(
        &self,
        user_id: Uuid,
        families: &[FamilyWithRole],
    ) -> Result<()> {
        let uid = user_id.to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.conn();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let res = (|| -> Result<()> {
            conn.execute("DELETE FROM families_cache WHERE user_id = ?1", [&uid])?;
            for fam in families {
                if let Ok(payload) = serde_json::to_string(fam) {
                    conn.execute(
                        "INSERT INTO families_cache (id, user_id, payload, updated_at)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(id) DO UPDATE SET
                             user_id = excluded.user_id,
                             payload = excluded.payload,
                             updated_at = excluded.updated_at",
                        params![fam.id.to_string(), &uid, payload, &now],
                    )?;
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => conn.execute("COMMIT", []).map(|_| ()),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    pub fn list_families_for_user(&self, user_id: Uuid) -> Result<Vec<FamilyWithRole>> {
        let mut stmt = self
            .db
            .conn()
            .prepare("SELECT payload FROM families_cache WHERE user_id = ?1 ORDER BY rowid ASC")?;
        let rows = stmt.query_map([user_id.to_string()], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(parsed) = serde_json::from_str::<FamilyWithRole>(&row?) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn replace_family_members(
        &self,
        family_id: Uuid,
        members: &[FamilyMemberView],
    ) -> Result<()> {
        let fid = family_id.to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.conn();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let res = (|| -> Result<()> {
            conn.execute(
                "DELETE FROM family_members_cache WHERE family_id = ?1",
                [&fid],
            )?;
            for member in members {
                if let Ok(payload) = serde_json::to_string(member) {
                    conn.execute(
                        "INSERT INTO family_members_cache (id, family_id, user_id, payload, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)
                         ON CONFLICT(id) DO UPDATE SET
                             family_id = excluded.family_id,
                             user_id = excluded.user_id,
                             payload = excluded.payload,
                             updated_at = excluded.updated_at",
                        params![
                            member.id.to_string(),
                            &fid,
                            member.user_id.to_string(),
                            payload,
                            &now
                        ],
                    )?;
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => conn.execute("COMMIT", []).map(|_| ()),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    pub fn list_family_members(&self, family_id: Uuid) -> Result<Vec<FamilyMemberView>> {
        let mut stmt = self.db.conn().prepare(
            "SELECT payload FROM family_members_cache WHERE family_id = ?1 ORDER BY rowid ASC",
        )?;
        let rows = stmt.query_map([family_id.to_string()], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(parsed) = serde_json::from_str::<FamilyMemberView>(&row?) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn replace_join_requests(
        &self,
        family_id: Uuid,
        requests: &[FamilyJoinRequestView],
    ) -> Result<()> {
        let fid = family_id.to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.conn();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let res = (|| -> Result<()> {
            conn.execute(
                "DELETE FROM family_join_requests_cache WHERE family_id = ?1",
                [&fid],
            )?;
            for req in requests {
                if let Ok(payload) = serde_json::to_string(req) {
                    conn.execute(
                        "INSERT INTO family_join_requests_cache (id, family_id, payload, updated_at)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(id) DO UPDATE SET
                             family_id = excluded.family_id,
                             payload = excluded.payload,
                             updated_at = excluded.updated_at",
                        params![req.id.to_string(), &fid, payload, &now],
                    )?;
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => conn.execute("COMMIT", []).map(|_| ()),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    pub fn list_join_requests(&self, family_id: Uuid) -> Result<Vec<FamilyJoinRequestView>> {
        let mut stmt = self.db.conn().prepare(
            "SELECT payload FROM family_join_requests_cache WHERE family_id = ?1 ORDER BY rowid ASC",
        )?;
        let rows = stmt.query_map([family_id.to_string()], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(parsed) = serde_json::from_str::<FamilyJoinRequestView>(&row?) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn replace_wallet_custodian_names(
        &self,
        scope: &LedgerScope,
        names: &HashMap<Uuid, String>,
    ) -> Result<()> {
        let (scope_type, fid_str, uid_str) = match scope {
            LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
            LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
        };
        let now = Utc::now().to_rfc3339();
        let conn = self.db.conn();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let res = (|| -> Result<()> {
            conn.execute(
                "DELETE FROM wallet_custodians_cache
                 WHERE scope_type = ?1
                   AND (?2 IS NULL OR family_id = ?2)
                   AND (?3 IS NULL OR user_id = ?3)",
                params![scope_type, fid_str, uid_str],
            )?;
            for (wallet_id, name) in names {
                conn.execute(
                    "INSERT INTO wallet_custodians_cache
                     (wallet_id, scope_type, family_id, user_id, custodian_name, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(wallet_id) DO UPDATE SET
                         scope_type = excluded.scope_type,
                         family_id = excluded.family_id,
                         user_id = excluded.user_id,
                         custodian_name = excluded.custodian_name,
                         updated_at = excluded.updated_at",
                    params![
                        wallet_id.to_string(),
                        scope_type,
                        fid_str,
                        uid_str,
                        name,
                        &now
                    ],
                )?;
            }
            Ok(())
        })();
        match res {
            Ok(()) => conn.execute("COMMIT", []).map(|_| ()),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    pub fn list_wallet_custodian_names(
        &self,
        scope: &LedgerScope,
    ) -> Result<HashMap<Uuid, String>> {
        let (scope_type, fid_str, uid_str) = match scope {
            LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
            LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
        };
        let mut stmt = self.db.conn().prepare(
            "SELECT wallet_id, custodian_name
             FROM wallet_custodians_cache
             WHERE scope_type = ?1
               AND (?2 IS NULL OR family_id = ?2)
               AND (?3 IS NULL OR user_id = ?3)",
        )?;
        let rows = stmt.query_map(params![scope_type, fid_str, uid_str], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut out = HashMap::new();
        for row in rows {
            let (wid_str, name) = row?;
            if let Ok(wid) = Uuid::from_str(&wid_str) {
                out.insert(wid, name);
            }
        }
        Ok(out)
    }

    pub fn replace_notifications(
        &self,
        user_id: Uuid,
        rows: &[UserNotificationView],
    ) -> Result<()> {
        let uid = user_id.to_string();
        let conn = self.db.conn();
        conn.execute("BEGIN IMMEDIATE", [])?;
        let res = (|| -> Result<()> {
            conn.execute("DELETE FROM notifications_cache WHERE user_id = ?1", [&uid])?;
            for item in rows {
                if let Ok(payload) = serde_json::to_string(item) {
                    conn.execute(
                        "INSERT INTO notifications_cache (id, user_id, created_at, payload)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(id) DO UPDATE SET
                             user_id = excluded.user_id,
                             created_at = excluded.created_at,
                             payload = excluded.payload",
                        params![
                            item.id.to_string(),
                            &uid,
                            item.created_at.to_rfc3339(),
                            payload
                        ],
                    )?;
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => conn.execute("COMMIT", []).map(|_| ()),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(err)
            }
        }
    }

    pub fn upsert_notification(&self, user_id: Uuid, item: &UserNotificationView) -> Result<()> {
        if let Ok(payload) = serde_json::to_string(item) {
            self.db.conn().execute(
                "INSERT INTO notifications_cache (id, user_id, created_at, payload)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                     user_id = excluded.user_id,
                     created_at = excluded.created_at,
                     payload = excluded.payload",
                params![
                    item.id.to_string(),
                    user_id.to_string(),
                    item.created_at.to_rfc3339(),
                    payload
                ],
            )?;
        }
        Ok(())
    }

    pub fn list_notifications(
        &self,
        user_id: Uuid,
        limit: usize,
    ) -> Result<Vec<UserNotificationView>> {
        let mut stmt = self.db.conn().prepare(
            "SELECT payload FROM notifications_cache WHERE user_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![user_id.to_string(), limit as i64], |row| {
            row.get::<_, String>(0)
        })?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(parsed) = serde_json::from_str::<UserNotificationView>(&row?) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn mark_all_notifications_read(&self, user_id: Uuid) -> Result<()> {
        let mut items = self.list_notifications(user_id, 500)?;
        for item in &mut items {
            item.is_read = true;
        }
        self.replace_notifications(user_id, &items)
    }

    pub fn clear_user_caches(&self, user_id: Uuid) -> Result<()> {
        let uid = user_id.to_string();
        self.db
            .conn()
            .execute("DELETE FROM families_cache WHERE user_id = ?1", [&uid])?;
        self.db
            .conn()
            .execute("DELETE FROM notifications_cache WHERE user_id = ?1", [&uid])?;
        Ok(())
    }
}
