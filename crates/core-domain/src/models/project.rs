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

/// Error returned when a `HH:MM` target time string or hour/minute input is out of range or malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTimeError;

impl std::fmt::Display for InvalidTimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid HH:MM 24-hour time")
    }
}

impl std::error::Error for InvalidTimeError {}

/// Validates and normalizes an `"HH:MM"` 24-hour time string into canonical zero-padded `"HH:MM"`.
/// Returns `Ok(None)` when `raw` is empty/whitespace.
pub fn normalize_target_time(raw: &str) -> Result<Option<String>, InvalidTimeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let Some((h_str, m_str)) = trimmed.split_once(':') else {
        return Err(InvalidTimeError);
    };
    if m_str.contains(':') || h_str.is_empty() || m_str.is_empty() {
        return Err(InvalidTimeError);
    }
    let hour: u8 = h_str.parse().map_err(|_| InvalidTimeError)?;
    let minute: u8 = m_str.parse().map_err(|_| InvalidTimeError)?;
    if hour > 23 || minute > 59 {
        return Err(InvalidTimeError);
    }
    Ok(Some(format!("{hour:02}:{minute:02}")))
}

/// Parses separate hour (`0..=23`) and minute (`0..=59`) text fields into canonical `"HH:MM"`.
/// - Both blank -> `Ok(None)`
/// - Hour blank while minute non-blank -> `Err(InvalidTimeError)`
/// - Valid hour with blank minute defaults minute to `00`
pub fn parse_hour_minute_inputs(
    hour_raw: &str,
    minute_raw: &str,
) -> Result<Option<String>, InvalidTimeError> {
    let h_trim = hour_raw.trim();
    let m_trim = minute_raw.trim();
    if h_trim.is_empty() && m_trim.is_empty() {
        return Ok(None);
    }
    if h_trim.is_empty() {
        return Err(InvalidTimeError);
    }
    let hour: u8 = h_trim.parse().map_err(|_| InvalidTimeError)?;
    if hour > 23 {
        return Err(InvalidTimeError);
    }
    let minute: u8 = if m_trim.is_empty() {
        0
    } else {
        m_trim.parse().map_err(|_| InvalidTimeError)?
    };
    if minute > 59 {
        return Err(InvalidTimeError);
    }
    Ok(Some(format!("{hour:02}:{minute:02}")))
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
    #[serde(default)]
    #[schema(example = "09:30")]
    pub target_time: Option<String>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates_target_time() {
        assert_eq!(normalize_target_time(""), Ok(None));
        assert_eq!(normalize_target_time("   "), Ok(None));
        assert_eq!(normalize_target_time("9:5"), Ok(Some("09:05".to_string())));
        assert_eq!(
            normalize_target_time("23:59"),
            Ok(Some("23:59".to_string()))
        );
        assert_eq!(normalize_target_time("24:00"), Err(InvalidTimeError));
        assert_eq!(normalize_target_time("12:60"), Err(InvalidTimeError));
        assert_eq!(normalize_target_time("1230"), Err(InvalidTimeError));
    }

    #[test]
    fn parses_hour_and_minute_fields_correctly() {
        assert_eq!(parse_hour_minute_inputs("", ""), Ok(None));
        assert_eq!(
            parse_hour_minute_inputs("9", ""),
            Ok(Some("09:00".to_string()))
        );
        assert_eq!(
            parse_hour_minute_inputs("14", "30"),
            Ok(Some("14:30".to_string()))
        );
        assert_eq!(
            parse_hour_minute_inputs("0", "5"),
            Ok(Some("00:05".to_string()))
        );
        assert_eq!(parse_hour_minute_inputs("", "30"), Err(InvalidTimeError));
        assert_eq!(parse_hour_minute_inputs("24", "00"), Err(InvalidTimeError));
        assert_eq!(parse_hour_minute_inputs("10", "65"), Err(InvalidTimeError));
    }
}
