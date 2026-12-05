//! Pure financial aggregations and analytical snapshot builders for the Familion Dashboard.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{
    FamilyRelationship, FamilyRole, LoanDirection, LoanStatus, ProjectStatus, Transaction,
    TransactionType, WalletChannel,
};
use umuryango_i18n::{Locale, t};

use crate::components::dashboard::{
    BalanceHeroData, CategorySpendingItem, FamilyNetworkItem, GoalProgressItem, GoalTarget,
    JoinRequestNetworkItem, LoansOverviewBox, MemberNetworkItem, PendingInviteItem, RecentTxItem,
    ScopeNetworkData, WalletStripItem, WeeklyCashflowBar,
};
use crate::state::{AppState, DashboardTxFilter};

pub use super::formatters::{
    DESKTOP_SIDEBAR_WIDTH_PX, DashboardLayoutTier, DashboardPeriod, format_compact_axis,
    format_compact_rwf_precise, format_compact_short, format_grouped_i128, format_month_year_short,
    format_recency_label, format_rwf, format_short_month_day, format_signed_amount_only,
    format_signed_grouped, format_signed_rwf, format_wallet_card_rwf, month_full_name,
    month_short_name, previous_year_month,
};

/// Complete immutable analytical snapshot driving both Family and Personal dashboards.
#[derive(Debug, Clone)]
pub struct DashboardSnapshot {
    pub is_family: bool,
    pub active_period: DashboardPeriod,
    pub total_custody: Decimal,
    pub period_inflow: Decimal,
    pub period_expense: Decimal,
    pub net_savings: Decimal,

    pub balance_hero: BalanceHeroData,

    pub cashflow_month_name: String,
    pub cashflow_y_ticks: [String; 4],
    pub cashflow_bars: Vec<WeeklyCashflowBar>,

    pub recent_transactions: Vec<RecentTxItem>,
    pub wallets: Vec<WalletStripItem>,

    pub total_spent_compact: String,
    pub spending_categories: Vec<CategorySpendingItem>,

    pub loans_title: String,
    pub payments_box: LoansOverviewBox,
    pub loans_box: LoansOverviewBox,
    pub expense_ratio_pct: i32,
    pub income_ratio_pct: i32,

    pub goals: Vec<GoalProgressItem>,
    pub scope_network: ScopeNetworkData,
}

impl DashboardSnapshot {
    pub fn compute(state: &AppState, now: DateTime<Utc>) -> Self {
        let locale = state.locale;
        let theme = &state.theme;
        let is_family = state.active_scope.is_family();
        let active_period = DashboardPeriod::resolve(state, now);

        let total_custody = state.total_balance();

        let period_txs: Vec<&Transaction> = state
            .transactions
            .iter()
            .filter(|tx| active_period.matches(tx.tx_date, now))
            .collect();

        let mut period_inflow = Decimal::ZERO;
        let mut period_expense = Decimal::ZERO;
        let mut inflow_entries = 0usize;
        let mut expense_entries = 0usize;

        for tx in &period_txs {
            match tx.tx_type {
                TransactionType::Income => {
                    period_inflow += tx.amount;
                    inflow_entries += 1;
                }
                TransactionType::Expense => {
                    period_expense += tx.amount;
                    expense_entries += 1;
                }
                TransactionType::Handover => {}
            }
        }
        let net_savings = period_inflow - period_expense;

        let saved_rate_tenths = if period_inflow > Decimal::ZERO {
            ((net_savings * Decimal::from(1000)) / period_inflow)
                .round()
                .to_f64()
                .unwrap_or(0.0)
                .clamp(-9999.0, 9999.0)
                / 10.0
        } else {
            0.0
        };
        let saved_rate_str = format!("{saved_rate_tenths:.1}");

        // Previous-month MoM deltas when viewing current month and baseline exists
        let (prev_y, prev_m) = previous_year_month(now.year(), now.month());
        let mut prev_inflow = Decimal::ZERO;
        let mut prev_expense = Decimal::ZERO;
        if active_period == DashboardPeriod::CurrentMonth {
            for tx in &state.transactions {
                if tx.tx_date.year() == prev_y && tx.tx_date.month() == prev_m {
                    match tx.tx_type {
                        TransactionType::Income => prev_inflow += tx.amount,
                        TransactionType::Expense => prev_expense += tx.amount,
                        TransactionType::Handover => {}
                    }
                }
            }
        }

        let income_sub_text =
            format_delta_or_entries(locale, period_inflow, prev_inflow, inflow_entries);
        let expenses_sub_text =
            format_delta_or_entries(locale, period_expense, prev_expense, expense_entries);

        let balance_hero = BalanceHeroData {
            caption_caps: if is_family {
                t(locale, "dashboard.current_balance_caps")
            } else {
                t(locale, "dashboard.total_personal_balance_caps")
            },
            total_balance_text: format_rwf(total_custody),
            income_label: t(locale, "dashboard.income_label"),
            income_value_text: format_grouped_i128(period_inflow.round().to_i128().unwrap_or(0)),
            income_sub_text,
            expenses_label: t(locale, "dashboard.expenses_label"),
            expenses_value_text: format_grouped_i128(period_expense.round().to_i128().unwrap_or(0)),
            expenses_sub_text,
            savings_label: t(locale, "dashboard.savings_label"),
            savings_value_text: format_signed_grouped(net_savings),
            savings_sub_text: t(locale, "dashboard.rate_pct_label")
                .replace("{pct}", &saved_rate_str),
            savings_is_positive: net_savings >= Decimal::ZERO,
        };

        // 4 Weekly cashflow bars (`Wk 1..Wk 4`)
        let (target_y, target_m) = resolve_cashflow_year_month(state, active_period, now);
        let cashflow_month_name = month_full_name(locale, target_m);
        let mut wk_in = [Decimal::ZERO; 4];
        let mut wk_out = [Decimal::ZERO; 4];

        for tx in &state.transactions {
            if tx.tx_date.year() == target_y && tx.tx_date.month() == target_m {
                let idx = ((tx.tx_date.day().saturating_sub(1)) / 7).min(3) as usize;
                match tx.tx_type {
                    TransactionType::Income => wk_in[idx] += tx.amount,
                    TransactionType::Expense => wk_out[idx] += tx.amount,
                    TransactionType::Handover => {}
                }
            }
        }

        let max_weekly = wk_in
            .iter()
            .chain(wk_out.iter())
            .copied()
            .fold(Decimal::ZERO, Decimal::max);
        let y_max = if max_weekly > Decimal::ZERO {
            max_weekly
        } else {
            Decimal::from(100_000)
        };
        let y_max_f32 = y_max.to_f32().unwrap_or(100_000.0).max(1.0);

        let cashflow_y_ticks = [
            format_compact_rwf_precise(y_max),
            format_compact_rwf_precise((y_max * Decimal::from(2)) / Decimal::from(3)),
            format_compact_rwf_precise(y_max / Decimal::from(3)),
            "0".to_string(),
        ];

        let cashflow_bars = (0..4)
            .map(|idx| {
                let inc = wk_in[idx];
                let out = wk_out[idx];
                WeeklyCashflowBar {
                    label: t(locale, "dashboard.week_short").replace("{n}", &(idx + 1).to_string()),
                    inflow_ratio: (inc.to_f32().unwrap_or(0.0) / y_max_f32).clamp(0.0, 1.0),
                    outflow_ratio: (out.to_f32().unwrap_or(0.0) / y_max_f32).clamp(0.0, 1.0),
                    has_inflow: inc > Decimal::ZERO,
                    has_outflow: out > Decimal::ZERO,
                }
            })
            .collect();

        // Recent transactions (up to 4, sorted newest first, filtered for Personal scope)
        let mut sorted_txs: Vec<&Transaction> = period_txs.clone();
        sorted_txs.sort_by_key(|a| std::cmp::Reverse(a.tx_date));

        let recent_transactions = sorted_txs
            .into_iter()
            .filter(|tx| {
                if is_family {
                    true
                } else {
                    match state.dashboard_tx_filter {
                        DashboardTxFilter::All => true,
                        DashboardTxFilter::Income => tx.tx_type == TransactionType::Income,
                        DashboardTxFilter::Expense => tx.tx_type == TransactionType::Expense,
                    }
                }
            })
            .take(4)
            .map(|tx| build_recent_tx_item(state, tx))
            .collect();

        // Horizontal wallet strip (custody breakdown / personal wallets)
        let wallets = build_wallet_strip_items(state, now);

        // Spending by category (donut + top 4 expense categories)
        let (total_spent, spending_categories) = build_category_spending(&period_txs, state, theme);
        let total_spent_compact = format_compact_rwf_precise(total_spent);

        // Loans & monthly ratios
        let (payments_box, loans_box) = build_loans_boxes(state, locale);
        let expense_ratio_pct = if period_inflow > Decimal::ZERO {
            ((period_expense * Decimal::from(100)) / period_inflow)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100)
        } else if period_expense > Decimal::ZERO {
            100
        } else {
            0
        };
        let income_ratio_pct = if period_inflow > Decimal::ZERO {
            ((net_savings.max(Decimal::ZERO) * Decimal::from(100)) / period_inflow)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100)
        } else {
            0
        };

        let loans_title = if is_family {
            t(locale, "dashboard.family_loans_plans_title")
        } else {
            t(locale, "dashboard.personal_loans_plans_title")
        };

        // Active Projects & Future Plans
        let goals = if is_family {
            build_family_goals(state, total_custody, locale)
        } else {
            Vec::new()
        };

        // Bottom scope network card (Members for Family, Families + Invites for Personal)
        let scope_network = build_scope_network(state, is_family, locale);

        Self {
            is_family,
            active_period,
            total_custody,
            period_inflow,
            period_expense,
            net_savings,
            balance_hero,
            cashflow_month_name,
            cashflow_y_ticks,
            cashflow_bars,
            recent_transactions,
            wallets,
            total_spent_compact,
            spending_categories,
            loans_title,
            payments_box,
            loans_box,
            expense_ratio_pct,
            income_ratio_pct,
            goals,
            scope_network,
        }
    }
}

fn format_delta_or_entries(
    locale: Locale,
    current: Decimal,
    previous: Decimal,
    entries_count: usize,
) -> String {
    let currency = t(locale, "common.currency_rwf");
    if previous > Decimal::ZERO {
        let delta_tenths = (((current - previous) * Decimal::from(1000)) / previous)
            .round()
            .to_f64()
            .unwrap_or(0.0)
            .clamp(-9999.0, 9999.0)
            / 10.0;
        let sign = if delta_tenths >= 0.0 { "+" } else { "" };
        format!("{currency} · {sign}{delta_tenths:.1}%")
    } else {
        let count_str = t(locale, "dashboard.entries_count_label")
            .replace("{count}", &entries_count.to_string());
        format!("{currency} · {count_str}")
    }
}

fn resolve_cashflow_year_month(
    state: &AppState,
    active_period: DashboardPeriod,
    now: DateTime<Utc>,
) -> (i32, u32) {
    match active_period {
        DashboardPeriod::PreviousMonth => previous_year_month(now.year(), now.month()),
        DashboardPeriod::CurrentMonth => (now.year(), now.month()),
        DashboardPeriod::ThisYear | DashboardPeriod::AllTime => state
            .transactions
            .iter()
            .map(|tx| tx.tx_date)
            .max()
            .map(|d| (d.year(), d.month()))
            .unwrap_or_else(|| (now.year(), now.month())),
    }
}

fn build_recent_tx_item(state: &AppState, tx: &Transaction) -> RecentTxItem {
    let locale = state.locale;
    let member = state
        .family_members
        .iter()
        .find(|m| m.user_id == tx.authorized_by);

    let actor_name = member
        .map(|m| {
            m.display_name
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&m.full_name)
                .to_string()
        })
        .or_else(|| state.actor_name(tx.authorized_by))
        .unwrap_or_else(|| t(locale, "wallets.unassigned_custodian"));

    let actor_avatar_url = member.and_then(|m| m.avatar_url.clone()).or_else(|| {
        if tx.authorized_by == state.user_id {
            state.user_avatar_url.clone()
        } else {
            None
        }
    });

    let actor_role = member.map(|m| m.role).unwrap_or_else(|| {
        if tx.authorized_by == state.user_id {
            state.active_role
        } else {
            FamilyRole::Member
        }
    });
    let first_name = actor_name.split_whitespace().next().unwrap_or(&actor_name);
    let role_short = short_role_label(locale, actor_role);
    let actor_role_short = format!("{first_name} ({role_short})");

    let cat = if tx.category.trim().is_empty() {
        t(locale, "transactions.general")
    } else {
        tx.category.clone()
    };

    let title = tx
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| cat.clone());

    let subtitle = if tx.tx_type == TransactionType::Handover {
        handover_route_subtitle(state, tx).unwrap_or_else(|| {
            format!(
                "{} · {} · {}",
                cat,
                state.wallet_name(tx.source_wallet_id),
                format_short_month_day(locale, tx.tx_date.date_naive())
            )
        })
    } else {
        format!(
            "{} · {} · {}",
            cat,
            state.wallet_name(tx.source_wallet_id),
            format_short_month_day(locale, tx.tx_date.date_naive())
        )
    };

    RecentTxItem {
        title,
        subtitle,
        amount_text: format_signed_amount_only(tx.tx_type, tx.amount),
        tx_type: tx.tx_type,
        actor_name,
        actor_avatar_url,
        actor_role_short,
    }
}

fn handover_route_subtitle(state: &AppState, tx: &Transaction) -> Option<String> {
    let from = state
        .wallets
        .iter()
        .find(|w| w.id == tx.source_wallet_id)
        .map(|w| w.name.as_str())?;
    let to = tx
        .destination_wallet_id
        .and_then(|id| state.wallets.iter().find(|w| w.id == id))
        .map(|w| w.name.as_str())?;
    Some(format!("{from} → {to}"))
}

fn build_wallet_strip_items(state: &AppState, now: DateTime<Utc>) -> Vec<WalletStripItem> {
    let locale = state.locale;
    let mut wallets: Vec<_> = state.wallets.iter().filter(|w| w.is_active).collect();
    if wallets.is_empty() {
        wallets = state.wallets.iter().collect();
    }

    wallets
        .into_iter()
        .map(|w| {
            let channel_upper = match w.channel {
                WalletChannel::Bank => t(locale, "wallets.channel_bank_upper"),
                WalletChannel::MobileMoney => t(locale, "wallets.channel_momo_upper"),
                WalletChannel::CashInHand => t(locale, "wallets.channel_cash_upper"),
            };

            let last_activity = state
                .transactions
                .iter()
                .filter(|tx| tx.source_wallet_id == w.id || tx.destination_wallet_id == Some(w.id))
                .map(|tx| tx.tx_date)
                .max()
                .unwrap_or(w.updated_at);

            let custodian_name = state
                .custodian_name_for_wallet(w)
                .unwrap_or_else(|| t(locale, "wallets.unassigned_custodian"));
            let custodian_short_name = custodian_name
                .split_whitespace()
                .next()
                .unwrap_or(&custodian_name)
                .to_string();

            let custodian_avatar_url = w.custodian_id.and_then(|cid| {
                state
                    .family_members
                    .iter()
                    .find(|m| m.user_id == cid)
                    .and_then(|m| m.avatar_url.clone())
                    .or_else(|| {
                        if cid == state.user_id {
                            state.user_avatar_url.clone()
                        } else {
                            None
                        }
                    })
            });

            WalletStripItem {
                id: w.id,
                name: w.name.clone(),
                channel_upper,
                balance_text: format_wallet_card_rwf(w.balance),
                recency_label: format_recency_label(locale, last_activity, now),
                custodian_name,
                custodian_short_name,
                custodian_avatar_url,
            }
        })
        .collect()
}

fn build_category_spending(
    period_txs: &[&Transaction],
    state: &AppState,
    theme: &crate::theme::SemanticTheme,
) -> (Decimal, Vec<CategorySpendingItem>) {
    let mut totals: HashMap<String, Decimal> = HashMap::new();
    let mut grand_total = Decimal::ZERO;

    for tx in period_txs {
        if tx.tx_type == TransactionType::Expense && tx.amount > Decimal::ZERO {
            let key = if tx.category.trim().is_empty() {
                t(state.locale, "transactions.general")
            } else {
                tx.category.clone()
            };
            *totals.entry(key).or_insert(Decimal::ZERO) += tx.amount;
            grand_total += tx.amount;
        }
    }

    if grand_total <= Decimal::ZERO {
        return (Decimal::ZERO, Vec::new());
    }

    let mut rows: Vec<(String, Decimal)> = totals.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(4);

    let palette = [
        theme.primary_hover,
        theme.primary,
        theme.text_primary,
        theme.text_muted,
    ];

    let items = rows
        .into_iter()
        .enumerate()
        .map(|(idx, (name, amount))| {
            let share_pct = ((amount * Decimal::from(100)) / grand_total)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100);
            CategorySpendingItem {
                name,
                compact_amount: format_compact_rwf_precise(amount),
                share_pct,
                value_f32: amount.to_f32().unwrap_or(0.0).max(0.01),
                color: palette[idx % palette.len()],
            }
        })
        .collect();

    (grand_total, items)
}

fn build_loans_boxes(state: &AppState, locale: Locale) -> (LoansOverviewBox, LoansOverviewBox) {
    let mut lent_sum = Decimal::ZERO;
    let mut lent_count = 0usize;
    let mut lent_due: Option<NaiveDate> = None;

    let mut borrowed_sum = Decimal::ZERO;
    let mut borrowed_count = 0usize;
    let mut borrowed_due: Option<NaiveDate> = None;

    for loan in &state.loans {
        if loan.status != LoanStatus::Active {
            continue;
        }
        let rem = loan.balance_remaining.max(Decimal::ZERO);
        match loan.direction {
            LoanDirection::Lent => {
                lent_sum += rem;
                lent_count += 1;
                if let Some(d) = loan.due_date {
                    lent_due = Some(lent_due.map_or(d, |cur| cur.min(d)));
                }
            }
            LoanDirection::Borrowed => {
                borrowed_sum += rem;
                borrowed_count += 1;
                if let Some(d) = loan.due_date {
                    borrowed_due = Some(borrowed_due.map_or(d, |cur| cur.min(d)));
                }
            }
        }
    }

    let lent_due_str = lent_due
        .map(|d| {
            t(locale, "dashboard.due_date_short")
                .replace("{date}", &format_short_month_day(locale, d))
        })
        .unwrap_or_else(|| t(locale, "dashboard.no_due_date"));
    let lent_sub = if lent_count == 1 {
        t(locale, "dashboard.person_single_due").replace("{due}", &lent_due_str)
    } else {
        t(locale, "dashboard.people_count_due")
            .replace("{count}", &lent_count.to_string())
            .replace("{due}", &lent_due_str)
    };

    let borrowed_due_str = borrowed_due
        .map(|d| {
            t(locale, "dashboard.due_date_short")
                .replace("{date}", &format_short_month_day(locale, d))
        })
        .unwrap_or_else(|| t(locale, "dashboard.no_due_date"));
    let borrowed_sub = if borrowed_count == 1 {
        t(locale, "dashboard.loan_single_due").replace("{due}", &borrowed_due_str)
    } else {
        t(locale, "dashboard.loans_count_due")
            .replace("{count}", &borrowed_count.to_string())
            .replace("{due}", &borrowed_due_str)
    };

    (
        LoansOverviewBox {
            label: t(locale, "dashboard.payments_receivable"),
            amount_text: format_rwf(lent_sum),
            subtitle: lent_sub,
        },
        LoansOverviewBox {
            label: t(locale, "dashboard.loans_payable"),
            amount_text: format_rwf(borrowed_sum),
            subtitle: borrowed_sub,
        },
    )
}

fn build_family_goals(
    state: &AppState,
    total_custody: Decimal,
    locale: Locale,
) -> Vec<GoalProgressItem> {
    let mut items = Vec::with_capacity(3);

    for plan in state.future_plans.iter().filter(|p| !p.is_achieved) {
        if items.len() >= 3 {
            break;
        }
        let target_short = format_compact_short(plan.estimated_cost);
        let pct = if plan.estimated_cost > Decimal::ZERO {
            ((total_custody.max(Decimal::ZERO) * Decimal::from(100)) / plan.estimated_cost)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100)
        } else {
            0
        };
        let subtitle = match plan.target_date {
            Some(d) => format!(
                "{} / {} RWF · {}",
                format_compact_short(total_custody.max(Decimal::ZERO)),
                target_short,
                t(locale, "dashboard.target_date_short")
                    .replace("{date}", &format_month_year_short(locale, d))
            ),
            None => format!("{target_short} RWF"),
        };

        items.push(GoalProgressItem {
            id: plan.id,
            title: plan.title.clone(),
            subtitle,
            pct,
            show_pct_label: plan.target_date.is_some(),
            target: GoalTarget::FuturePlan {
                plan_id: plan.id,
                title: plan.title.clone(),
            },
        });
    }

    for proj in state.projects.iter().filter(|p| {
        p.is_linked_to_savings() && !p.is_completed && p.status != ProjectStatus::Completed
    }) {
        if items.len() >= 3 {
            break;
        }
        let alloc_short = format_compact_short(proj.allocated_amount);
        let target_short = format_compact_short(proj.target_amount);
        let pct = if proj.target_amount > Decimal::ZERO {
            ((proj.allocated_amount * Decimal::from(100)) / proj.target_amount)
                .round()
                .to_i32()
                .unwrap_or(0)
                .clamp(0, 100)
        } else {
            0
        };
        let mut subtitle = format!("{alloc_short} / {target_short} RWF");
        if let Some(d) = proj.target_end_date {
            subtitle.push_str(" · ");
            subtitle.push_str(
                &t(locale, "dashboard.target_date_short")
                    .replace("{date}", &format_month_year_short(locale, d)),
            );
        }
        let wallet_name = proj
            .linked_wallet_id
            .map(|wid| state.wallet_name(wid))
            .filter(|w| w != "\u{2014}");

        items.push(GoalProgressItem {
            id: proj.id,
            title: proj.name.clone(),
            subtitle,
            pct,
            show_pct_label: true,
            target: GoalTarget::Project {
                project_id: proj.id,
                title: proj.name.clone(),
                remaining: proj.remaining_amount(),
                wallet_name,
            },
        });
    }

    items
}

fn build_scope_network(state: &AppState, is_family: bool, locale: Locale) -> ScopeNetworkData {
    if is_family {
        let active_members: Vec<_> = state
            .family_members
            .iter()
            .filter(|m| m.is_active)
            .collect();
        let total_active_count = active_members.len();
        let viewer_is_head = state.active_role == FamilyRole::Head;

        let pending_requests = state
            .family_join_requests
            .iter()
            .map(|r| {
                let relationship_label = r
                    .relationship_role
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|raw| {
                        FamilyRelationship::from_slug(raw)
                            .map(|rel| t(locale, rel.i18n_key()))
                            .unwrap_or_else(|| raw.to_string())
                    })
                    .unwrap_or_else(|| t(locale, FamilyRelationship::Other.i18n_key()));
                JoinRequestNetworkItem {
                    request_id: r.id,
                    family_id: r.family_id,
                    full_name: r.full_name.clone(),
                    phone: r.phone.clone(),
                    avatar_url: r.avatar_url.clone(),
                    relationship_label,
                }
            })
            .collect();

        let members = active_members
            .into_iter()
            .take(3)
            .map(|m| {
                let name = m
                    .display_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&m.full_name)
                    .to_string();
                let next_role = match m.role {
                    FamilyRole::Member => FamilyRole::Custodian,
                    FamilyRole::Custodian => FamilyRole::Head,
                    FamilyRole::Head => FamilyRole::Member,
                };
                let relationship_label = m
                    .relationship_role
                    .as_deref()
                    .and_then(FamilyRelationship::from_slug)
                    .map(|rel| t(locale, rel.i18n_key()));

                MemberNetworkItem {
                    member_id: m.id,
                    name,
                    phone: m.phone.clone(),
                    avatar_url: m.avatar_url.clone(),
                    role: m.role,
                    role_short_label: short_role_label(locale, m.role),
                    relationship_label,
                    next_role,
                    is_you: m.user_id == state.user_id,
                }
            })
            .collect();

        ScopeNetworkData::Members {
            total_active_count,
            viewer_is_head,
            members,
            pending_requests,
        }
    } else {
        let allowed = FamilyRelationship::for_gender(&state.user_gender);
        let gender_scope_key = FamilyRelationship::gender_scope_key(&state.user_gender);
        let allowed_roles: Vec<(&'static str, String)> = allowed
            .iter()
            .map(|rel| (rel.slug(), t(locale, rel.i18n_key())))
            .collect();

        let pending_invites = state
            .pending_invites
            .iter()
            .map(|inv| {
                let selected_role_slug = state
                    .onboarding_invite_roles
                    .get(&inv.id)
                    .copied()
                    .filter(|rel| allowed.contains(rel))
                    .map(|rel| rel.slug().to_string());
                PendingInviteItem {
                    invite_id: inv.id,
                    family_name: inv.family_name.clone(),
                    subtitle: t(locale, "dashboard.invited_by_short")
                        .replace("{name}", &inv.invited_by_name),
                    allowed_roles: allowed_roles.clone(),
                    gender_scope_key,
                    selected_role_slug,
                }
            })
            .collect();

        let families = state
            .families
            .iter()
            .map(|fam| {
                let role_str = short_role_label(locale, fam.role);
                FamilyNetworkItem {
                    family_id: fam.id,
                    family_name: fam.name.clone(),
                    role_subtitle: t(locale, "members.role_label").replace("{role}", &role_str),
                }
            })
            .collect();

        ScopeNetworkData::Families {
            pending_invites,
            families,
        }
    }
}

fn short_role_label(locale: Locale, role: FamilyRole) -> String {
    match role {
        FamilyRole::Head => t(locale, "members.role_head_short"),
        FamilyRole::Custodian => t(locale, "members.role_custodian_short"),
        FamilyRole::Member => t(locale, "members.role_member_short"),
    }
}

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
