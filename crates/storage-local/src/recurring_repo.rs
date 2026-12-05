use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Result, params};
use rust_decimal::Decimal;
use umuryango_core_domain::models::{RecurringFrequency, RecurringRule, TransactionType};
use umuryango_core_domain::scope::LedgerScope;
use uuid::Uuid;

use crate::db::LocalDatabase;

pub struct RecurringRepository<'a> {
    db: &'a LocalDatabase,
}

impl<'a> RecurringRepository<'a> {
    pub fn new(db: &'a LocalDatabase) -> Self {
        Self { db }
    }

    pub fn save_recurring_rule(&self, rule: &RecurringRule) -> Result<()> {
        let (scope_type, family_id, user_id) = scope_columns(&rule.scope);
        let tx_type_str = match rule.tx_type {
            TransactionType::Income => "income",
            TransactionType::Expense | TransactionType::Handover => "expense",
        };
        let wallet_id_str = rule.wallet_id.map(|id| id.to_string());

        self.db.conn().execute(
            r#"
            INSERT INTO recurring_rules (
                id, scope_type, family_id, user_id, tx_type, title, amount,
                frequency, next_due_date, wallet_id, category, is_active, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(id) DO UPDATE SET
                tx_type = excluded.tx_type,
                title = excluded.title,
                amount = excluded.amount,
                frequency = excluded.frequency,
                next_due_date = excluded.next_due_date,
                wallet_id = excluded.wallet_id,
                category = excluded.category,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
            params![
                rule.id.to_string(),
                scope_type,
                family_id,
                user_id,
                tx_type_str,
                rule.title,
                rule.amount.to_string(),
                rule.frequency.as_str(),
                rule.next_due_date.format("%Y-%m-%d").to_string(),
                wallet_id_str,
                rule.category,
                if rule.is_active { 1 } else { 0 },
                rule.created_at.to_rfc3339(),
                rule.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_recurring_rules(&self, scope: &LedgerScope) -> Result<Vec<RecurringRule>> {
        let (sql, param_val) = match scope {
            LedgerScope::Family { family_id } => (
                "SELECT id, scope_type, family_id, user_id, tx_type, title, amount,
                        frequency, next_due_date, wallet_id, category, is_active, created_at, updated_at
                 FROM recurring_rules
                 WHERE scope_type = 'family' AND family_id = ?1
                 ORDER BY is_active DESC, next_due_date ASC, created_at DESC",
                family_id.to_string(),
            ),
            LedgerScope::Personal { user_id } => (
                "SELECT id, scope_type, family_id, user_id, tx_type, title, amount,
                        frequency, next_due_date, wallet_id, category, is_active, created_at, updated_at
                 FROM recurring_rules
                 WHERE scope_type = 'personal' AND user_id = ?1
                 ORDER BY is_active DESC, next_due_date ASC, created_at DESC",
                user_id.to_string(),
            ),
        };

        let mut stmt = self.db.conn().prepare(sql)?;
        let rows = stmt.query_map(params![param_val], |row| {
            let id_str: String = row.get(0)?;
            let scope_type: String = row.get(1)?;
            let fam_str: Option<String> = row.get(2)?;
            let user_str: Option<String> = row.get(3)?;
            let tx_type_str: String = row.get(4)?;
            let title: String = row.get(5)?;
            let amount_str: String = row.get(6)?;
            let freq_str: String = row.get(7)?;
            let due_str: String = row.get(8)?;
            let wallet_str: Option<String> = row.get(9)?;
            let category: String = row.get(10)?;
            let is_active_int: i64 = row.get(11)?;
            let created_str: String = row.get(12)?;
            let updated_str: String = row.get(13)?;

            let scope = if scope_type == "family" {
                LedgerScope::Family {
                    family_id: fam_str
                        .and_then(|s| Uuid::parse_str(&s).ok())
                        .unwrap_or_default(),
                }
            } else {
                LedgerScope::Personal {
                    user_id: user_str
                        .and_then(|s| Uuid::parse_str(&s).ok())
                        .unwrap_or_default(),
                }
            };

            let tx_type = if tx_type_str == "income" {
                TransactionType::Income
            } else {
                TransactionType::Expense
            };

            let next_due_date = NaiveDate::parse_from_str(&due_str, "%Y-%m-%d")
                .unwrap_or_else(|_| Utc::now().date_naive());

            Ok(RecurringRule {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                scope,
                tx_type,
                title,
                amount: Decimal::from_str(&amount_str).unwrap_or(Decimal::ZERO),
                frequency: RecurringFrequency::from_str_lossy(&freq_str),
                next_due_date,
                wallet_id: wallet_str.and_then(|s| Uuid::parse_str(&s).ok()),
                category,
                is_active: is_active_int != 0,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                updated_at: DateTime::parse_from_rfc3339(&updated_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn set_recurring_active(&self, id: Uuid, is_active: bool) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.db.conn().execute(
            "UPDATE recurring_rules SET is_active = ?1, updated_at = ?2 WHERE id = ?3",
            params![if is_active { 1 } else { 0 }, now, id.to_string()],
        )?;
        Ok(())
    }

    pub fn delete_recurring_rule(&self, id: Uuid) -> Result<()> {
        self.db.conn().execute(
            "DELETE FROM recurring_rules WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }
}

fn scope_columns(scope: &LedgerScope) -> (&'static str, Option<String>, Option<String>) {
    match scope {
        LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
        LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recurring_rule_roundtrip_and_toggle() {
        let db = LocalDatabase::open_in_memory().expect("open memory db");
        let repo = RecurringRepository::new(&db);
        let family_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id };
        let now = Utc::now();
        let rule = RecurringRule {
            id: Uuid::new_v4(),
            scope,
            tx_type: TransactionType::Income,
            title: "Bruno Monthly Salary".to_string(),
            amount: Decimal::from(80_000),
            frequency: RecurringFrequency::Monthly,
            next_due_date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(),
            wallet_id: None,
            category: "Salary".to_string(),
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        repo.save_recurring_rule(&rule).expect("save rule");
        let loaded = repo.list_recurring_rules(&scope).expect("list rules");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Bruno Monthly Salary");
        assert!(loaded[0].is_active);

        repo.set_recurring_active(rule.id, false).expect("pause");
        let paused = repo.list_recurring_rules(&scope).expect("list after pause");
        assert!(!paused[0].is_active);

        repo.delete_recurring_rule(rule.id).expect("delete");
        assert!(repo.list_recurring_rules(&scope).unwrap().is_empty());
    }
}
