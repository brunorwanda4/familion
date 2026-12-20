use std::collections::{HashMap, HashSet};

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::models::{
    FamilyMemberView, FamilyRelationship, FamilyRole, Project, ProjectItemKind, ProjectStatus,
    RecurringFrequency, RecurringRule, Transaction, TransactionType, Wallet, WalletChannel,
};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::components::dashboard::{CategorySpendingItem, RecentTxItem, short_role_label};
use crate::components::wallet_card::WalletCard;
use crate::screens::dashboard::formatters::{
    format_compact_rwf_precise, format_compact_short, format_rwf, format_short_month_day,
    format_signed_amount_only, format_signed_grouped,
};
use crate::state::{AppState, MemberTxFilter};
use crate::theme::SemanticTheme;

#[derive(Debug, Clone)]
pub struct MemberWalletItem {
    pub id: Uuid,
    pub name: String,
    pub channel: WalletChannel,
    pub channel_label: String,
    pub account_number: Option<String>,
    pub balance_text: String,
    pub is_active: bool,
}

#[derive(Debug, Clone)]
pub struct MemberProjectItem {
    pub id: Uuid,
    pub title: String,
    pub kind_label: String,
    pub status_label: String,
    pub is_completed: bool,
    pub target_date_label: Option<String>,
    pub progress_text: Option<String>,
    pub pct: i32,
}

#[derive(Debug, Clone)]
pub struct MemberRecurringItem {
    pub id: Uuid,
    pub title: String,
    pub tx_type: TransactionType,
    pub amount_text: String,
    pub frequency_label: String,
    pub wallet_name: String,
    pub next_due_label: String,
    pub is_active: bool,
}

#[derive(Debug, Clone)]
pub struct MemberDetailSnapshot {
    pub member_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub phone: String,
    pub avatar_url: Option<String>,
    pub role: FamilyRole,
    pub next_role: FamilyRole,
    pub role_full_label: String,
    pub role_short_label: String,
    pub role_desc: String,
    pub relationship_label: Option<String>,
    pub joined_label: String,
    pub birthday_label: Option<String>,
    pub is_you: bool,
    pub can_cycle_role: bool,

    pub total_custody_balance_text: String,
    pub wallets_count_label: String,
    pub income_total_text: String,
    pub income_count_label: String,
    pub expense_total_text: String,
    pub expense_count_label: String,
    pub net_flow_positive: bool,
    pub net_flow_text: String,
    pub handovers_breakdown_label: String,

    pub held_wallets: Vec<MemberWalletItem>,
    pub total_spent_compact: String,
    pub expense_categories: Vec<CategorySpendingItem>,
    pub transactions: Vec<RecentTxItem>,
    pub projects: Vec<MemberProjectItem>,
    pub recurring_rules: Vec<MemberRecurringItem>,
}

impl MemberDetailSnapshot {
    pub fn compute(state: &AppState, target_user_id: Uuid, theme: &SemanticTheme) -> Option<Self> {
        let member = resolve_member(&state.family_members, target_user_id)?;
        let loc = state.locale;
        let name = member_display_name(member);
        let next_role = next_family_role(member.role);
        let is_you = member.user_id == state.user_id;
        let can_cycle_role = state.active_role == FamilyRole::Head && !is_you && !state.is_busy;

        let role_full_label = match member.role {
            FamilyRole::Head => t(loc, "members.role_head"),
            FamilyRole::Custodian => t(loc, "members.role_custodian"),
            FamilyRole::Member => t(loc, "members.role_member"),
        };
        let role_desc = match member.role {
            FamilyRole::Head => t(loc, "members.head_desc"),
            FamilyRole::Custodian => t(loc, "members.custodian_desc"),
            FamilyRole::Member => t(loc, "members.member_desc"),
        };
        let relationship_label = member
            .relationship_role
            .as_deref()
            .and_then(FamilyRelationship::from_slug)
            .map(|rel| t(loc, rel.i18n_key()));

        let joined_date = format_short_month_day(loc, member.joined_at.date_naive());
        let joined_label = t(loc, "members.joined_on").replace(
            "{date}",
            &format!("{joined_date} {}", member.joined_at.format("%Y")),
        );
        let birthday_label = member.birth_date.map(|dob| {
            t(loc, "members.birthday_label").replace("{date}", &format_short_month_day(loc, dob))
        });

        let held_wallets_raw = collect_held_wallets(&state.wallets, target_user_id);
        let held_wallet_ids: HashSet<Uuid> = held_wallets_raw.iter().map(|w| w.id).collect();
        let total_custody: Decimal = held_wallets_raw.iter().map(|w| w.balance).sum();
        let wallets_count_label = if held_wallets_raw.len() == 1 {
            t(loc, "members.wallet_single")
        } else {
            t(loc, "members.wallets_count").replace("{count}", &held_wallets_raw.len().to_string())
        };
        let held_wallets: Vec<MemberWalletItem> = held_wallets_raw
            .iter()
            .map(|w| MemberWalletItem {
                id: w.id,
                name: w.name.clone(),
                channel: w.channel,
                channel_label: WalletCard::channel_label(w.channel, loc),
                account_number: w
                    .account_number
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned),
                balance_text: WalletCard::format_balance(w),
                is_active: w.is_active,
            })
            .collect();

        let source_txs = if !state.report_transactions.is_empty() {
            &state.report_transactions
        } else {
            &state.transactions
        };
        let mut member_txs: Vec<&Transaction> = source_txs
            .iter()
            .filter(|tx| is_member_transaction(tx, target_user_id, &held_wallet_ids))
            .collect();
        member_txs.sort_by(|a, b| {
            b.tx_date
                .cmp(&a.tx_date)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });

        let mut income_total = Decimal::ZERO;
        let mut income_count = 0usize;
        let mut expense_total = Decimal::ZERO;
        let mut expense_count = 0usize;
        let mut handover_sent = Decimal::ZERO;
        let mut handover_received = Decimal::ZERO;

        for tx in &member_txs {
            match tx.tx_type {
                TransactionType::Income => {
                    income_total += tx.amount;
                    income_count += 1;
                }
                TransactionType::Expense => {
                    expense_total += tx.amount;
                    expense_count += 1;
                }
                TransactionType::Handover => {
                    let from_member_wallet = held_wallet_ids.contains(&tx.source_wallet_id);
                    let to_member_wallet = tx
                        .destination_wallet_id
                        .is_some_and(|id| held_wallet_ids.contains(&id));
                    if from_member_wallet {
                        handover_sent += tx.amount;
                    }
                    if to_member_wallet {
                        handover_received += tx.amount;
                    }
                    if !from_member_wallet
                        && !to_member_wallet
                        && tx.authorized_by == target_user_id
                    {
                        handover_sent += tx.amount;
                    }
                }
            }
        }

        let net_flow = income_total - expense_total;
        let net_flow_positive = net_flow >= Decimal::ZERO;
        let net_flow_text = format!("{} RWF", format_signed_grouped(net_flow));
        let handovers_breakdown_label = t(loc, "members.handovers_breakdown")
            .replace("{sent}", &format_compact_short(handover_sent))
            .replace("{received}", &format_compact_short(handover_received));

        let (total_spent_val, expense_categories) =
            build_member_expense_categories(&member_txs, loc, theme);

        let transactions: Vec<RecentTxItem> = member_txs
            .iter()
            .copied()
            .filter(|tx| matches_filter(tx.tx_type, state.member_detail_tx_filter))
            .take(30)
            .map(|tx| build_member_tx_item(state, tx, member, &name))
            .collect();

        let projects =
            build_member_projects(&state.projects, target_user_id, &held_wallet_ids, loc);
        let recurring_rules =
            build_member_recurring(state, &state.recurring_rules, &held_wallet_ids, loc);

        Some(Self {
            member_id: member.id,
            user_id: member.user_id,
            name,
            phone: member.phone.clone(),
            avatar_url: member.avatar_url.clone(),
            role: member.role,
            next_role,
            role_full_label,
            role_short_label: short_role_label(loc, member.role),
            role_desc,
            relationship_label,
            joined_label,
            birthday_label,
            is_you,
            can_cycle_role,
            total_custody_balance_text: format_rwf(total_custody),
            wallets_count_label,
            income_total_text: format_rwf(income_total),
            income_count_label: t(loc, "members.tx_count")
                .replace("{count}", &income_count.to_string()),
            expense_total_text: format_rwf(expense_total),
            expense_count_label: t(loc, "members.tx_count")
                .replace("{count}", &expense_count.to_string()),
            net_flow_positive,
            net_flow_text,
            handovers_breakdown_label,
            held_wallets,
            total_spent_compact: format_compact_rwf_precise(total_spent_val),
            expense_categories,
            transactions,
            projects,
            recurring_rules,
        })
    }
}

fn resolve_member(members: &[FamilyMemberView], user_id: Uuid) -> Option<&FamilyMemberView> {
    members
        .iter()
        .find(|m| m.user_id == user_id && m.is_active)
        .or_else(|| members.iter().find(|m| m.user_id == user_id))
}

fn member_display_name(m: &FamilyMemberView) -> String {
    m.display_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&m.full_name)
        .to_string()
}

const fn next_family_role(role: FamilyRole) -> FamilyRole {
    match role {
        FamilyRole::Member => FamilyRole::Custodian,
        FamilyRole::Custodian => FamilyRole::Head,
        FamilyRole::Head => FamilyRole::Member,
    }
}

fn collect_held_wallets(wallets: &[Wallet], target_user_id: Uuid) -> Vec<&Wallet> {
    let mut held: Vec<&Wallet> = wallets
        .iter()
        .filter(|w| w.custodian_id == Some(target_user_id))
        .collect();
    held.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    held
}

fn is_member_transaction(
    tx: &Transaction,
    target_user_id: Uuid,
    held_wallet_ids: &HashSet<Uuid>,
) -> bool {
    tx.authorized_by == target_user_id
        || held_wallet_ids.contains(&tx.source_wallet_id)
        || tx
            .destination_wallet_id
            .is_some_and(|id| held_wallet_ids.contains(&id))
}

const fn matches_filter(tx_type: TransactionType, filter: MemberTxFilter) -> bool {
    match filter {
        MemberTxFilter::All => true,
        MemberTxFilter::Income => matches!(tx_type, TransactionType::Income),
        MemberTxFilter::Expense => matches!(tx_type, TransactionType::Expense),
        MemberTxFilter::Handover => matches!(tx_type, TransactionType::Handover),
    }
}

fn build_member_expense_categories(
    txs: &[&Transaction],
    locale: Locale,
    theme: &SemanticTheme,
) -> (Decimal, Vec<CategorySpendingItem>) {
    let mut totals: HashMap<String, Decimal> = HashMap::new();
    let mut grand_total = Decimal::ZERO;

    for tx in txs {
        if tx.tx_type == TransactionType::Expense && tx.amount > Decimal::ZERO {
            let key = if tx.category.trim().is_empty() {
                t(locale, "transactions.general")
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

fn build_member_tx_item(
    state: &AppState,
    tx: &Transaction,
    member: &FamilyMemberView,
    member_name: &str,
) -> RecentTxItem {
    let locale = state.locale;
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

    let date_label = format_short_month_day(locale, tx.tx_date.date_naive());
    let subtitle = if tx.tx_type == TransactionType::Handover {
        let from = state.wallet_name(tx.source_wallet_id);
        let to = tx
            .destination_wallet_id
            .map(|id| state.wallet_name(id))
            .unwrap_or_else(|| "\u{2014}".to_string());
        format!("{from} -> {to} · {date_label}")
    } else {
        format!(
            "{cat} · {} · {date_label}",
            state.wallet_name(tx.source_wallet_id)
        )
    };

    RecentTxItem {
        title,
        subtitle,
        amount_text: format_signed_amount_only(tx.tx_type, tx.amount),
        tx_type: tx.tx_type,
        actor_name: member_name.to_string(),
        actor_avatar_url: member.avatar_url.clone(),
        actor_role_short: short_role_label(locale, member.role),
    }
}

fn build_member_projects(
    projects: &[Project],
    target_user_id: Uuid,
    held_wallet_ids: &HashSet<Uuid>,
    locale: Locale,
) -> Vec<MemberProjectItem> {
    let mut matched: Vec<&Project> = projects
        .iter()
        .filter(|p| {
            p.assigned_to == Some(target_user_id)
                || p.created_by == target_user_id
                || p.linked_wallet_id
                    .is_some_and(|wid| held_wallet_ids.contains(&wid))
        })
        .collect();
    matched.sort_by(|a, b| {
        let a_done = a.is_completed || a.status == ProjectStatus::Completed;
        let b_done = b.is_completed || b.status == ProjectStatus::Completed;
        a_done
            .cmp(&b_done)
            .then_with(|| a.target_end_date.cmp(&b.target_end_date))
            .then_with(|| b.created_at.cmp(&a.created_at))
    });

    matched
        .into_iter()
        .map(|p| {
            let is_completed = p.is_completed || p.status == ProjectStatus::Completed;
            let kind_label = match p.item_kind {
                ProjectItemKind::Savings => t(locale, "projects.kind_savings"),
                ProjectItemKind::Event => t(locale, "projects.kind_event"),
                ProjectItemKind::Task => t(locale, "projects.kind_task"),
            };
            let status_label = if is_completed {
                t(locale, "projects.status_completed")
            } else {
                t(locale, "projects.status_in_progress")
            };
            let target_date_label = p.target_end_date.map(|d| format_short_month_day(locale, d));
            let progress_text = p.is_linked_to_savings().then(|| {
                format!(
                    "{} / {} RWF",
                    format_compact_short(p.allocated_amount),
                    format_compact_short(p.target_amount)
                )
            });

            MemberProjectItem {
                id: p.id,
                title: p.name.clone(),
                kind_label,
                status_label,
                is_completed,
                target_date_label,
                progress_text,
                pct: p.funding_pct(),
            }
        })
        .collect()
}

fn build_member_recurring(
    state: &AppState,
    rules: &[RecurringRule],
    held_wallet_ids: &HashSet<Uuid>,
    locale: Locale,
) -> Vec<MemberRecurringItem> {
    rules
        .iter()
        .filter(|r| {
            r.wallet_id
                .is_some_and(|wid| held_wallet_ids.contains(&wid))
        })
        .map(|r| {
            let frequency_label = match r.frequency {
                RecurringFrequency::Weekly => t(locale, "money_page.freq_weekly"),
                RecurringFrequency::Monthly => t(locale, "money_page.freq_monthly"),
                RecurringFrequency::Quarterly => t(locale, "money_page.freq_quarterly"),
                RecurringFrequency::Yearly => t(locale, "money_page.freq_yearly"),
            };
            let wallet_name = r
                .wallet_id
                .map(|id| state.wallet_name(id))
                .unwrap_or_else(|| "\u{2014}".to_string());
            let next_due_label = t(locale, "money_page.next_due_prefix")
                .replace("{date}", &format_short_month_day(locale, r.next_due_date));

            MemberRecurringItem {
                id: r.id,
                title: r.title.clone(),
                tx_type: r.tx_type,
                amount_text: format_signed_amount_only(r.tx_type, r.amount),
                frequency_label,
                wallet_name,
                next_due_label,
                is_active: r.is_active,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Utc};
    use rust_decimal::Decimal;
    use umuryango_core_domain::models::{
        FamilyMemberView, FamilyRole, Project, ProjectItemKind, ProjectStatus, RecurringFrequency,
        RecurringRule, Transaction, TransactionType, Wallet, WalletChannel,
    };
    use umuryango_core_domain::scope::LedgerScope;
    use umuryango_i18n::Locale;
    use uuid::Uuid;

    use super::MemberDetailSnapshot;
    use crate::state::{AppState, MemberTxFilter};
    use crate::theme::{SemanticTheme, ThemeConfig, ThemeMode};

    fn test_theme() -> SemanticTheme {
        SemanticTheme::from_config(&ThemeConfig::default(), ThemeMode::Dark)
    }

    #[test]
    fn computes_custody_wallets_flows_categories_and_linked_plans() {
        let now = Utc::now();
        let family_id = Uuid::new_v4();
        let scope = LedgerScope::Family { family_id };
        let head_id = Uuid::new_v4();
        let target_uid = Uuid::new_v4();
        let other_uid = Uuid::new_v4();

        let momo_wallet_id = Uuid::new_v4();
        let cash_wallet_id = Uuid::new_v4();
        let other_wallet_id = Uuid::new_v4();

        let state = AppState {
            user_id: head_id,
            active_role: FamilyRole::Head,
            active_scope: scope,
            locale: Locale::En,
            family_members: vec![
                FamilyMemberView {
                    id: Uuid::new_v4(),
                    family_id,
                    user_id: target_uid,
                    full_name: "Mama Diane".to_string(),
                    display_name: None,
                    phone: "+250788100002".to_string(),
                    avatar_url: None,
                    birth_date: NaiveDate::from_ymd_opt(1975, 4, 18),
                    role: FamilyRole::Custodian,
                    relationship_role: Some("mother".to_string()),
                    is_active: true,
                    joined_at: now,
                },
                FamilyMemberView {
                    id: Uuid::new_v4(),
                    family_id,
                    user_id: other_uid,
                    full_name: "Eric".to_string(),
                    display_name: None,
                    phone: "+250788100003".to_string(),
                    avatar_url: None,
                    birth_date: None,
                    role: FamilyRole::Member,
                    relationship_role: Some("son".to_string()),
                    is_active: true,
                    joined_at: now,
                },
            ],
            wallets: vec![
                Wallet {
                    id: momo_wallet_id,
                    scope,
                    channel: WalletChannel::MobileMoney,
                    name: "Mama MoMo".to_string(),
                    account_number: Some("0788100002".to_string()),
                    currency: "RWF".to_string(),
                    balance: Decimal::from(250_000),
                    custodian_id: Some(target_uid),
                    is_active: true,
                    created_at: now,
                    updated_at: now,
                },
                Wallet {
                    id: cash_wallet_id,
                    scope,
                    channel: WalletChannel::CashInHand,
                    name: "Household Cash".to_string(),
                    account_number: None,
                    currency: "RWF".to_string(),
                    balance: Decimal::from(50_000),
                    custodian_id: Some(target_uid),
                    is_active: true,
                    created_at: now,
                    updated_at: now,
                },
                Wallet {
                    id: other_wallet_id,
                    scope,
                    channel: WalletChannel::Bank,
                    name: "Bank Equity".to_string(),
                    account_number: None,
                    currency: "RWF".to_string(),
                    balance: Decimal::from(900_000),
                    custodian_id: Some(other_uid),
                    is_active: true,
                    created_at: now,
                    updated_at: now,
                },
            ],
            transactions: vec![
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: momo_wallet_id,
                    destination_wallet_id: None,
                    tx_type: TransactionType::Income,
                    amount: Decimal::from(200_000),
                    currency: "RWF".to_string(),
                    category: "Salary".to_string(),
                    description: Some("Monthly Allowance".to_string()),
                    authorized_by: target_uid,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: cash_wallet_id,
                    destination_wallet_id: None,
                    tx_type: TransactionType::Expense,
                    amount: Decimal::from(75_000),
                    currency: "RWF".to_string(),
                    category: "Groceries".to_string(),
                    description: Some("Kimironko Market".to_string()),
                    authorized_by: target_uid,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: other_wallet_id,
                    destination_wallet_id: Some(momo_wallet_id),
                    tx_type: TransactionType::Handover,
                    amount: Decimal::from(100_000),
                    currency: "RWF".to_string(),
                    category: "Handover".to_string(),
                    description: Some("House budget transfer".to_string()),
                    authorized_by: head_id,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
                Transaction {
                    id: Uuid::new_v4(),
                    scope,
                    source_wallet_id: other_wallet_id,
                    destination_wallet_id: None,
                    tx_type: TransactionType::Expense,
                    amount: Decimal::from(40_000),
                    currency: "RWF".to_string(),
                    category: "Fuel".to_string(),
                    description: None,
                    authorized_by: other_uid,
                    paid_to: None,
                    tx_date: now,
                    created_at: now,
                },
            ],
            projects: vec![
                Project {
                    id: Uuid::new_v4(),
                    scope,
                    name: "Kitchen Pantry".to_string(),
                    description: None,
                    item_kind: ProjectItemKind::Task,
                    connect_to_savings: false,
                    linked_wallet_id: None,
                    assigned_to: Some(target_uid),
                    is_completed: false,
                    target_amount: Decimal::ZERO,
                    allocated_amount: Decimal::ZERO,
                    status: ProjectStatus::InProgress,
                    start_date: None,
                    target_end_date: NaiveDate::from_ymd_opt(2026, 12, 20),
                    target_time: None,
                    created_by: head_id,
                    created_at: now,
                    updated_at: now,
                },
                Project {
                    id: Uuid::new_v4(),
                    scope,
                    name: "Other Member Task".to_string(),
                    description: None,
                    item_kind: ProjectItemKind::Task,
                    connect_to_savings: false,
                    linked_wallet_id: None,
                    assigned_to: Some(other_uid),
                    is_completed: false,
                    target_amount: Decimal::ZERO,
                    allocated_amount: Decimal::ZERO,
                    status: ProjectStatus::Planning,
                    start_date: None,
                    target_end_date: None,
                    target_time: None,
                    created_by: other_uid,
                    created_at: now,
                    updated_at: now,
                },
            ],
            recurring_rules: vec![RecurringRule {
                id: Uuid::new_v4(),
                scope,
                tx_type: TransactionType::Expense,
                title: "Water Bill".to_string(),
                amount: Decimal::from(18_000),
                frequency: RecurringFrequency::Monthly,
                next_due_date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(),
                wallet_id: Some(momo_wallet_id),
                recipient_member_id: None,
                recipient_name: None,
                recipient_wallet_id: None,
                recipient_wallet_name: None,
                category: "Utilities".to_string(),
                is_active: true,
                created_at: now,
                updated_at: now,
            }],
            member_detail_tx_filter: MemberTxFilter::All,
            ..Default::default()
        };

        let snap = MemberDetailSnapshot::compute(&state, target_uid, &test_theme())
            .expect("member snapshot");

        assert_eq!(snap.name, "Mama Diane");
        assert!(snap.can_cycle_role);
        assert_eq!(snap.held_wallets.len(), 2);
        assert_eq!(snap.total_custody_balance_text, "300,000 RWF");
        assert_eq!(snap.income_total_text, "200,000 RWF");
        assert_eq!(snap.expense_total_text, "75,000 RWF");
        assert_eq!(snap.net_flow_text, "+125,000 RWF");
        assert!(snap.net_flow_positive);
        assert_eq!(snap.handovers_breakdown_label, "0 sent · 100k received");
        assert_eq!(snap.expense_categories.len(), 1);
        assert_eq!(snap.expense_categories[0].name, "Groceries");
        assert_eq!(snap.transactions.len(), 3);
        assert_eq!(snap.projects.len(), 1);
        assert_eq!(snap.projects[0].title, "Kitchen Pantry");
        assert_eq!(snap.recurring_rules.len(), 1);
        assert_eq!(snap.recurring_rules[0].title, "Water Bill");

        let mut filtered_state = state;
        filtered_state.member_detail_tx_filter = MemberTxFilter::Handover;
        let handover_snap =
            MemberDetailSnapshot::compute(&filtered_state, target_uid, &test_theme())
                .expect("filtered snapshot");
        assert_eq!(handover_snap.transactions.len(), 1);
        assert_eq!(handover_snap.transactions[0].title, "House budget transfer");
    }
}
