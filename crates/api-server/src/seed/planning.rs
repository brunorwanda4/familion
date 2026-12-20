use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::wallets_categories::{
    WALLET_F1_BANK, WALLET_F1_DIASPORA, WALLET_F1_MOMO, WALLET_F2_MOMO, WALLET_P_BOSCO_BANK,
};
use super::{
    FAMILY_ABAHIRE, FAMILY_AMAHORO, KIND_LOAN, KIND_PLAN, KIND_PROJECT, SeedError, USER_BOSCO,
    USER_CLARISSE, USER_DIANE, USER_ERIC, demo_id,
};

#[derive(Debug, Default)]
pub(crate) struct PlanningSeedCounts {
    pub projects: usize,
    pub loans: usize,
    pub future_plans: usize,
}

pub(crate) async fn seed_planning_data(
    tx: &mut Transaction<'_, Postgres>,
    now: DateTime<Utc>,
) -> Result<PlanningSeedCounts, SeedError> {
    let today = now.date_naive();
    let mut counts = PlanningSeedCounts::default();

    #[allow(clippy::type_complexity)]
    let project_specs: &[(
        u128,
        &str,
        Option<Uuid>,
        Uuid,
        &str,
        &str,
        &str,
        bool,
        Option<Uuid>,
        Option<Uuid>,
        bool,
        i64,
        i64,
        &str,
        i64,
        i64,
        Option<&str>,
    )] = &[
        (
            1,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Kigali Roof Renovation",
            "Replace iron sheets and add rain harvesting gutters on main house.",
            "savings",
            true,
            Some(WALLET_F1_BANK),
            Some(USER_BOSCO),
            false,
            3_500_000,
            1_850_000,
            "in_progress",
            -45,
            60,
            None,
        ),
        (
            2,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_DIANE,
            "Emergency Medical Reserve",
            "Dedicated cushion for mutuelle, dental, and clinic visits.",
            "savings",
            true,
            Some(WALLET_F1_MOMO),
            Some(USER_DIANE),
            false,
            1_000_000,
            650_000,
            "in_progress",
            -30,
            90,
            None,
        ),
        (
            3,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Solar Inverter Installation",
            "Hybrid 3kW inverter and lithium backup installation completed.",
            "savings",
            true,
            Some(WALLET_F1_BANK),
            Some(USER_BOSCO),
            true,
            900_000,
            900_000,
            "completed",
            -80,
            -10,
            None,
        ),
        (
            4,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_ERIC,
            "Nyamata Plot Downpayment",
            "Paused while roof renovation finishes first.",
            "savings",
            true,
            Some(WALLET_F1_DIASPORA),
            Some(USER_ERIC),
            false,
            6_000_000,
            1_200_000,
            "paused",
            -60,
            240,
            None,
        ),
        (
            5,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_CLARISSE,
            "Mama Diane Birthday Dinner",
            "Family dinner celebration at home with cake and grandparents.",
            "event",
            true,
            Some(WALLET_F1_MOMO),
            Some(USER_CLARISSE),
            false,
            250_000,
            180_000,
            "in_progress",
            -7,
            3,
            Some("18:30"),
        ),
        (
            6,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Umuganda and Sunday Lunch",
            "Monthly family planning review over Sunday lunch.",
            "event",
            false,
            None,
            Some(USER_BOSCO),
            false,
            0,
            0,
            "planning",
            0,
            10,
            Some("12:30"),
        ),
        (
            7,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_DIANE,
            "Pay Term 1 School Tuition",
            "Confirm bank slip with bursar before Monday deadline.",
            "task",
            false,
            None,
            Some(USER_DIANE),
            false,
            0,
            0,
            "in_progress",
            -2,
            5,
            Some("09:00"),
        ),
        (
            8,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Submit RRA Land Tax Receipt",
            "Annual Kigali parcel lease tax filing and receipt archive.",
            "task",
            false,
            None,
            Some(USER_BOSCO),
            true,
            0,
            0,
            "completed",
            -10,
            -2,
            Some("14:00"),
        ),
        (
            9,
            "family",
            Some(FAMILY_AMAHORO),
            USER_ERIC,
            "Coffee Drying Tables",
            "Raised mesh tables for Huye cooperative harvest quality.",
            "savings",
            true,
            Some(WALLET_F2_MOMO),
            Some(USER_ERIC),
            false,
            1_200_000,
            420_000,
            "in_progress",
            -20,
            45,
            None,
        ),
        (
            10,
            "personal",
            None,
            USER_BOSCO,
            "Laptop Upgrade Fund",
            "Workstation upgrade for consulting and accounting software.",
            "savings",
            true,
            Some(WALLET_P_BOSCO_BANK),
            Some(USER_BOSCO),
            false,
            1_400_000,
            800_000,
            "in_progress",
            -35,
            40,
            None,
        ),
        (
            11,
            "personal",
            None,
            USER_BOSCO,
            "Renew Car Insurance",
            "Renew comprehensive vehicle policy and technical inspection.",
            "task",
            false,
            None,
            Some(USER_BOSCO),
            false,
            0,
            0,
            "planning",
            0,
            12,
            Some("10:30"),
        ),
    ];

    for &(
        seq,
        scope,
        family_id,
        user_id,
        name,
        desc,
        kind,
        connect,
        wallet_id,
        assigned_to,
        done,
        target,
        alloc,
        status,
        start_off,
        end_off,
        time,
    ) in project_specs
    {
        sqlx::query(
            r#"
            INSERT INTO projects (
                id, scope, family_id, user_id, name, description, item_kind,
                connect_to_savings, linked_wallet_id, assigned_to, is_completed,
                target_amount, allocated_amount, status, start_date, target_end_date,
                target_time, created_by, created_at, updated_at
            )
            VALUES (
                $1, $2::financial_scope, $3, $4, $5, $6, $7::project_item_kind,
                $8, $9, $10, $11,
                $12, $13, $14::project_status, $15, $16,
                $17, $4, $18, $19
            )
            ON CONFLICT (id) DO UPDATE SET
                scope = EXCLUDED.scope,
                family_id = EXCLUDED.family_id,
                user_id = EXCLUDED.user_id,
                name = EXCLUDED.name,
                description = EXCLUDED.description,
                item_kind = EXCLUDED.item_kind,
                connect_to_savings = EXCLUDED.connect_to_savings,
                linked_wallet_id = EXCLUDED.linked_wallet_id,
                assigned_to = EXCLUDED.assigned_to,
                is_completed = EXCLUDED.is_completed,
                target_amount = EXCLUDED.target_amount,
                allocated_amount = EXCLUDED.allocated_amount,
                status = EXCLUDED.status,
                start_date = EXCLUDED.start_date,
                target_end_date = EXCLUDED.target_end_date,
                target_time = EXCLUDED.target_time,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(demo_id(KIND_PROJECT, seq))
        .bind(scope)
        .bind(family_id)
        .bind(user_id)
        .bind(name)
        .bind(desc)
        .bind(kind)
        .bind(connect)
        .bind(wallet_id)
        .bind(assigned_to)
        .bind(done)
        .bind(Decimal::new(target, 0))
        .bind(Decimal::new(alloc, 0))
        .bind(status)
        .bind(today + Duration::days(start_off))
        .bind(today + Duration::days(end_off))
        .bind(time)
        .bind(now - Duration::days(30))
        .bind(now)
        .execute(&mut **tx)
        .await?;
        counts.projects += 1;
    }

    let loan_specs = [
        (
            1u128,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Uncle Jean Paul Nkurunziza",
            300_000i64,
            150_000i64,
            0i64,
            45i64,
            "given",
            "active",
            "Water pump repair bridge support; half repaid via MoMo.",
        ),
        (
            2,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Bank of Kigali Home Top-Up",
            1_200_000,
            750_000,
            1150,
            180,
            "taken",
            "active",
            "Roof and solar upgrade facility at 11.50% annual rate.",
        ),
        (
            3,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_DIANE,
            "Aunt Vestine Mukeshimana",
            180_000,
            0,
            0,
            -15,
            "given",
            "repaid",
            "Short-term school uniform advance, repaid in full.",
        ),
        (
            4,
            "family",
            Some(FAMILY_AMAHORO),
            USER_ERIC,
            "Huye Agri-Coop Seed Credit",
            400_000,
            220_000,
            500,
            60,
            "taken",
            "active",
            "Seasonal fertilizer input credit at 5.00%.",
        ),
        (
            5,
            "family",
            Some(FAMILY_AMAHORO),
            USER_ERIC,
            "Former Transport Contractor",
            85_000,
            85_000,
            0,
            -90,
            "given",
            "defaulted",
            "Unsettled crate advance written to defaulted watch list.",
        ),
        (
            6,
            "personal",
            None,
            USER_BOSCO,
            "Colleague Samuel Habineza",
            100_000,
            40_000,
            0,
            20,
            "given",
            "active",
            "Personal emergency loan; next installment due end of month.",
        ),
    ];

    for (
        seq,
        scope,
        family_id,
        user_id,
        counterparty,
        principal,
        remaining,
        rate_bps,
        due_off,
        loan_type,
        status,
        notes,
    ) in loan_specs
    {
        sqlx::query(
            r#"
            INSERT INTO loans (
                id, scope, family_id, user_id, counterparty_name, principal_amount,
                balance_remaining, interest_rate, due_date, loan_type, status,
                notes, created_at, updated_at
            )
            VALUES (
                $1, $2::financial_scope, $3, $4, $5, $6,
                $7, $8, $9, $10::loan_type, $11::loan_status,
                $12, $13, $14
            )
            ON CONFLICT (id) DO UPDATE SET
                scope = EXCLUDED.scope,
                family_id = EXCLUDED.family_id,
                user_id = EXCLUDED.user_id,
                counterparty_name = EXCLUDED.counterparty_name,
                principal_amount = EXCLUDED.principal_amount,
                balance_remaining = EXCLUDED.balance_remaining,
                interest_rate = EXCLUDED.interest_rate,
                due_date = EXCLUDED.due_date,
                loan_type = EXCLUDED.loan_type,
                status = EXCLUDED.status,
                notes = EXCLUDED.notes,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(demo_id(KIND_LOAN, seq))
        .bind(scope)
        .bind(family_id)
        .bind(user_id)
        .bind(counterparty)
        .bind(Decimal::new(principal, 0))
        .bind(Decimal::new(remaining, 0))
        .bind(Decimal::new(rate_bps, 2))
        .bind(today + Duration::days(due_off))
        .bind(loan_type)
        .bind(status)
        .bind(notes)
        .bind(now - Duration::days(40))
        .bind(now)
        .execute(&mut **tx)
        .await?;
        counts.loans += 1;
    }

    let plan_specs = [
        (
            1u128,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "University Tuition Reserve (Clarisse)",
            "Save ahead for first year engineering tuition and laptop.",
            4_500_000i64,
            300i64,
            false,
        ),
        (
            2,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_DIANE,
            "Family Greenhouse and Drip Kit",
            "Backyard vegetable greenhouse for steady kitchen savings.",
            2_200_000,
            150,
            false,
        ),
        (
            3,
            "family",
            Some(FAMILY_ABAHIRE),
            USER_BOSCO,
            "Solar Backup Battery Phase 1",
            "Initial battery bank and surge protection completed.",
            850_000,
            -20,
            true,
        ),
        (
            4,
            "family",
            Some(FAMILY_AMAHORO),
            USER_ERIC,
            "Solar Maize and Coffee Dryer",
            "Cooperative drying shed expansion in Huye.",
            1_800_000,
            210,
            false,
        ),
        (
            5,
            "personal",
            None,
            USER_BOSCO,
            "CPA Rwanda Exam Module",
            "Exam registration and revision materials.",
            650_000,
            90,
            false,
        ),
        (
            6,
            "personal",
            None,
            USER_DIANE,
            "Industrial Embroidery Machine",
            "Expand Diane tailoring shop output.",
            950_000,
            120,
            false,
        ),
    ];

    for (seq, scope, family_id, user_id, title, description, cost, target_off, is_achieved) in
        plan_specs
    {
        sqlx::query(
            r#"
            INSERT INTO future_plans (
                id, scope, family_id, user_id, title, description,
                estimated_cost, target_date, is_achieved, created_at, updated_at
            )
            VALUES ($1, $2::financial_scope, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            ON CONFLICT (id) DO UPDATE SET
                scope = EXCLUDED.scope,
                family_id = EXCLUDED.family_id,
                user_id = EXCLUDED.user_id,
                title = EXCLUDED.title,
                description = EXCLUDED.description,
                estimated_cost = EXCLUDED.estimated_cost,
                target_date = EXCLUDED.target_date,
                is_achieved = EXCLUDED.is_achieved,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(demo_id(KIND_PLAN, seq))
        .bind(scope)
        .bind(family_id)
        .bind(user_id)
        .bind(title)
        .bind(description)
        .bind(Decimal::new(cost, 0))
        .bind(today + Duration::days(target_off))
        .bind(is_achieved)
        .bind(now - Duration::days(25))
        .bind(now)
        .execute(&mut **tx)
        .await?;
        counts.future_plans += 1;
    }

    Ok(counts)
}
