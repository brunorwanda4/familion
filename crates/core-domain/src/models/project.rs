use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::scope::LedgerScope;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(example = "savings")]
pub enum ProjectItemKind {
    #[default]
    Savings,
    Event,
    Task,
}

impl ProjectItemKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Savings => "savings",
            Self::Event => "event",
            Self::Task => "task",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "event" => Self::Event,
            "task" => Self::Task,
            _ => Self::Savings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(example = "planning")]
pub enum ProjectStatus {
    Planning,
    InProgress,
    Completed,
    Paused,
}

impl ProjectStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Planning | Self::InProgress)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Paused => "paused",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "in_progress" => Self::InProgress,
            "completed" => Self::Completed,
            "paused" => Self::Paused,
            _ => Self::Planning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Project {
    #[schema(example = "3c3a4411-9a71-44bb-9972-e19c30114a90")]
    pub id: Uuid,
    pub scope: LedgerScope,
    #[schema(example = "Bugesera Family House")]
    pub name: String,
    #[schema(example = "Building boundary wall and foundation")]
    pub description: Option<String>,
    #[serde(default)]
    pub item_kind: ProjectItemKind,
    #[serde(default = "default_true")]
    pub connect_to_savings: bool,
    #[serde(default)]
    pub linked_wallet_id: Option<Uuid>,
    #[serde(default)]
    pub assigned_to: Option<Uuid>,
    #[serde(default)]
    pub is_completed: bool,
    #[schema(example = "15000000.00")]
    pub target_amount: Decimal,
    #[schema(example = "6500000.00")]
    pub allocated_amount: Decimal,
    pub status: ProjectStatus,
    #[schema(example = "2026-01-15")]
    pub start_date: Option<NaiveDate>,
    #[schema(example = "2026-12-31")]
    pub target_end_date: Option<NaiveDate>,
    #[schema(example = "415d18d4-5487-432a-bb3b-31d7f6b96e47")]
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Project {
    pub fn is_linked_to_savings(&self) -> bool {
        self.connect_to_savings && self.target_amount > Decimal::ZERO
    }

    pub fn remaining_amount(&self) -> Decimal {
        (self.target_amount - self.allocated_amount).max(Decimal::ZERO)
    }

    pub fn funding_pct(&self) -> i32 {
        if self.target_amount <= Decimal::ZERO {
            return 0;
        }
        ((self.allocated_amount * Decimal::from(100)) / self.target_amount)
            .round()
            .to_i32()
            .unwrap_or(0)
            .clamp(0, 100)
    }
}
