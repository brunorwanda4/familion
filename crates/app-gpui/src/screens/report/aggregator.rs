//! Pure Rust financial report aggregation engine with strict Personal vs. Family scope isolation.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{
    FamilyMemberView, FuturePlan, Loan, Project, RecurringRule, Transaction, TransactionType,
    Wallet,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{
    CacheRepository, FamilyCacheRepository, LocalDatabase, ProjectRepository, RecurringRepository,
};
use crate::screens::dashboard::formatters::{format_short_month_day, month_full_name};
use crate::state::{AppState, ReportPeriod};
use crate::theme::SemanticTheme;

use super::aggregator_periods::{
    AllTimeScopeMeta, build_all_time_data, build_custody_groups, build_day_data, build_month_data,
    build_tx_ledger_row, build_week_data, build_year_data, channel_label, liquid_wallet_total,
};
use super::types::*;

struct ScopeInputs<'a> {
    scope: LedgerScope,
    user_id: Uuid,
    user_name: &'a str,
    user_phone: &'a str,
    user_birth_date: Option<NaiveDate>,
    family_name: Option<&'a str>,
    invite_code: Option<&'a str>,
    locale: Locale,
    theme: &'a SemanticTheme,
    wallets: Vec<Wallet>,
    custodian_names: HashMap<Uuid, String>,
    transactions: Vec<Transaction>,
    projects: Vec<Project>,
    loans: Vec<Loan>,
    recurring_rules: Vec<RecurringRule>,
    future_plans: Vec<FuturePlan>,
    members: Vec<FamilyMemberView>,
}

/// Moves the report anchor date forward or backward by one logical period unit.
pub fn shift_anchor_date(period: ReportPeriod, anchor: NaiveDate, delta: i32) -> NaiveDate {
    if delta == 0 {
        return anchor;
    }
    match period {
        ReportPeriod::Day => anchor + Duration::days(i64::from(delta)),
        ReportPeriod::Week => anchor + Duration::days(7 * i64::from(delta)),
        ReportPeriod::Month => {
            if delta > 0 {
                anchor
                    .checked_add_months(Months::new(delta as u32))
                    .unwrap_or(anchor)
            } else {
                anchor
                    .checked_sub_months(Months::new(delta.unsigned_abs()))
                    .unwrap_or(anchor)
            }
        }
        ReportPeriod::Year => anchor
            .with_year(anchor.year() + delta)
            .unwrap_or_else(|| anchor + Duration::days(365 * i64::from(delta))),
        ReportPeriod::All => anchor,
    }
}

impl ReportSnapshot {
    /// Computes the full 5-tab report snapshot from `AppState` (works on all platforms including WASM).
    pub fn compute(state: &AppState, now: DateTime<Utc>) -> Self {
        let tx_slice = if !state.report_transactions.is_empty() {
            state.report_transactions.clone()
        } else {
            state.transactions.clone()
        };

        let inputs = ScopeInputs {
            scope: state.active_scope,
            user_id: state.user_id,
            user_name: &state.user_name,
            user_phone: &state.user_phone,
            user_birth_date: state.user_birth_date,
            family_name: state.active_family_name.as_deref(),
            invite_code: state.active_family_invite_code.as_deref(),
            locale: state.locale,
            theme: &state.theme,
            wallets: state.wallets.clone(),
            custodian_names: state.wallet_custodian_names.clone(),
            transactions: tx_slice,
            projects: state.projects.clone(),
            loans: state.loans.clone(),
            recurring_rules: state.recurring_rules.clone(),
            future_plans: state.future_plans.clone(),
            members: state.family_members.clone(),
        };
        compute_from_inputs(inputs, state.report_period, state.report_anchor_date, now)
    }

    /// Computes the report snapshot directly from the local SQLite store when available,
    /// enforcing strict `active_scope` isolation across every table.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn compute_with_db(state: &AppState, db: &LocalDatabase, now: DateTime<Utc>) -> Self {
        let scope = state.active_scope;
        let cache = CacheRepository::new(db);
        let project_repo = ProjectRepository::new(db);
        let recurring_repo = RecurringRepository::new(db);
        let family_repo = FamilyCacheRepository::new(db);

        let wallets = cache
            .list_wallets(&scope)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| state.wallets.clone());
        let transactions = cache
            .list_transactions(&scope, 50_000)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                if !state.report_transactions.is_empty() {
                    state.report_transactions.clone()
                } else {
                    state.transactions.clone()
                }
            });
        let projects = project_repo
            .list_projects(&scope)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| state.projects.clone());
        let loans = cache
            .list_loans(&scope)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| state.loans.clone());
        let recurring_rules = recurring_repo
            .list_recurring_rules(&scope)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| state.recurring_rules.clone());
        let future_plans = cache
            .list_future_plans(&scope)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| state.future_plans.clone());

        let (members, custodian_names) = match scope {
            LedgerScope::Family { family_id } => (
                family_repo
                    .list_family_members(family_id)
                    .ok()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| state.family_members.clone()),
                family_repo
                    .list_wallet_custodian_names(&scope)
                    .ok()
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| state.wallet_custodian_names.clone()),
            ),
            LedgerScope::Personal { .. } => (Vec::new(), HashMap::new()),
        };

        let inputs = ScopeInputs {
            scope,
            user_id: state.user_id,
            user_name: &state.user_name,
            user_phone: &state.user_phone,
            user_birth_date: state.user_birth_date,
            family_name: state.active_family_name.as_deref(),
            invite_code: state.active_family_invite_code.as_deref(),
            locale: state.locale,
            theme: &state.theme,
            wallets,
            custodian_names,
            transactions,
            projects,
            loans,
            recurring_rules,
            future_plans,
            members,
        };
        compute_from_inputs(inputs, state.report_period, state.report_anchor_date, now)
    }
}

fn compute_from_inputs(
    inputs: ScopeInputs<'_>,
    period: ReportPeriod,
    anchor: NaiveDate,
    now: DateTime<Utc>,
) -> ReportSnapshot {
    let scope = inputs.scope;
    let is_family = scope.is_family();
    let locale = inputs.locale;
    let today = now.date_naive();

    // Hard scope isolation filter on every record.
    let mut wallets: Vec<Wallet> = inputs
        .wallets
        .into_iter()
        .filter(|w| w.scope == scope)
        .collect();
    wallets.sort_by(|a, b| a.name.cmp(&b.name));

    let mut txs: Vec<Transaction> = inputs
        .transactions
        .into_iter()
        .filter(|tx| tx.scope == scope)
        .collect();
    txs.sort_by(|a, b| {
        b.tx_date
            .cmp(&a.tx_date)
            .then_with(|| b.created_at.cmp(&a.created_at))
    });

    let projects: Vec<Project> = inputs
        .projects
        .into_iter()
        .filter(|p| p.scope == scope)
        .collect();
    let loans: Vec<Loan> = inputs
        .loans
        .into_iter()
        .filter(|l| l.scope == scope)
        .collect();
    let recurring_rules: Vec<RecurringRule> = inputs
        .recurring_rules
        .into_iter()
        .filter(|r| r.scope == scope)
        .collect();
    let future_plans: Vec<FuturePlan> = inputs
        .future_plans
        .into_iter()
        .filter(|p| p.scope == scope)
        .collect();

    // Personal scope must have zero family members or family metadata.
    let members: Vec<FamilyMemberView> = if is_family {
        inputs
            .members
            .into_iter()
            .filter(|m| Some(m.family_id) == scope.family_id())
            .collect()
    } else {
        Vec::new()
    };

    let scope_title = if is_family {
        inputs
            .family_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| t(locale, "report.family_scope_title"))
    } else {
        t(locale, "report.personal_scope_title")
    };

    let mut actor_map: HashMap<Uuid, String> = HashMap::new();
    if !inputs.user_id.is_nil() && !inputs.user_name.trim().is_empty() {
        actor_map.insert(inputs.user_id, inputs.user_name.trim().to_string());
    }
    if is_family {
        for m in &members {
            let display = m
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| m.full_name.trim());
            if !display.is_empty() {
                actor_map.insert(m.user_id, display.to_string());
            }
        }
    }

    let mut wallet_map: HashMap<Uuid, &Wallet> = HashMap::new();
    for w in &wallets {
        wallet_map.insert(w.id, w);
    }

    let resolve_custodian = |w: &Wallet| -> String {
        if !is_family {
            if !inputs.user_name.trim().is_empty() {
                return inputs.user_name.trim().to_string();
            }
            return t(locale, "report.personal_scope_title");
        }
        if let Some(name) = inputs.custodian_names.get(&w.id)
            && !name.trim().is_empty()
        {
            return name.trim().to_string();
        }
        if let Some(cid) = w.custodian_id
            && let Some(name) = actor_map.get(&cid)
        {
            return name.clone();
        }
        t(locale, "report.unassigned")
    };

    let window = build_period_window(period, anchor, today, locale, &txs);

    let current_liquid = liquid_wallet_total(&wallets);
    let mut post_window_net = Decimal::ZERO;
    let mut period_income = Decimal::ZERO;
    let mut period_expense = Decimal::ZERO;
    let mut period_handover = Decimal::ZERO;
    let mut income_tx_count = 0usize;
    let mut expense_tx_count = 0usize;
    let mut handover_count = 0usize;

    let mut wallet_in: HashMap<Uuid, Decimal> = HashMap::new();
    let mut wallet_out: HashMap<Uuid, Decimal> = HashMap::new();
    let mut wallet_handover: HashMap<Uuid, Decimal> = HashMap::new();
    let mut wallet_touched: HashSet<Uuid> = HashSet::new();

    let mut period_tx_rows = Vec::new();
    let mut period_handover_rows = Vec::new();

    for tx in &txs {
        let d = tx.tx_date.date_naive();
        if d > window.end_date {
            match tx.tx_type {
                TransactionType::Income => post_window_net += tx.amount,
                TransactionType::Expense => post_window_net -= tx.amount,
                TransactionType::Handover => {}
            }
            continue;
        }
        if d < window.start_date {
            continue;
        }

        let src_name = wallet_map
            .get(&tx.source_wallet_id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| "\u{2014}".to_string());
        let dst_name = tx.destination_wallet_id.and_then(|id| {
            wallet_map
                .get(&id)
                .map(|w| w.name.clone())
                .or_else(|| Some("\u{2014}".to_string()))
        });
        let actor_name = actor_map
            .get(&tx.authorized_by)
            .cloned()
            .unwrap_or_else(|| t(locale, "report.unassigned"));

        match tx.tx_type {
            TransactionType::Income => {
                period_income += tx.amount;
                income_tx_count += 1;
                *wallet_in
                    .entry(tx.source_wallet_id)
                    .or_insert(Decimal::ZERO) += tx.amount;
                wallet_touched.insert(tx.source_wallet_id);
            }
            TransactionType::Expense => {
                period_expense += tx.amount;
                expense_tx_count += 1;
                *wallet_out
                    .entry(tx.source_wallet_id)
                    .or_insert(Decimal::ZERO) += tx.amount;
                wallet_touched.insert(tx.source_wallet_id);
            }
            TransactionType::Handover => {
                period_handover += tx.amount;
                handover_count += 1;
                *wallet_handover
                    .entry(tx.source_wallet_id)
                    .or_insert(Decimal::ZERO) += tx.amount;
                wallet_touched.insert(tx.source_wallet_id);
                if let Some(dest_id) = tx.destination_wallet_id {
                    *wallet_handover.entry(dest_id).or_insert(Decimal::ZERO) += tx.amount;
                    wallet_touched.insert(dest_id);
                }
                period_handover_rows.push(HandoverAuditRow {
                    id: tx.id,
                    tx_date: tx.tx_date,
                    date_label: format_short_month_day(locale, d),
                    from_wallet: src_name.clone(),
                    to_wallet: dst_name.clone().unwrap_or_else(|| "\u{2014}".to_string()),
                    actor_name: actor_name.clone(),
                    amount: tx.amount,
                    description: tx
                        .description
                        .clone()
                        .unwrap_or_else(|| t(locale, "transactions.handover")),
                });
            }
        }

        period_tx_rows.push(build_tx_ledger_row(
            tx,
            &src_name,
            dst_name,
            &actor_name,
            locale,
        ));
    }

    let closing_balance = current_liquid - post_window_net;
    let net_cash_flow = period_income - period_expense;
    let opening_balance = closing_balance - net_cash_flow;
    let savings_rate_pct = if period_income > Decimal::ZERO {
        ((net_cash_flow * Decimal::from(1000)) / period_income)
            .round()
            .to_f64()
            .unwrap_or(0.0)
            / 10.0
    } else {
        0.0
    };

    let metrics = CoreMoneyMetrics {
        opening_balance,
        external_income: period_income,
        expenses: period_expense,
        closing_balance,
        net_cash_flow,
        savings_rate_pct,
        income_velocity: compute_velocity(period_income, window.active_days),
        expense_velocity: compute_velocity(period_expense, window.active_days),
        income_tx_count,
        expense_tx_count,
        handover_audit_total: period_handover,
        handover_count,
    };

    let wallet_rows: Vec<WalletSummaryRow> = wallets
        .iter()
        .map(|w| WalletSummaryRow {
            id: w.id,
            name: w.name.clone(),
            channel: w.channel,
            channel_label: channel_label(w.channel, locale),
            custodian_name: resolve_custodian(w),
            balance: w.balance,
            is_active: w.is_active,
            period_in: wallet_in.get(&w.id).copied().unwrap_or(Decimal::ZERO),
            period_out: wallet_out.get(&w.id).copied().unwrap_or(Decimal::ZERO),
            period_handovers: wallet_handover.get(&w.id).copied().unwrap_or(Decimal::ZERO),
            touched_in_period: wallet_touched.contains(&w.id),
        })
        .collect();

    let custody_groups = build_custody_groups(&wallet_rows, current_liquid);

    let day_data = build_day_data(
        anchor,
        locale,
        &txs,
        &wallet_map,
        &actor_map,
        &wallet_rows,
        &projects,
        &future_plans,
        &members,
        is_family,
        inputs.user_id,
        inputs.user_name,
        inputs.user_birth_date,
    );

    let week_data = build_week_data(
        anchor,
        today,
        locale,
        inputs.theme,
        &txs,
        &wallet_map,
        &actor_map,
        &recurring_rules,
        &projects,
        &future_plans,
        &members,
        is_family,
        inputs.user_id,
        inputs.user_name,
        inputs.user_birth_date,
    );

    let month_data = build_month_data(
        anchor,
        today,
        locale,
        inputs.theme,
        &txs,
        &wallet_map,
        &actor_map,
        &recurring_rules,
        &loans,
        &projects,
        &future_plans,
        &members,
        is_family,
        inputs.user_id,
        inputs.user_name,
        inputs.user_birth_date,
    );

    let year_data = build_year_data(
        anchor,
        locale,
        inputs.theme,
        current_liquid,
        &txs,
        &loans,
        &projects,
        &members,
        &wallet_rows,
        is_family,
        &actor_map,
    );

    let _ = inputs.user_phone;
    let all_data = build_all_time_data(
        AllTimeScopeMeta {
            scope,
            is_family,
            user_id: inputs.user_id,
            user_name: inputs.user_name,
            user_birth_date: inputs.user_birth_date,
            family_name: inputs.family_name,
            invite_code: inputs.invite_code,
        },
        locale,
        today,
        current_liquid,
        &wallet_rows,
        &txs,
        &wallet_map,
        &actor_map,
        &loans,
        &recurring_rules,
        &projects,
        &future_plans,
        &members,
    );

    ReportSnapshot {
        scope,
        is_family,
        scope_title,
        locale,
        generated_at: now,
        window,
        metrics,
        wallets: wallet_rows,
        custody_groups,
        period_transactions: period_tx_rows,
        period_handovers: period_handover_rows,
        day: day_data,
        week: week_data,
        month: month_data,
        year: year_data,
        all: all_data,
    }
}

fn build_period_window(
    period: ReportPeriod,
    anchor: NaiveDate,
    today: NaiveDate,
    locale: Locale,
    txs: &[Transaction],
) -> PeriodWindow {
    match period {
        ReportPeriod::Day => {
            let label = format!(
                "{} {:02}, {}",
                month_full_name(locale, anchor.month()),
                anchor.day(),
                anchor.year()
            );
            PeriodWindow {
                period,
                anchor_date: anchor,
                start_date: anchor,
                end_date: anchor,
                active_days: 1,
                title: label.clone(),
                range_label: label,
            }
        }
        ReportPeriod::Week => {
            let offset = i64::from(anchor.weekday().num_days_from_monday());
            let start = anchor - Duration::days(offset);
            let end = start + Duration::days(6);
            let elapsed_end = if start <= today && today <= end {
                today
            } else {
                end
            };
            let active_days = (elapsed_end - start).num_days().max(0) + 1;
            let range = t_args(
                locale,
                "report.period_range",
                &[
                    ("start", &format_short_month_day(locale, start)),
                    (
                        "end",
                        &format!("{} {}", format_short_month_day(locale, end), end.year()),
                    ),
                ],
            );
            PeriodWindow {
                period,
                anchor_date: anchor,
                start_date: start,
                end_date: end,
                active_days,
                title: range.clone(),
                range_label: range,
            }
        }
        ReportPeriod::Month => {
            let start = NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap_or(anchor);
            let next_month = start.checked_add_months(Months::new(1)).unwrap_or(start);
            let end = next_month.pred_opt().unwrap_or(start);
            let elapsed_end = if start <= today && today <= end {
                today
            } else {
                end
            };
            let active_days = (elapsed_end - start).num_days().max(0) + 1;
            let title = format!(
                "{} {}",
                month_full_name(locale, anchor.month()),
                anchor.year()
            );
            let range = t_args(
                locale,
                "report.period_range",
                &[
                    ("start", &start.format("%Y-%m-%d").to_string()),
                    ("end", &end.format("%Y-%m-%d").to_string()),
                ],
            );
            PeriodWindow {
                period,
                anchor_date: anchor,
                start_date: start,
                end_date: end,
                active_days,
                title,
                range_label: range,
            }
        }
        ReportPeriod::Year => {
            let start = NaiveDate::from_ymd_opt(anchor.year(), 1, 1).unwrap_or(anchor);
            let end = NaiveDate::from_ymd_opt(anchor.year(), 12, 31).unwrap_or(anchor);
            let elapsed_end = if start <= today && today <= end {
                today
            } else {
                end
            };
            let active_days = (elapsed_end - start).num_days().max(0) + 1;
            let title = anchor.year().to_string();
            let range = t_args(
                locale,
                "report.period_range",
                &[
                    ("start", &start.format("%Y-%m-%d").to_string()),
                    ("end", &end.format("%Y-%m-%d").to_string()),
                ],
            );
            PeriodWindow {
                period,
                anchor_date: anchor,
                start_date: start,
                end_date: end,
                active_days,
                title,
                range_label: range,
            }
        }
        ReportPeriod::All => {
            let min_tx = txs.iter().map(|t| t.tx_date.date_naive()).min();
            let max_tx = txs.iter().map(|t| t.tx_date.date_naive()).max();
            let start = min_tx.unwrap_or(today).min(today);
            let end = max_tx.unwrap_or(today).max(today);
            let active_days = (end - start).num_days().max(0) + 1;
            let range = t_args(
                locale,
                "report.period_range",
                &[
                    ("start", &start.format("%Y-%m-%d").to_string()),
                    ("end", &end.format("%Y-%m-%d").to_string()),
                ],
            );
            PeriodWindow {
                period,
                anchor_date: anchor,
                start_date: start,
                end_date: end,
                active_days,
                title: t(locale, "report.lifetime_statement_title"),
                range_label: range,
            }
        }
    }
}

fn compute_velocity(total: Decimal, active_days: i64) -> MoneyVelocity {
    let days = Decimal::from(active_days.max(1));
    let per_day = total / days;
    MoneyVelocity {
        per_day,
        per_week: per_day * Decimal::from(7),
        per_month: per_day * Decimal::from(30),
        per_year: per_day * Decimal::from(365),
    }
}

#[cfg(test)]
#[path = "aggregator_tests.rs"]
mod tests;
