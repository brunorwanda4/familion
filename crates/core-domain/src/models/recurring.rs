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
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
