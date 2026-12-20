//! Pure view-models and formatting helpers for Recurring Rule details & payment history.

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use umuryango_core_domain::models::{
    RecurringFrequency, RecurringPaymentTiming, RecurringRule, TransactionType,
};
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

use crate::actions_recurring::format_timing_text;
use crate::screens::dashboard::formatters::{
    format_rwf, format_short_month_day, format_signed_amount_only, month_short_name,
};
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecurringRuleStatus {
    Overdue { days: u32 },
    DueToday,
    Upcoming { days: u32 },
    Paused,
}

pub fn rule_status(
    is_active: bool,
    next_due_date: NaiveDate,
    today: NaiveDate,
) -> RecurringRuleStatus {
    if !is_active {
        return RecurringRuleStatus::Paused;
    }
    let delta = next_due_date.signed_duration_since(today).num_days();
    if delta < 0 {
        RecurringRuleStatus::Overdue {
            days: delta.unsigned_abs().min(u32::MAX as u64) as u32,
        }
    } else if delta == 0 {
        RecurringRuleStatus::DueToday
    } else {
        RecurringRuleStatus::Upcoming {
            days: delta.min(u32::MAX as i64) as u32,
        }
    }
}

pub fn format_rule_status_label(locale: Locale, status: RecurringRuleStatus) -> String {
    match status {
        RecurringRuleStatus::Overdue { days } => t_args(
            locale,
            "money_page.recurring_status_overdue",
            &[("days", &days.to_string())],
        ),
        RecurringRuleStatus::DueToday => t(locale, "money_page.recurring_status_due_today"),
        RecurringRuleStatus::Upcoming { days } => t_args(
            locale,
            "money_page.recurring_status_upcoming",
            &[("days", &days.to_string())],
        ),
        RecurringRuleStatus::Paused => t(locale, "money_page.recurring_paused_badge"),
    }
}

pub fn format_recipient_summary(person: Option<&str>, wallet: Option<&str>) -> Option<String> {
    let p = person.map(str::trim).filter(|s| !s.is_empty());
    let w = wallet.map(str::trim).filter(|s| !s.is_empty());
    match (p, w) {
        (Some(person), Some(wallet)) => Some(format!("{person} · {wallet}")),
        (Some(person), None) => Some(person.to_string()),
        (None, Some(wallet)) => Some(wallet.to_string()),
        (None, None) => None,
    }
}

pub fn format_frequency_label(locale: Locale, freq: RecurringFrequency) -> String {
    let key = match freq {
        RecurringFrequency::Weekly => "money_page.freq_weekly",
        RecurringFrequency::Monthly => "money_page.freq_monthly",
        RecurringFrequency::Quarterly => "money_page.freq_quarterly",
        RecurringFrequency::Yearly => "money_page.freq_yearly",
    };
    t(locale, key)
}

pub fn format_full_short_date(locale: Locale, date: NaiveDate) -> String {
    format!(
        "{} {}, {}",
        month_short_name(locale, date.month()),
        date.day(),
        date.year()
    )
}

#[derive(Debug, Clone)]
pub struct RecurringPaymentItem {
    pub id: Uuid,
    pub scheduled_vs_paid_text: String,
    pub timing: RecurringPaymentTiming,
    pub timing_label: String,
    pub amount_text: String,
    pub tx_type: TransactionType,
    pub wallet_label: String,
    pub recipient_summary: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RecurringDetailSnapshot {
    pub rule_id: Uuid,
    pub title: String,
    pub category: String,
    pub tx_type: TransactionType,
    pub is_active: bool,
    pub amount_text: String,
    pub frequency_label: String,
    pub next_due_text: String,
    pub status: RecurringRuleStatus,
    pub status_label: String,
    pub wallet_label: String,
    pub recipient_person_label: Option<String>,
    pub recipient_wallet_label: Option<String>,
    pub total_paid_text: String,
    pub payments_count_text: String,
    pub on_time_rate_text: String,
    pub last_paid_text: String,
    pub payments: Vec<RecurringPaymentItem>,
}

impl RecurringDetailSnapshot {
    pub fn compute(state: &AppState, rule_id: Uuid, today: NaiveDate) -> Option<Self> {
        let rule: &RecurringRule = state.recurring_rules.iter().find(|r| r.id == rule_id)?;
        let locale = state.locale;

        let status = rule_status(rule.is_active, rule.next_due_date, today);
        let status_label = format_rule_status_label(locale, status);

        let wallet_label = rule
            .wallet_id
            .map(|wid| state.wallet_name(wid))
            .unwrap_or_else(|| t(locale, "wallets.unassigned_custodian"));

        let recipient_person_label = if rule.tx_type == TransactionType::Expense {
            rule.recipient_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    rule.recipient_member_id
                        .and_then(|uid| state.actor_name(uid))
                })
        } else {
            None
        };

        let recipient_wallet_label = if rule.tx_type == TransactionType::Expense {
            rule.recipient_wallet_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| rule.recipient_wallet_id.map(|wid| state.wallet_name(wid)))
        } else {
            None
        };

        let mut records: Vec<_> = state
            .recurring_payments
            .iter()
            .filter(|p| p.recurring_rule_id == rule_id)
            .collect();
        records.sort_by(|a, b| {
            b.paid_date
                .cmp(&a.paid_date)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });

        let total_paid: Decimal = records.iter().map(|p| p.amount).sum();
        let on_time_or_early_count = records
            .iter()
            .filter(|p| {
                matches!(
                    p.timing(),
                    RecurringPaymentTiming::Early { .. } | RecurringPaymentTiming::OnTime
                )
            })
            .count();

        let total_count = records.len();
        let on_time_rate_text = match (on_time_or_early_count * 100).checked_div(total_count) {
            Some(pct) => format!("{on_time_or_early_count}/{total_count} ({pct}%)"),
            None => "—".to_string(),
        };

        let last_paid_text = records
            .first()
            .map(|p| format_short_month_day(locale, p.paid_date))
            .unwrap_or_else(|| t(locale, "money_page.recurring_never_paid"));

        let payments = records
            .into_iter()
            .map(|p| {
                let timing = p.timing();
                let timing_label = format_timing_text(locale, timing);
                let due_str = format_short_month_day(locale, p.scheduled_due_date);
                let paid_str = format_short_month_day(locale, p.paid_date);
                let scheduled_vs_paid_text = t_args(
                    locale,
                    "money_page.recurring_scheduled_vs_paid",
                    &[("due", &due_str), ("paid", &paid_str)],
                );
                let w_label = p
                    .wallet_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .or_else(|| p.wallet_id.map(|wid| state.wallet_name(wid)))
                    .unwrap_or_else(|| t(locale, "wallets.unassigned_custodian"));

                let recip_person = p
                    .recipient_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .or_else(|| p.recipient_member_id.and_then(|uid| state.actor_name(uid)));
                let recip_wallet = p
                    .recipient_wallet_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .or_else(|| p.recipient_wallet_id.map(|wid| state.wallet_name(wid)));
                let recipient_summary =
                    format_recipient_summary(recip_person.as_deref(), recip_wallet.as_deref());

                RecurringPaymentItem {
                    id: p.id,
                    scheduled_vs_paid_text,
                    timing,
                    timing_label,
                    amount_text: format_signed_amount_only(p.tx_type, p.amount),
                    tx_type: p.tx_type,
                    wallet_label: w_label,
                    recipient_summary,
                    note: p
                        .note
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned),
                }
            })
            .collect();

        Some(Self {
            rule_id: rule.id,
            title: rule.title.clone(),
            category: rule.category.clone(),
            tx_type: rule.tx_type,
            is_active: rule.is_active,
            amount_text: format_signed_amount_only(rule.tx_type, rule.amount),
            frequency_label: format_frequency_label(locale, rule.frequency),
            next_due_text: format_full_short_date(locale, rule.next_due_date),
            status,
            status_label,
            wallet_label,
            recipient_person_label,
            recipient_wallet_label,
            total_paid_text: format_rwf(total_paid),
            payments_count_text: total_count.to_string(),
            on_time_rate_text,
            last_paid_text,
            payments,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use umuryango_core_domain::models::{RecurringPaymentRecord, Wallet, WalletChannel};
    use umuryango_core_domain::scope::LedgerScope;

    use super::*;

    #[test]
    fn detail_snapshot_computes_timing_counts_and_recipient_summary() {
        let now = Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap();
        let today = now.date_naive();
        let uid = Uuid::new_v4();
        let wid = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let scope = LedgerScope::Personal { user_id: uid };

        let mut state = AppState {
            user_id: uid,
            active_scope: scope,
            locale: Locale::En,
            ..Default::default()
        };
        state.wallets.push(Wallet {
            id: wid,
            scope,
            name: "BK Checking".to_string(),
            channel: WalletChannel::Bank,
            balance: Decimal::from(500_000),
            currency: "RWF".to_string(),
            account_number: None,
            custodian_id: Some(uid),
            is_active: true,
            created_at: now,
            updated_at: now,
        });
        state.recurring_rules.push(RecurringRule {
            id: rule_id,
            scope,
            tx_type: TransactionType::Expense,
            title: "House Rent".to_string(),
            amount: Decimal::from(200_000),
            frequency: RecurringFrequency::Monthly,
            next_due_date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
            wallet_id: Some(wid),
            category: "Housing".to_string(),
            recipient_member_id: None,
            recipient_name: Some("Landlord Jean".to_string()),
            recipient_wallet_id: None,
            recipient_wallet_name: Some("MTN MoMo 0788000111".to_string()),
            is_active: true,
            created_at: now,
            updated_at: now,
        });
        state.recurring_payments.push(RecurringPaymentRecord {
            id: Uuid::new_v4(),
            recurring_rule_id: rule_id,
            scope,
            transaction_id: None,
            tx_type: TransactionType::Expense,
            amount: Decimal::from(200_000),
            scheduled_due_date: NaiveDate::from_ymd_opt(2026, 11, 15).unwrap(),
            paid_date: NaiveDate::from_ymd_opt(2026, 11, 13).unwrap(),
            wallet_id: Some(wid),
            wallet_name: Some("BK Checking".to_string()),
            recipient_member_id: None,
            recipient_name: Some("Landlord Jean".to_string()),
            recipient_wallet_id: None,
            recipient_wallet_name: Some("MTN MoMo 0788000111".to_string()),
            note: Some("Paid early".to_string()),
            created_at: now,
        });
        state.recurring_payments.push(RecurringPaymentRecord {
            id: Uuid::new_v4(),
            recurring_rule_id: rule_id,
            scope,
            transaction_id: None,
            tx_type: TransactionType::Expense,
            amount: Decimal::from(200_000),
            scheduled_due_date: NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
            paid_date: NaiveDate::from_ymd_opt(2026, 10, 18).unwrap(),
            wallet_id: Some(wid),
            wallet_name: Some("BK Checking".to_string()),
            recipient_member_id: None,
            recipient_name: Some("Landlord Jean".to_string()),
            recipient_wallet_id: None,
            recipient_wallet_name: Some("MTN MoMo 0788000111".to_string()),
            note: None,
            created_at: now,
        });

        let snap = RecurringDetailSnapshot::compute(&state, rule_id, today).expect("detail snap");
        assert_eq!(snap.status, RecurringRuleStatus::Upcoming { days: 5 });
        assert_eq!(snap.total_paid_text, "400,000 RWF");
        assert_eq!(snap.payments_count_text, "2");
        assert_eq!(snap.on_time_rate_text, "1/2 (50%)");
        assert_eq!(
            snap.recipient_person_label.as_deref(),
            Some("Landlord Jean")
        );
        assert_eq!(
            snap.recipient_wallet_label.as_deref(),
            Some("MTN MoMo 0788000111")
        );
        assert_eq!(snap.payments.len(), 2);
        assert_eq!(
            snap.payments[0].timing,
            RecurringPaymentTiming::Early { days: 2 }
        );
        assert_eq!(
            snap.payments[1].timing,
            RecurringPaymentTiming::Late { days: 3 }
        );
    }
}
