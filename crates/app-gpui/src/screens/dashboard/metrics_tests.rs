use super::*;
use chrono::TimeZone;
use umuryango_core_domain::models::{
    FamilyJoinRequestView, FamilyMemberView, FamilyWithRole, FuturePlan, Loan, PendingFamilyInvite,
    Project, ProjectItemKind, Wallet,
};
use umuryango_core_domain::scope::LedgerScope;
use uuid::Uuid;

fn utc_ymd(year: i32, month: u32, day: u32) -> DateTime<Utc> {
    let date = NaiveDate::from_ymd_opt(year, month, day).expect("valid test date");
    Utc.from_utc_datetime(&date.and_hms_opt(12, 0, 0).expect("valid test time"))
}

#[test]
fn layout_tiers_adapt_to_content_width() {
    assert_eq!(
        DashboardLayoutTier::from_content_width(1200.0),
        DashboardLayoutTier::Wide
    );
    assert!(!DashboardLayoutTier::Wide.is_mobile());
    assert_eq!(
        DashboardLayoutTier::from_content_width(820.0),
        DashboardLayoutTier::Medium
    );
    assert!(!DashboardLayoutTier::Medium.is_mobile());
    assert_eq!(
        DashboardLayoutTier::from_content_width(500.0),
        DashboardLayoutTier::Compact
    );
    assert!(DashboardLayoutTier::Compact.is_mobile());
    assert_eq!(
        DashboardLayoutTier::from_content_width(360.0),
        DashboardLayoutTier::NarrowMobile
    );
    assert!(DashboardLayoutTier::NarrowMobile.is_mobile());
}

#[test]
fn family_snapshot_computes_weekly_bars_categories_loans_goals_and_members() {
    let family_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();
    let member_two_id = Uuid::new_v4();
    let requester_id = Uuid::new_v4();
    let scope = LedgerScope::Family { family_id };
    let now = utc_ymd(2026, 11, 29);

    let bk_id = Uuid::new_v4();
    let mut state = AppState {
        user_id: actor_id,
        user_name: "Bruno Rwanda".to_string(),
        active_scope: scope,
        active_role: FamilyRole::Head,
        locale: Locale::En,
        is_authenticated: true,
        ..Default::default()
    };

    state.wallets.push(Wallet {
        id: bk_id,
        scope,
        channel: WalletChannel::Bank,
        name: "Bank of Kigali".to_string(),
        account_number: None,
        currency: "RWF".to_string(),
        balance: Decimal::from(1_240_000),
        custodian_id: Some(actor_id),
        is_active: true,
        created_at: now,
        updated_at: now,
    });

    // Week 1 income (580k) + Week 2 expense (180k) + Week 3 expense (45k)
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: bk_id,
        destination_wallet_id: None,
        tx_type: TransactionType::Income,
        amount: Decimal::from(580_000),
        currency: "RWF".to_string(),
        category: "Salary".to_string(),
        description: Some("November Retainer".to_string()),
        authorized_by: actor_id,
        paid_to: None,
        tx_date: utc_ymd(2026, 11, 3),
        created_at: now,
    });
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: bk_id,
        destination_wallet_id: None,
        tx_type: TransactionType::Expense,
        amount: Decimal::from(180_000),
        currency: "RWF".to_string(),
        category: "Rent".to_string(),
        description: None,
        authorized_by: actor_id,
        paid_to: None,
        tx_date: utc_ymd(2026, 11, 10),
        created_at: now,
    });
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: bk_id,
        destination_wallet_id: None,
        tx_type: TransactionType::Expense,
        amount: Decimal::from(45_000),
        currency: "RWF".to_string(),
        category: "Airtime/Data".to_string(),
        description: None,
        authorized_by: actor_id,
        paid_to: None,
        tx_date: utc_ymd(2026, 11, 18),
        created_at: now,
    });

    state.loans.push(Loan {
        id: Uuid::new_v4(),
        scope,
        counterparty_name: "Jean".to_string(),
        principal_amount: Decimal::from(200_000),
        balance_remaining: Decimal::from(185_000),
        interest_rate: Decimal::ZERO,
        due_date: NaiveDate::from_ymd_opt(2026, 12, 5),
        direction: LoanDirection::Lent,
        status: LoanStatus::Active,
        notes: None,
        created_at: now,
        updated_at: now,
    });
    state.loans.push(Loan {
        id: Uuid::new_v4(),
        scope,
        counterparty_name: "Coop".to_string(),
        principal_amount: Decimal::from(100_000),
        balance_remaining: Decimal::from(75_000),
        interest_rate: Decimal::ZERO,
        due_date: NaiveDate::from_ymd_opt(2026, 12, 8),
        direction: LoanDirection::Borrowed,
        status: LoanStatus::Active,
        notes: None,
        created_at: now,
        updated_at: now,
    });

    state.future_plans.push(FuturePlan {
        id: Uuid::new_v4(),
        scope,
        title: "Long time savings".to_string(),
        description: None,
        estimated_cost: Decimal::from(8_000_000),
        target_date: None,
        is_achieved: false,
        created_at: now,
        updated_at: now,
    });
    state.projects.push(Project {
        id: Uuid::new_v4(),
        scope,
        item_kind: ProjectItemKind::Savings,
        connect_to_savings: true,
        linked_wallet_id: None,
        name: "Household Emergency Reserve".to_string(),
        description: None,
        target_amount: Decimal::from(1_200_000),
        allocated_amount: Decimal::from(900_000),
        status: ProjectStatus::InProgress,
        start_date: None,
        target_end_date: NaiveDate::from_ymd_opt(2027, 3, 1),
        target_time: None,
        assigned_to: None,
        is_completed: false,
        created_by: actor_id,
        created_at: now,
        updated_at: now,
    });

    state.family_members.push(FamilyMemberView {
        id: Uuid::new_v4(),
        family_id,
        user_id: actor_id,
        full_name: "Bruno Rwanda".to_string(),
        avatar_url: None,
        birth_date: None,
        phone: "+250781419525".to_string(),
        display_name: None,
        role: FamilyRole::Head,
        relationship_role: Some("father".to_string()),
        is_active: true,
        joined_at: now,
    });
    state.family_members.push(FamilyMemberView {
        id: Uuid::new_v4(),
        family_id,
        user_id: member_two_id,
        full_name: "Allen Mugisha".to_string(),
        avatar_url: None,
        birth_date: None,
        phone: "+250788000111".to_string(),
        display_name: None,
        role: FamilyRole::Member,
        relationship_role: Some("son".to_string()),
        is_active: true,
        joined_at: now,
    });
    state.family_join_requests.push(FamilyJoinRequestView {
        id: Uuid::new_v4(),
        family_id,
        family_name: "Mugisha Family".to_string(),
        user_id: requester_id,
        full_name: "Diane Uwase".to_string(),
        phone: "+250788222333".to_string(),
        avatar_url: None,
        gender: "female".to_string(),
        relationship_role: Some("daughter".to_string()),
        status: "pending".to_string(),
        created_at: now,
    });

    let snap = DashboardSnapshot::compute(&state, now);
    assert!(snap.is_family);
    assert_eq!(snap.balance_hero.total_balance_text, "1,240,000 RWF");
    assert_eq!(snap.cashflow_month_name, "November");
    assert_eq!(snap.cashflow_y_ticks[0], "580.0k");
    assert_eq!(snap.cashflow_bars.len(), 4);
    assert!(snap.cashflow_bars[0].has_inflow);
    assert!(snap.cashflow_bars[1].has_outflow);
    assert_eq!(snap.spending_categories.len(), 2);
    assert_eq!(snap.spending_categories[0].name, "Rent");
    assert_eq!(snap.spending_categories[0].share_pct, 80);
    assert_eq!(snap.payments_box.amount_text, "185,000 RWF");
    assert_eq!(snap.payments_box.subtitle, "1 person · Due Dec 05");
    assert_eq!(snap.loans_box.amount_text, "75,000 RWF");
    assert_eq!(snap.loans_box.subtitle, "1 loan · Due Dec 08");
    assert_eq!(snap.goals.len(), 2);
    assert_eq!(snap.goals[0].subtitle, "8M RWF");
    assert_eq!(snap.goals[1].subtitle, "900k / 1.20M RWF · Target Mar 2027");
    assert_eq!(snap.goals[1].pct, 75);
    match snap.scope_network {
        ScopeNetworkData::Members {
            total_active_count,
            viewer_is_head,
            members,
            pending_requests,
        } => {
            assert_eq!(total_active_count, 2);
            assert!(viewer_is_head);
            assert_eq!(members[0].role_short_label, "Head");
            assert_eq!(members[1].relationship_label.as_deref(), Some("Son"));
            assert_eq!(pending_requests.len(), 1);
            assert_eq!(pending_requests[0].full_name, "Diane Uwase");
            assert_eq!(pending_requests[0].relationship_label, "Daughter");
        }
        _ => panic!("expected Family members network"),
    }
}

#[test]
fn personal_snapshot_applies_tx_filter_and_lists_real_families_and_invites() {
    let user_id = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id };
    let now = utc_ymd(2026, 11, 29);
    let wallet_id = Uuid::new_v4();
    let invite_id = Uuid::new_v4();

    let mut state = AppState {
        user_id,
        user_name: "Bruno Rwanda".to_string(),
        user_gender: "male".to_string(),
        active_scope: scope,
        dashboard_tx_filter: DashboardTxFilter::Expense,
        locale: Locale::En,
        ..Default::default()
    };
    state
        .onboarding_invite_roles
        .insert(invite_id, FamilyRelationship::Son);
    state.wallets.push(Wallet {
        id: wallet_id,
        scope,
        channel: WalletChannel::MobileMoney,
        name: "MTN MoMo".to_string(),
        account_number: None,
        currency: "RWF".to_string(),
        balance: Decimal::from(600_000),
        custodian_id: Some(user_id),
        is_active: true,
        created_at: now,
        updated_at: now,
    });
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: wallet_id,
        destination_wallet_id: None,
        tx_type: TransactionType::Income,
        amount: Decimal::from(580_000),
        currency: "RWF".to_string(),
        category: "Salary".to_string(),
        description: Some("November Retainer".to_string()),
        authorized_by: user_id,
        paid_to: None,
        tx_date: now,
        created_at: now,
    });
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: wallet_id,
        destination_wallet_id: None,
        tx_type: TransactionType::Expense,
        amount: Decimal::from(118_500),
        currency: "RWF".to_string(),
        category: "Food".to_string(),
        description: Some("Kimironko Market".to_string()),
        authorized_by: user_id,
        paid_to: None,
        tx_date: now,
        created_at: now,
    });
    state.pending_invites.push(PendingFamilyInvite {
        id: invite_id,
        family_id: Uuid::new_v4(),
        family_name: "Ingabire Family".to_string(),
        invited_by_name: "Mama".to_string(),
        invited_phone: "+250788000001".to_string(),
        role: FamilyRole::Member,
        status: "PENDING".to_string(),
        created_at: now,
    });
    state.families.push(FamilyWithRole {
        id: Uuid::new_v4(),
        name: "Mugisha Family".to_string(),
        description: None,
        currency: "RWF".to_string(),
        role: FamilyRole::Head,
        relationship_role: Some("father".to_string()),
        invite_code: Some("HK0N".to_string()),
        created_by: None,
        joined_at: now,
    });

    let snap = DashboardSnapshot::compute(&state, now);
    assert!(!snap.is_family);
    assert_eq!(snap.recent_transactions.len(), 1);
    assert_eq!(snap.recent_transactions[0].amount_text, "-118,500");
    assert_eq!(snap.wallets[0].channel_upper, "MOBILE MONEY");
    assert_eq!(snap.wallets[0].recency_label, "Today");

    match snap.scope_network {
        ScopeNetworkData::Families {
            pending_invites,
            families,
        } => {
            assert_eq!(pending_invites.len(), 1);
            assert_eq!(pending_invites[0].family_name, "Ingabire Family");
            assert_eq!(pending_invites[0].subtitle, "Invited by Mama");
            assert_eq!(pending_invites[0].gender_scope_key, "male");
            assert_eq!(
                pending_invites[0].selected_role_slug.as_deref(),
                Some("son")
            );
            assert!(
                pending_invites[0]
                    .allowed_roles
                    .iter()
                    .all(|(slug, _)| *slug != "mother" && *slug != "daughter")
            );
            assert_eq!(families.len(), 1);
            assert_eq!(families[0].family_name, "Mugisha Family");
            assert_eq!(families[0].role_subtitle, "Role: Head");
        }
        _ => panic!("expected Personal families network"),
    }
}
