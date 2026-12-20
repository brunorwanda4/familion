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

/// 12-hour clock period (`AM` / `PM`) used when `12h` task time entry is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TimeMeridiem {
    #[default]
    Am,
    Pm,
}

impl TimeMeridiem {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Am => "am",
            Self::Pm => "pm",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("pm") {
            Self::Pm
        } else {
            Self::Am
        }
    }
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

/// Returns `true` when `raw` is a valid keystroke buffer for a minute field (`""` or `"00"`..`"59"`).
pub fn is_valid_minute_input(raw: &str) -> bool {
    if raw.is_empty() {
        return true;
    }
    raw.len() <= 2
        && raw.bytes().all(|b| b.is_ascii_digit())
        && raw.parse::<u8>().is_ok_and(|m| m <= 59)
}

/// Returns `true` when `raw` is a valid keystroke buffer for an hour field
/// (`0..=23` in 24-hour mode, `1..=12` or leading `"0"` prefix in 12-hour AM/PM mode).
pub fn is_valid_hour_input(raw: &str, use_12h: bool) -> bool {
    if raw.is_empty() {
        return true;
    }
    if raw.len() > 2 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if use_12h {
        if raw == "0" {
            return true;
        }
        raw.parse::<u8>().is_ok_and(|h| (1..=12).contains(&h))
    } else {
        raw.parse::<u8>().is_ok_and(|h| h <= 23)
    }
}

/// Converts an existing hour field string cleanly when toggling between `24h` and `AM/PM` modes.
pub fn convert_hour_between_formats(
    hour_raw: &str,
    to_12h: bool,
    current_meridiem: TimeMeridiem,
) -> (String, TimeMeridiem) {
    let trimmed = hour_raw.trim();
    if trimmed.is_empty() {
        return (String::new(), current_meridiem);
    }
    let Ok(parsed) = trimmed.parse::<u8>() else {
        return (String::new(), current_meridiem);
    };

    if to_12h {
        if parsed > 23 {
            return (String::new(), current_meridiem);
        }
        match parsed {
            0 => ("12".to_string(), TimeMeridiem::Am),
            1..=11 => (format!("{parsed:02}"), TimeMeridiem::Am),
            12 => ("12".to_string(), TimeMeridiem::Pm),
            13..=23 => (format!("{:02}", parsed - 12), TimeMeridiem::Pm),
            _ => unreachable!(),
        }
    } else {
        if !(1..=12).contains(&parsed) {
            return (String::new(), current_meridiem);
        }
        let h24 = match (parsed, current_meridiem) {
            (12, TimeMeridiem::Am) => 0,
            (12, TimeMeridiem::Pm) => 12,
            (h, TimeMeridiem::Am) => h,
            (h, TimeMeridiem::Pm) => h + 12,
        };
        (format!("{h24:02}"), current_meridiem)
    }
}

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
    parse_formatted_hour_minute_inputs(hour_raw, minute_raw, false, TimeMeridiem::Am)
}

/// Parses separate hour and minute text fields using either 24-hour (`0..=23`) or
/// 12-hour `AM/PM` (`1..=12`) rules into canonical 24-hour `"HH:MM"`.
pub fn parse_formatted_hour_minute_inputs(
    hour_raw: &str,
    minute_raw: &str,
    use_12h: bool,
    meridiem: TimeMeridiem,
) -> Result<Option<String>, InvalidTimeError> {
    let h_trim = hour_raw.trim();
    let m_trim = minute_raw.trim();
    if h_trim.is_empty() && m_trim.is_empty() {
        return Ok(None);
    }
    if h_trim.is_empty() {
        return Err(InvalidTimeError);
    }
    let parsed_hour: u8 = h_trim.parse().map_err(|_| InvalidTimeError)?;
    let hour_24 = if use_12h {
        if !(1..=12).contains(&parsed_hour) {
            return Err(InvalidTimeError);
        }
        match (parsed_hour, meridiem) {
            (12, TimeMeridiem::Am) => 0,
            (12, TimeMeridiem::Pm) => 12,
            (h, TimeMeridiem::Am) => h,
            (h, TimeMeridiem::Pm) => h + 12,
        }
    } else {
        if parsed_hour > 23 {
            return Err(InvalidTimeError);
        }
        parsed_hour
    };

    let minute: u8 = if m_trim.is_empty() {
        0
    } else {
        m_trim.parse().map_err(|_| InvalidTimeError)?
    };
    if minute > 59 {
        return Err(InvalidTimeError);
    }
    Ok(Some(format!("{hour_24:02}:{minute:02}")))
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

    #[test]
    fn validates_keystroke_ranges_for_hours_and_minutes() {
        assert!(is_valid_minute_input(""));
        assert!(is_valid_minute_input("0"));
        assert!(is_valid_minute_input("05"));
        assert!(is_valid_minute_input("59"));
        assert!(!is_valid_minute_input("60"));
        assert!(!is_valid_minute_input("99"));
        assert!(!is_valid_minute_input("123"));
        assert!(!is_valid_minute_input("ab"));

        assert!(is_valid_hour_input("0", false));
        assert!(is_valid_hour_input("23", false));
        assert!(!is_valid_hour_input("24", false));

        assert!(is_valid_hour_input("0", true));
        assert!(is_valid_hour_input("09", true));
        assert!(is_valid_hour_input("12", true));
        assert!(!is_valid_hour_input("00", true));
        assert!(!is_valid_hour_input("13", true));
    }

    #[test]
    fn parses_12h_am_pm_and_converts_between_formats() {
        assert_eq!(
            parse_formatted_hour_minute_inputs("12", "15", true, TimeMeridiem::Am),
            Ok(Some("00:15".to_string()))
        );
        assert_eq!(
            parse_formatted_hour_minute_inputs("12", "15", true, TimeMeridiem::Pm),
            Ok(Some("12:15".to_string()))
        );
        assert_eq!(
            parse_formatted_hour_minute_inputs("2", "30", true, TimeMeridiem::Pm),
            Ok(Some("14:30".to_string()))
        );
        assert_eq!(
            parse_formatted_hour_minute_inputs("0", "30", true, TimeMeridiem::Am),
            Err(InvalidTimeError)
        );
        assert_eq!(
            parse_formatted_hour_minute_inputs("13", "30", true, TimeMeridiem::Pm),
            Err(InvalidTimeError)
        );

        assert_eq!(
            convert_hour_between_formats("00", true, TimeMeridiem::Am),
            ("12".to_string(), TimeMeridiem::Am)
        );
        assert_eq!(
            convert_hour_between_formats("14", true, TimeMeridiem::Am),
            ("02".to_string(), TimeMeridiem::Pm)
        );
        assert_eq!(
            convert_hour_between_formats("02", false, TimeMeridiem::Pm),
            ("14".to_string(), TimeMeridiem::Pm)
        );
        assert_eq!(
            convert_hour_between_formats("12", false, TimeMeridiem::Am),
            ("00".to_string(), TimeMeridiem::Am)
        );
    }
}
