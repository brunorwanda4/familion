use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::TransactionType;
use crate::scope::LedgerScope;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RecurringFrequency {
    Weekly,
    #[default]
    Monthly,
    Quarterly,
    Yearly,
}

impl RecurringFrequency {
    pub const ALL: [Self; 4] = [Self::Weekly, Self::Monthly, Self::Quarterly, Self::Yearly];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Quarterly => "quarterly",
            Self::Yearly => "yearly",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "weekly" => Self::Weekly,
            "quarterly" => Self::Quarterly,
            "yearly" => Self::Yearly,
            _ => Self::Monthly,
        }
    }

    pub fn advance_date(self, date: NaiveDate) -> NaiveDate {
        match self {
            Self::Weekly => date + chrono::Duration::days(7),
            Self::Monthly => date.checked_add_months(Months::new(1)).unwrap_or(date),
            Self::Quarterly => date.checked_add_months(Months::new(3)).unwrap_or(date),
            Self::Yearly => date
                .with_year(date.year() + 1)
                .unwrap_or_else(|| date + chrono::Duration::days(365)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecurringPaymentTiming {
    Early { days: u32 },
    OnTime,
    Late { days: u32 },
}

impl RecurringPaymentTiming {
    pub fn from_dates(scheduled_due_date: NaiveDate, paid_date: NaiveDate) -> Self {
        let diff = (paid_date - scheduled_due_date).num_days();
        if diff < 0 {
            Self::Early {
                days: diff.unsigned_abs() as u32,
            }
        } else if diff > 0 {
            Self::Late { days: diff as u32 }
        } else {
            Self::OnTime
        }
    }

    pub fn signed_delta_days(scheduled_due_date: NaiveDate, paid_date: NaiveDate) -> i64 {
        (paid_date - scheduled_due_date).num_days()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RecurringRule {
    pub id: Uuid,
    pub scope: LedgerScope,
    pub tx_type: TransactionType,
    pub title: String,
    pub amount: Decimal,
    pub frequency: RecurringFrequency,
    pub next_due_date: NaiveDate,
    pub wallet_id: Option<Uuid>,
    pub category: String,
    #[serde(default)]
    pub recipient_member_id: Option<Uuid>,
    #[serde(default)]
    pub recipient_name: Option<String>,
    #[serde(default)]
    pub recipient_wallet_id: Option<Uuid>,
    #[serde(default)]
    pub recipient_wallet_name: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RecurringPaymentRecord {
    pub id: Uuid,
    pub recurring_rule_id: Uuid,
    pub scope: LedgerScope,
    #[serde(default)]
    pub transaction_id: Option<Uuid>,
    pub tx_type: TransactionType,
    pub amount: Decimal,
    pub scheduled_due_date: NaiveDate,
    pub paid_date: NaiveDate,
    #[serde(default)]
    pub wallet_id: Option<Uuid>,
    #[serde(default)]
    pub wallet_name: Option<String>,
    #[serde(default)]
    pub recipient_member_id: Option<Uuid>,
    #[serde(default)]
    pub recipient_name: Option<String>,
    #[serde(default)]
    pub recipient_wallet_id: Option<Uuid>,
    #[serde(default)]
    pub recipient_wallet_name: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl RecurringPaymentRecord {
    pub fn timing(&self) -> RecurringPaymentTiming {
        RecurringPaymentTiming::from_dates(self.scheduled_due_date, self.paid_date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("valid date")
    }

    #[test]
    fn payment_timing_classifies_early_on_time_and_late() {
        let due = d(2026, 12, 10);
        assert_eq!(
            RecurringPaymentTiming::from_dates(due, d(2026, 12, 6)),
            RecurringPaymentTiming::Early { days: 4 }
        );
        assert_eq!(
            RecurringPaymentTiming::from_dates(due, d(2026, 12, 10)),
            RecurringPaymentTiming::OnTime
        );
        assert_eq!(
            RecurringPaymentTiming::from_dates(due, d(2026, 12, 13)),
            RecurringPaymentTiming::Late { days: 3 }
        );
        assert_eq!(
            RecurringPaymentTiming::signed_delta_days(due, d(2026, 12, 6)),
            -4
        );
    }

    #[test]
    fn recurring_rule_legacy_json_deserializes_with_default_recipients() {
        let legacy = serde_json::json!({
            "id": Uuid::new_v4(),
            "scope": { "type": "personal", "user_id": Uuid::new_v4() },
            "tx_type": "expense",
            "title": "Water Bill",
            "amount": "15000",
            "frequency": "monthly",
            "next_due_date": "2026-12-15",
            "wallet_id": null,
            "category": "Utilities",
            "is_active": true,
            "created_at": Utc::now(),
            "updated_at": Utc::now()
        });
        let parsed: RecurringRule = serde_json::from_value(legacy).expect("deserialize legacy");
        assert!(parsed.recipient_member_id.is_none());
        assert!(parsed.recipient_name.is_none());
        assert!(parsed.recipient_wallet_id.is_none());
        assert!(parsed.recipient_wallet_name.is_none());
    }
}
