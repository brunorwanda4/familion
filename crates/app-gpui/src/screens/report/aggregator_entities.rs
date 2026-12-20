//! Entity collection helpers (recurring bills, loans, projects, events/birthdays, tasks) for financial reports.

use std::collections::HashMap;

use chrono::{Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{
    FamilyMemberView, FuturePlan, Loan, LoanStatus, Project, ProjectItemKind, ProjectStatus,
    RecurringRule, Transaction, Wallet,
};
use umuryango_core_domain::next_birthday_occurrence;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::screens::dashboard::formatters::format_short_month_day;

use super::types::{
    EventSummaryRow, LoanSummaryRow, ProjectSummaryRow, RecurringSummaryRow, TaskSummaryRow,
};

const BIRTHDAY_EVENT_ID_SALT: u128 = 0x4249_5254_4844_4159;

pub(super) fn build_recurring_rows(
    rules: &[RecurringRule],
    wallet_map: &HashMap<Uuid, &Wallet>,
    window_txs: &[&Transaction],
    today: NaiveDate,
) -> Vec<RecurringSummaryRow> {
    let seven_days = today + Duration::days(7);
    let mut rows: Vec<RecurringSummaryRow> = rules
        .iter()
        .map(|r| {
            let needle = r.title.to_ascii_lowercase();
            let paid_in_window = window_txs.iter().any(|tx| {
                tx.tx_type == r.tx_type
                    && (tx.category.eq_ignore_ascii_case(&r.category)
                        || tx
                            .description
                            .as_deref()
                            .is_some_and(|d| d.to_ascii_lowercase().contains(&needle)))
            });
            let due_in_next_7d =
                r.is_active && r.next_due_date >= today && r.next_due_date <= seven_days;
            RecurringSummaryRow {
                id: r.id,
                title: r.title.clone(),
                tx_type: r.tx_type,
                amount: r.amount,
                category: r.category.clone(),
                wallet_name: r
                    .wallet_id
                    .and_then(|id| wallet_map.get(&id).map(|w| w.name.clone()))
                    .unwrap_or_else(|| "\u{2014}".to_string()),
                frequency: r.frequency,
                next_due_date: r.next_due_date,
                is_active: r.is_active,
                paid_in_window,
                due_in_next_7d,
            }
        })
        .collect();
    rows.sort_by_key(|r| (!r.is_active, r.next_due_date));
    rows
}

pub(super) fn collect_loans(loans: &[Loan]) -> Vec<LoanSummaryRow> {
    let mut rows: Vec<LoanSummaryRow> = loans
        .iter()
        .map(|l| {
            let repaid = (l.principal_amount - l.balance_remaining).max(Decimal::ZERO);
            let repaid_pct = if l.principal_amount > Decimal::ZERO {
                ((repaid * Decimal::from(100)) / l.principal_amount)
                    .round()
                    .to_i32()
                    .unwrap_or(0)
                    .clamp(0, 100)
            } else {
                0
            };
            LoanSummaryRow {
                id: l.id,
                counterparty: l.counterparty_name.clone(),
                direction: l.direction,
                principal: l.principal_amount,
                remaining: l.balance_remaining,
                repaid_pct,
                status: l.status,
                due_date: l.due_date,
            }
        })
        .collect();
    rows.sort_by_key(|l| (l.status == LoanStatus::Repaid, l.due_date));
    rows
}

pub(super) fn collect_projects(
    projects: &[Project],
    wallet_map: &HashMap<Uuid, &Wallet>,
) -> Vec<ProjectSummaryRow> {
    let mut rows: Vec<ProjectSummaryRow> = projects
        .iter()
        .filter(|p| p.is_linked_to_savings() || p.item_kind == ProjectItemKind::Savings)
        .map(|p| ProjectSummaryRow {
            id: p.id,
            name: p.name.clone(),
            status: p.status,
            is_completed: p.is_completed || p.status == ProjectStatus::Completed,
            target_amount: p.target_amount,
            allocated_amount: p.allocated_amount,
            remaining_amount: p.remaining_amount(),
            pct: p.funding_pct(),
            wallet_name: p
                .linked_wallet_id
                .and_then(|id| wallet_map.get(&id).map(|w| w.name.clone())),
            target_date: p.target_end_date,
        })
        .collect();
    rows.sort_by_key(|p| (p.is_completed, p.target_date.unwrap_or(NaiveDate::MAX)));
    rows
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_events(
    projects: &[Project],
    future_plans: &[FuturePlan],
    members: &[FamilyMemberView],
    is_family: bool,
    user_id: Uuid,
    user_name: &str,
    user_birth_date: Option<NaiveDate>,
    date_range: Option<(NaiveDate, NaiveDate)>,
    locale: Locale,
    actor_map: &HashMap<Uuid, String>,
) -> Vec<EventSummaryRow> {
    let mut rows = Vec::new();
    let ref_date = date_range
        .map(|(s, _)| s)
        .unwrap_or_else(|| Utc::now().date_naive());

    let in_range = |d: Option<NaiveDate>| -> bool {
        match (date_range, d) {
            (None, _) => true,
            (Some((s, e)), Some(dt)) => dt >= s && dt <= e,
            (Some(_), None) => false,
        }
    };

    for p in projects
        .iter()
        .filter(|p| p.item_kind == ProjectItemKind::Event)
    {
        if !in_range(p.target_end_date) {
            continue;
        }
        rows.push(EventSummaryRow {
            id: p.id,
            title: p.name.clone(),
            date: p.target_end_date,
            date_label: p
                .target_end_date
                .map(|d| format_short_month_day(locale, d))
                .unwrap_or_else(|| "\u{2014}".to_string()),
            organizer: p.assigned_to.and_then(|id| actor_map.get(&id).cloned()),
            is_birthday: false,
            is_completed: p.is_completed || p.status == ProjectStatus::Completed,
            linked_savings_pct: if p.is_linked_to_savings() {
                Some(p.funding_pct())
            } else {
                None
            },
        });
    }

    for plan in future_plans {
        if !in_range(plan.target_date) {
            continue;
        }
        rows.push(EventSummaryRow {
            id: plan.id,
            title: plan.title.clone(),
            date: plan.target_date,
            date_label: plan
                .target_date
                .map(|d| format_short_month_day(locale, d))
                .unwrap_or_else(|| "\u{2014}".to_string()),
            organizer: None,
            is_birthday: false,
            is_completed: plan.is_achieved,
            linked_savings_pct: None,
        });
    }

    let mut bday_sources: Vec<(Uuid, String, Option<NaiveDate>)> = Vec::new();
    if is_family {
        for m in members {
            let name = actor_map
                .get(&m.user_id)
                .cloned()
                .unwrap_or_else(|| m.full_name.clone());
            bday_sources.push((m.user_id, name, m.birth_date));
        }
    } else if !user_id.is_nil() {
        bday_sources.push((user_id, user_name.to_string(), user_birth_date));
    }

    for (uid, name, birth_opt) in bday_sources {
        let Some(dob) = birth_opt else {
            continue;
        };
        let Some(occ) = next_birthday_occurrence(dob, ref_date) else {
            continue;
        };
        let next_bday = occ.next_date;
        if !in_range(Some(next_bday)) {
            continue;
        }
        rows.push(EventSummaryRow {
            id: Uuid::from_u128(uid.as_u128() ^ BIRTHDAY_EVENT_ID_SALT),
            title: format!("{} - {}", name, t(locale, "report.birthday_tag")),
            date: Some(next_bday),
            date_label: format_short_month_day(locale, next_bday),
            organizer: Some(name),
            is_birthday: true,
            is_completed: false,
            linked_savings_pct: None,
        });
    }

    rows.sort_by_key(|e| (e.is_completed, e.date.unwrap_or(NaiveDate::MAX)));
    rows
}

pub(super) fn collect_tasks(
    projects: &[Project],
    date_range: Option<(NaiveDate, NaiveDate)>,
    locale: Locale,
    actor_map: &HashMap<Uuid, String>,
) -> Vec<TaskSummaryRow> {
    let mut rows: Vec<TaskSummaryRow> = projects
        .iter()
        .filter(|p| p.item_kind == ProjectItemKind::Task)
        .filter(|p| match date_range {
            None => true,
            Some((s, e)) => {
                if let Some(due) = p.target_end_date {
                    due >= s && due <= e
                } else {
                    let updated = p.updated_at.date_naive();
                    updated >= s && updated <= e
                }
            }
        })
        .map(|p| TaskSummaryRow {
            id: p.id,
            title: p.name.clone(),
            due_date: p.target_end_date,
            due_label: p
                .target_end_date
                .map(|d| format_short_month_day(locale, d))
                .unwrap_or_else(|| t(locale, "projects.ongoing_label")),
            target_time: p.target_time.clone(),
            assignee: p.assigned_to.and_then(|id| actor_map.get(&id).cloned()),
            is_completed: p.is_completed || p.status == ProjectStatus::Completed,
        })
        .collect();
    rows.sort_by_key(|t| (t.is_completed, t.due_date.unwrap_or(NaiveDate::MAX)));
    rows
}
