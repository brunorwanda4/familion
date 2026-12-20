use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::models::{
    CategoryKind, FamilyJoinRequestView, FamilyMemberView, FamilyRelationship, FamilyRole,
    FamilyWithRole, FuturePlan, Loan, MoneyCategory, PendingFamilyInvite, Project,
    RecurringPaymentRecord, RecurringRule, Transaction, TransactionType, Wallet,
};
pub use umuryango_core_domain::models::{
    CornerRadiusPreset, NotificationPreferences, ThemePreferenceMode, UserDeviceView,
};
use umuryango_core_domain::realtime::RealtimeEvent;
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::api_bridge::{ScopeSnapshot, resolve_api_urls};
use crate::db_facade::LocalDatabase;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{CacheRepository, FamilyCacheRepository};
use crate::safe_area::SafeAreaInsets;
use crate::screens::dashboard::metrics::DashboardPeriod;
pub use crate::state_types::*;
use crate::theme::{SemanticTheme, ThemeConfig, ThemeMode};
use crate::updater::{AppUpdater, RuntimeAppRules};

pub(crate) const SESSION_KEY_TOKEN: &str = "session.token";
pub(crate) const SESSION_KEY_USER_ID: &str = "session.user_id";
pub(crate) const SESSION_KEY_USER_NAME: &str = "session.user_name";
pub(crate) const SESSION_KEY_USER_PHONE: &str = "session.user_phone";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SESSION_KEY_USER_GENDER: &str = "session.user_gender";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SESSION_KEY_USER_AVATAR: &str = "session.user_avatar_url";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SESSION_KEY_USER_EMAIL: &str = "session.user_email";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SESSION_KEY_USER_BIRTH_DATE: &str = "session.user_birth_date";
pub(crate) const SESSION_KEY_LOCALE: &str = "session.locale";
pub(crate) const SESSION_KEY_FAMILY_ID: &str = "session.active_family_id";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SETTINGS_KEY_THEME_PREFERENCE: &str = "settings.theme_preference";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SETTINGS_KEY_RADIUS_PRESET: &str = "settings.radius_preset";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SETTINGS_KEY_NOTIFICATION_PREFS: &str = "settings.notification_prefs";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SETTINGS_KEY_DEVICE_FINGERPRINT: &str = "settings.device_fingerprint";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const SETTINGS_KEY_ANDROID_PUSH_PROMPTED: &str = "settings.android_push_prompted";

pub struct AppState {
    pub user_id: Uuid,
    pub user_name: String,
    pub user_phone: String,
    pub user_email: Option<String>,
    pub user_birth_date: Option<NaiveDate>,
    pub user_gender: String,
    pub user_avatar_url: Option<String>,
    pub auth_token: Option<String>,
    pub api_base_url: String,

    pub active_scope: LedgerScope,
    pub active_family_id: Option<Uuid>,
    pub active_family_name: Option<String>,
    pub active_family_invite_code: Option<String>,
    pub active_role: FamilyRole,
    pub families: Vec<FamilyWithRole>,
    pub sidebar_open: bool,
    pub sidebar_pinned: bool,
    pub money_expanded: bool,
    pub user_menu_open: bool,
    pub families_menu_open: bool,
    pub show_command_palette: bool,
    pub command_query: String,
    pub dashboard_period: Option<DashboardPeriod>,
    pub dashboard_tx_filter: DashboardTxFilter,
    pub money_tab: MoneyTab,
    pub cashflow_sub_tab: CashFlowSubTab,
    pub commit_sub_tab: CommitSubTab,
    pub projects_filter: ProjectsFilter,
    pub money_cashflow_filter: MoneyCashflowFilter,
    pub money_loan_filter: MoneyLoanFilter,
    pub money_recurring_filter: MoneyRecurringFilter,
    pub money_cashflow_search: String,
    pub money_loans_search: String,
    pub money_handovers_search: String,
    pub money_recurring_search: String,
    pub period_menu_open: bool,
    pub money_filter_menu_open: bool,

    // Financial Reports state
    pub report_period: ReportPeriod,
    pub report_anchor_date: NaiveDate,
    pub report_category_kind: CategoryKind,
    pub report_include_tx_appendix: bool,
    pub report_period_menu_open: bool,
    pub report_export_menu_open: bool,
    pub report_share_dialog_open: bool,
    pub report_last_export_path: Option<String>,

    pub locale: Locale,
    pub theme_preference: ThemePreferenceMode,
    pub radius_preset: CornerRadiusPreset,
    pub theme_mode: ThemeMode,
    pub theme_config: ThemeConfig,
    pub theme: SemanticTheme,
    pub notification_prefs: NotificationPreferences,
    pub android_fcm_token: Option<String>,
    pub pending_notification_deep_link: Option<(String, Option<String>)>,
    pub android_push_permission_prompted: bool,
    pub android_notifications_permitted: bool,
    pub settings_subpage: SettingsSubpage,
    pub settings_return_screen: Option<Screen>,
    pub settings_inputs_dirty: bool,
    pub settings_profile_name_draft: String,
    pub settings_profile_birth_day: Option<u32>,
    pub settings_profile_birth_month: Option<u32>,
    pub settings_profile_birth_year: Option<i32>,
    pub settings_profile_phone_draft: String,
    pub settings_profile_gender_draft: String,
    pub settings_profile_google_link_pending: bool,
    pub settings_family_id: Option<Uuid>,
    pub settings_family_members: Vec<FamilyMemberView>,
    pub settings_family_join_requests: Vec<FamilyJoinRequestView>,
    pub settings_family_name_draft: String,
    pub settings_family_desc_draft: String,
    pub settings_family_invite_phone: String,
    pub settings_family_setup_open: bool,
    pub settings_family_setup_tab: usize,
    pub user_devices: Vec<UserDeviceView>,
    pub device_fingerprint: String,

    pub wallets: Vec<Wallet>,
    pub wallet_custodian_names: HashMap<Uuid, String>,
    pub categories: Vec<MoneyCategory>,
    pub transactions: Vec<Transaction>,
    pub report_transactions: Vec<Transaction>,
    pub recurring_rules: Vec<RecurringRule>,
    pub recurring_payments: Vec<RecurringPaymentRecord>,
    pub selected_recurring_rule_id: Option<Uuid>,
    pub recurring_detail_return_screen: Option<Screen>,
    pub projects: Vec<Project>,
    pub loans: Vec<Loan>,
    pub future_plans: Vec<FuturePlan>,
    pub family_members: Vec<FamilyMemberView>,
    pub family_join_requests: Vec<FamilyJoinRequestView>,
    pub selected_member_id: Option<Uuid>,
    pub member_detail_return_screen: Option<Screen>,
    pub member_detail_tx_filter: MemberTxFilter,

    pub sync_status: SyncStatus,
    pub is_busy: bool,
    pub current_screen: Screen,
    pub toast_message: Option<(String, bool)>,
    pub toast_id: u64,
    pub show_quick_entry: bool,
    pub active_modal: Option<ActiveModal>,
    pub entity_form: EntityFormState,

    // Money Category AlertDialog state
    pub active_category_dialog: Option<String>,
    pub editing_category_id: Option<Uuid>,
    pub category_form_kind: CategoryKind,
    pub category_form_name: String,

    // Realtime Notifications Page
    pub notifications_return_screen: Option<Screen>,
    pub notifications_unread_only: bool,
    pub notifications: Vec<NotificationItem>,
    pub unread_notifications_count: usize,
    pub shown_db_notification_ids: HashSet<Uuid>,

    // Authentication & Onboarding
    pub is_authenticated: bool,
    pub pending_invites: Vec<PendingFamilyInvite>,
    pub my_join_requests: Vec<FamilyJoinRequestView>,
    pub onboarding_invite_roles: HashMap<Uuid, FamilyRelationship>,
    pub auth_view_mode: AuthViewMode,
    pub auth_mode_register: bool,
    pub auth_register_step: u8,
    pub auth_terms_accepted: bool,
    pub terms_return_screen: Option<Screen>,
    pub auth_prefs_open: bool,
    pub google_oauth_pending: bool,
    pub auth_phone: String,
    pub auth_password: String,
    pub auth_confirm_password: String,
    pub auth_full_name: String,
    pub auth_gender: String,
    pub auth_birth_day: Option<u32>,
    pub auth_birth_month: Option<u32>,
    pub auth_birth_year: Option<i32>,
    pub auth_google_signup_token: Option<String>,
    pub auth_google_email: Option<String>,
    pub auth_google_avatar_url: Option<String>,
    pub pending_auth_full_name_prefill: Option<String>,
    pub pending_auth_clear_passwords: bool,
    pub pending_auth_focus: Option<AuthFocusField>,
    pub auth_step_transition_id: u64,
    pub auth_step_direction: i8,
    pub onboarding_step: OnboardingStep,
    pub onboarding_family_name: String,
    pub onboarding_family_role: Option<FamilyRelationship>,
    pub onboarding_phone_draft: String,
    pub onboarding_member_phones: Vec<String>,
    pub onboarding_join_code: String,
    pub pending_onboarding_inputs_clear: bool,

    // Safe Area Insets (status bar, navigation bar, cutouts, IME)
    pub safe_area: SafeAreaInsets,

    // Automatic Self-Updating and OTA Engine
    pub updater: AppUpdater,
    pub runtime_rules: RuntimeAppRules,
}

impl Default for AppState {
    fn default() -> Self {
        let user_id = Uuid::nil();
        let theme_config = ThemeConfig::default();
        let theme_mode = ThemeMode::Light;
        let radius_preset = CornerRadiusPreset::Default;
        let theme = SemanticTheme::from_config_with_radius(
            &theme_config,
            theme_mode,
            radius_preset.base_px(),
        );
        let safe_area = crate::safe_area::platform::query_system_window_insets();
        let (api_base_url, _) = resolve_api_urls();

        Self {
            user_id,
            user_name: String::new(),
            user_phone: String::new(),
            user_email: None,
            user_birth_date: None,
            user_gender: "OTHER".to_string(),
            user_avatar_url: None,
            auth_token: None,
            api_base_url,

            active_scope: LedgerScope::Personal { user_id },
            active_family_id: None,
            active_family_name: None,
            active_family_invite_code: None,
            active_role: FamilyRole::Member,
            families: Vec::new(),
            sidebar_open: true,
            sidebar_pinned: false,
            money_expanded: true,
            user_menu_open: false,
            families_menu_open: false,
            show_command_palette: false,
            command_query: String::new(),
            dashboard_period: None,
            dashboard_tx_filter: DashboardTxFilter::All,
            money_tab: MoneyTab::Overview,
            cashflow_sub_tab: CashFlowSubTab::CashFlow,
            commit_sub_tab: CommitSubTab::Loans,
            projects_filter: ProjectsFilter::All,
            money_cashflow_filter: MoneyCashflowFilter::All,
            money_loan_filter: MoneyLoanFilter::All,
            money_recurring_filter: MoneyRecurringFilter::All,
            money_cashflow_search: String::new(),
            money_loans_search: String::new(),
            money_handovers_search: String::new(),
            money_recurring_search: String::new(),
            period_menu_open: false,
            money_filter_menu_open: false,

            report_period: ReportPeriod::Month,
            report_anchor_date: Utc::now().date_naive(),
            report_category_kind: CategoryKind::Expense,
            report_include_tx_appendix: false,
            report_period_menu_open: false,
            report_export_menu_open: false,
            report_share_dialog_open: false,
            report_last_export_path: None,

            locale: Locale::Rw,
            theme_preference: ThemePreferenceMode::System,
            radius_preset,
            theme_mode,
            theme_config,
            theme,
            notification_prefs: NotificationPreferences::default(),
            android_fcm_token: None,
            pending_notification_deep_link: None,
            android_push_permission_prompted: false,
            android_notifications_permitted:
                crate::notifications_native::has_notification_permission(),
            settings_subpage: SettingsSubpage::Main,
            settings_return_screen: None,
            settings_inputs_dirty: true,
            settings_profile_name_draft: String::new(),
            settings_profile_birth_day: None,
            settings_profile_birth_month: None,
            settings_profile_birth_year: None,
            settings_profile_phone_draft: String::new(),
            settings_profile_gender_draft: "MALE".to_string(),
            settings_profile_google_link_pending: false,
            settings_family_id: None,
            settings_family_members: Vec::new(),
            settings_family_join_requests: Vec::new(),
            settings_family_name_draft: String::new(),
            settings_family_desc_draft: String::new(),
            settings_family_invite_phone: String::new(),
            settings_family_setup_open: false,
            settings_family_setup_tab: 0,
            user_devices: Vec::new(),
            device_fingerprint: String::new(),

            wallets: Vec::new(),
            wallet_custodian_names: HashMap::new(),
            categories: Vec::new(),
            transactions: Vec::new(),
            report_transactions: Vec::new(),
            recurring_rules: Vec::new(),
            recurring_payments: Vec::new(),
            selected_recurring_rule_id: None,
            recurring_detail_return_screen: None,
            projects: Vec::new(),
            loans: Vec::new(),
            future_plans: Vec::new(),
            family_members: Vec::new(),
            family_join_requests: Vec::new(),
            selected_member_id: None,
            member_detail_return_screen: None,
            member_detail_tx_filter: MemberTxFilter::All,

            sync_status: SyncStatus::Synced,
            is_busy: false,
            current_screen: Screen::Auth,
            toast_message: None,
            toast_id: 0,
            show_quick_entry: false,
            active_modal: None,
            entity_form: EntityFormState::default(),

            active_category_dialog: None,
            editing_category_id: None,
            category_form_kind: CategoryKind::Expense,
            category_form_name: String::new(),

            notifications_return_screen: None,
            notifications_unread_only: false,
            notifications: Vec::new(),
            unread_notifications_count: 0,
            shown_db_notification_ids: HashSet::new(),

            is_authenticated: false,
            pending_invites: Vec::new(),
            my_join_requests: Vec::new(),
            onboarding_invite_roles: HashMap::new(),
            auth_view_mode: AuthViewMode::Welcome,
            auth_mode_register: false,
            auth_register_step: 1,
            auth_terms_accepted: false,
            terms_return_screen: None,
            auth_prefs_open: false,
            google_oauth_pending: false,
            auth_phone: String::new(),
            auth_password: String::new(),
            auth_confirm_password: String::new(),
            auth_full_name: String::new(),
            auth_gender: "MALE".to_string(),
            auth_birth_day: None,
            auth_birth_month: None,
            auth_birth_year: None,
            auth_google_signup_token: None,
            auth_google_email: None,
            auth_google_avatar_url: None,
            pending_auth_full_name_prefill: None,
            pending_auth_clear_passwords: false,
            pending_auth_focus: None,
            auth_step_transition_id: 0,
            auth_step_direction: 1,
            onboarding_step: OnboardingStep::Choose,
            onboarding_family_name: String::new(),
            onboarding_family_role: None,
            onboarding_phone_draft: String::new(),
            onboarding_member_phones: Vec::new(),
            onboarding_join_code: String::new(),
            pending_onboarding_inputs_clear: false,

            safe_area,
            updater: AppUpdater::new(env!("CARGO_PKG_VERSION").to_string()),
            runtime_rules: RuntimeAppRules::default(),
        }
    }
}

impl AppState {
    pub fn new(user_id: Uuid, user_name: String) -> Self {
        Self {
            user_id,
            user_name,
            active_scope: LedgerScope::Personal { user_id },
            ..Default::default()
        }
    }

    pub fn update_safe_area(&mut self, insets: SafeAreaInsets) {
        self.safe_area = insets;
    }

    pub fn update_ime_height(&mut self, height: f32) {
        self.safe_area.ime_height = height;
    }

    /// Applies an authoritative snapshot fetched from the backend PostgreSQL database.
    pub fn apply_scope_snapshot(&mut self, snap: ScopeSnapshot) {
        self.families = snap.families;
        self.pending_invites = snap.pending_invites;
        self.my_join_requests = snap.my_join_requests;

        if let Some(ref me) = snap.current_user {
            if !me.full_name.trim().is_empty() {
                self.user_name = me.full_name.clone();
            }
            if !me.phone.trim().is_empty() {
                self.user_phone = me.phone.clone();
            }
            self.user_email = me
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            self.user_birth_date = me.birth_date;
            let normalized_gender = FamilyRelationship::normalize_gender(&me.gender);
            if normalized_gender != "OTHER" || self.user_gender.trim().is_empty() {
                self.user_gender = normalized_gender.to_string();
            }
            if let Some(avatar) = me
                .avatar_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                self.user_avatar_url = Some(avatar.to_string());
            }
            if self.current_screen != Screen::Settings {
                self.settings_inputs_dirty = true;
            }
        }

        if let Some(avatar) = snap
            .members
            .iter()
            .find(|m| m.user_id == self.user_id)
            .and_then(|m| m.avatar_url.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.user_avatar_url = Some(avatar.to_string());
        }

        if snap.scope == self.active_scope {
            self.wallets = snap.wallets;
            self.wallet_custodian_names = snap.custodian_names;
            if !snap.categories.is_empty() || self.categories.is_empty() {
                self.categories = snap.categories;
            }
            self.report_transactions = snap.transactions.clone();
            self.transactions = snap.transactions;
            self.projects = snap.projects;
            self.loans = snap.loans;
            self.future_plans = snap.future_plans;
            self.family_members = snap.members;
            self.family_join_requests = snap.family_join_requests;
        }

        if let LedgerScope::Family { family_id } = self.active_scope
            && let Some(fam) = self.families.iter().find(|f| f.id == family_id)
        {
            self.active_family_id = Some(fam.id);
            self.active_family_name = Some(fam.name.clone());
            self.active_family_invite_code = fam.invite_code.clone();
            self.active_role = fam.role;
        }

        self.merge_backend_notifications(&snap.notifications);

        self.sync_status = if snap.pending_sync_count > 0 {
            SyncStatus::PendingSync(snap.pending_sync_count)
        } else {
            SyncStatus::Synced
        };
    }

    pub fn switch_scope(
        &mut self,
        new_scope: LedgerScope,
        family_name: Option<String>,
        invite_code: Option<String>,
        role: FamilyRole,
        db: Option<&LocalDatabase>,
    ) {
        self.active_scope = new_scope;
        self.active_family_id = new_scope.family_id();
        self.active_family_name = family_name;
        self.active_family_invite_code = invite_code;
        self.active_role = role;
        self.dashboard_period = None;
        self.dashboard_tx_filter = DashboardTxFilter::All;
        self.money_tab = MoneyTab::Overview;
        self.cashflow_sub_tab = CashFlowSubTab::CashFlow;
        self.commit_sub_tab = CommitSubTab::Loans;
        self.projects_filter = ProjectsFilter::All;
        self.money_cashflow_filter = MoneyCashflowFilter::All;
        self.money_loan_filter = MoneyLoanFilter::All;
        self.money_recurring_filter = MoneyRecurringFilter::All;
        self.money_cashflow_search.clear();
        self.money_loans_search.clear();
        self.money_handovers_search.clear();
        self.money_recurring_search.clear();
        self.period_menu_open = false;
        self.money_filter_menu_open = false;
        self.report_period_menu_open = false;
        self.report_export_menu_open = false;
        self.report_share_dialog_open = false;
        self.report_last_export_path = None;
        self.wallets.clear();
        self.wallet_custodian_names.clear();
        self.categories.clear();
        self.transactions.clear();
        self.report_transactions.clear();
        self.recurring_rules.clear();
        self.recurring_payments.clear();
        self.selected_recurring_rule_id = None;
        self.recurring_detail_return_screen = None;
        self.projects.clear();
        self.loans.clear();
        self.future_plans.clear();
        self.family_members.clear();
        self.family_join_requests.clear();
        self.selected_member_id = None;
        self.member_detail_return_screen = None;
        self.member_detail_tx_filter = MemberTxFilter::All;

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            self.load_from_db(database);
            self.save_session_to_db(database);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;
    }

    pub fn select_screen(&mut self, screen: Screen) {
        if self.current_screen == Screen::Notifications && screen != Screen::Notifications {
            if self.has_unread_notifications() {
                self.mark_all_notifications_as_read();
            }
            self.notifications_unread_only = false;
        }
        if screen == Screen::Onboarding {
            self.onboarding_step = OnboardingStep::Choose;
        }
        if screen == Screen::Notifications && self.current_screen != Screen::Notifications {
            self.notifications_return_screen = Some(self.current_screen);
        }
        if screen == Screen::Settings {
            if self.current_screen != Screen::Settings {
                self.settings_return_screen = Some(self.current_screen);
                self.settings_subpage = SettingsSubpage::Main;
            }
            self.settings_inputs_dirty = true;
        } else {
            self.settings_subpage = SettingsSubpage::Main;
            self.settings_family_setup_open = false;
        }
        self.user_menu_open = false;
        self.families_menu_open = false;
        self.period_menu_open = false;
        self.money_filter_menu_open = false;
        self.report_period_menu_open = false;
        self.report_export_menu_open = false;
        self.report_share_dialog_open = false;
        self.selected_member_id = None;
        self.member_detail_return_screen = None;
        self.member_detail_tx_filter = MemberTxFilter::All;
        self.selected_recurring_rule_id = None;
        self.recurring_detail_return_screen = None;
        self.auth_prefs_open = false;
        self.show_command_palette = false;
        self.current_screen = screen;
    }

    pub fn open_terms_screen(&mut self) {
        self.terms_return_screen = Some(self.current_screen);
        self.select_screen(Screen::Terms);
    }

    pub fn close_terms_screen(&mut self) -> Screen {
        self.terms_return_screen
            .take()
            .unwrap_or(if self.is_authenticated {
                Screen::Settings
            } else {
                Screen::Auth
            })
    }

    pub fn open_notifications_screen(&mut self) {
        self.select_screen(Screen::Notifications);
    }

    pub fn close_notifications_screen(&mut self) -> Screen {
        self.notifications_return_screen
            .take()
            .filter(|s| *s != Screen::Notifications && s.requires_auth())
            .unwrap_or(Screen::Dashboard)
    }

    pub fn active_wallets(&self) -> &[Wallet] {
        &self.wallets
    }

    pub fn is_family_admin(&self) -> bool {
        self.active_scope.is_family() && self.active_role == FamilyRole::Head
    }

    pub fn can_create_wallet(&self) -> bool {
        !self.active_scope.is_family() || self.active_role == FamilyRole::Head
    }

    pub fn switch_locale(&mut self, locale: Locale) {
        self.locale = locale;
        for item in &mut self.notifications {
            item.message = item.event.format_notification(locale);
        }
    }

    pub fn toggle_theme(&mut self, db: Option<&LocalDatabase>) {
        let new_mode = self.theme_mode.toggle();
        self.set_theme_mode(new_mode, db);
    }

    pub fn set_radius_preset(&mut self, preset: CornerRadiusPreset) {
        self.radius_preset = preset;
        self.theme = SemanticTheme::from_config_with_radius(
            &self.theme_config,
            self.theme_mode,
            self.radius_preset.base_px(),
        );
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode, db: Option<&LocalDatabase>) {
        self.theme_mode = mode;
        self.theme = SemanticTheme::from_config_with_radius(
            &self.theme_config,
            self.theme_mode,
            self.radius_preset.base_px(),
        );
        crate::safe_area::platform::set_system_bars_contrast(self.theme_mode != ThemeMode::Dark);

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            self.save_theme_mode_to_db(database);
            if !self.user_id.is_nil() {
                let repo = CacheRepository::new(database);
                let prefs = self.theme_config.to_prefs(self.theme_mode);
                let _ = repo.save_theme_prefs(self.user_id, &prefs);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;
    }

    pub fn set_theme_config(&mut self, config: ThemeConfig, db: Option<&LocalDatabase>) {
        self.theme_config = config;
        self.theme = SemanticTheme::from_config_with_radius(
            &self.theme_config,
            self.theme_mode,
            self.radius_preset.base_px(),
        );
        crate::safe_area::platform::set_system_bars_contrast(self.theme_mode != ThemeMode::Dark);

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db
            && !self.user_id.is_nil()
        {
            let repo = CacheRepository::new(database);
            let prefs = self.theme_config.to_prefs(self.theme_mode);
            let _ = repo.save_theme_prefs(self.user_id, &prefs);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;
    }

    pub fn set_toast(&mut self, message: String, is_error: bool) {
        self.toast_id = self.toast_id.wrapping_add(1);
        self.toast_message = Some((message, is_error));
    }

    pub fn clear_toast(&mut self) {
        self.toast_message = None;
    }

    pub fn has_unread_notifications(&self) -> bool {
        self.unread_notifications_count > 0 || self.notifications.iter().any(|n| !n.is_read)
    }

    pub fn mark_all_notifications_as_read(&mut self) {
        for n in &mut self.notifications {
            n.is_read = true;
        }
        self.unread_notifications_count = 0;
    }

    pub fn is_own_category(&self, cat: &MoneyCategory) -> bool {
        cat.created_by
            .map(|uid| uid == self.user_id)
            .unwrap_or(!self.active_scope.is_family())
    }

    pub fn is_own_transaction(&self, tx: &Transaction) -> bool {
        tx.authorized_by == self.user_id
            && matches!(
                tx.tx_type,
                TransactionType::Income | TransactionType::Expense
            )
    }

    /// Resolves the custodian display name for a wallet from real PostgreSQL metadata.
    pub fn custodian_name_for_wallet(&self, wallet: &Wallet) -> Option<String> {
        if let Some(name) = self.wallet_custodian_names.get(&wallet.id) {
            return Some(name.clone());
        }
        if let Some(cid) = wallet.custodian_id {
            return self.actor_name(cid);
        }
        None
    }

    /// Resolves a wallet ID to its display name in the active scope.
    pub fn wallet_name(&self, wallet_id: Uuid) -> String {
        self.wallets
            .iter()
            .find(|w| w.id == wallet_id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| "\u{2014}".to_string())
    }

    /// Resolves a user ID to a real member name (or current user's name).
    pub fn actor_name(&self, user_id: Uuid) -> Option<String> {
        if user_id == self.user_id && !self.user_name.is_empty() {
            return Some(self.user_name.clone());
        }
        self.family_members
            .iter()
            .find(|m| m.user_id == user_id)
            .map(|m| {
                m.display_name
                    .clone()
                    .unwrap_or_else(|| m.full_name.clone())
            })
    }

    /// Resolves an acting member's avatar URL from current profile or cached family member lists.
    pub fn resolve_actor_avatar(&self, actor_name: &str) -> Option<&str> {
        let needle = actor_name.trim();
        if needle.is_empty() {
            return None;
        }
        if !self.user_name.trim().is_empty()
            && self.user_name.trim().eq_ignore_ascii_case(needle)
            && let Some(url) = self
                .user_avatar_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            return Some(url);
        }
        for member in self
            .family_members
            .iter()
            .chain(self.settings_family_members.iter())
        {
            let matches_full = member.full_name.trim().eq_ignore_ascii_case(needle);
            let matches_display = member
                .display_name
                .as_deref()
                .map(str::trim)
                .is_some_and(|d| d.eq_ignore_ascii_case(needle));
            if (matches_full || matches_display)
                && let Some(url) = member
                    .avatar_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                return Some(url);
            }
        }
        None
    }

    /// Process an incoming real-time event received from the WebSocket broadcast hub.
    pub fn apply_realtime_event(&mut self, event: RealtimeEvent, db: Option<&LocalDatabase>) {
        let formatted = event.format_notification(self.locale);
        let item = NotificationItem {
            id: Uuid::new_v4(),
            event: event.clone(),
            message: formatted.clone(),
            timestamp: Utc::now(),
            is_read: false,
        };

        self.updater.handle_realtime_event(&event);

        match &event {
            RealtimeEvent::IncomeAdded {
                wallet_id,
                new_wallet_balance,
                ..
            }
            | RealtimeEvent::ExpenseLogged {
                wallet_id,
                new_wallet_balance,
                ..
            } => {
                if let Some(w) = self.wallets.iter_mut().find(|w| w.id == *wallet_id) {
                    w.balance = *new_wallet_balance;
                }
            }
            _ => {}
        }

        let is_error = matches!(event, RealtimeEvent::FamilyJoinDeclined { .. });
        self.notifications.insert(0, item.clone());
        self.unread_notifications_count += 1;
        self.set_toast(formatted, is_error);

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            if !self.user_id.is_nil() {
                let view = umuryango_core_domain::models::UserNotificationView {
                    id: item.id,
                    event: item.event,
                    is_read: false,
                    created_at: item.timestamp,
                };
                let _ =
                    FamilyCacheRepository::new(database).upsert_notification(self.user_id, &view);
            }
            self.load_from_db(database);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;
    }

    // ================= KPI COMPUTATIONS =================

    pub fn total_balance(&self) -> Decimal {
        self.wallets.iter().map(|w| w.balance).sum()
    }

    pub fn total_income(&self) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.tx_type == TransactionType::Income)
            .map(|t| t.amount)
            .sum()
    }

    pub fn total_expenses(&self) -> Decimal {
        self.transactions
            .iter()
            .filter(|t| t.tx_type == TransactionType::Expense)
            .map(|t| t.amount)
            .sum()
    }

    pub fn active_projects_budget(&self) -> Decimal {
        self.projects
            .iter()
            .filter(|p| p.is_linked_to_savings())
            .map(|p| p.target_amount)
            .sum()
    }

    /// Computes dynamic expense breakdown by category from real transactions.
    /// Returns `(category, amount, percentage)` sorted descending by amount.
    pub fn expense_category_breakdown(&self) -> Vec<(String, Decimal, i32)> {
        let mut totals: HashMap<String, Decimal> = HashMap::new();
        let mut grand_total = Decimal::ZERO;

        for tx in &self.transactions {
            if tx.tx_type == TransactionType::Expense && tx.amount > Decimal::ZERO {
                *totals.entry(tx.category.clone()).or_insert(Decimal::ZERO) += tx.amount;
                grand_total += tx.amount;
            }
        }

        if grand_total <= Decimal::ZERO {
            return Vec::new();
        }

        let mut rows: Vec<(String, Decimal, i32)> = totals
            .into_iter()
            .map(|(cat, amt)| {
                let pct = ((amt / grand_total) * Decimal::from(100))
                    .round()
                    .to_i32()
                    .unwrap_or(0);
                (cat, amt, pct)
            })
            .collect();

        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(6);
        rows
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
