use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::wallets_categories::{
    DemoWalletSpec, WALLET_F1_BANK, WALLET_F1_CASH, WALLET_F1_DIASPORA, WALLET_F1_MOMO,
    WALLET_F2_CASH, WALLET_F2_MOMO, WALLET_P_BOSCO_BANK, WALLET_P_BOSCO_MOMO, WALLET_P_DIANE_MOMO,
    WALLET_P_ERIC_CASH,
};
use super::{
    FAMILY_ABAHIRE, FAMILY_AMAHORO, KIND_HANDOVER, KIND_TX, KIND_TX_IDEMPOTENCY, SeedError,
    USER_BOSCO, USER_CLARISSE, USER_DIANE, USER_ERIC, demo_id,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoTransactionSpec {
    pub id: Uuid,
    pub idempotency_key: Uuid,
    pub scope: &'static str,
    pub user_id: Uuid,
    pub family_id: Option<Uuid>,
    pub source_wallet_id: Uuid,
    pub destination_wallet_id: Option<Uuid>,
    pub tx_type: &'static str,
    pub amount: i64,
    pub category: &'static str,
    pub description: &'static str,
    pub days_ago: i64,
    pub hours_offset: i64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DemoHandoverSpec {
    pub id: Uuid,
    pub family_id: Uuid,
    pub wallet_id: Uuid,
    pub from_custodian_id: Uuid,
    pub to_custodian_id: Uuid,
    pub amount: i64,
    pub status: &'static str,
    pub notes: &'static str,
    pub initiated_days_ago: i64,
    pub acknowledged_days_ago: Option<i64>,
    pub acknowledged_by: Option<Uuid>,
}

pub(crate) fn demo_transactions() -> Vec<DemoTransactionSpec> {
    #[allow(clippy::type_complexity)]
    let raw: &[(
        u128,
        &str,
        Uuid,
        Option<Uuid>,
        Uuid,
        Option<Uuid>,
        &str,
        i64,
        &str,
        &str,
        i64,
        i64,
    )] = &[
        // Family 1 (>30 days ago for positive opening balance)
        (
            1,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_BANK,
            None,
            "income",
            1_800_000,
            "Salary",
            "October household reserve deposit",
            42,
            9,
        ),
        (
            2,
            "family",
            USER_ERIC,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_DIASPORA,
            None,
            "income",
            750_000,
            "Diaspora Support",
            "October remittance from Eric",
            39,
            14,
        ),
        (
            3,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "income",
            320_000,
            "Rental Income",
            "Kimironko annex monthly rent",
            36,
            11,
        ),
        (
            4,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "expense",
            115_000,
            "Groceries & Market",
            "Kimironko market monthly bulk provisions",
            34,
            16,
        ),
        (
            5,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_BANK,
            Some(WALLET_F1_CASH),
            "custody_handover",
            180_000,
            "Custody Handover",
            "Monthly home cash float handed to Mama Diane",
            33,
            10,
        ),
        // Family 1 (Last 28 days)
        (
            6,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_BANK,
            None,
            "income",
            1_250_000,
            "Salary",
            "November family joint contribution",
            27,
            9,
        ),
        (
            7,
            "family",
            USER_ERIC,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_DIASPORA,
            None,
            "income",
            620_000,
            "Diaspora Support",
            "November family roof and tuition support",
            24,
            15,
        ),
        (
            8,
            "family",
            USER_ERIC,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_DIASPORA,
            Some(WALLET_F1_MOMO),
            "custody_handover",
            320_000,
            "Custody Handover",
            "Disbursed remittance to Mama Diane MoMo wallet",
            23,
            12,
        ),
        (
            9,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "income",
            320_000,
            "Rental Income",
            "Kimironko annex rent payment",
            20,
            10,
        ),
        (
            10,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_BANK,
            None,
            "expense",
            420_000,
            "School Fees",
            "Clarisse Term 1 school tuition installment",
            18,
            8,
        ),
        (
            11,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "expense",
            85_000,
            "Utilities & Water",
            "EUCL electricity tokens and WASAC water bill",
            16,
            13,
        ),
        (
            12,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_CASH,
            None,
            "expense",
            64_000,
            "Groceries & Market",
            "Fresh produce, beans, rice, and cooking oil",
            14,
            17,
        ),
        (
            13,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "expense",
            48_000,
            "Healthcare",
            "Mutuelle and pharmacy prescription refill",
            12,
            11,
        ),
        (
            14,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            Some(WALLET_F1_CASH),
            "custody_handover",
            120_000,
            "Custody Handover",
            "MoMo cash-out into home envelope",
            10,
            14,
        ),
        (
            15,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_BANK,
            None,
            "income",
            280_000,
            "Agribusiness",
            "Rwamagana avocado harvest proceeds",
            8,
            16,
        ),
        (
            16,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_CASH,
            None,
            "expense",
            71_000,
            "Groceries & Market",
            "Weekly household food basket",
            6,
            12,
        ),
        (
            17,
            "family",
            USER_BOSCO,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "expense",
            52_000,
            "Transport & Fuel",
            "Fuel and Kigali city transit card",
            4,
            9,
        ),
        (
            18,
            "family",
            USER_CLARISSE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "expense",
            95_000,
            "Family Events",
            "Advance bakery and cake deposit for Mama Diane birthday",
            2,
            15,
        ),
        (
            19,
            "family",
            USER_DIANE,
            Some(FAMILY_ABAHIRE),
            WALLET_F1_MOMO,
            None,
            "income",
            145_000,
            "Agribusiness",
            "Poultry egg sales week 1",
            1,
            10,
        ),
        // Family 2 (Amahoro, Huye)
        (
            20,
            "family",
            USER_ERIC,
            Some(FAMILY_AMAHORO),
            WALLET_F2_MOMO,
            None,
            "income",
            680_000,
            "Harvest Sales",
            "Huye coffee parchment batch A settlement",
            32,
            10,
        ),
        (
            21,
            "family",
            USER_ERIC,
            Some(FAMILY_AMAHORO),
            WALLET_F2_MOMO,
            Some(WALLET_F2_CASH),
            "custody_handover",
            220_000,
            "Custody Handover",
            "Field labor cash float transferred to Bosco",
            25,
            11,
        ),
        (
            22,
            "family",
            USER_BOSCO,
            Some(FAMILY_AMAHORO),
            WALLET_F2_CASH,
            None,
            "expense",
            95_000,
            "Labor & Tools",
            "Pruning shears and seasonal harvest labor",
            19,
            16,
        ),
        (
            23,
            "family",
            USER_ERIC,
            Some(FAMILY_AMAHORO),
            WALLET_F2_MOMO,
            None,
            "income",
            310_000,
            "Cooperative Dividend",
            "Annual cooperative member payout",
            11,
            14,
        ),
        (
            24,
            "family",
            USER_BOSCO,
            Some(FAMILY_AMAHORO),
            WALLET_F2_MOMO,
            None,
            "expense",
            135_000,
            "Seeds & Fertilizer",
            "Organic compost and NPK bags",
            5,
            9,
        ),
        // Personal (Bosco)
        (
            25,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_BANK,
            None,
            "income",
            950_000,
            "Monthly Salary",
            "October net salary credit",
            35,
            8,
        ),
        (
            26,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_BANK,
            None,
            "income",
            950_000,
            "Monthly Salary",
            "November net salary credit",
            15,
            8,
        ),
        (
            27,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_BANK,
            None,
            "expense",
            240_000,
            "Gym & Wellness",
            "Quarterly fitness club and checkup",
            13,
            18,
        ),
        (
            28,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_MOMO,
            None,
            "income",
            290_000,
            "Consulting",
            "Weekend accounting advisory fee",
            9,
            15,
        ),
        (
            29,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_MOMO,
            None,
            "expense",
            42_000,
            "Personal Meals",
            "Client lunches and coffee meetings",
            7,
            13,
        ),
        (
            30,
            "personal",
            USER_BOSCO,
            None,
            WALLET_P_BOSCO_MOMO,
            None,
            "expense",
            18_000,
            "Mobile Airtime",
            "MTN monthly voice and fiber bundle",
            3,
            11,
        ),
        // Personal (Diane)
        (
            31,
            "personal",
            USER_DIANE,
            None,
            WALLET_P_DIANE_MOMO,
            None,
            "income",
            265_000,
            "Tailoring Shop",
            "Kitenge tailoring orders November",
            21,
            14,
        ),
        (
            32,
            "personal",
            USER_DIANE,
            None,
            WALLET_P_DIANE_MOMO,
            None,
            "expense",
            55_000,
            "Salon & Care",
            "Haircare and personal essentials",
            6,
            16,
        ),
        // Personal (Eric)
        (
            33,
            "personal",
            USER_ERIC,
            None,
            WALLET_P_ERIC_CASH,
            None,
            "income",
            180_000,
            "Travel Allowance",
            "Kigali visit cash reserve",
            17,
            12,
        ),
        (
            34,
            "personal",
            USER_ERIC,
            None,
            WALLET_P_ERIC_CASH,
            None,
            "expense",
            45_000,
            "Transport",
            "Airport shuttle and local transport",
            4,
            17,
        ),
    ];

    raw.iter()
        .map(
            |&(
                seq,
                scope,
                user_id,
                family_id,
                src,
                dst,
                tx_type,
                amount,
                category,
                description,
                days_ago,
                hours_offset,
            )| {
                DemoTransactionSpec {
                    id: demo_id(KIND_TX, seq),
                    idempotency_key: demo_id(KIND_TX_IDEMPOTENCY, seq),
                    scope,
                    user_id,
                    family_id,
                    source_wallet_id: src,
                    destination_wallet_id: dst,
                    tx_type,
                    amount,
                    category,
                    description,
                    days_ago,
                    hours_offset,
                }
            },
        )
        .collect()
}

pub(crate) fn compute_reconciled_balances(
    wallets: &[DemoWalletSpec],
    transactions: &[DemoTransactionSpec],
) -> Result<BTreeMap<Uuid, Decimal>, SeedError> {
    let mut balances: BTreeMap<Uuid, Decimal> =
        wallets.iter().map(|w| (w.id, Decimal::ZERO)).collect();

    for tx in transactions {
        let amt = Decimal::new(tx.amount, 0);
        match tx.tx_type {
            "income" => {
                let bal = balances
                    .get_mut(&tx.source_wallet_id)
                    .ok_or(SeedError::InvalidSeedData("unknown source wallet"))?;
                *bal += amt;
            }
            "expense" => {
                let bal = balances
                    .get_mut(&tx.source_wallet_id)
                    .ok_or(SeedError::InvalidSeedData("unknown source wallet"))?;
                *bal -= amt;
            }
            "custody_handover" => {
                let dest_id = tx
                    .destination_wallet_id
                    .ok_or(SeedError::InvalidSeedData("handover missing destination"))?;
                let src_bal = balances
                    .get_mut(&tx.source_wallet_id)
                    .ok_or(SeedError::InvalidSeedData("unknown source wallet"))?;
                *src_bal -= amt;
                let dst_bal = balances
                    .get_mut(&dest_id)
                    .ok_or(SeedError::InvalidSeedData("unknown destination wallet"))?;
                *dst_bal += amt;
            }
            _ => return Err(SeedError::InvalidSeedData("unsupported tx_type")),
        }
    }

    for bal in balances.values() {
        if *bal < Decimal::ZERO {
            return Err(SeedError::InvalidSeedData(
                "seeded wallet reconciled to negative balance",
            ));
        }
    }

    Ok(balances)
}

pub(crate) fn demo_handovers() -> Vec<DemoHandoverSpec> {
    vec![
        DemoHandoverSpec {
            id: demo_id(KIND_HANDOVER, 1),
            family_id: FAMILY_ABAHIRE,
            wallet_id: WALLET_F1_CASH,
            from_custodian_id: USER_BOSCO,
            to_custodian_id: USER_DIANE,
            amount: 180_000,
            status: "confirmed",
            notes: "Monthly home cash float handed to Mama Diane",
            initiated_days_ago: 33,
            acknowledged_days_ago: Some(33),
            acknowledged_by: Some(USER_DIANE),
        },
        DemoHandoverSpec {
            id: demo_id(KIND_HANDOVER, 2),
            family_id: FAMILY_ABAHIRE,
            wallet_id: WALLET_F1_MOMO,
            from_custodian_id: USER_ERIC,
            to_custodian_id: USER_DIANE,
            amount: 320_000,
            status: "confirmed",
            notes: "Diaspora remittance settled into Mama Diane MoMo wallet",
            initiated_days_ago: 23,
            acknowledged_days_ago: Some(23),
            acknowledged_by: Some(USER_DIANE),
        },
        DemoHandoverSpec {
            id: demo_id(KIND_HANDOVER, 3),
            family_id: FAMILY_ABAHIRE,
            wallet_id: WALLET_F1_BANK,
            from_custodian_id: USER_BOSCO,
            to_custodian_id: USER_ERIC,
            amount: 150_000,
            status: "pending",
            notes: "Pending custody review for roofing materials deposit",
            initiated_days_ago: 1,
            acknowledged_days_ago: None,
            acknowledged_by: None,
        },
        DemoHandoverSpec {
            id: demo_id(KIND_HANDOVER, 4),
            family_id: FAMILY_ABAHIRE,
            wallet_id: WALLET_F1_CASH,
            from_custodian_id: USER_DIANE,
            to_custodian_id: USER_BOSCO,
            amount: 40_000,
            status: "rejected",
            notes: "Returned duplicate request for petty cash count",
            initiated_days_ago: 18,
            acknowledged_days_ago: Some(17),
            acknowledged_by: Some(USER_BOSCO),
        },
        DemoHandoverSpec {
            id: demo_id(KIND_HANDOVER, 5),
            family_id: FAMILY_AMAHORO,
            wallet_id: WALLET_F2_MOMO,
            from_custodian_id: USER_ERIC,
            to_custodian_id: USER_BOSCO,
            amount: 75_000,
            status: "cancelled",
            notes: "Cancelled after paying fertilizer supplier directly",
            initiated_days_ago: 9,
            acknowledged_days_ago: None,
            acknowledged_by: None,
        },
    ]
}

pub(crate) async fn seed_transactions_and_handovers(
    tx: &mut Transaction<'_, Postgres>,
    now: DateTime<Utc>,
    transactions: &[DemoTransactionSpec],
) -> Result<(usize, usize), SeedError> {
    let mut tx_count = 0usize;
    for t_spec in transactions {
        let tx_date = (now - Duration::days(t_spec.days_ago))
            .date_naive()
            .and_hms_opt(t_spec.hours_offset as u32, 15, 0)
            .map(|naive| naive.and_utc())
            .unwrap_or(now - Duration::days(t_spec.days_ago));
        let amount = Decimal::new(t_spec.amount, 0);

        sqlx::query(
            r#"
            INSERT INTO transactions (
                id, scope, user_id, family_id, source_wallet_id, destination_wallet_id,
                tx_type, amount, currency, category, description, receipt_url,
                idempotency_key, tx_date, created_at
            )
            VALUES (
                $1, $2::financial_scope, $3, $4, $5, $6,
                $7::transaction_type, $8, 'RWF', $9, $10, NULL,
                $11, $12, $12
            )
            ON CONFLICT (id) DO UPDATE SET
                scope = EXCLUDED.scope,
                user_id = EXCLUDED.user_id,
                family_id = EXCLUDED.family_id,
                source_wallet_id = EXCLUDED.source_wallet_id,
                destination_wallet_id = EXCLUDED.destination_wallet_id,
                tx_type = EXCLUDED.tx_type,
                amount = EXCLUDED.amount,
                category = EXCLUDED.category,
                description = EXCLUDED.description,
                idempotency_key = EXCLUDED.idempotency_key,
                tx_date = EXCLUDED.tx_date
            "#,
        )
        .bind(t_spec.id)
        .bind(t_spec.scope)
        .bind(t_spec.user_id)
        .bind(t_spec.family_id)
        .bind(t_spec.source_wallet_id)
        .bind(t_spec.destination_wallet_id)
        .bind(t_spec.tx_type)
        .bind(amount)
        .bind(t_spec.category)
        .bind(t_spec.description)
        .bind(t_spec.idempotency_key)
        .bind(tx_date)
        .execute(&mut **tx)
        .await?;
        tx_count += 1;
    }

    let handovers = demo_handovers();
    let mut handover_count = 0usize;
    for h in handovers {
        let initiated_at = now - Duration::days(h.initiated_days_ago);
        let acknowledged_at = h.acknowledged_days_ago.map(|d| now - Duration::days(d));
        let amount = Decimal::new(h.amount, 0);
        sqlx::query(
            r#"
            INSERT INTO custody_handovers (
                id, family_id, wallet_id, from_custodian_id, to_custodian_id,
                amount, currency, status, notes, initiated_at,
                acknowledged_at, acknowledged_by, created_at, updated_at
            )
            VALUES (
                $1, $2, $3, $4, $5,
                $6, 'RWF', $7::handover_status, $8, $9,
                $10, $11, $9, $12
            )
            ON CONFLICT (id) DO UPDATE SET
                family_id = EXCLUDED.family_id,
                wallet_id = EXCLUDED.wallet_id,
                from_custodian_id = EXCLUDED.from_custodian_id,
                to_custodian_id = EXCLUDED.to_custodian_id,
                amount = EXCLUDED.amount,
                status = EXCLUDED.status,
                notes = EXCLUDED.notes,
                acknowledged_at = EXCLUDED.acknowledged_at,
                acknowledged_by = EXCLUDED.acknowledged_by,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(h.id)
        .bind(h.family_id)
        .bind(h.wallet_id)
        .bind(h.from_custodian_id)
        .bind(h.to_custodian_id)
        .bind(amount)
        .bind(h.status)
        .bind(h.notes)
        .bind(initiated_at)
        .bind(acknowledged_at)
        .bind(h.acknowledged_by)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        handover_count += 1;
    }

    Ok((tx_count, handover_count))
}
