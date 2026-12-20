use super::*;
use umuryango_core_domain::models::{
    CategoryKind, MoneyCategory, User, UserNotificationView, WalletChannel,
};

#[test]
fn test_default_state_has_no_fake_seed_data() {
    let state = AppState::default();
    assert!(!state.is_authenticated);
    assert!(state.user_name.is_empty());
    assert!(state.user_avatar_url.is_none());
    assert!(state.auth_google_avatar_url.is_none());
    assert!(state.active_family_name.is_none());
    assert!(state.wallets.is_empty());
    assert!(state.categories.is_empty());
    assert!(state.transactions.is_empty());
    assert!(state.family_members.is_empty());
    assert!(state.family_join_requests.is_empty());
    assert!(state.my_join_requests.is_empty());
    assert!(state.sidebar_open);
    assert!(!state.families_menu_open);
    assert!(!state.show_command_palette);
    assert!(!state.settings_family_setup_open);
    assert_eq!(state.settings_family_setup_tab, 0);
    assert!(!state.pending_onboarding_inputs_clear);
    assert!(state.active_category_dialog.is_none());
    assert_eq!(state.cashflow_sub_tab, CashFlowSubTab::CashFlow);
    assert_eq!(state.category_form_kind, CategoryKind::Expense);
    assert!(state.dashboard_period.is_none());
    assert_eq!(state.current_screen, Screen::Auth);
    assert_eq!(state.onboarding_step, OnboardingStep::Choose);
    assert_eq!(state.toast_id, 0);
}

#[test]
fn settings_family_setup_state_resets_on_screen_leave_and_session_reset() {
    let mut state = AppState {
        is_authenticated: true,
        current_screen: Screen::Settings,
        settings_subpage: SettingsSubpage::Family,
        settings_family_setup_open: true,
        settings_family_setup_tab: 1,
        ..Default::default()
    };

    state.select_screen(Screen::Settings);
    assert!(state.settings_family_setup_open);
    assert_eq!(state.settings_subpage, SettingsSubpage::Family);

    state.select_screen(Screen::Dashboard);
    assert!(!state.settings_family_setup_open);
    assert_eq!(state.settings_subpage, SettingsSubpage::Main);

    state.settings_family_setup_open = true;
    state.settings_family_setup_tab = 1;
    state.reset_session();
    assert!(!state.settings_family_setup_open);
    assert_eq!(state.settings_family_setup_tab, 0);
    assert!(state.pending_onboarding_inputs_clear);
}

#[test]
fn terms_screen_remembers_auth_or_settings_return_route() {
    let mut state = AppState {
        auth_view_mode: AuthViewMode::Register,
        auth_full_name: "Typed registration name".to_string(),
        ..Default::default()
    };

    state.open_terms_screen();
    assert_eq!(state.current_screen, Screen::Terms);
    assert_eq!(state.terms_return_screen, Some(Screen::Auth));
    assert_eq!(state.close_terms_screen(), Screen::Auth);
    assert_eq!(state.auth_view_mode, AuthViewMode::Register);
    assert_eq!(state.auth_full_name, "Typed registration name");
    assert!(state.terms_return_screen.is_none());

    state.current_screen = Screen::Settings;
    state.open_terms_screen();
    assert_eq!(state.close_terms_screen(), Screen::Settings);
}

#[test]
fn test_save_money_category_local_persists_and_sorts() {
    let user_id = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id };
    let mut state = AppState {
        user_id,
        active_scope: scope,
        is_authenticated: true,
        ..Default::default()
    };

    #[cfg(not(target_arch = "wasm32"))]
    let db = LocalDatabase::open_in_memory().ok();
    #[cfg(target_arch = "wasm32")]
    let db: Option<LocalDatabase> = None;

    let cat_expense = MoneyCategory {
        id: Uuid::new_v4(),
        scope,
        kind: CategoryKind::Expense,
        name: "School Fees".to_string(),
        created_by: Some(user_id),
        is_active: true,
        created_at: Utc::now(),
    };
    let cat_income = MoneyCategory {
        id: Uuid::new_v4(),
        scope,
        kind: CategoryKind::Income,
        name: "Coffee Harvest".to_string(),
        created_by: Some(user_id),
        is_active: true,
        created_at: Utc::now(),
    };

    state.save_money_category_local(cat_expense, db.as_ref(), false);
    state.save_money_category_local(cat_income, db.as_ref(), true);

    assert_eq!(state.categories.len(), 2);
    assert_eq!(state.categories[0].name, "Coffee Harvest");
    assert_eq!(state.categories[0].kind, CategoryKind::Income);
    assert_eq!(state.categories[1].name, "School Fees");
    assert_eq!(state.categories[1].kind, CategoryKind::Expense);

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(ref database) = db {
        let mut reloaded = AppState {
            user_id,
            active_scope: scope,
            is_authenticated: true,
            ..Default::default()
        };
        reloaded.load_from_db(database);
        assert_eq!(reloaded.categories.len(), 2);
        assert_eq!(reloaded.categories[0].name, "Coffee Harvest");
        assert_eq!(reloaded.categories[1].name, "School Fees");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_session_persistence_round_trips_and_clears_user_avatar_url() {
    let db = LocalDatabase::open_in_memory().unwrap();
    let user_id = Uuid::new_v4();
    let avatar = "https://lh3.googleusercontent.com/a/example-avatar".to_string();
    let state = AppState {
        user_id,
        user_name: "Bruno".to_string(),
        user_phone: "+250788123456".to_string(),
        user_gender: "FEMALE".to_string(),
        user_avatar_url: Some(avatar.clone()),
        auth_token: Some("jwt-test-token".to_string()),
        is_authenticated: true,
        ..Default::default()
    };

    state.save_session_to_db(&db);

    let mut restored = AppState::default();
    let token = restored.restore_session_from_db(&db);
    assert_eq!(token.as_deref(), Some("jwt-test-token"));
    assert_eq!(restored.user_gender, "FEMALE");
    assert_eq!(restored.user_avatar_url.as_deref(), Some(avatar.as_str()));

    AppState::clear_session_in_db(&db);
    restored.reset_session();
    assert_eq!(restored.user_gender, "OTHER");
    assert!(restored.user_avatar_url.is_none());

    let mut after_clear = AppState::default();
    assert!(after_clear.restore_session_from_db(&db).is_none());
    assert_eq!(after_clear.user_gender, "OTHER");
    assert!(after_clear.user_avatar_url.is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn session_persistence_normalizes_lowercase_gender_on_save_and_restore() {
    let db = LocalDatabase::open_in_memory().unwrap();
    let user_id = Uuid::new_v4();
    let state = AppState {
        user_id,
        user_name: "Jean".to_string(),
        user_phone: "+250788000111".to_string(),
        user_gender: " male ".to_string(),
        auth_token: Some("jwt-normalize-token".to_string()),
        is_authenticated: true,
        ..Default::default()
    };

    state.save_session_to_db(&db);

    let mut restored = AppState::default();
    let token = restored.restore_session_from_db(&db);
    assert_eq!(token.as_deref(), Some("jwt-normalize-token"));
    assert_eq!(restored.user_gender, "MALE");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn load_from_db_restores_family_avatars_custodians_notifications_and_offline_status() {
    let db = LocalDatabase::open_in_memory().unwrap();
    let user_id = Uuid::new_v4();
    let family_id = Uuid::new_v4();
    let wallet_id = Uuid::new_v4();
    let scope = LedgerScope::Family { family_id };
    let member_avatar = "https://cdn.example.com/members/mama.png";
    let requester_avatar = "https://cdn.example.com/members/bob.png";

    let fam_repo = crate::db_facade::FamilyCacheRepository::new(&db);
    fam_repo
        .replace_families_for_user(
            user_id,
            &[FamilyWithRole {
                id: family_id,
                name: "Umuryango".to_string(),
                description: None,
                currency: "RWF".to_string(),
                invite_code: Some("FAM777".to_string()),
                role: FamilyRole::Head,
                relationship_role: Some("Father".to_string()),
                created_by: Some(user_id),
                joined_at: Utc::now(),
            }],
        )
        .unwrap();
    fam_repo
        .replace_family_members(
            family_id,
            &[FamilyMemberView {
                id: Uuid::new_v4(),
                family_id,
                user_id: Uuid::new_v4(),
                full_name: "Mama Keza".to_string(),
                avatar_url: Some(member_avatar.to_string()),
                birth_date: None,
                phone: "+250788111222".to_string(),
                display_name: Some("Mama".to_string()),
                role: FamilyRole::Member,
                relationship_role: Some("Mother".to_string()),
                is_active: true,
                joined_at: Utc::now(),
            }],
        )
        .unwrap();
    fam_repo
        .replace_join_requests(
            family_id,
            &[FamilyJoinRequestView {
                id: Uuid::new_v4(),
                family_id,
                family_name: "Umuryango".to_string(),
                user_id: Uuid::new_v4(),
                full_name: "Bob".to_string(),
                avatar_url: Some(requester_avatar.to_string()),
                phone: "+250788333444".to_string(),
                gender: "MALE".to_string(),
                relationship_role: Some("Brother".to_string()),
                status: "pending".to_string(),
                created_at: Utc::now(),
            }],
        )
        .unwrap();
    let mut custodian_names = HashMap::new();
    custodian_names.insert(wallet_id, "Mama Keza".to_string());
    fam_repo
        .replace_wallet_custodian_names(&scope, &custodian_names)
        .unwrap();
    fam_repo
        .replace_notifications(
            user_id,
            &[UserNotificationView {
                id: Uuid::new_v4(),
                event: RealtimeEvent::FamilyActivity {
                    family_id,
                    activity_kind: "project_created".to_string(),
                    target_name: "Roof".to_string(),
                    actor_name: "Mama Keza".to_string(),
                    actor_avatar_url: Some(member_avatar.to_string()),
                },
                is_read: false,
                created_at: Utc::now(),
            }],
        )
        .unwrap();

    let mut state = AppState {
        user_id,
        active_scope: scope,
        active_family_id: Some(family_id),
        is_authenticated: true,
        sync_status: SyncStatus::Offline,
        locale: Locale::En,
        ..Default::default()
    };
    state.load_from_db(&db);

    assert_eq!(state.sync_status, SyncStatus::Offline);
    assert_eq!(state.families.len(), 1);
    assert_eq!(state.active_family_name.as_deref(), Some("Umuryango"));
    assert_eq!(state.active_family_invite_code.as_deref(), Some("FAM777"));
    assert_eq!(state.active_role, FamilyRole::Head);
    assert_eq!(state.family_members.len(), 1);
    assert_eq!(
        state.family_members[0].avatar_url.as_deref(),
        Some(member_avatar)
    );
    assert_eq!(state.settings_family_members.len(), 1);
    assert_eq!(state.family_join_requests.len(), 1);
    assert_eq!(
        state.family_join_requests[0].avatar_url.as_deref(),
        Some(requester_avatar)
    );
    assert_eq!(state.settings_family_join_requests.len(), 1);
    assert_eq!(
        state
            .wallet_custodian_names
            .get(&wallet_id)
            .map(String::as_str),
        Some("Mama Keza")
    );
    assert_eq!(state.notifications.len(), 1);
    assert_eq!(state.unread_notifications_count, 1);
    assert_eq!(state.resolve_actor_avatar("Mama"), Some(member_avatar));
}

#[test]
fn reset_session_resets_auth_gender_to_male_and_user_gender_to_other() {
    let mut state = AppState {
        user_gender: "FEMALE".to_string(),
        auth_gender: "FEMALE".to_string(),
        is_authenticated: true,
        ..Default::default()
    };

    state.reset_session();

    assert_eq!(state.auth_gender, "MALE");
    assert_eq!(state.user_gender, "OTHER");
    assert!(!state.is_authenticated);
}

#[test]
fn apply_scope_snapshot_syncs_gender_and_profile_from_current_user() {
    let user_id = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id };
    let mut state = AppState {
        user_id,
        active_scope: scope,
        user_gender: "OTHER".to_string(),
        is_authenticated: true,
        ..Default::default()
    };

    let now = Utc::now();
    let snapshot = ScopeSnapshot {
        scope,
        current_user: Some(User {
            id: user_id,
            full_name: "Jean Claude".to_string(),
            email: None,
            avatar_url: Some("data:image/svg+xml;utf8,<svg/>".to_string()),
            phone: "+250788999000".to_string(),
            phone_number: None,
            gender: " male ".to_string(),
            birth_date: None,
            preferred_locale: Locale::Rw,
            is_active: true,
            created_at: now,
            updated_at: now,
        }),
        wallets: Vec::new(),
        custodian_names: HashMap::new(),
        categories: Vec::new(),
        transactions: Vec::new(),
        projects: Vec::new(),
        loans: Vec::new(),
        future_plans: Vec::new(),
        members: Vec::new(),
        families: Vec::new(),
        pending_invites: Vec::new(),
        family_join_requests: Vec::new(),
        my_join_requests: Vec::new(),
        notifications: Vec::new(),
        pending_sync_count: 0,
    };

    state.apply_scope_snapshot(snapshot);

    assert_eq!(state.user_name, "Jean Claude");
    assert_eq!(state.user_phone, "+250788999000");
    assert_eq!(state.user_gender, "MALE");
    assert_eq!(
        state.user_avatar_url.as_deref(),
        Some("data:image/svg+xml;utf8,<svg/>")
    );
}

#[test]
fn test_set_toast_increments_id_and_clear_resets_message() {
    let mut state = AppState::default();
    state.set_toast("First".to_string(), false);
    assert_eq!(state.toast_id, 1);
    assert_eq!(state.toast_message, Some(("First".to_string(), false)));

    state.set_toast("Second".to_string(), true);
    assert_eq!(state.toast_id, 2);
    assert_eq!(state.toast_message, Some(("Second".to_string(), true)));

    state.clear_toast();
    assert_eq!(state.toast_id, 2);
    assert!(state.toast_message.is_none());
}

#[test]
fn test_apply_realtime_income_event() {
    let family_id = Uuid::new_v4();
    let mut state = AppState {
        locale: Locale::Rw,
        user_id: Uuid::new_v4(),
        active_scope: LedgerScope::Family { family_id },
        ..Default::default()
    };

    let wallet_id = Uuid::new_v4();
    state.wallets.push(Wallet {
        id: wallet_id,
        scope: LedgerScope::Family { family_id },
        channel: WalletChannel::MobileMoney,
        name: "MoMo Main".to_string(),
        account_number: None,
        currency: "RWF".to_string(),
        balance: Decimal::new(20000, 0),
        custodian_id: Some(state.user_id),
        is_active: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    });

    assert_eq!(state.unread_notifications_count, 0);

    let event = RealtimeEvent::IncomeAdded {
        family_id,
        wallet_id,
        wallet_name: "MoMo Main".to_string(),
        amount: Decimal::new(50000, 0),
        currency: "RWF".to_string(),
        added_by_name: "Alice".to_string(),
        added_by_avatar_url: None,
        source_description: "Salary".to_string(),
        new_wallet_balance: Decimal::new(70000, 0),
        occurred_at: Utc::now(),
    };

    state.apply_realtime_event(event, None);

    assert_eq!(state.wallets[0].balance, Decimal::new(70000, 0));
    assert_eq!(state.unread_notifications_count, 1);
    assert_eq!(state.notifications.len(), 1);
    assert!(
        state.notifications[0]
            .message
            .contains("Alice yongeye 50000 RWF")
    );
    assert_eq!(
        state.toast_message,
        Some((state.notifications[0].message.clone(), false))
    );

    state.mark_all_notifications_as_read();
    assert_eq!(state.unread_notifications_count, 0);
    assert!(state.notifications[0].is_read);
}

#[test]
fn merge_backend_notifications_toasts_once_and_dedupes_live_events() {
    let family_id = Uuid::new_v4();
    let now = Utc::now();
    let mut state = AppState {
        locale: Locale::En,
        ..Default::default()
    };

    let live_event = RealtimeEvent::FamilyJoinApproved {
        family_id,
        family_name: "Kagame Family".to_string(),
        actor_name: "Jean".to_string(),
        actor_avatar_url: None,
    };
    state.apply_realtime_event(live_event.clone(), None);
    assert_eq!(state.toast_id, 1);

    let live_db_row = UserNotificationView {
        id: Uuid::new_v4(),
        event: live_event,
        is_read: false,
        created_at: now,
    };
    let offline_db_row = UserNotificationView {
        id: Uuid::new_v4(),
        event: RealtimeEvent::FamilyJoinDeclined {
            family_id,
            family_name: "Other Family".to_string(),
            actor_name: "Paul".to_string(),
            actor_avatar_url: None,
        },
        is_read: false,
        created_at: now + chrono::Duration::seconds(5),
    };

    state.merge_backend_notifications(&[live_db_row.clone(), offline_db_row.clone()]);
    assert_eq!(state.notifications.len(), 2);
    assert_eq!(state.unread_notifications_count, 2);
    assert_eq!(state.toast_id, 2);
    assert!(matches!(state.toast_message, Some((_, true))));

    // Re-syncing the same persisted rows must not re-toast.
    state.merge_backend_notifications(&[live_db_row, offline_db_row]);
    assert_eq!(state.notifications.len(), 2);
    assert_eq!(state.toast_id, 2);
}

#[test]
fn family_join_declined_realtime_event_sets_error_toast() {
    let mut state = AppState {
        locale: Locale::En,
        ..Default::default()
    };
    let event = RealtimeEvent::FamilyJoinDeclined {
        family_id: Uuid::new_v4(),
        family_name: "Kagame Family".to_string(),
        actor_name: "Alice".to_string(),
        actor_avatar_url: None,
    };
    state.apply_realtime_event(event, None);
    assert!(matches!(state.toast_message, Some((_, true))));
    assert_eq!(state.unread_notifications_count, 1);
}

#[test]
fn test_expense_category_breakdown_from_real_transactions() {
    let mut state = AppState::default();
    let uid = Uuid::new_v4();
    let wid = Uuid::new_v4();
    let scope = LedgerScope::Personal { user_id: uid };
    let now = Utc::now();

    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: wid,
        destination_wallet_id: None,
        tx_type: TransactionType::Expense,
        amount: Decimal::from(7500),
        currency: "RWF".to_string(),
        category: "Food".to_string(),
        description: None,
        authorized_by: uid,
        paid_to: None,
        tx_date: now,
        created_at: now,
    });
    state.transactions.push(Transaction {
        id: Uuid::new_v4(),
        scope,
        source_wallet_id: wid,
        destination_wallet_id: None,
        tx_type: TransactionType::Expense,
        amount: Decimal::from(2500),
        currency: "RWF".to_string(),
        category: "Transport".to_string(),
        description: None,
        authorized_by: uid,
        paid_to: None,
        tx_date: now,
        created_at: now,
    });

    let rows = state.expense_category_breakdown();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], ("Food".to_string(), Decimal::from(7500), 75));
    assert_eq!(rows[1], ("Transport".to_string(), Decimal::from(2500), 25));
}

#[test]
fn test_safe_area_insets_state() {
    let mut state = AppState::default();
    assert_eq!(state.safe_area.top, 0.0);
    let insets = SafeAreaInsets::new(32.0, 48.0, 0.0, 0.0).with_ime(200.0);
    state.update_safe_area(insets);
    assert_eq!(state.safe_area.top, 32.0);
    assert_eq!(state.safe_area.total_bottom(), 200.0);
}

#[test]
fn test_app_update_realtime_handling() {
    let mut state = AppState::default();
    let event = RealtimeEvent::AppUpdateAvailable {
        version: "0.2.0".to_string(),
        platform: "WINDOWS".to_string(),
        is_mandatory: false,
    };
    state.apply_realtime_event(event, None);
    if cfg!(windows) {
        match state.updater.status {
            crate::updater::UpdateStatus::Available { version, .. } => {
                assert_eq!(version, "0.2.0");
            }
            _ => panic!("Expected update available"),
        }
    }
}

#[test]
fn settings_preferences_and_device_fingerprint_persist_to_sqlite() {
    let db = crate::db_facade::LocalDatabase::open_in_memory().unwrap();
    let mut state = AppState::default();
    state.theme_preference = crate::state::ThemePreferenceMode::Dark;
    state.set_radius_preset(crate::state::CornerRadiusPreset::Rounded);
    state.notification_prefs = crate::state::NotificationPreferences {
        phone_notifications_enabled: false,
        transaction_alerts: false,
        reminders_enabled: true,
        loan_and_handover_reminders: true,
        hide_balances_on_lock_screen: false,
        update_alerts: false,
        sound_enabled: true,
    };
    let fp = state.ensure_device_fingerprint(Some(&db));
    assert!(!fp.is_empty());
    state.save_settings_to_db(&db);

    let mut restored = AppState::default();
    restored.restore_settings_from_db(&db);
    assert_eq!(
        restored.theme_preference,
        crate::state::ThemePreferenceMode::Dark
    );
    assert_eq!(restored.theme_mode, ThemeMode::Dark);
    assert_eq!(
        restored.radius_preset,
        crate::state::CornerRadiusPreset::Rounded
    );
    assert_eq!(restored.theme.radius_lg(), gpui_kit::px(14.0));
    assert_eq!(restored.device_fingerprint, fp);
    assert!(!restored.notification_prefs.transaction_alerts);
    assert!(restored.notification_prefs.loan_and_handover_reminders);
    assert!(!restored.notification_prefs.update_alerts);
    assert!(restored.notification_prefs.sound_enabled);
}

#[test]
fn resolve_actor_avatar_matches_user_and_family_members() {
    let uid = Uuid::new_v4();
    let other_id = Uuid::new_v4();
    let mut state = AppState {
        user_id: uid,
        user_name: "Mama Keza".to_string(),
        user_avatar_url: Some("https://cdn.example.com/mama.png".to_string()),
        ..Default::default()
    };
    state.family_members.push(FamilyMemberView {
        id: Uuid::new_v4(),
        family_id: Uuid::new_v4(),
        user_id: other_id,
        full_name: "Jean Paul".to_string(),
        birth_date: None,
        phone: "+250788000111".to_string(),
        display_name: Some("JP".to_string()),
        relationship_role: Some("brother".to_string()),
        avatar_url: Some("https://cdn.example.com/jp.png".to_string()),
        role: FamilyRole::Member,
        is_active: true,
        joined_at: Utc::now(),
    });

    assert_eq!(
        state.resolve_actor_avatar("mama keza"),
        Some("https://cdn.example.com/mama.png")
    );
    assert_eq!(
        state.resolve_actor_avatar("JP"),
        Some("https://cdn.example.com/jp.png")
    );
    assert_eq!(state.resolve_actor_avatar("Unknown Person"), None);
}

#[test]
fn switch_locale_retranslates_existing_notifications() {
    let mut state = AppState {
        locale: Locale::En,
        ..Default::default()
    };
    state.apply_realtime_event(
        RealtimeEvent::FamilyActivity {
            family_id: Uuid::new_v4(),
            activity_kind: "project_created".to_string(),
            target_name: "New Roof".to_string(),
            actor_name: "Alice".to_string(),
            actor_avatar_url: None,
        },
        None,
    );
    assert_eq!(
        state.notifications[0].message,
        "Alice created project 'New Roof'."
    );

    state.switch_locale(Locale::Rw);
    assert_eq!(
        state.notifications[0].message,
        "Alice yashyizeho umushinga 'New Roof'."
    );
}

#[test]
fn notifications_screen_remembers_and_restores_return_route() {
    let mut state = AppState {
        is_authenticated: true,
        current_screen: Screen::Projects,
        ..Default::default()
    };
    state.open_notifications_screen();
    assert_eq!(state.current_screen, Screen::Notifications);
    assert_eq!(state.notifications_return_screen, Some(Screen::Projects));
    assert_eq!(state.close_notifications_screen(), Screen::Projects);
    assert!(state.notifications_return_screen.is_none());
}

#[test]
fn cashflow_sub_tab_roundtrips_and_resets_on_scope_switch_and_logout() {
    assert_eq!(CashFlowSubTab::default(), CashFlowSubTab::CashFlow);
    assert_eq!(CashFlowSubTab::CashFlow.to_index(), 0);
    assert_eq!(CashFlowSubTab::Categories.to_index(), 1);
    assert_eq!(CashFlowSubTab::from_index(0), CashFlowSubTab::CashFlow);
    assert_eq!(CashFlowSubTab::from_index(1), CashFlowSubTab::Categories);
    assert_eq!(CashFlowSubTab::from_index(99), CashFlowSubTab::CashFlow);

    let uid = Uuid::new_v4();
    let mut state = AppState {
        user_id: uid,
        is_authenticated: true,
        money_tab: MoneyTab::CashFlow,
        cashflow_sub_tab: CashFlowSubTab::Categories,
        ..Default::default()
    };

    state.switch_scope(
        LedgerScope::Personal { user_id: uid },
        None,
        None,
        FamilyRole::Member,
        None,
    );
    assert_eq!(state.money_tab, MoneyTab::Overview);
    assert_eq!(state.cashflow_sub_tab, CashFlowSubTab::CashFlow);

    state.money_tab = MoneyTab::CashFlow;
    state.cashflow_sub_tab = CashFlowSubTab::Categories;
    state.reset_session();
    assert_eq!(state.money_tab, MoneyTab::Overview);
    assert_eq!(state.cashflow_sub_tab, CashFlowSubTab::CashFlow);
}

#[test]
fn leaving_notifications_screen_marks_all_notifications_as_read() {
    let mut state = AppState {
        is_authenticated: true,
        current_screen: Screen::Dashboard,
        notifications_unread_only: true,
        ..Default::default()
    };
    state.apply_realtime_event(
        RealtimeEvent::FamilyActivity {
            family_id: Uuid::new_v4(),
            activity_kind: "project_created".to_string(),
            target_name: "School Fees".to_string(),
            actor_name: "Mama".to_string(),
            actor_avatar_url: None,
        },
        None,
    );
    assert_eq!(state.unread_notifications_count, 1);
    assert!(!state.notifications[0].is_read);

    // Opening Notifications keeps unread items highlighted so new items remain visible.
    state.open_notifications_screen();
    assert_eq!(state.current_screen, Screen::Notifications);
    assert_eq!(state.unread_notifications_count, 1);
    assert!(!state.notifications[0].is_read);

    // Re-selecting Notifications while already on Notifications keeps items unread.
    state.select_screen(Screen::Notifications);
    assert_eq!(state.unread_notifications_count, 1);
    assert!(!state.notifications[0].is_read);

    // Navigating to any next screen marks all notifications as read and resets the unread filter.
    state.select_screen(Screen::Transactions);
    assert_eq!(state.current_screen, Screen::Transactions);
    assert_eq!(state.unread_notifications_count, 0);
    assert!(state.notifications[0].is_read);
    assert!(!state.notifications_unread_only);
}
