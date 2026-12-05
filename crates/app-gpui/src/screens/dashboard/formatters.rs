//! Responsive layout tiers, time-period filters, date labels, and exact RWF formatters
//! for the Familion Dashboard.

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::TransactionType;
use umuryango_i18n::Locale;

use crate::state::AppState;

/// Width of the collapsible desktop sidebar in [`crate::components::sidebar::Sidebar`].
pub const DESKTOP_SIDEBAR_WIDTH_PX: f32 = 240.0;

/// Responsive layout tier computed from available dashboard content width
/// (viewport width minus active sidebar and horizontal safe-area insets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardLayoutTier {
    /// `>= 1060px`: Desktop multi-column bento grid.
    Wide,
    /// `680px .. 1060px`: Tablet 2-column grid.
    Medium,
    /// `420px .. 680px`: Mobile single-column layout.
    Compact,
    /// `< 420px`: Narrow phone single-column layout.
    NarrowMobile,
}

impl DashboardLayoutTier {
    #[inline]
    pub fn from_content_width(width_px: f32) -> Self {
        if width_px >= 1060.0 {
            Self::Wide
        } else if width_px >= 680.0 {
            Self::Medium
        } else if width_px >= 420.0 {
            Self::Compact
        } else {
            Self::NarrowMobile
        }
    }

    #[inline]
    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Compact | Self::NarrowMobile)
    }

    #[inline]
    pub const fn kpi_columns(self) -> u16 {
        match self {
            Self::Wide => 5,
            Self::Medium => 3,
            Self::Compact => 2,
            Self::NarrowMobile => 1,
        }
    }

    #[inline]
    pub const fn outer_padding_px(self) -> f32 {
        match self {
            Self::Wide => 24.0,
            Self::Medium => 20.0,
            Self::Compact | Self::NarrowMobile => 14.0,
        }
    }

    #[inline]
    pub const fn grid_gap_px(self) -> f32 {
        match self {
            Self::Wide | Self::Medium => 16.0,
            Self::Compact | Self::NarrowMobile => 14.0,
        }
    }
}

/// Time window filter shared by dashboard cashflow and summary metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardPeriod {
    CurrentMonth,
    PreviousMonth,
    ThisYear,
    AllTime,
}

impl DashboardPeriod {
    pub const ALL: [Self; 4] = [
        Self::CurrentMonth,
        Self::PreviousMonth,
        Self::ThisYear,
        Self::AllTime,
    ];

    /// Resolves the active period, defaulting to `CurrentMonth` when current-month
    /// transactions exist (or the ledger is brand new), and `AllTime` when historical
    /// transactions exist only in earlier months.
    pub fn resolve(state: &AppState, now: DateTime<Utc>) -> Self {
        if let Some(explicit) = state.dashboard_period {
            return explicit;
        }
        if state.transactions.is_empty() {
            return Self::CurrentMonth;
        }
        let has_current = state
            .transactions
            .iter()
            .any(|tx| tx.tx_date.year() == now.year() && tx.tx_date.month() == now.month());
        if has_current {
            Self::CurrentMonth
        } else {
            Self::AllTime
        }
    }

    pub fn matches(self, tx_date: DateTime<Utc>, now: DateTime<Utc>) -> bool {
        let (prev_year, prev_month) = previous_year_month(now.year(), now.month());
        match self {
            Self::CurrentMonth => tx_date.year() == now.year() && tx_date.month() == now.month(),
            Self::PreviousMonth => tx_date.year() == prev_year && tx_date.month() == prev_month,
            Self::ThisYear => tx_date.year() == now.year(),
            Self::AllTime => true,
        }
    }

    pub fn label(self, locale: Locale, now: DateTime<Utc>) -> String {
        match self {
            Self::CurrentMonth => {
                format!("{} {}", month_full_name(locale, now.month()), now.year())
            }
            Self::PreviousMonth => {
                let (py, pm) = previous_year_month(now.year(), now.month());
                format!("{} {}", month_full_name(locale, pm), py)
            }
            Self::ThisYear => umuryango_i18n::t(locale, "dashboard.period_this_year")
                .replace("{year}", &now.year().to_string()),
            Self::AllTime => umuryango_i18n::t(locale, "dashboard.period_all_time"),
        }
    }
}

pub fn previous_year_month(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

pub fn month_full_name(locale: Locale, month: u32) -> String {
    let clamped = month.clamp(1, 12);
    umuryango_i18n::t(locale, &format!("dashboard.month_{clamped}"))
}

pub fn month_short_name(locale: Locale, month: u32) -> String {
    let clamped = month.clamp(1, 12);
    umuryango_i18n::t(locale, &format!("dashboard.month_short_{clamped}"))
}

/// Formats an integer/decimal RWF value with thousands separators and `" RWF"` suffix
/// (e.g. `1450000.00` -> `"1,450,000 RWF"`).
pub fn format_rwf(amount: Decimal) -> String {
    let rounded = amount.round().to_i128().unwrap_or(0);
    format!("{} RWF", format_grouped_i128(rounded))
}

/// Formats a signed RWF value without currency suffix (`+580,000` / `-486,500` / `920,000`).
pub fn format_signed_grouped(amount: Decimal) -> String {
    let rounded = amount.round().to_i128().unwrap_or(0);
    if rounded > 0 {
        format!("+{}", format_grouped_i128(rounded))
    } else {
        format_grouped_i128(rounded)
    }
}

/// Formats a transaction amount with explicit `+` / `-` sign and `" RWF"` suffix.
pub fn format_signed_rwf(tx_type: TransactionType, amount: Decimal) -> String {
    let rounded = amount.abs().round().to_i128().unwrap_or(0);
    let grouped = format_grouped_i128(rounded);
    match tx_type {
        TransactionType::Income => format!("+{grouped} RWF"),
        TransactionType::Expense => format!("-{grouped} RWF"),
        TransactionType::Handover => format!("{grouped} RWF"),
    }
}

/// Formats a transaction amount with explicit `+` / `-` sign without repeating `" RWF"`
/// (used in tight mobile transaction rows).
pub fn format_signed_amount_only(tx_type: TransactionType, amount: Decimal) -> String {
    let rounded = amount.abs().round().to_i128().unwrap_or(0);
    let grouped = format_grouped_i128(rounded);
    match tx_type {
        TransactionType::Income => format!("+{grouped}"),
        TransactionType::Expense => format!("-{grouped}"),
        TransactionType::Handover => grouped,
    }
}

/// Formats compact RWF amounts with 1 decimal for `k` and up to 2 decimals for `M`
/// (e.g., `580,000` -> `"580.0k"`, `456,500` -> `"456.5k"`, `1,240,000` -> `"1.24M"`).
pub fn format_compact_rwf_precise(amount: Decimal) -> String {
    let rounded = amount.round().to_i128().unwrap_or(0);
    let sign = if rounded < 0 { "-" } else { "" };
    let abs = rounded.unsigned_abs();
    if abs == 0 {
        return "0".to_string();
    }
    if abs >= 1_000_000 {
        let hundredths = (abs * 100 + 500_000) / 1_000_000;
        let whole = hundredths / 100;
        let frac = hundredths % 100;
        if frac == 0 {
            format!("{sign}{whole}M")
        } else if frac.is_multiple_of(10) {
            format!("{sign}{whole}.{}M", frac / 10)
        } else {
            format!("{sign}{whole}.{frac:02}M")
        }
    } else if abs >= 1_000 {
        let tenths = (abs * 10 + 500) / 1_000;
        format!("{sign}{}.{}k", tenths / 10, tenths % 10)
    } else {
        format!("{sign}{abs}")
    }
}

/// Formats a compact token suitable for goals/targets (`8M`, `1.20M`, `900k`).
pub fn format_compact_short(amount: Decimal) -> String {
    let rounded = amount.round().to_i128().unwrap_or(0);
    let sign = if rounded < 0 { "-" } else { "" };
    let abs = rounded.unsigned_abs();
    if abs == 0 {
        return "0".to_string();
    }
    if abs >= 1_000_000 {
        let hundredths = (abs * 100 + 500_000) / 1_000_000;
        let whole = hundredths / 100;
        let frac = hundredths % 100;
        if frac == 0 {
            format!("{sign}{whole}M")
        } else {
            format!("{sign}{whole}.{frac:02}M")
        }
    } else if abs >= 1_000 {
        if abs.is_multiple_of(1_000) {
            format!("{sign}{}k", abs / 1_000)
        } else {
            let tenths = (abs * 10 + 500) / 1_000;
            format!("{sign}{}.{}k", tenths / 10, tenths % 10)
        }
    } else {
        format!("{sign}{abs}")
    }
}

/// Formats wallet balance for horizontal cards (`1.24M RWF` when >= 1M, exact `format_rwf` below).
pub fn format_wallet_card_rwf(amount: Decimal) -> String {
    let rounded = amount.round().to_i128().unwrap_or(0);
    if rounded.unsigned_abs() >= 1_000_000 {
        format!("{} RWF", format_compact_short(amount))
    } else {
        format_rwf(amount)
    }
}

/// Formats y-axis values compactly (`+200k`, `+100k`, `0`, `-100k`, `-200k`).
pub fn format_compact_axis(val: f64) -> String {
    let rounded = val.round() as i64;
    if rounded == 0 {
        return "0".to_string();
    }
    let sign = if rounded > 0 { "+" } else { "-" };
    let abs = rounded.unsigned_abs();
    if abs >= 1_000_000 {
        let millions = abs as f64 / 1_000_000.0;
        if (millions - millions.round()).abs() < 0.05 {
            format!("{sign}{}M", millions.round() as u64)
        } else {
            format!("{sign}{millions:.1}M")
        }
    } else if abs >= 1_000 {
        format!("{sign}{}k", abs / 1_000)
    } else {
        format!("{sign}{abs}")
    }
}

pub fn format_grouped_i128(value: i128) -> String {
    let is_neg = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if is_neg {
        out.push('-');
    }
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn format_short_month_day(locale: Locale, date: NaiveDate) -> String {
    format!(
        "{} {:02}",
        month_short_name(locale, date.month()),
        date.day()
    )
}

pub fn format_month_year_short(locale: Locale, date: NaiveDate) -> String {
    format!("{} {}", month_short_name(locale, date.month()), date.year())
}

pub fn format_recency_label(locale: Locale, date: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let d = date.date_naive();
    let today = now.date_naive();
    if d == today {
        umuryango_i18n::t(locale, "dashboard.today_label")
    } else if today.pred_opt() == Some(d) {
        umuryango_i18n::t(locale, "dashboard.yesterday_label")
    } else {
        format_short_month_day(locale, d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_precise_matches_chart_and_category_scales() {
        assert_eq!(format_compact_rwf_precise(Decimal::ZERO), "0");
        assert_eq!(format_compact_rwf_precise(Decimal::from(580_000)), "580.0k");
        assert_eq!(format_compact_rwf_precise(Decimal::from(456_500)), "456.5k");
        assert_eq!(format_compact_rwf_precise(Decimal::from(386_700)), "386.7k");
        assert_eq!(format_compact_rwf_precise(Decimal::from(118_500)), "118.5k");
        assert_eq!(format_compact_rwf_precise(Decimal::from(45_000)), "45.0k");
        assert_eq!(
            format_compact_rwf_precise(Decimal::from(1_240_000)),
            "1.24M"
        );
    }

    #[test]
    fn compact_short_matches_goals_and_wallet_scales() {
        assert_eq!(format_compact_short(Decimal::from(8_000_000)), "8M");
        assert_eq!(format_compact_short(Decimal::from(1_200_000)), "1.20M");
        assert_eq!(format_compact_short(Decimal::from(900_000)), "900k");
        assert_eq!(
            format_wallet_card_rwf(Decimal::from(1_240_000)),
            "1.24M RWF"
        );
        assert_eq!(
            format_wallet_card_rwf(Decimal::from(850_000)),
            "850,000 RWF"
        );
    }

    #[test]
    fn recency_labels_cover_today_yesterday_and_dates() {
        let now = DateTime::parse_from_rfc3339("2026-11-30T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let yest = DateTime::parse_from_rfc3339("2026-11-29T18:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let older = DateTime::parse_from_rfc3339("2026-11-20T09:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        assert_eq!(format_recency_label(Locale::En, now, now), "Today");
        assert_eq!(format_recency_label(Locale::En, yest, now), "Yesterday");
        assert_eq!(format_recency_label(Locale::En, older, now), "Nov 20");
    }
}
