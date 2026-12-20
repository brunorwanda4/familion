use super::*;
use chrono::TimeZone;
use umuryango_core_domain::models::{
    FamilyRole, LoanDirection, LoanStatus, ProjectItemKind, ProjectStatus, Transaction,
    TransactionType, Wallet, WalletChannel,
};

fn utc_dt(y: i32, m: u32, d: u32, h: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
}

fn make_wallet(
    id: Uuid,
    scope: LedgerScope,
    name: &str,
    balance: i64,
    custodian: Option<Uuid>,
) -> Wallet {
    Wallet {
        id,
        scope,
        channel: WalletChannel::MobileMoney,
        name: name.to_string(),
        account_number: None,
        currency: "RWF".to_string(),
        balance: Decimal::from(balance),
        custodian_id: custodian,
        is_active: true,
        created_at: utc_dt(2026, 1, 1, 8),
        updated_at: utc_dt(2026, 12, 1, 8),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_tx(
    scope: LedgerScope,
    wallet_id: Uuid,
    dest_id: Option<Uuid>,
    tx_type: TransactionType,
    amount: i64,
    category: &str,
    actor: Uuid,
    dt: DateTime<Utc>,
) -> Transaction {
    Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: wallet_id,
        destination_wallet_id: dest_id,
        tx_type,
        amount: Decimal::from(amount),
        currency: "RWF".to_string(),
        category: category.to_string(),
        description: Some(format!("{category} entry")),
        authorized_by: actor,
        paid_to: None,
        tx_date: dt,
        created_at: dt,
    }
}

#[test]
fn handovers_excluded_from_income_expense_and_categories_but_audited() {
    let user_id = Uuid::new_v4();
    let fam_id = Uuid::new_v4();
    let scope = LedgerScope::Family { family_id: fam_id };
    let w1 = Uuid::new_v4();
    let w2 = Uuid::new_v4();
    let now = utc_dt(2026, 11, 20, 12);

    let mut state = AppState::new(user_id, "Papa".to_string());
    state.active_scope = scope;
    state.active_family_id = Some(fam_id);
    state.active_family_name = Some("Mugisha Family".to_string());
    state.report_period = ReportPeriod::Month;
    state.report_anchor_date = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
    state.wallets = vec![
        make_wallet(w1, scope, "BK Account", 700_000, Some(user_id)),
        make_wallet(w2, scope, "Mom Cash", 300_000, Some(user_id)),
    ];
    state.transactions = vec![
        make_tx(
            scope,
            w1,
            None,
            TransactionType::Income,
            600_000,
            "Salary",
            user_id,
            utc_dt(2026, 11, 2, 9),
        ),
        make_tx(
            scope,
            w1,
            Some(w2),
            TransactionType::Handover,
            250_000,
            "Handover",
            user_id,
            utc_dt(2026, 11, 5, 10),
        ),
        make_tx(
            scope,
            w2,
            None,
            TransactionType::Expense,
            150_000,
            "Food",
            user_id,
            utc_dt(2026, 11, 10, 14),
        ),
    ];

    let snap = ReportSnapshot::compute(&state, now);
    assert_eq!(snap.metrics.external_income, Decimal::from(600_000));
    assert_eq!(snap.metrics.expenses, Decimal::from(150_000));
    assert_eq!(snap.metrics.net_cash_flow, Decimal::from(450_000));
    assert_eq!(snap.metrics.handover_audit_total, Decimal::from(250_000));
    assert_eq!(snap.metrics.handover_count, 1);
    assert_eq!(snap.metrics.closing_balance, Decimal::from(1_000_000));
    assert_eq!(snap.metrics.opening_balance, Decimal::from(550_000));
    assert_eq!(snap.month.expense_categories.len(), 1);
    assert_eq!(snap.month.expense_categories[0].name, "Food");
}

#[test]
fn personal_scope_strictly_isolates_family_data() {
    let user_id = Uuid::new_v4();
    let fam_id = Uuid::new_v4();
    let personal = LedgerScope::Personal { user_id };
    let family = LedgerScope::Family { family_id: fam_id };
    let pw = Uuid::new_v4();
    let fw = Uuid::new_v4();
    let now = utc_dt(2026, 11, 20, 12);

    let mut state = AppState::new(user_id, "Alice".to_string());
    state.active_scope = personal;
    state.active_family_name = Some("Secret Family".to_string());
    state.report_period = ReportPeriod::All;
    state.report_anchor_date = now.date_naive();

    // Mix personal and stale family items intentionally to verify strict isolation
    state.wallets = vec![
        make_wallet(pw, personal, "Personal MoMo", 120_000, Some(user_id)),
        make_wallet(fw, family, "Family Treasury", 9_999_999, Some(user_id)),
    ];
    state.transactions = vec![
        make_tx(
            personal,
            pw,
            None,
            TransactionType::Income,
            100_000,
            "Freelance",
            user_id,
            utc_dt(2026, 11, 1, 8),
        ),
        make_tx(
            family,
            fw,
            None,
            TransactionType::Income,
            5_000_000,
            "Family Rent",
            user_id,
            utc_dt(2026, 11, 2, 8),
        ),
    ];
    state.family_members = vec![FamilyMemberView {
        id: Uuid::new_v4(),
        family_id: fam_id,
        user_id: Uuid::new_v4(),
        full_name: "Cousin Bob".to_string(),
        avatar_url: None,
        birth_date: None,
        phone: "0788000000".to_string(),
        display_name: None,
        role: FamilyRole::Custodian,
        relationship_role: None,
        is_active: true,
        joined_at: now,
    }];

    let snap = ReportSnapshot::compute(&state, now);
    assert!(!snap.is_family);
    assert_eq!(snap.wallets.len(), 1);
    assert_eq!(snap.wallets[0].name, "Personal MoMo");
    assert_eq!(snap.metrics.external_income, Decimal::from(100_000));
    assert_eq!(snap.all.liquid_wallets, Decimal::from(120_000));
    assert!(snap.all.members.is_empty());
    assert!(snap.all.family_name.is_none());
}

#[test]
fn velocity_reconciliation_and_all_time_net_worth_math() {
    let user_id = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id };
    let w = Uuid::new_v4();
    // Current date is Nov 30, viewing Oct 2026 (completed 31-day month)
    let now = utc_dt(2026, 11, 30, 10);

    let mut state = AppState::new(user_id, "Bruno".to_string());
    state.active_scope = scope;
    state.report_period = ReportPeriod::Month;
    state.report_anchor_date = NaiveDate::from_ymd_opt(2026, 10, 15).unwrap();
    state.wallets = vec![make_wallet(w, scope, "Main", 800_000, Some(user_id))];
    state.transactions = vec![
        // Oct 2026: +310,000 income, -62,000 expense -> net +248,000
        make_tx(
            scope,
            w,
            None,
            TransactionType::Income,
            310_000,
            "Salary",
            user_id,
            utc_dt(2026, 10, 5, 9),
        ),
        make_tx(
            scope,
            w,
            None,
            TransactionType::Expense,
            62_000,
            "Transport",
            user_id,
            utc_dt(2026, 10, 12, 9),
        ),
        // Nov 2026 (post window): +200,000 income
        make_tx(
            scope,
            w,
            None,
            TransactionType::Income,
            200_000,
            "Bonus",
            user_id,
            utc_dt(2026, 11, 4, 9),
        ),
    ];
    state.projects = vec![Project {
        id: Uuid::new_v4(),
        scope,
        name: "Land Fund".to_string(),
        description: None,
        item_kind: ProjectItemKind::Savings,
        connect_to_savings: true,
        linked_wallet_id: Some(w),
        assigned_to: Some(user_id),
        is_completed: false,
        target_amount: Decimal::from(2_000_000),
        allocated_amount: Decimal::from(500_000),
        status: ProjectStatus::InProgress,
        start_date: None,
        target_end_date: None,
        target_time: None,
        created_by: user_id,
        created_at: now,
        updated_at: now,
    }];
    state.loans = vec![
        Loan {
            id: Uuid::new_v4(),
            scope,
            counterparty_name: "Jean".to_string(),
            principal_amount: Decimal::from(200_000),
            balance_remaining: Decimal::from(150_000),
            interest_rate: Decimal::ZERO,
            due_date: None,
            direction: LoanDirection::Lent,
            status: LoanStatus::Active,
            notes: None,
            created_at: now,
            updated_at: now,
        },
        Loan {
            id: Uuid::new_v4(),
            scope,
            counterparty_name: "SACCO".to_string(),
            principal_amount: Decimal::from(300_000),
            balance_remaining: Decimal::from(100_000),
            interest_rate: Decimal::ZERO,
            due_date: None,
            direction: LoanDirection::Borrowed,
            status: LoanStatus::Active,
            notes: None,
            created_at: now,
            updated_at: now,
        },
    ];

    let snap = ReportSnapshot::compute(&state, now);
    // Closing as of Oct 31 = 800,000 - 200,000 = 600,000
    assert_eq!(snap.metrics.closing_balance, Decimal::from(600_000));
    // Opening as of Oct 1 = 600,000 - 248,000 = 352,000
    assert_eq!(snap.metrics.opening_balance, Decimal::from(352_000));
    // Velocity over 31 days: 310,000 / 31 = 10,000 per day
    assert_eq!(snap.metrics.income_velocity.per_day, Decimal::from(10_000));
    assert_eq!(snap.metrics.income_velocity.per_week, Decimal::from(70_000));
    assert_eq!(snap.metrics.expense_velocity.per_day, Decimal::from(2_000));
    assert_eq!(snap.metrics.savings_rate_pct, 80.0);

    // Net worth = 800,000 + 500,000 + 150,000 - 100,000 = 1,350,000
    assert_eq!(snap.all.true_net_worth, Decimal::from(1_350_000));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn compute_with_db_loads_full_history_beyond_100_rows() {
    let db = LocalDatabase::open_in_memory().unwrap();
    let repo = CacheRepository::new(&db);
    let user_id = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id };
    let w = Uuid::new_v4();
    let now = utc_dt(2026, 12, 1, 10);

    repo.upsert_wallet(&make_wallet(w, scope, "Vault", 500_000, Some(user_id)))
        .unwrap();

    for i in 0..125 {
        let day = (i % 28) + 1;
        let month = ((i / 28) % 12) + 1;
        let tx = make_tx(
            scope,
            w,
            None,
            TransactionType::Expense,
            1_000,
            "Groceries",
            user_id,
            utc_dt(2026, month as u32, day as u32, 9),
        );
        repo.save_transaction(&tx).unwrap();
    }

    let mut state = AppState::new(user_id, "Tester".to_string());
    state.active_scope = scope;
    state.report_period = ReportPeriod::Year;
    state.report_anchor_date = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();

    let snap = ReportSnapshot::compute_with_db(&state, &db, now);
    assert_eq!(snap.metrics.expense_tx_count, 125);
    assert_eq!(snap.metrics.expenses, Decimal::from(125_000));
}
