use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{
    FAMILY_ABAHIRE, FAMILY_AMAHORO, KIND_CATEGORY, KIND_WALLET, SeedError, USER_BOSCO, USER_DIANE,
    USER_ERIC, demo_id,
};

pub(crate) const WALLET_F1_BANK: Uuid = demo_id(KIND_WALLET, 1);
pub(crate) const WALLET_F1_MOMO: Uuid = demo_id(KIND_WALLET, 2);
pub(crate) const WALLET_F1_CASH: Uuid = demo_id(KIND_WALLET, 3);
pub(crate) const WALLET_F1_DIASPORA: Uuid = demo_id(KIND_WALLET, 4);
pub(crate) const WALLET_F2_MOMO: Uuid = demo_id(KIND_WALLET, 5);
pub(crate) const WALLET_F2_CASH: Uuid = demo_id(KIND_WALLET, 6);
pub(crate) const WALLET_P_BOSCO_MOMO: Uuid = demo_id(KIND_WALLET, 7);
pub(crate) const WALLET_P_BOSCO_BANK: Uuid = demo_id(KIND_WALLET, 8);
pub(crate) const WALLET_P_DIANE_MOMO: Uuid = demo_id(KIND_WALLET, 9);
pub(crate) const WALLET_P_ERIC_CASH: Uuid = demo_id(KIND_WALLET, 10);

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoWalletSpec {
    pub id: Uuid,
    pub scope: &'static str,
    pub user_id: Option<Uuid>,
    pub family_id: Option<Uuid>,
    pub wallet_type: &'static str,
    pub name: &'static str,
    pub account_number: Option<&'static str>,
    pub currency: &'static str,
    pub custodian_id: Uuid,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoCategorySpec {
    pub id: Uuid,
    pub scope_type: &'static str,
    pub family_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub kind: &'static str,
    pub name: &'static str,
    pub is_active: bool,
}

pub(crate) fn demo_wallets() -> Vec<DemoWalletSpec> {
    let f = |id, family_id, wallet_type, name, acct, custodian_id| DemoWalletSpec {
        id,
        scope: "family",
        user_id: None,
        family_id: Some(family_id),
        wallet_type,
        name,
        account_number: acct,
        currency: "RWF",
        custodian_id,
    };
    let p = |id, user_id, wallet_type, name, acct| DemoWalletSpec {
        id,
        scope: "personal",
        user_id: Some(user_id),
        family_id: None,
        wallet_type,
        name,
        account_number: acct,
        currency: "RWF",
        custodian_id: user_id,
    };

    vec![
        f(
            WALLET_F1_BANK,
            FAMILY_ABAHIRE,
            "bank",
            "Bank of Kigali Joint",
            Some("BK-00044128-91"),
            USER_BOSCO,
        ),
        f(
            WALLET_F1_MOMO,
            FAMILY_ABAHIRE,
            "momo",
            "MTN MoMo (Mama Diane)",
            Some("+250788100002"),
            USER_DIANE,
        ),
        f(
            WALLET_F1_CASH,
            FAMILY_ABAHIRE,
            "cash",
            "Home Cash Envelope",
            None,
            USER_DIANE,
        ),
        f(
            WALLET_F1_DIASPORA,
            FAMILY_ABAHIRE,
            "bank",
            "Diaspora Transfer Escrow",
            Some("EQ-44100921"),
            USER_ERIC,
        ),
        f(
            WALLET_F2_MOMO,
            FAMILY_AMAHORO,
            "momo",
            "Huye Agribusiness MoMo",
            Some("+250788100003"),
            USER_ERIC,
        ),
        f(
            WALLET_F2_CASH,
            FAMILY_AMAHORO,
            "cash",
            "Farm Petty Cash",
            None,
            USER_BOSCO,
        ),
        p(
            WALLET_P_BOSCO_MOMO,
            USER_BOSCO,
            "momo",
            "Bosco Personal MoMo",
            Some("+250788100001"),
        ),
        p(
            WALLET_P_BOSCO_BANK,
            USER_BOSCO,
            "bank",
            "Bosco BK Salary",
            Some("BK-99210441"),
        ),
        p(
            WALLET_P_DIANE_MOMO,
            USER_DIANE,
            "momo",
            "Diane Personal MoMo",
            Some("+250788100002"),
        ),
        p(
            WALLET_P_ERIC_CASH,
            USER_ERIC,
            "cash",
            "Eric Travel Cash",
            None,
        ),
    ]
}

pub(crate) fn demo_categories() -> Vec<DemoCategorySpec> {
    let entries = [
        (
            1,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "income",
            "Salary",
            true,
        ),
        (
            2,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "income",
            "Diaspora Support",
            true,
        ),
        (
            3,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "income",
            "Rental Income",
            true,
        ),
        (
            4,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "income",
            "Agribusiness",
            true,
        ),
        (
            5,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "income",
            "Seasonal Bonus",
            false,
        ),
        (
            6,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "Groceries & Market",
            true,
        ),
        (
            7,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "School Fees",
            true,
        ),
        (
            8,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "Utilities & Water",
            true,
        ),
        (
            9,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "Healthcare",
            true,
        ),
        (
            10,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "Transport & Fuel",
            true,
        ),
        (
            11,
            "family",
            Some(FAMILY_ABAHIRE),
            Some(USER_BOSCO),
            "expense",
            "Family Events",
            true,
        ),
        (
            12,
            "family",
            Some(FAMILY_AMAHORO),
            Some(USER_ERIC),
            "income",
            "Harvest Sales",
            true,
        ),
        (
            13,
            "family",
            Some(FAMILY_AMAHORO),
            Some(USER_ERIC),
            "income",
            "Cooperative Dividend",
            true,
        ),
        (
            14,
            "family",
            Some(FAMILY_AMAHORO),
            Some(USER_ERIC),
            "expense",
            "Seeds & Fertilizer",
            true,
        ),
        (
            15,
            "family",
            Some(FAMILY_AMAHORO),
            Some(USER_ERIC),
            "expense",
            "Labor & Tools",
            true,
        ),
        (
            16,
            "personal",
            None,
            Some(USER_BOSCO),
            "income",
            "Monthly Salary",
            true,
        ),
        (
            17,
            "personal",
            None,
            Some(USER_BOSCO),
            "income",
            "Consulting",
            true,
        ),
        (
            18,
            "personal",
            None,
            Some(USER_BOSCO),
            "expense",
            "Personal Meals",
            true,
        ),
        (
            19,
            "personal",
            None,
            Some(USER_BOSCO),
            "expense",
            "Mobile Airtime",
            true,
        ),
        (
            20,
            "personal",
            None,
            Some(USER_BOSCO),
            "expense",
            "Gym & Wellness",
            true,
        ),
        (
            21,
            "personal",
            None,
            Some(USER_DIANE),
            "income",
            "Tailoring Shop",
            true,
        ),
        (
            22,
            "personal",
            None,
            Some(USER_DIANE),
            "expense",
            "Salon & Care",
            true,
        ),
    ];

    entries
        .into_iter()
        .map(
            |(seq, scope_type, family_id, user_id, kind, name, is_active)| DemoCategorySpec {
                id: demo_id(KIND_CATEGORY, seq),
                scope_type,
                family_id,
                user_id,
                kind,
                name,
                is_active,
            },
        )
        .collect()
}

pub(crate) async fn seed_wallets_and_categories(
    tx: &mut Transaction<'_, Postgres>,
    now: DateTime<Utc>,
    wallets: &[DemoWalletSpec],
    balances: &BTreeMap<Uuid, Decimal>,
) -> Result<(usize, usize), SeedError> {
    let mut wallet_count = 0usize;
    for (idx, w) in wallets.iter().enumerate() {
        let balance = balances.get(&w.id).copied().unwrap_or(Decimal::ZERO);
        let created_at = now - Duration::days(60 - (idx as i64) * 2);
        sqlx::query(
            r#"
            INSERT INTO wallets (
                id, scope, user_id, family_id, wallet_type, name, account_number,
                currency, balance, custodian_id, is_active, created_at, updated_at
            )
            VALUES (
                $1, $2::financial_scope, $3, $4, $5::wallet_type, $6, $7,
                $8, $9, $10, TRUE, $11, $12
            )
            ON CONFLICT (id) DO UPDATE SET
                scope = EXCLUDED.scope,
                user_id = EXCLUDED.user_id,
                family_id = EXCLUDED.family_id,
                wallet_type = EXCLUDED.wallet_type,
                name = EXCLUDED.name,
                account_number = EXCLUDED.account_number,
                currency = EXCLUDED.currency,
                balance = EXCLUDED.balance,
                custodian_id = EXCLUDED.custodian_id,
                is_active = TRUE,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(w.id)
        .bind(w.scope)
        .bind(w.user_id)
        .bind(w.family_id)
        .bind(w.wallet_type)
        .bind(w.name)
        .bind(w.account_number)
        .bind(w.currency)
        .bind(balance)
        .bind(w.custodian_id)
        .bind(created_at)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        wallet_count += 1;
    }

    let categories = demo_categories();
    let mut category_count = 0usize;
    for (idx, c) in categories.iter().enumerate() {
        let created_at = now - Duration::days(55 - (idx as i64));
        sqlx::query(
            r#"
            INSERT INTO money_categories (
                id, scope_type, family_id, user_id, kind, name, is_active, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET
                scope_type = EXCLUDED.scope_type,
                family_id = EXCLUDED.family_id,
                user_id = EXCLUDED.user_id,
                kind = EXCLUDED.kind,
                name = EXCLUDED.name,
                is_active = EXCLUDED.is_active
            "#,
        )
        .bind(c.id)
        .bind(c.scope_type)
        .bind(c.family_id)
        .bind(c.user_id)
        .bind(c.kind)
        .bind(c.name)
        .bind(c.is_active)
        .bind(created_at)
        .execute(&mut **tx)
        .await?;
        category_count += 1;
    }

    Ok((wallet_count, category_count))
}
