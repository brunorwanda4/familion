use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Result, params};
use rust_decimal::Decimal;
use umuryango_core_domain::models::{
    RecurringFrequency, RecurringPaymentRecord, RecurringRule, TransactionType,
};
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
        let tx_type_str = tx_type_to_str(rule.tx_type);
        let wallet_id_str = rule.wallet_id.map(|id| id.to_string());
        let recipient_member_str = rule.recipient_member_id.map(|id| id.to_string());
        let recipient_wallet_str = rule.recipient_wallet_id.map(|id| id.to_string());

        self.db.conn().execute(
            r#"
            INSERT INTO recurring_rules (
                id, scope_type, family_id, user_id, tx_type, title, amount,
                frequency, next_due_date, wallet_id, category,
                recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                is_active, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                tx_type = excluded.tx_type,
                title = excluded.title,
                amount = excluded.amount,
                frequency = excluded.frequency,
                next_due_date = excluded.next_due_date,
                wallet_id = excluded.wallet_id,
                category = excluded.category,
                recipient_member_id = excluded.recipient_member_id,
                recipient_name = excluded.recipient_name,
                recipient_wallet_id = excluded.recipient_wallet_id,
                recipient_wallet_name = excluded.recipient_wallet_name,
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
                recipient_member_str,
                rule.recipient_name,
                recipient_wallet_str,
                rule.recipient_wallet_name,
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
                        frequency, next_due_date, wallet_id, category,
                        recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                        is_active, created_at, updated_at
                 FROM recurring_rules
                 WHERE scope_type = 'family' AND family_id = ?1
                 ORDER BY is_active DESC, next_due_date ASC, created_at DESC",
                family_id.to_string(),
            ),
            LedgerScope::Personal { user_id } => (
                "SELECT id, scope_type, family_id, user_id, tx_type, title, amount,
                        frequency, next_due_date, wallet_id, category,
                        recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                        is_active, created_at, updated_at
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
            let rec_member_str: Option<String> = row.get(11)?;
            let recipient_name: Option<String> = row.get(12)?;
            let rec_wallet_str: Option<String> = row.get(13)?;
            let recipient_wallet_name: Option<String> = row.get(14)?;
            let is_active_int: i64 = row.get(15)?;
            let created_str: String = row.get(16)?;
            let updated_str: String = row.get(17)?;

            Ok(RecurringRule {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                scope: parse_scope(&scope_type, fam_str, user_str),
                tx_type: str_to_tx_type(&tx_type_str),
                title,
                amount: Decimal::from_str(&amount_str).unwrap_or(Decimal::ZERO),
                frequency: RecurringFrequency::from_str_lossy(&freq_str),
                next_due_date: parse_date_or_today(&due_str),
                wallet_id: parse_opt_uuid(wallet_str),
                category,
                recipient_member_id: parse_opt_uuid(rec_member_str),
                recipient_name,
                recipient_wallet_id: parse_opt_uuid(rec_wallet_str),
                recipient_wallet_name,
                is_active: is_active_int != 0,
                created_at: parse_dt(&created_str),
                updated_at: parse_dt(&updated_str),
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
        let id_str = id.to_string();
        self.db.conn().execute(
            "DELETE FROM recurring_payments WHERE recurring_rule_id = ?1",
            params![&id_str],
        )?;
        self.db.conn().execute(
            "DELETE FROM recurring_rules WHERE id = ?1",
            params![&id_str],
        )?;
        Ok(())
    }

    pub fn save_recurring_payment(&self, record: &RecurringPaymentRecord) -> Result<()> {
        let (scope_type, family_id, user_id) = scope_columns(&record.scope);
        self.db.conn().execute(
            r#"
            INSERT INTO recurring_payments (
                id, recurring_rule_id, scope_type, family_id, user_id,
                transaction_id, tx_type, amount, scheduled_due_date, paid_date,
                wallet_id, wallet_name,
                recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                note, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                transaction_id = excluded.transaction_id,
                amount = excluded.amount,
                scheduled_due_date = excluded.scheduled_due_date,
                paid_date = excluded.paid_date,
                wallet_id = excluded.wallet_id,
                wallet_name = excluded.wallet_name,
                recipient_member_id = excluded.recipient_member_id,
                recipient_name = excluded.recipient_name,
                recipient_wallet_id = excluded.recipient_wallet_id,
                recipient_wallet_name = excluded.recipient_wallet_name,
                note = excluded.note
            "#,
            params![
                record.id.to_string(),
                record.recurring_rule_id.to_string(),
                scope_type,
                family_id,
                user_id,
                record.transaction_id.map(|id| id.to_string()),
                tx_type_to_str(record.tx_type),
                record.amount.to_string(),
                record.scheduled_due_date.format("%Y-%m-%d").to_string(),
                record.paid_date.format("%Y-%m-%d").to_string(),
                record.wallet_id.map(|id| id.to_string()),
                record.wallet_name,
                record.recipient_member_id.map(|id| id.to_string()),
                record.recipient_name,
                record.recipient_wallet_id.map(|id| id.to_string()),
                record.recipient_wallet_name,
                record.note,
                record.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_recurring_payments(
        &self,
        scope: &LedgerScope,
    ) -> Result<Vec<RecurringPaymentRecord>> {
        let (sql, param_val) = match scope {
            LedgerScope::Family { family_id } => (
                "SELECT id, recurring_rule_id, scope_type, family_id, user_id,
                        transaction_id, tx_type, amount, scheduled_due_date, paid_date,
                        wallet_id, wallet_name,
                        recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                        note, created_at
                 FROM recurring_payments
                 WHERE scope_type = 'family' AND family_id = ?1
                 ORDER BY paid_date DESC, created_at DESC",
                family_id.to_string(),
            ),
            LedgerScope::Personal { user_id } => (
                "SELECT id, recurring_rule_id, scope_type, family_id, user_id,
                        transaction_id, tx_type, amount, scheduled_due_date, paid_date,
                        wallet_id, wallet_name,
                        recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                        note, created_at
                 FROM recurring_payments
                 WHERE scope_type = 'personal' AND user_id = ?1
                 ORDER BY paid_date DESC, created_at DESC",
                user_id.to_string(),
            ),
        };
        self.query_payments(sql, &param_val)
    }

    pub fn list_payments_for_rule(&self, rule_id: Uuid) -> Result<Vec<RecurringPaymentRecord>> {
        self.query_payments(
            "SELECT id, recurring_rule_id, scope_type, family_id, user_id,
                    transaction_id, tx_type, amount, scheduled_due_date, paid_date,
                    wallet_id, wallet_name,
                    recipient_member_id, recipient_name, recipient_wallet_id, recipient_wallet_name,
                    note, created_at
             FROM recurring_payments
             WHERE recurring_rule_id = ?1
             ORDER BY paid_date DESC, created_at DESC",
            &rule_id.to_string(),
        )
    }

    fn query_payments(&self, sql: &str, param_val: &str) -> Result<Vec<RecurringPaymentRecord>> {
        let mut stmt = self.db.conn().prepare(sql)?;
        let rows = stmt.query_map(params![param_val], |row| {
            let id_str: String = row.get(0)?;
            let rule_id_str: String = row.get(1)?;
            let scope_type: String = row.get(2)?;
            let fam_str: Option<String> = row.get(3)?;
            let user_str: Option<String> = row.get(4)?;
            let tx_id_str: Option<String> = row.get(5)?;
            let tx_type_str: String = row.get(6)?;
            let amount_str: String = row.get(7)?;
            let scheduled_str: String = row.get(8)?;
            let paid_str: String = row.get(9)?;
            let wallet_str: Option<String> = row.get(10)?;
            let wallet_name: Option<String> = row.get(11)?;
            let rec_member_str: Option<String> = row.get(12)?;
            let recipient_name: Option<String> = row.get(13)?;
            let rec_wallet_str: Option<String> = row.get(14)?;
            let recipient_wallet_name: Option<String> = row.get(15)?;
            let note: Option<String> = row.get(16)?;
            let created_str: String = row.get(17)?;

            Ok(RecurringPaymentRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                recurring_rule_id: Uuid::parse_str(&rule_id_str).unwrap_or_default(),
                scope: parse_scope(&scope_type, fam_str, user_str),
                transaction_id: parse_opt_uuid(tx_id_str),
                tx_type: str_to_tx_type(&tx_type_str),
                amount: Decimal::from_str(&amount_str).unwrap_or(Decimal::ZERO),
                scheduled_due_date: parse_date_or_today(&scheduled_str),
                paid_date: parse_date_or_today(&paid_str),
                wallet_id: parse_opt_uuid(wallet_str),
                wallet_name,
                recipient_member_id: parse_opt_uuid(rec_member_str),
                recipient_name,
                recipient_wallet_id: parse_opt_uuid(rec_wallet_str),
                recipient_wallet_name,
                note,
                created_at: parse_dt(&created_str),
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }
}

fn scope_columns(scope: &LedgerScope) -> (&'static str, Option<String>, Option<String>) {
    match scope {
        LedgerScope::Family { family_id } => ("family", Some(family_id.to_string()), None),
        LedgerScope::Personal { user_id } => ("personal", None, Some(user_id.to_string())),
    }
}

fn parse_scope(scope_type: &str, fam_str: Option<String>, user_str: Option<String>) -> LedgerScope {
    if scope_type == "family" {
        LedgerScope::Family {
            family_id: parse_opt_uuid(fam_str).unwrap_or_default(),
        }
    } else {
        LedgerScope::Personal {
            user_id: parse_opt_uuid(user_str).unwrap_or_default(),
        }
    }
}

fn tx_type_to_str(tx_type: TransactionType) -> &'static str {
    match tx_type {
        TransactionType::Income => "income",
        TransactionType::Expense | TransactionType::Handover => "expense",
    }
}

fn str_to_tx_type(raw: &str) -> TransactionType {
    if raw == "income" {
        TransactionType::Income
    } else {
        TransactionType::Expense
    }
}

fn parse_opt_uuid(raw: Option<String>) -> Option<Uuid> {
    raw.and_then(|s| Uuid::parse_str(&s).ok())
}

fn parse_date_or_today(raw: &str) -> NaiveDate {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap_or_else(|_| Utc::now().date_naive())
}

fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use umuryango_core_domain::models::RecurringPaymentTiming;

    use super::*;

    #[test]
    fn recurring_rule_roundtrip_update_and_payment_history() {
        let db = LocalDatabase::open_in_memory().expect("open memory db");
        let repo = RecurringRepository::new(&db);
        let family_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id };
        let now = Utc::now();
        let wallet_id = Uuid::new_v4();
        let recipient_member_id = Uuid::new_v4();
        let recipient_wallet_id = Uuid::new_v4();

        let mut rule = RecurringRule {
            id: Uuid::new_v4(),
            scope,
            tx_type: TransactionType::Expense,
            title: "House Rent".to_string(),
            amount: Decimal::from(250_000),
            frequency: RecurringFrequency::Monthly,
            next_due_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            wallet_id: Some(wallet_id),
            category: "Housing".to_string(),
            recipient_member_id: Some(recipient_member_id),
            recipient_name: Some("Mama Diane".to_string()),
            recipient_wallet_id: Some(recipient_wallet_id),
            recipient_wallet_name: Some("Mama MoMo".to_string()),
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        repo.save_recurring_rule(&rule).expect("save rule");
        let loaded = repo.list_recurring_rules(&scope).expect("list rules");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].recipient_name.as_deref(), Some("Mama Diane"));
        assert_eq!(
            loaded[0].recipient_wallet_name.as_deref(),
            Some("Mama MoMo")
        );

        let new_wallet_id = Uuid::new_v4();
        rule.wallet_id = Some(new_wallet_id);
        rule.recipient_wallet_name = Some("BK Savings".to_string());
        repo.save_recurring_rule(&rule).expect("update rule");
        let reloaded = repo.list_recurring_rules(&scope).expect("list updated");
        assert_eq!(reloaded[0].wallet_id, Some(new_wallet_id));
        assert_eq!(
            reloaded[0].recipient_wallet_name.as_deref(),
            Some("BK Savings")
        );

        let early_payment = RecurringPaymentRecord {
            id: Uuid::new_v4(),
            recurring_rule_id: rule.id,
            scope,
            transaction_id: Some(Uuid::new_v4()),
            tx_type: TransactionType::Expense,
            amount: Decimal::from(250_000),
            scheduled_due_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            paid_date: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            wallet_id: Some(new_wallet_id),
            wallet_name: Some("Papa BK".to_string()),
            recipient_member_id: Some(recipient_member_id),
            recipient_name: Some("Mama Diane".to_string()),
            recipient_wallet_id: Some(recipient_wallet_id),
            recipient_wallet_name: Some("BK Savings".to_string()),
            note: Some("Paid early before travel".to_string()),
            created_at: now,
        };
        repo.save_recurring_payment(&early_payment)
            .expect("save payment");

        let by_scope = repo.list_recurring_payments(&scope).expect("list scope");
        assert_eq!(by_scope.len(), 1);
        assert_eq!(
            by_scope[0].timing(),
            RecurringPaymentTiming::Early { days: 3 }
        );
        assert_eq!(repo.list_payments_for_rule(rule.id).unwrap().len(), 1);

        repo.set_recurring_active(rule.id, false).expect("pause");
        assert!(!repo.list_recurring_rules(&scope).unwrap()[0].is_active);

        repo.delete_recurring_rule(rule.id).expect("delete");
        assert!(repo.list_recurring_rules(&scope).unwrap().is_empty());
        assert!(repo.list_payments_for_rule(rule.id).unwrap().is_empty());
    }
}
