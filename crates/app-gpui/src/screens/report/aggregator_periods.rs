//! Period-specific aggregation builders (`Day`, `Week`, `Month`, `Year`, `All`) for the Financial Report engine.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Duration, Months, NaiveDate};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{
    CategoryKind, FamilyMemberView, FuturePlan, Loan, LoanDirection, LoanStatus, Project,
    RecurringRule, Transaction, TransactionType, Wallet, WalletChannel,
};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

use crate::screens::dashboard::formatters::{
    format_compact_rwf_precise, format_short_month_day, month_full_name, month_short_name,
    previous_year_month,
};
use crate::theme::SemanticTheme;

use super::aggregator_entities::{
    build_recurring_rows, collect_events, collect_loans, collect_projects, collect_tasks,
};
use super::types::*;

pub(super) struct AllTimeScopeMeta<'a> {
    pub scope: LedgerScope,
    pub is_family: bool,
    pub user_id: Uuid,
    pub user_name: &'a str,
    pub user_birth_date: Option<NaiveDate>,
    pub family_name: Option<&'a str>,
    pub invite_code: Option<&'a str>,
}

pub(super) fn liquid_wallet_total(wallets: &[Wallet]) -> Decimal {
    let active_sum: Decimal = wallets
        .iter()
        .filter(|w| w.is_active)
        .map(|w| w.balance)
        .sum();
    if wallets.iter().any(|w| w.is_active) {
        active_sum
    } else {
        wallets.iter().map(|w| w.balance).sum()
    }
}

pub(super) fn channel_label(channel: WalletChannel, locale: Locale) -> String {
    match channel {
        WalletChannel::Bank => t(locale, "wallets.channel_bank"),
        WalletChannel::MobileMoney => t(locale, "wallets.channel_momo"),
        WalletChannel::CashInHand => t(locale, "wallets.channel_cash"),
    }
}

pub(super) fn build_tx_ledger_row(
    tx: &Transaction,
    src_name: &str,
    dst_name: Option<String>,
    actor_name: &str,
    locale: Locale,
) -> TxLedgerRow {
    let desc = tx
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            tx.paid_to
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| tx.category.clone());

    TxLedgerRow {
        id: tx.id,
        tx_date: tx.tx_date,
        date_label: format_short_month_day(locale, tx.tx_date.date_naive()),
        time_label: tx.tx_date.format("%H:%M").to_string(),
        tx_type: tx.tx_type,
        category: tx.category.clone(),
        description: desc,
        wallet_name: src_name.to_string(),
        destination_wallet_name: dst_name,
        actor_name: actor_name.to_string(),
        paid_to: tx.paid_to.clone(),
        amount: tx.amount,
    }
}

pub(super) fn build_custody_groups(
    wallets: &[WalletSummaryRow],
    total_balance: Decimal,
) -> Vec<CustodyGroup> {
    let mut map: BTreeMap<String, Vec<WalletSummaryRow>> = BTreeMap::new();
    for w in wallets {
        map.entry(w.custodian_name.clone())
            .or_default()
            .push(w.clone());
    }
    let denom = if total_balance > Decimal::ZERO {
        total_balance
    } else {
        wallets.iter().map(|w| w.balance.max(Decimal::ZERO)).sum()
    };

    let mut groups: Vec<CustodyGroup> = map
        .into_iter()
        .map(|(custodian_name, group_wallets)| {
            let total: Decimal = group_wallets.iter().map(|w| w.balance).sum();
            let share_pct = if denom > Decimal::ZERO {
                ((total.max(Decimal::ZERO) * Decimal::from(100)) / denom)
                    .round()
                    .to_i32()
                    .unwrap_or(0)
                    .clamp(0, 100)
            } else {
                0
            };
            CustodyGroup {
                custodian_name,
                total_balance: total,
                share_pct,
                wallets: group_wallets,
            }
        })
        .collect();
    groups.sort_by_key(|a| std::cmp::Reverse(a.total_balance));
    groups
}

pub(super) fn build_cashflow_buckets(
    raw: Vec<(String, Decimal, Decimal)>,
) -> ([String; 4], Vec<CashflowBucket>) {
    let max_val = raw
        .iter()
        .flat_map(|(_, inc, exp)| [*inc, *exp])
        .fold(Decimal::ZERO, Decimal::max);
    let y_max = if max_val > Decimal::ZERO {
        max_val
    } else {
        Decimal::from(100_000)
    };
    let y_max_f32 = y_max.to_f32().unwrap_or(100_000.0).max(1.0);
    let y_ticks = [
        format_compact_rwf_precise(y_max),
        format_compact_rwf_precise((y_max * Decimal::from(2)) / Decimal::from(3)),
        format_compact_rwf_precise(y_max / Decimal::from(3)),
        "0".to_string(),
    ];
    let bars = raw
        .into_iter()
        .map(|(label, income, expense)| CashflowBucket {
            label,
            income,
            expense,
            inflow_ratio: (income.to_f32().unwrap_or(0.0) / y_max_f32).clamp(0.0, 1.0),
            outflow_ratio: (expense.to_f32().unwrap_or(0.0) / y_max_f32).clamp(0.0, 1.0),
            has_inflow: income > Decimal::ZERO,
            has_outflow: expense > Decimal::ZERO,
        })
        .collect();
    (y_ticks, bars)
}

pub(super) fn build_category_slices(
    current: &[&Transaction],
    previous: Option<&[&Transaction]>,
    kind: CategoryKind,
    theme: &SemanticTheme,
    limit: usize,
) -> Vec<CategorySlice> {
    let target_type = match kind {
        CategoryKind::Income => TransactionType::Income,
        CategoryKind::Expense => TransactionType::Expense,
    };
    let mut totals: HashMap<String, Decimal> = HashMap::new();
    let mut grand = Decimal::ZERO;
    for tx in current {
        if tx.tx_type == target_type && tx.amount > Decimal::ZERO {
            *totals.entry(tx.category.clone()).or_insert(Decimal::ZERO) += tx.amount;
            grand += tx.amount;
        }
    }
    if grand <= Decimal::ZERO {
        return Vec::new();
    }

    let mut prev_totals: HashMap<String, Decimal> = HashMap::new();
    if let Some(prev_txs) = previous {
        for tx in prev_txs {
            if tx.tx_type == target_type && tx.amount > Decimal::ZERO {
                *prev_totals
                    .entry(tx.category.clone())
                    .or_insert(Decimal::ZERO) += tx.amount;
            }
        }
    }

    let palette = [
        theme.primary,
        theme.income_color,
        theme.accent_secondary,
        theme.warning_color,
        theme.primary_hover,
        theme.text_muted,
    ];

    let mut items: Vec<(String, Decimal)> = totals.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    if items.len() > limit {
        let mut head = items.drain(..(limit - 1)).collect::<Vec<_>>();
        let rest: Decimal = items.into_iter().map(|(_, amt)| amt).sum();
        if rest > Decimal::ZERO {
            head.push(("Other".to_string(), rest));
        }
        items = head;
    }

    items
        .into_iter()
        .enumerate()
        .map(|(idx, (name, amount))| {
            let share_pct = ((amount * Decimal::from(100)) / grand)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100);
            let prev_amt = prev_totals.get(&name).copied();
            let delta_pct = prev_amt.and_then(|p| {
                if p > Decimal::ZERO {
                    let pct = (((amount - p) * Decimal::from(1000)) / p)
                        .round()
                        .to_f64()?
                        / 10.0;
                    Some(pct)
                } else {
                    None
                }
            });
            CategorySlice {
                name,
                amount,
                compact_amount: format_compact_rwf_precise(amount),
                share_pct,
                value_f32: amount.to_f32().unwrap_or(0.0).max(0.0),
                prev_amount: prev_amt,
                delta_pct,
                color: palette[idx % palette.len()],
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_day_data(
    anchor: NaiveDate,
    locale: Locale,
    txs: &[Transaction],
    wallet_map: &HashMap<Uuid, &Wallet>,
    actor_map: &HashMap<Uuid, String>,
    wallet_rows: &[WalletSummaryRow],
    projects: &[Project],
    future_plans: &[FuturePlan],
    members: &[FamilyMemberView],
    is_family: bool,
    user_id: Uuid,
    user_name: &str,
    user_birth_date: Option<NaiveDate>,
) -> DayReportData {
    let mut spending_today = Decimal::ZERO;
    let mut day_txs = Vec::new();
    let mut day_handovers = Vec::new();
    let mut touched_ids = HashSet::new();

    let baseline_start = anchor - Duration::days(30);
    let mut prior_expense = Decimal::ZERO;
    let mut earliest_prior: Option<NaiveDate> = None;

    for tx in txs {
        let d = tx.tx_date.date_naive();
        if d < anchor && d >= baseline_start && tx.tx_type == TransactionType::Expense {
            prior_expense += tx.amount;
            earliest_prior = Some(earliest_prior.map_or(d, |e| e.min(d)));
        }
        if d != anchor {
            continue;
        }
        let src_name = wallet_map
            .get(&tx.source_wallet_id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| "\u{2014}".to_string());
        let dst_name = tx
            .destination_wallet_id
            .and_then(|id| wallet_map.get(&id).map(|w| w.name.clone()));
        let actor_name = actor_map
            .get(&tx.authorized_by)
            .cloned()
            .unwrap_or_else(|| t(locale, "report.unassigned"));

        touched_ids.insert(tx.source_wallet_id);
        if let Some(dst) = tx.destination_wallet_id {
            touched_ids.insert(dst);
        }

        if tx.tx_type == TransactionType::Handover {
            day_handovers.push(HandoverAuditRow {
                id: tx.id,
                tx_date: tx.tx_date,
                date_label: format_short_month_day(locale, d),
                from_wallet: src_name,
                to_wallet: dst_name.unwrap_or_else(|| "\u{2014}".to_string()),
                actor_name,
                amount: tx.amount,
                description: tx
                    .description
                    .clone()
                    .unwrap_or_else(|| t(locale, "transactions.handover")),
            });
        } else {
            if tx.tx_type == TransactionType::Expense {
                spending_today += tx.amount;
            }
            day_txs.push(build_tx_ledger_row(
                tx,
                &src_name,
                dst_name,
                &actor_name,
                locale,
            ));
        }
    }

    day_txs.sort_by_key(|a| a.tx_date);

    let span_days = earliest_prior
        .map(|e| (anchor - e).num_days().clamp(1, 30))
        .unwrap_or(1);
    let baseline_daily_avg = if prior_expense > Decimal::ZERO {
        prior_expense / Decimal::from(span_days)
    } else {
        Decimal::ZERO
    };
    let pace_delta_pct = if baseline_daily_avg > Decimal::ZERO {
        let pct = (((spending_today - baseline_daily_avg) * Decimal::from(1000))
            / baseline_daily_avg)
            .round()
            .to_f64()
            .unwrap_or(0.0)
            / 10.0;
        Some(pct)
    } else {
        None
    };

    let wallets_touched = wallet_rows
        .iter()
        .filter(|w| touched_ids.contains(&w.id))
        .cloned()
        .collect();

    let events = collect_events(
        projects,
        future_plans,
        members,
        is_family,
        user_id,
        user_name,
        user_birth_date,
        Some((anchor, anchor)),
        locale,
        actor_map,
    );
    let tasks = collect_tasks(projects, Some((anchor, anchor)), locale, actor_map);

    DayReportData {
        spending_today,
        baseline_daily_avg,
        pace_delta_pct,
        wallets_touched,
        transactions: day_txs,
        handovers: day_handovers,
        events,
        tasks,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_week_data(
    anchor: NaiveDate,
    today: NaiveDate,
    locale: Locale,
    theme: &SemanticTheme,
    txs: &[Transaction],
    wallet_map: &HashMap<Uuid, &Wallet>,
    actor_map: &HashMap<Uuid, String>,
    recurring_rules: &[RecurringRule],
    projects: &[Project],
    future_plans: &[FuturePlan],
    members: &[FamilyMemberView],
    is_family: bool,
    user_id: Uuid,
    user_name: &str,
    user_birth_date: Option<NaiveDate>,
) -> WeekReportData {
    let offset = i64::from(anchor.weekday().num_days_from_monday());
    let start = anchor - Duration::days(offset);
    let end = start + Duration::days(6);

    let mut day_in = [Decimal::ZERO; 7];
    let mut day_out = [Decimal::ZERO; 7];
    let mut week_txs = Vec::new();

    for tx in txs {
        let d = tx.tx_date.date_naive();
        if d >= start && d <= end {
            week_txs.push(tx);
            let idx = d.weekday().num_days_from_monday() as usize;
            match tx.tx_type {
                TransactionType::Income => day_in[idx] += tx.amount,
                TransactionType::Expense => day_out[idx] += tx.amount,
                TransactionType::Handover => {}
            }
        }
    }

    let elapsed_days = if start <= today && today <= end {
        (today - start).num_days().max(0) + 1
    } else {
        7
    };
    let week_expense: Decimal = day_out.iter().copied().sum();
    let avg_spend_per_day = week_expense / Decimal::from(elapsed_days.max(1));

    let raw_bars: Vec<(String, Decimal, Decimal)> = (0..7)
        .map(|i| {
            let lbl = t(locale, &format!("report.wk_{}", i + 1));
            (lbl, day_in[i], day_out[i])
        })
        .collect();
    let (y_ticks, mon_sun_bars) = build_cashflow_buckets(raw_bars);
    let top_categories = build_category_slices(&week_txs, None, CategoryKind::Expense, theme, 5);
    let recurring_bills = build_recurring_rows(recurring_rules, wallet_map, &week_txs, today);
    let project_allocs = collect_projects(projects, wallet_map);
    let tasks = collect_tasks(projects, Some((start, end)), locale, actor_map);
    let tasks_done = tasks.iter().filter(|t| t.is_completed).count();
    let tasks_total = tasks.len();
    let events = collect_events(
        projects,
        future_plans,
        members,
        is_family,
        user_id,
        user_name,
        user_birth_date,
        Some((start, end)),
        locale,
        actor_map,
    );

    WeekReportData {
        avg_spend_per_day,
        mon_sun_bars,
        y_ticks,
        top_categories,
        recurring_bills,
        project_allocs,
        tasks_done,
        tasks_total,
        tasks,
        events,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_month_data(
    anchor: NaiveDate,
    today: NaiveDate,
    locale: Locale,
    theme: &SemanticTheme,
    txs: &[Transaction],
    wallet_map: &HashMap<Uuid, &Wallet>,
    actor_map: &HashMap<Uuid, String>,
    recurring_rules: &[RecurringRule],
    loans: &[Loan],
    projects: &[Project],
    future_plans: &[FuturePlan],
    members: &[FamilyMemberView],
    is_family: bool,
    user_id: Uuid,
    user_name: &str,
    user_birth_date: Option<NaiveDate>,
) -> MonthReportData {
    let start = NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap_or(anchor);
    let end = start
        .checked_add_months(Months::new(1))
        .unwrap_or(start)
        .pred_opt()
        .unwrap_or(start);
    let (prev_y, prev_m) = previous_year_month(anchor.year(), anchor.month());

    let mut wk_in = [Decimal::ZERO; 4];
    let mut wk_out = [Decimal::ZERO; 4];
    let mut month_txs = Vec::new();
    let mut prev_txs = Vec::new();
    let mut handovers = Vec::new();

    for tx in txs {
        let d = tx.tx_date.date_naive();
        if d.year() == prev_y && d.month() == prev_m {
            prev_txs.push(tx);
        }
        if d.year() == anchor.year() && d.month() == anchor.month() {
            month_txs.push(tx);
            let idx = ((d.day().saturating_sub(1)) / 7).min(3) as usize;
            match tx.tx_type {
                TransactionType::Income => wk_in[idx] += tx.amount,
                TransactionType::Expense => wk_out[idx] += tx.amount,
                TransactionType::Handover => {
                    let from_wallet = wallet_map
                        .get(&tx.source_wallet_id)
                        .map(|w| w.name.clone())
                        .unwrap_or_else(|| "\u{2014}".to_string());
                    let to_wallet = tx
                        .destination_wallet_id
                        .and_then(|id| wallet_map.get(&id).map(|w| w.name.clone()))
                        .unwrap_or_else(|| "\u{2014}".to_string());
                    let actor_name = actor_map
                        .get(&tx.authorized_by)
                        .cloned()
                        .unwrap_or_else(|| t(locale, "report.unassigned"));
                    handovers.push(HandoverAuditRow {
                        id: tx.id,
                        tx_date: tx.tx_date,
                        date_label: format_short_month_day(locale, d),
                        from_wallet,
                        to_wallet,
                        actor_name,
                        amount: tx.amount,
                        description: tx
                            .description
                            .clone()
                            .unwrap_or_else(|| t(locale, "transactions.handover")),
                    });
                }
            }
        }
    }

    let raw_bars: Vec<(String, Decimal, Decimal)> = (0..4)
        .map(|i| {
            let lbl = t_args(
                locale,
                "report.week_n_short",
                &[("n", &(i + 1).to_string())],
            );
            (lbl, wk_in[i], wk_out[i])
        })
        .collect();
    let (y_ticks, week_bars) = build_cashflow_buckets(raw_bars);
    let expense_categories =
        build_category_slices(&month_txs, Some(&prev_txs), CategoryKind::Expense, theme, 6);
    let income_categories =
        build_category_slices(&month_txs, Some(&prev_txs), CategoryKind::Income, theme, 6);

    MonthReportData {
        week_bars,
        y_ticks,
        expense_categories,
        income_categories,
        recurring_bills: build_recurring_rows(recurring_rules, wallet_map, &month_txs, today),
        loans: collect_loans(loans),
        handovers,
        projects: collect_projects(projects, wallet_map),
        events: collect_events(
            projects,
            future_plans,
            members,
            is_family,
            user_id,
            user_name,
            user_birth_date,
            Some((start, end)),
            locale,
            actor_map,
        ),
        tasks: collect_tasks(projects, Some((start, end)), locale, actor_map),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_year_data(
    anchor: NaiveDate,
    locale: Locale,
    theme: &SemanticTheme,
    current_liquid: Decimal,
    txs: &[Transaction],
    loans: &[Loan],
    projects: &[Project],
    members: &[FamilyMemberView],
    wallet_rows: &[WalletSummaryRow],
    is_family: bool,
    actor_map: &HashMap<Uuid, String>,
) -> YearReportData {
    let year = anchor.year();
    let mut m_in = [Decimal::ZERO; 12];
    let mut m_out = [Decimal::ZERO; 12];
    let mut year_txs = Vec::new();
    let mut prev_year_txs = Vec::new();
    let mut post_year_net = Decimal::ZERO;

    let mut member_contrib: HashMap<Uuid, Decimal> = HashMap::new();
    let mut member_spent: HashMap<Uuid, Decimal> = HashMap::new();

    for tx in txs {
        let d = tx.tx_date.date_naive();
        if d.year() > year {
            match tx.tx_type {
                TransactionType::Income => post_year_net += tx.amount,
                TransactionType::Expense => post_year_net -= tx.amount,
                TransactionType::Handover => {}
            }
        } else if d.year() == year {
            year_txs.push(tx);
            let idx = d.month0() as usize;
            match tx.tx_type {
                TransactionType::Income => {
                    m_in[idx] += tx.amount;
                    *member_contrib
                        .entry(tx.authorized_by)
                        .or_insert(Decimal::ZERO) += tx.amount;
                }
                TransactionType::Expense => {
                    m_out[idx] += tx.amount;
                    *member_spent
                        .entry(tx.authorized_by)
                        .or_insert(Decimal::ZERO) += tx.amount;
                }
                TransactionType::Handover => {}
            }
        } else if d.year() == year - 1 {
            prev_year_txs.push(tx);
        }
    }

    let yearly_inc: Decimal = m_in.iter().copied().sum();
    let yearly_exp: Decimal = m_out.iter().copied().sum();
    let year_end_balance = current_liquid - post_year_net;
    let year_growth = yearly_inc - yearly_exp;
    let year_start_balance = year_end_balance - year_growth;

    let raw_bars: Vec<(String, Decimal, Decimal)> = (1..=12u32)
        .map(|m| {
            let idx = (m - 1) as usize;
            (month_short_name(locale, m), m_in[idx], m_out[idx])
        })
        .collect();
    let (y_ticks, month_bars) = build_cashflow_buckets(raw_bars);

    let peak_income_month = (0..12)
        .filter(|&i| m_in[i] > Decimal::ZERO)
        .max_by(|&a, &b| m_in[a].cmp(&m_in[b]))
        .map(|i| (month_full_name(locale, (i + 1) as u32), m_in[i]));
    let peak_spend_month = (0..12)
        .filter(|&i| m_out[i] > Decimal::ZERO)
        .max_by(|&a, &b| m_out[a].cmp(&m_out[b]))
        .map(|i| (month_full_name(locale, (i + 1) as u32), m_out[i]));
    let low_spend_month = (0..12)
        .filter(|&i| m_out[i] > Decimal::ZERO)
        .min_by(|&a, &b| m_out[a].cmp(&m_out[b]))
        .map(|i| (month_full_name(locale, (i + 1) as u32), m_out[i]));

    let active_months = Decimal::from(12);
    let expense_categories = build_category_slices(
        &year_txs,
        Some(&prev_year_txs),
        CategoryKind::Expense,
        theme,
        6,
    );
    let income_categories = build_category_slices(
        &year_txs,
        Some(&prev_year_txs),
        CategoryKind::Income,
        theme,
        6,
    );

    let dummy_map = HashMap::new();
    let all_proj = collect_projects(projects, &dummy_map);
    let (completed_projects, active_projects): (Vec<_>, Vec<_>) =
        all_proj.into_iter().partition(|p| p.is_completed);

    let member_contributions = if is_family {
        let mut held_by_name: HashMap<String, Decimal> = HashMap::new();
        for w in wallet_rows {
            *held_by_name
                .entry(w.custodian_name.clone())
                .or_insert(Decimal::ZERO) += w.balance;
        }
        members
            .iter()
            .map(|m| {
                let name = actor_map
                    .get(&m.user_id)
                    .cloned()
                    .unwrap_or_else(|| m.full_name.clone());
                MemberContributionRow {
                    role_label: m.role.as_str().to_uppercase(),
                    contributed: member_contrib
                        .get(&m.user_id)
                        .copied()
                        .unwrap_or(Decimal::ZERO),
                    spent: member_spent
                        .get(&m.user_id)
                        .copied()
                        .unwrap_or(Decimal::ZERO),
                    currently_held: held_by_name.get(&name).copied().unwrap_or(Decimal::ZERO),
                    member_name: name,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    YearReportData {
        monthly_avg_income: yearly_inc / active_months,
        monthly_avg_expense: yearly_exp / active_months,
        year_start_balance,
        year_end_balance,
        year_growth,
        month_bars,
        y_ticks,
        peak_income_month,
        peak_spend_month,
        low_spend_month,
        expense_categories,
        income_categories,
        completed_projects,
        active_projects,
        loans: collect_loans(loans),
        member_contributions,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_all_time_data(
    meta: AllTimeScopeMeta<'_>,
    locale: Locale,
    today: NaiveDate,
    current_liquid: Decimal,
    wallet_rows: &[WalletSummaryRow],
    txs: &[Transaction],
    wallet_map: &HashMap<Uuid, &Wallet>,
    actor_map: &HashMap<Uuid, String>,
    loans: &[Loan],
    recurring_rules: &[RecurringRule],
    projects: &[Project],
    future_plans: &[FuturePlan],
    members: &[FamilyMemberView],
) -> AllTimeReportData {
    let _ = meta.scope;
    let is_family = meta.is_family;
    let allocated_projects: Decimal = projects
        .iter()
        .filter(|p| p.is_linked_to_savings())
        .map(|p| p.allocated_amount)
        .sum();
    let owed_to_us: Decimal = loans
        .iter()
        .filter(|l| l.direction == LoanDirection::Lent && l.status != LoanStatus::Repaid)
        .map(|l| l.balance_remaining)
        .sum();
    let we_owe: Decimal = loans
        .iter()
        .filter(|l| l.direction == LoanDirection::Borrowed && l.status != LoanStatus::Repaid)
        .map(|l| l.balance_remaining)
        .sum();
    let true_net_worth = current_liquid + allocated_projects + owed_to_us - we_owe;

    let member_dir = if is_family {
        let mut held_by_name: HashMap<String, Decimal> = HashMap::new();
        for w in wallet_rows {
            *held_by_name
                .entry(w.custodian_name.clone())
                .or_insert(Decimal::ZERO) += w.balance;
        }
        members
            .iter()
            .map(|m| {
                let name = actor_map
                    .get(&m.user_id)
                    .cloned()
                    .unwrap_or_else(|| m.full_name.clone());
                MemberDirectoryRow {
                    role_label: m.role.as_str().to_uppercase(),
                    relationship_label: m.relationship_role.clone(),
                    phone: m.phone.clone(),
                    held_balance: held_by_name.get(&name).copied().unwrap_or(Decimal::ZERO),
                    name,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let mut by_year: BTreeMap<i32, (Decimal, Decimal, Decimal, usize)> = BTreeMap::new();
    let mut all_tx_refs = Vec::with_capacity(txs.len());
    let mut handovers = Vec::new();
    let mut full_ledger = Vec::with_capacity(txs.len());

    for tx in txs {
        all_tx_refs.push(tx);
        let entry = by_year.entry(tx.tx_date.year()).or_insert((
            Decimal::ZERO,
            Decimal::ZERO,
            Decimal::ZERO,
            0,
        ));
        entry.3 += 1;
        match tx.tx_type {
            TransactionType::Income => entry.0 += tx.amount,
            TransactionType::Expense => entry.1 += tx.amount,
            TransactionType::Handover => entry.2 += tx.amount,
        }

        let src_name = wallet_map
            .get(&tx.source_wallet_id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| "\u{2014}".to_string());
        let dst_name = tx
            .destination_wallet_id
            .and_then(|id| wallet_map.get(&id).map(|w| w.name.clone()));
        let actor_name = actor_map
            .get(&tx.authorized_by)
            .cloned()
            .unwrap_or_else(|| t(locale, "report.unassigned"));

        if tx.tx_type == TransactionType::Handover {
            handovers.push(HandoverAuditRow {
                id: tx.id,
                tx_date: tx.tx_date,
                date_label: format_short_month_day(locale, tx.tx_date.date_naive()),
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
        full_ledger.push(build_tx_ledger_row(
            tx,
            &src_name,
            dst_name,
            &actor_name,
            locale,
        ));
    }

    let mut yearly_history = Vec::with_capacity(by_year.len());
    let mut running_post_net = Decimal::ZERO;
    for (year, (income, expense, handover_volume, tx_count)) in by_year.into_iter().rev() {
        let closing_balance = current_liquid - running_post_net;
        let net_flow = income - expense;
        running_post_net += net_flow;
        yearly_history.push(YearHistoryRow {
            year,
            income,
            expense,
            net_flow,
            closing_balance,
            handover_volume,
            tx_count,
        });
    }

    AllTimeReportData {
        family_name: if is_family {
            meta.family_name.map(ToOwned::to_owned)
        } else {
            None
        },
        invite_code: if is_family {
            meta.invite_code.map(ToOwned::to_owned)
        } else {
            None
        },
        members: member_dir,
        liquid_wallets: current_liquid,
        allocated_projects,
        owed_to_us,
        we_owe,
        true_net_worth,
        yearly_history,
        loans: collect_loans(loans),
        recurring: build_recurring_rows(recurring_rules, wallet_map, &all_tx_refs, today),
        handovers,
        projects: collect_projects(projects, wallet_map),
        events: collect_events(
            projects,
            future_plans,
            members,
            is_family,
            meta.user_id,
            meta.user_name,
            meta.user_birth_date,
            None,
            locale,
            actor_map,
        ),
        tasks: collect_tasks(projects, None, locale, actor_map),
        full_ledger,
    }
}
