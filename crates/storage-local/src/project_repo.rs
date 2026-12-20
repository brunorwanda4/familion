use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Result, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use umuryango_core_domain::models::{Project, ProjectItemKind, ProjectStatus};
use umuryango_core_domain::scope::LedgerScope;
use uuid::Uuid;

use crate::db::LocalDatabase;

pub struct ProjectRepository<'a> {
    db: &'a LocalDatabase,
}

impl<'a> ProjectRepository<'a> {
    pub fn new(db: &'a LocalDatabase) -> Self {
        Self { db }
    }

    pub fn save_project(&self, project: &Project) -> Result<()> {
        let (scope_type, fid_str, uid_str) = match project.scope {
            LedgerScope::Personal { user_id } => ("personal", None, user_id.to_string()),
            LedgerScope::Family { family_id } => (
                "family",
                Some(family_id.to_string()),
                project.created_by.to_string(),
            ),
        };

        self.db.conn().execute(
            r#"
            INSERT INTO projects (
                id, scope_type, family_id, user_id, name, description,
                item_kind, connect_to_savings, linked_wallet_id, assigned_to, is_completed,
                target_amount, allocated_amount, status, start_date, target_end_date, target_time,
                created_by, created_at, updated_at
            )
            VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15, ?16, ?17,
                ?18, ?19, ?20
            )
            ON CONFLICT(id) DO UPDATE SET
                scope_type = excluded.scope_type,
                family_id = excluded.family_id,
                user_id = excluded.user_id,
                name = excluded.name,
                description = excluded.description,
                item_kind = excluded.item_kind,
                connect_to_savings = excluded.connect_to_savings,
                linked_wallet_id = excluded.linked_wallet_id,
                assigned_to = excluded.assigned_to,
                is_completed = excluded.is_completed,
                target_amount = excluded.target_amount,
                allocated_amount = excluded.allocated_amount,
                status = excluded.status,
                start_date = excluded.start_date,
                target_end_date = excluded.target_end_date,
                target_time = excluded.target_time,
                updated_at = excluded.updated_at
            "#,
            params![
                project.id.to_string(),
                scope_type,
                fid_str,
                uid_str,
                project.name,
                project.description,
                project.item_kind.as_str(),
                if project.connect_to_savings { 1 } else { 0 },
                project.linked_wallet_id.map(|u| u.to_string()),
                project.assigned_to.map(|u| u.to_string()),
                if project.is_completed { 1 } else { 0 },
                project.target_amount.to_string(),
                project.allocated_amount.to_string(),
                project.status.as_str(),
                project.start_date.map(|d| d.to_string()),
                project.target_end_date.map(|d| d.to_string()),
                project.target_time,
                project.created_by.to_string(),
                project.created_at.to_rfc3339(),
                project.updated_at.to_rfc3339(),
            ],
        )?;

        Ok(())
    }

    pub fn get_project(&self, project_id: Uuid) -> Result<Option<Project>> {
        let mut stmt = self.db.conn().prepare(
            r#"
            SELECT id, scope_type, family_id, user_id, name, description,
                   item_kind, connect_to_savings, linked_wallet_id, assigned_to, is_completed,
                   target_amount, allocated_amount, status, start_date, target_end_date, target_time,
                   created_by, created_at, updated_at
            FROM projects
            WHERE id = ?1
            "#,
        )?;
        let mut rows = stmt.query_map([project_id.to_string()], Self::map_project_row)?;
        if let Some(first) = rows.next() {
            Ok(Some(first?))
        } else {
            Ok(None)
        }
    }

    pub fn list_projects(&self, scope: &LedgerScope) -> Result<Vec<Project>> {
        let (scope_type, fid_str, uid_str) = match scope {
            LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
            LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
        };

        let mut stmt = self.db.conn().prepare(
            r#"
            SELECT id, scope_type, family_id, user_id, name, description,
                   item_kind, connect_to_savings, linked_wallet_id, assigned_to, is_completed,
                   target_amount, allocated_amount, status, start_date, target_end_date, target_time,
                   created_by, created_at, updated_at
            FROM projects
            WHERE scope_type = ?1
              AND (?2 IS NULL OR family_id = ?2)
              AND (?3 IS NULL OR user_id = ?3)
            ORDER BY is_completed ASC, COALESCE(target_end_date, '9999-12-31') ASC, COALESCE(target_time, '99:99') ASC, created_at DESC
            "#,
        )?;

        let rows = stmt.query_map(params![scope_type, fid_str, uid_str], Self::map_project_row)?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn set_project_completed(&self, project_id: Uuid, is_completed: bool) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let next_status = if is_completed {
            "completed"
        } else {
            let allocated = self
                .get_project(project_id)?
                .map(|p| p.allocated_amount)
                .unwrap_or(Decimal::ZERO);
            if allocated > Decimal::ZERO {
                "in_progress"
            } else {
                "planning"
            }
        };
        self.db.conn().execute(
            "UPDATE projects SET is_completed = ?1, status = ?2, updated_at = ?3 WHERE id = ?4",
            params![
                if is_completed { 1 } else { 0 },
                next_status,
                now,
                project_id.to_string()
            ],
        )?;
        Ok(())
    }

    pub fn delete_project(&self, project_id: Uuid) -> Result<()> {
        self.db.conn().execute(
            "DELETE FROM projects WHERE id = ?1",
            params![project_id.to_string()],
        )?;
        Ok(())
    }

    fn map_project_row(row: &rusqlite::Row<'_>) -> Result<Project> {
        let id: String = row.get(0)?;
        let row_scope_type: String = row.get(1)?;
        let family_id: Option<String> = row.get(2)?;
        let user_id: String = row.get(3)?;
        let name: String = row.get(4)?;
        let description: Option<String> = row.get(5)?;
        let item_kind_str: String = row.get(6)?;
        let connect_to_savings_int: i32 = row.get(7)?;
        let linked_wallet_str: Option<String> = row.get(8)?;
        let assigned_to_str: Option<String> = row.get(9)?;
        let is_completed_int: i32 = row.get(10)?;
        let target_str: String = row.get(11)?;
        let allocated_str: String = row.get(12)?;
        let status_str: String = row.get(13)?;
        let start_date_str: Option<String> = row.get(14)?;
        let target_end_str: Option<String> = row.get(15)?;
        let target_time: Option<String> = row.get(16)?;
        let created_by: String = row.get(17)?;
        let created_at_str: String = row.get(18)?;
        let updated_at_str: String = row.get(19)?;

        let scope = if row_scope_type == "family" {
            LedgerScope::Family {
                family_id: family_id
                    .and_then(|s| Uuid::from_str(&s).ok())
                    .unwrap_or_default(),
            }
        } else {
            LedgerScope::Personal {
                user_id: Uuid::from_str(&user_id).unwrap_or_default(),
            }
        };

        Ok(Project {
            id: Uuid::from_str(&id).unwrap_or_default(),
            scope,
            name,
            description,
            item_kind: ProjectItemKind::from_str_lossy(&item_kind_str),
            connect_to_savings: connect_to_savings_int != 0,
            linked_wallet_id: linked_wallet_str.and_then(|s| Uuid::from_str(&s).ok()),
            assigned_to: assigned_to_str.and_then(|s| Uuid::from_str(&s).ok()),
            is_completed: is_completed_int != 0,
            target_amount: Decimal::from_str(&target_str).unwrap_or(Decimal::ZERO),
            allocated_amount: Decimal::from_str(&allocated_str).unwrap_or(Decimal::ZERO),
            status: ProjectStatus::from_str_lossy(&status_str),
            start_date: start_date_str.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
            target_end_date: target_end_str
                .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
            target_time,
            created_by: Uuid::from_str(&created_by).unwrap_or_default(),
            created_at: DateTime::parse_from_rfc3339(&created_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            updated_at: DateTime::parse_from_rfc3339(&updated_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
        })
    }
}
