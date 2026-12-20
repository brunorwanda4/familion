mod extras;
mod planning;
mod transactions_handovers;
mod users_families;
mod wallets_categories;

use chrono::Utc;
use sqlx::{PgPool, Postgres, Transaction};
use thiserror::Error;
use uuid::Uuid;

use extras::seed_extras;
use planning::seed_planning_data;
use transactions_handovers::{
    compute_reconciled_balances, demo_transactions, seed_transactions_and_handovers,
};
use users_families::{
    build_demo_users, diane_birthday_info, hash_demo_password, seed_users_and_families,
};
use wallets_categories::{demo_wallets, seed_wallets_and_categories};

pub const DEMO_PASSWORD: &str = "Demo123!";

pub(crate) const KIND_USER: u128 = 1;
pub(crate) const KIND_FAMILY: u128 = 2;
pub(crate) const KIND_MEMBER: u128 = 3;
pub(crate) const KIND_PHONE_INVITE: u128 = 4;
pub(crate) const KIND_JOIN_REQ: u128 = 5;
pub(crate) const KIND_WALLET: u128 = 6;
pub(crate) const KIND_CATEGORY: u128 = 7;
pub(crate) const KIND_TX: u128 = 8;
pub(crate) const KIND_TX_IDEMPOTENCY: u128 = 9;
pub(crate) const KIND_HANDOVER: u128 = 10;
pub(crate) const KIND_PROJECT: u128 = 11;
pub(crate) const KIND_LOAN: u128 = 12;
pub(crate) const KIND_PLAN: u128 = 13;
pub(crate) const KIND_NOTIF: u128 = 14;
pub(crate) const KIND_BDAY_DISPATCH: u128 = 15;
pub(crate) const KIND_DEVICE: u128 = 16;
pub(crate) const KIND_RELEASE: u128 = 17;
pub(crate) const KIND_OTA: u128 = 18;

pub(crate) const fn demo_id(kind: u128, seq: u128) -> Uuid {
    Uuid::from_u128(0xD3B0_FA11_0000_4000_8000_0000_0000_0000_u128 | (kind << 16) | seq)
}

pub const USER_BOSCO: Uuid = demo_id(KIND_USER, 1);
pub const USER_DIANE: Uuid = demo_id(KIND_USER, 2);
pub const USER_ERIC: Uuid = demo_id(KIND_USER, 3);
pub const USER_CLARISSE: Uuid = demo_id(KIND_USER, 4);
pub const USER_GASPARD: Uuid = demo_id(KIND_USER, 5);
pub const USER_PATRICK: Uuid = demo_id(KIND_USER, 6);

pub const FAMILY_ABAHIRE: Uuid = demo_id(KIND_FAMILY, 1);
pub const FAMILY_AMAHORO: Uuid = demo_id(KIND_FAMILY, 2);

pub const SHARE_TOKEN_KGL1_RW: &str = "DEMOKGL1RWREPORT2026FAMILION0001";
pub const SHARE_TOKEN_KGL1_EN: &str = "DEMOKGL1ENREPORT2026FAMILION0002";
pub const SHARE_TOKEN_HUY2_RW: &str = "DEMOHUY2RWREPORT2026FAMILION0003";

pub const ZERO_TOKEN_KGL1: &str = "ZERO_KGL1_MOTHER_2026_DEMO";
pub const ZERO_TOKEN_HUY2: &str = "ZERO_HUY2_COOP_2026_DEMO";

const DEMO_USER_IDS: [Uuid; 6] = [
    USER_BOSCO,
    USER_DIANE,
    USER_ERIC,
    USER_CLARISSE,
    USER_GASPARD,
    USER_PATRICK,
];

const DEMO_FAMILY_IDS: [Uuid; 2] = [FAMILY_ABAHIRE, FAMILY_AMAHORO];
const DEMO_RELEASE_IDS: [Uuid; 2] = [demo_id(KIND_RELEASE, 1), demo_id(KIND_RELEASE, 2)];

#[derive(Debug, Clone, Copy, Default)]
pub struct SeedOptions {
    pub reset: bool,
}

#[derive(Debug, Clone)]
pub struct DemoAccountSummary {
    pub full_name: &'static str,
    pub phone: &'static str,
    pub email: &'static str,
    pub role_summary: &'static str,
    pub locale: &'static str,
}

#[derive(Debug, Clone)]
pub struct SeedReport {
    pub users: usize,
    pub families: usize,
    pub family_members: usize,
    pub family_phone_invites: usize,
    pub family_join_requests: usize,
    pub wallets: usize,
    pub money_categories: usize,
    pub transactions: usize,
    pub custody_handovers: usize,
    pub projects: usize,
    pub loans: usize,
    pub future_plans: usize,
    pub user_notifications: usize,
    pub birthday_notification_dispatches: usize,
    pub user_devices: usize,
    pub report_share_links: usize,
    pub zero_login_reports: usize,
    pub app_releases: usize,
    pub ota_bundles: usize,
    pub accounts: Vec<DemoAccountSummary>,
}

#[derive(Debug, Error)]
pub enum SeedError {
    #[error("Database error during seeding: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Password hashing error: {0}")]
    PasswordHash(String),
    #[error("JSON serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Invalid seed data invariant: {0}")]
    InvalidSeedData(&'static str),
}

async fn reset_demo_records(tx: &mut Transaction<'_, Postgres>) -> Result<(), SeedError> {
    let fids = &DEMO_FAMILY_IDS[..];
    let uids = &DEMO_USER_IDS[..];

    sqlx::query("DELETE FROM user_notifications WHERE user_id = ANY($1)")
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        "DELETE FROM birthday_notification_dispatches WHERE family_id = ANY($1) OR celebrant_user_id = ANY($2)",
    )
    .bind(fids)
    .bind(uids)
    .execute(&mut **tx)
    .await?;

    sqlx::query("DELETE FROM user_devices WHERE user_id = ANY($1)")
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM report_share_links WHERE family_id = ANY($1) OR created_by = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM zero_login_reports WHERE family_id = ANY($1) OR created_by = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        "DELETE FROM custody_handovers WHERE family_id = ANY($1) OR from_custodian_id = ANY($2) OR to_custodian_id = ANY($2)",
    )
    .bind(fids)
    .bind(uids)
    .execute(&mut **tx)
    .await?;

    sqlx::query("DELETE FROM transactions WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM projects WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM loans WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM future_plans WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM money_categories WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        "DELETE FROM wallets WHERE family_id = ANY($1) OR user_id = ANY($2) OR custodian_id = ANY($2)",
    )
    .bind(fids)
    .bind(uids)
    .execute(&mut **tx)
    .await?;

    sqlx::query("DELETE FROM family_join_requests WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        "DELETE FROM family_phone_invites WHERE family_id = ANY($1) OR invited_by_user_id = ANY($2)",
    )
    .bind(fids)
    .bind(uids)
    .execute(&mut **tx)
    .await?;

    sqlx::query("DELETE FROM family_members WHERE family_id = ANY($1) OR user_id = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM families WHERE id = ANY($1) OR created_by = ANY($2)")
        .bind(fids)
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM users WHERE id = ANY($1)")
        .bind(uids)
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM app_releases WHERE id = ANY($1)")
        .bind(&DEMO_RELEASE_IDS[..])
        .execute(&mut **tx)
        .await?;

    sqlx::query("DELETE FROM ota_bundles WHERE bundle_version = 1")
        .execute(&mut **tx)
        .await?;

    Ok(())
}

pub async fn run_seed(pool: &PgPool, options: SeedOptions) -> Result<SeedReport, SeedError> {
    let now = Utc::now();
    let today = now.date_naive();
    let users = build_demo_users(today);
    let birthday = diane_birthday_info(today);
    let password_hash = hash_demo_password()?;

    let wallets = demo_wallets();
    let transactions = demo_transactions();
    let balances = compute_reconciled_balances(&wallets, &transactions)?;

    let mut tx = pool.begin().await?;

    if options.reset {
        reset_demo_records(&mut tx).await?;
    }

    let (user_count, family_count, member_count, invite_count, join_req_count) =
        seed_users_and_families(&mut tx, now, &users, &password_hash).await?;
    let (wallet_count, category_count) =
        seed_wallets_and_categories(&mut tx, now, &wallets, &balances).await?;
    let (tx_count, handover_count) =
        seed_transactions_and_handovers(&mut tx, now, &transactions).await?;
    let planning_counts = seed_planning_data(&mut tx, now).await?;
    let extras_counts = seed_extras(&mut tx, now, &users, &birthday).await?;

    tx.commit().await?;

    Ok(SeedReport {
        users: user_count,
        families: family_count,
        family_members: member_count,
        family_phone_invites: invite_count,
        family_join_requests: join_req_count,
        wallets: wallet_count,
        money_categories: category_count,
        transactions: tx_count,
        custody_handovers: handover_count,
        projects: planning_counts.projects,
        loans: planning_counts.loans,
        future_plans: planning_counts.future_plans,
        user_notifications: extras_counts.user_notifications,
        birthday_notification_dispatches: extras_counts.birthday_dispatches,
        user_devices: extras_counts.user_devices,
        report_share_links: extras_counts.report_share_links,
        zero_login_reports: extras_counts.zero_login_reports,
        app_releases: extras_counts.app_releases,
        ota_bundles: extras_counts.ota_bundles,
        accounts: vec![
            DemoAccountSummary {
                full_name: "Jean Bosco Habimana",
                phone: "+250788100001",
                email: "bosco@familion.demo",
                role_summary: "Head (KGL1), Custodian (HUY2), rich Personal ledger",
                locale: "rw",
            },
            DemoAccountSummary {
                full_name: "Diane Mukamana",
                phone: "+250788100002",
                email: "diane@familion.demo",
                role_summary: "Custodian / Mother (KGL1), birthday in 3 days",
                locale: "rw",
            },
            DemoAccountSummary {
                full_name: "Eric Niyonzima",
                phone: "+250788100003",
                email: "eric@familion.demo",
                role_summary: "Diaspora Custodian (KGL1), Head (HUY2)",
                locale: "en",
            },
            DemoAccountSummary {
                full_name: "Clarisse Uwase",
                phone: "+250788100004",
                email: "clarisse@familion.demo",
                role_summary: "Member / Daughter (KGL1)",
                locale: "rw",
            },
            DemoAccountSummary {
                full_name: "Gaspard Rukundo",
                phone: "+250788100005",
                email: "gaspard@familion.demo",
                role_summary: "Observer / Grandfather (KGL1)",
                locale: "rw",
            },
            DemoAccountSummary {
                full_name: "Patrick Mugisha",
                phone: "+250788100006",
                email: "patrick@familion.demo",
                role_summary: "Pending join request (KGL1) & pending phone invite (HUY2)",
                locale: "en",
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::{Duration, Utc};
    use rust_decimal::Decimal;
    use umuryango_core_domain::RealtimeEvent;
    use umuryango_core_domain::models::{Transaction, TransactionType, Wallet, WalletChannel};
    use umuryango_core_domain::reporting::{LocalizedExporter, generate_mothers_report};
    use umuryango_core_domain::scope::LedgerScope;
    use umuryango_i18n::Locale;

    use super::extras::build_demo_notifications;
    use super::transactions_handovers::{
        compute_reconciled_balances, demo_handovers, demo_transactions,
    };
    use super::users_families::{build_demo_users, demo_families, diane_birthday_info};
    use super::wallets_categories::{
        WALLET_F1_BANK, WALLET_F1_CASH, WALLET_F1_DIASPORA, WALLET_F1_MOMO, demo_categories,
        demo_wallets,
    };
    use super::{FAMILY_ABAHIRE, USER_BOSCO};

    #[test]
    fn seeded_wallets_and_transactions_reconcile_to_exact_positive_balances() {
        let wallets = demo_wallets();
        let txs = demo_transactions();
        let balances = compute_reconciled_balances(&wallets, &txs).expect("reconciles cleanly");

        assert_eq!(balances.len(), wallets.len());
        assert_eq!(
            balances.get(&WALLET_F1_BANK).copied(),
            Some(Decimal::new(2_730_000, 0))
        );
        assert_eq!(
            balances.get(&WALLET_F1_MOMO).copied(),
            Some(Decimal::new(590_000, 0))
        );
        assert_eq!(
            balances.get(&WALLET_F1_CASH).copied(),
            Some(Decimal::new(165_000, 0))
        );
        assert_eq!(
            balances.get(&WALLET_F1_DIASPORA).copied(),
            Some(Decimal::new(1_050_000, 0))
        );

        let mut per_wallet = BTreeMap::new();
        for w in &wallets {
            per_wallet.insert(w.id, *balances.get(&w.id).unwrap_or(&Decimal::ZERO));
        }
        assert!(per_wallet.values().all(|&b| b > Decimal::ZERO));
    }

    #[test]
    fn seeded_notifications_deserialize_and_format_bilingually() {
        let now = Utc::now();
        let today = now.date_naive();
        let users = build_demo_users(today);
        let birthday = diane_birthday_info(today);
        let notifications = build_demo_notifications(now, &users, &birthday);

        assert_eq!(notifications.len(), 10);
        for (_, _, ev, _, _) in notifications {
            let json = serde_json::to_value(&ev).expect("serializes");
            let parsed: RealtimeEvent = serde_json::from_value(json).expect("deserializes");
            assert!(!parsed.format_notification(Locale::En).is_empty());
            assert!(!parsed.format_notification(Locale::Rw).is_empty());
        }
    }

    #[test]
    fn seeded_data_produces_non_empty_mothers_report() {
        let now = Utc::now();
        let wallets_spec = demo_wallets();
        let tx_specs = demo_transactions();
        let balances = compute_reconciled_balances(&wallets_spec, &tx_specs).expect("balances");

        let scope = LedgerScope::Family {
            family_id: FAMILY_ABAHIRE,
        };
        let wallets: Vec<Wallet> = wallets_spec
            .iter()
            .filter(|w| w.family_id == Some(FAMILY_ABAHIRE))
            .map(|w| Wallet {
                id: w.id,
                scope,
                channel: match w.wallet_type {
                    "bank" => WalletChannel::Bank,
                    "momo" => WalletChannel::MobileMoney,
                    _ => WalletChannel::CashInHand,
                },
                name: w.name.to_string(),
                account_number: w.account_number.map(str::to_string),
                currency: w.currency.to_string(),
                balance: *balances.get(&w.id).unwrap_or(&Decimal::ZERO),
                custodian_id: Some(w.custodian_id),
                is_active: true,
                created_at: now,
                updated_at: now,
            })
            .collect();

        let txs: Vec<Transaction> = tx_specs
            .iter()
            .filter(|t| t.family_id == Some(FAMILY_ABAHIRE))
            .map(|t| Transaction {
                id: t.id,
                scope,
                source_wallet_id: t.source_wallet_id,
                destination_wallet_id: t.destination_wallet_id,
                tx_type: match t.tx_type {
                    "income" => TransactionType::Income,
                    "expense" => TransactionType::Expense,
                    _ => TransactionType::Handover,
                },
                amount: Decimal::new(t.amount, 0),
                currency: "RWF".to_string(),
                category: t.category.to_string(),
                description: Some(t.description.to_string()),
                authorized_by: USER_BOSCO,
                paid_to: None,
                tx_date: now - Duration::days(t.days_ago),
                created_at: now - Duration::days(t.days_ago),
            })
            .collect();

        let report = generate_mothers_report(
            scope,
            &wallets,
            &txs,
            &[],
            &[],
            &[],
            now - Duration::days(30),
            now,
        );

        assert!(report.opening_balance > Decimal::ZERO);
        assert!(report.total_income > Decimal::ZERO);
        assert!(report.total_expenses > Decimal::ZERO);
        assert!(report.closing_balance > Decimal::ZERO);
        assert!(!report.expenses_by_category.is_empty());

        let rw_text = LocalizedExporter::format_mothers_report(&report, Locale::Rw);
        let en_text = LocalizedExporter::format_mothers_report(&report, Locale::En);
        assert!(!rw_text.is_empty());
        assert!(!en_text.is_empty());
    }

    #[test]
    fn seeded_strings_contain_zero_non_ascii_emojis() {
        let today = Utc::now().date_naive();
        for f in demo_families() {
            assert!(f.name.is_ascii());
            assert!(f.description.is_ascii());
            assert!(f.invite_code.len() == 4 && f.invite_code.is_ascii());
        }
        for u in build_demo_users(today) {
            assert!(u.full_name.is_ascii());
        }
        for c in demo_categories() {
            assert!(c.name.is_ascii());
        }
        for h in demo_handovers() {
            assert!(h.notes.is_ascii());
        }
    }
}
