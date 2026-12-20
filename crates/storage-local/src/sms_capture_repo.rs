use chrono::{DateTime, Duration, Utc};
use rusqlite::{OptionalExtension, Result, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use umuryango_core_domain::sms::{
    CategoryHint, PendingSms, SmsCaptureConfig, SmsKind, SmsProvider,
};

use crate::db::LocalDatabase;

pub const SMS_CAPTURE_CONFIG_KEY: &str = "sms_capture.config";

pub struct SmsCaptureRepository<'a> {
    db: &'a LocalDatabase,
}

impl<'a> SmsCaptureRepository<'a> {
    pub fn new(db: &'a LocalDatabase) -> Self {
        Self { db }
    }

    pub fn load_config(&self) -> Result<SmsCaptureConfig> {
        match self.db.get_config(SMS_CAPTURE_CONFIG_KEY)? {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_default()),
            None => Ok(SmsCaptureConfig::default()),
        }
    }

    pub fn save_config(&self, cfg: &SmsCaptureConfig) -> Result<()> {
        let json = serde_json::to_string(cfg).unwrap_or_else(|_| "{}".to_string());
        self.db.set_config(SMS_CAPTURE_CONFIG_KEY, &json)
    }

    /// Insert or update a pending SMS capture. Already recorded or ignored items are never
    /// reverted back to pending.
    pub fn upsert_pending(&self, item: &PendingSms) -> Result<()> {
        let (kind_str, transfer_to_str) = match item.kind {
            SmsKind::Income => ("income", None),
            SmsKind::Expense => ("expense", None),
            SmsKind::Transfer { to, .. } => ("transfer", Some(to.as_str())),
        };
        let fee_str = item.fee.map(|d| d.to_string());
        let cat_str = item.category_hint.map(|c| match c {
            CategoryHint::Airtime => "airtime",
        });

        self.db.conn().execute(
            "INSERT INTO sms_captures (
                fingerprint, sender, provider, kind, transfer_to, amount, fee,
                counterparty, counterparty_code, reference, account_hint, category_hint,
                received_at, status, tx_id
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'pending', NULL)
            ON CONFLICT(fingerprint) DO UPDATE SET
                kind = excluded.kind,
                transfer_to = excluded.transfer_to,
                amount = excluded.amount,
                fee = COALESCE(excluded.fee, sms_captures.fee),
                counterparty = COALESCE(excluded.counterparty, sms_captures.counterparty),
                counterparty_code = COALESCE(excluded.counterparty_code, sms_captures.counterparty_code),
                reference = COALESCE(excluded.reference, sms_captures.reference),
                account_hint = COALESCE(excluded.account_hint, sms_captures.account_hint),
                category_hint = COALESCE(excluded.category_hint, sms_captures.category_hint)
            WHERE sms_captures.status = 'pending'",
            params![
                item.fingerprint,
                item.sender,
                item.provider.as_str(),
                kind_str,
                transfer_to_str,
                item.amount.to_string(),
                fee_str,
                item.counterparty,
                item.counterparty_code,
                item.reference,
                item.account_hint,
                cat_str,
                item.received_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_pending(&self) -> Result<Vec<PendingSms>> {
        let mut stmt = self.db.conn().prepare(
            "SELECT fingerprint, sender, provider, kind, transfer_to, amount, fee,
                    counterparty, counterparty_code, reference, account_hint, category_hint,
                    received_at
             FROM sms_captures
             WHERE status = 'pending'
             ORDER BY received_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_pending_sms)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_pending(&self, fingerprint: &str) -> Result<Option<PendingSms>> {
        self.db
            .conn()
            .query_row(
                "SELECT fingerprint, sender, provider, kind, transfer_to, amount, fee,
                        counterparty, counterparty_code, reference, account_hint, category_hint,
                        received_at
                 FROM sms_captures
                 WHERE fingerprint = ?1 AND status = 'pending'",
                params![fingerprint],
                row_to_pending_sms,
            )
            .optional()
    }

    pub fn mark_recorded(&self, fingerprint: &str, tx_id: &str) -> Result<()> {
        self.db.conn().execute(
            "UPDATE sms_captures SET status = 'recorded', tx_id = ?2 WHERE fingerprint = ?1",
            params![fingerprint, tx_id],
        )?;
        Ok(())
    }

    pub fn mark_ignored(&self, fingerprint: &str) -> Result<()> {
        self.db.conn().execute(
            "UPDATE sms_captures SET status = 'ignored' WHERE fingerprint = ?1",
            params![fingerprint],
        )?;
        Ok(())
    }

    pub fn prune_older_than(&self, days: i64) -> Result<usize> {
        let cutoff = (Utc::now() - Duration::days(days)).to_rfc3339();
        let deleted = self.db.conn().execute(
            "DELETE FROM sms_captures WHERE received_at < ?1 AND status != 'pending'",
            params![cutoff],
        )?;
        Ok(deleted)
    }
}

fn row_to_pending_sms(row: &rusqlite::Row<'_>) -> Result<PendingSms> {
    let fingerprint: String = row.get(0)?;
    let sender: String = row.get(1)?;
    let provider_str: String = row.get(2)?;
    let kind_str: String = row.get(3)?;
    let transfer_to_str: Option<String> = row.get(4)?;
    let amount_str: String = row.get(5)?;
    let fee_str: Option<String> = row.get(6)?;
    let counterparty: Option<String> = row.get(7)?;
    let counterparty_code: Option<String> = row.get(8)?;
    let reference: Option<String> = row.get(9)?;
    let account_hint: Option<String> = row.get(10)?;
    let cat_str: Option<String> = row.get(11)?;
    let received_at_str: String = row.get(12)?;

    let provider = parse_provider(&provider_str);
    let transfer_to = transfer_to_str.as_deref().map(parse_provider);
    let kind = match kind_str.as_str() {
        "income" => SmsKind::Income,
        "transfer" => SmsKind::Transfer {
            from: provider,
            to: transfer_to.unwrap_or(SmsProvider::Custom),
        },
        _ => SmsKind::Expense,
    };

    let amount = Decimal::from_str(&amount_str).unwrap_or(Decimal::ZERO);
    let fee = fee_str.as_deref().and_then(|s| Decimal::from_str(s).ok());
    let category_hint = match cat_str.as_deref() {
        Some("airtime") => Some(CategoryHint::Airtime),
        _ => None,
    };
    let received_at = DateTime::parse_from_rfc3339(&received_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    Ok(PendingSms {
        fingerprint,
        sender,
        provider,
        kind,
        transfer_to,
        amount,
        fee,
        balance_after: None,
        counterparty,
        counterparty_code,
        reference,
        account_hint,
        category_hint,
        received_at,
        learned_own_name: None,
    })
}

fn parse_provider(raw: &str) -> SmsProvider {
    match raw {
        "mtn_momo" => SmsProvider::MtnMomo,
        "airtel_money" => SmsProvider::AirtelMoney,
        "bank_of_kigali" => SmsProvider::BankOfKigali,
        "equity" => SmsProvider::Equity,
        "im_bank" => SmsProvider::ImBank,
        "zigama" => SmsProvider::Zigama,
        _ => SmsProvider::Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(fp: &str, received_at: DateTime<Utc>) -> PendingSms {
        PendingSms {
            fingerprint: fp.to_string(),
            sender: "M-Money".to_string(),
            provider: SmsProvider::MtnMomo,
            kind: SmsKind::Expense,
            transfer_to: None,
            amount: Decimal::new(14400, 0),
            fee: Some(Decimal::ZERO),
            balance_after: None,
            counterparty: Some("DAY TO DAY".to_string()),
            counterparty_code: Some("025044".to_string()),
            reference: Some("32682246553".to_string()),
            account_hint: None,
            category_hint: None,
            received_at,
            learned_own_name: None,
        }
    }

    #[test]
    fn sms_capture_repo_lifecycle_and_no_resurrection() {
        let db = LocalDatabase::open_in_memory().expect("open db");
        let repo = SmsCaptureRepository::new(&db);

        let now = Utc::now();
        let item = sample_item("fp-1", now);
        repo.upsert_pending(&item).expect("upsert");
        assert_eq!(repo.list_pending().unwrap().len(), 1);

        repo.mark_recorded("fp-1", "tx-123").expect("mark recorded");
        assert_eq!(repo.list_pending().unwrap().len(), 0);

        // Re-upserting a recorded fingerprint must not resurrect it as pending
        repo.upsert_pending(&item).expect("re-upsert");
        assert_eq!(repo.list_pending().unwrap().len(), 0);

        let item2 = sample_item("fp-2", now - Duration::days(45));
        repo.upsert_pending(&item2).expect("upsert 2");
        repo.mark_ignored("fp-2").expect("ignore 2");
        let pruned = repo.prune_older_than(30).expect("prune");
        assert_eq!(pruned, 1);
    }

    #[test]
    fn sms_capture_config_roundtrip_in_app_config() {
        let db = LocalDatabase::open_in_memory().expect("open db");
        let repo = SmsCaptureRepository::new(&db);
        let mut cfg = repo.load_config().unwrap();
        assert!(!cfg.enabled);
        cfg.enabled = true;
        cfg.own_names.push("Bruno Happy Heart RWANDA".into());
        repo.save_config(&cfg).unwrap();

        let reloaded = repo.load_config().unwrap();
        assert!(reloaded.enabled);
        assert_eq!(reloaded.own_names, vec!["Bruno Happy Heart RWANDA"]);
    }
}
