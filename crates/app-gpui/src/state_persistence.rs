use umuryango_core_domain::DomainError;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::ledger::LedgerValidator;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FamilyRelationship, TransactionType};
use umuryango_core_domain::models::{FamilyRole, MoneyCategory, Transaction};
use umuryango_core_domain::scope::LedgerScope;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::db_facade::LocalDatabase;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{
    CacheRepository, FamilyCacheRepository, ProjectRepository, RecurringRepository, SyncMutation,
    SyncQueueRepository,
};
use crate::state::{
    AppState, AuthViewMode, CashFlowSubTab, CommitSubTab, MemberTxFilter, MoneyCashflowFilter,
    MoneyLoanFilter, MoneyRecurringFilter, MoneyTab, OnboardingStep, ProjectsFilter, ReportPeriod,
    Screen, SettingsSubpage,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::state::{
    CornerRadiusPreset, NotificationItem, NotificationPreferences, SESSION_KEY_FAMILY_ID,
    SESSION_KEY_LOCALE, SESSION_KEY_TOKEN, SESSION_KEY_USER_AVATAR, SESSION_KEY_USER_BIRTH_DATE,
    SESSION_KEY_USER_EMAIL, SESSION_KEY_USER_GENDER, SESSION_KEY_USER_ID, SESSION_KEY_USER_NAME,
    SESSION_KEY_USER_PHONE, SETTINGS_KEY_ANDROID_PUSH_PROMPTED, SETTINGS_KEY_DEVICE_FINGERPRINT,
    SETTINGS_KEY_NOTIFICATION_PREFS, SETTINGS_KEY_RADIUS_PRESET, SETTINGS_KEY_THEME_PREFERENCE,
    ThemePreferenceMode,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::theme::{SemanticTheme, ThemeConfig, ThemeMode};
#[cfg(not(target_arch = "wasm32"))]
use chrono::NaiveDate;

impl AppState {
    /// Reloads cached entities matching active scope from SQLite (never seeds fake records).
    #[cfg(target_arch = "wasm32")]
    pub fn load_from_db(&mut self, _db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_db(&mut self, db: &LocalDatabase) {
        let repo = CacheRepository::new(db);
        let project_repo = ProjectRepository::new(db);
        let recurring_repo = RecurringRepository::new(db);
        let fam_repo = FamilyCacheRepository::new(db);
        let queue = SyncQueueRepository::new(db);

        if !self.user_id.is_nil()
            && let Ok(Some(prefs)) = repo.get_theme_prefs(self.user_id)
        {
            self.theme_config = ThemeConfig::from_prefs(&prefs);
            self.theme_mode = if prefs.theme_mode == "dark" {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            self.theme = SemanticTheme::from_config_with_radius(
                &self.theme_config,
                self.theme_mode,
                self.radius_preset.base_px(),
            );
            crate::safe_area::platform::set_system_bars_contrast(
                self.theme_mode != ThemeMode::Dark,
            );
        }

        let currently_online = self.sync_status != SyncStatus::Offline;
        if let Ok(st) = queue.sync_status(currently_online) {
            self.sync_status = st;
        }

        if !self.is_authenticated {
            return;
        }

        if !self.user_id.is_nil() {
            let cached_families = fam_repo
                .list_families_for_user(self.user_id)
                .unwrap_or_default();
            if !cached_families.is_empty() {
                self.families = cached_families;
            }
        }

        if let LedgerScope::Family { family_id } = self.active_scope {
            if let Some(fam) = self.families.iter().find(|f| f.id == family_id) {
                self.active_family_id = Some(fam.id);
                self.active_family_name = Some(fam.name.clone());
                self.active_family_invite_code = fam.invite_code.clone();
                self.active_role = fam.role;
            }
            self.family_members = fam_repo.list_family_members(family_id).unwrap_or_default();
            self.family_join_requests = fam_repo.list_join_requests(family_id).unwrap_or_default();
        } else {
            self.family_members.clear();
            self.family_join_requests.clear();
            self.selected_member_id = None;
            self.member_detail_return_screen = None;
            self.member_detail_tx_filter = MemberTxFilter::All;
        }

        if let Some(settings_fid) = self
            .settings_family_id
            .or(self.active_family_id)
            .or_else(|| self.families.first().map(|f| f.id))
        {
            if self.settings_family_members.is_empty() {
                self.settings_family_members = fam_repo
                    .list_family_members(settings_fid)
                    .unwrap_or_default();
            }
            if self.settings_family_join_requests.is_empty() {
                self.settings_family_join_requests = fam_repo
                    .list_join_requests(settings_fid)
                    .unwrap_or_default();
            }
        }

        self.wallets = repo.list_wallets(&self.active_scope).unwrap_or_default();
        self.wallet_custodian_names = fam_repo
            .list_wallet_custodian_names(&self.active_scope)
            .unwrap_or_default();
        self.categories = repo
            .list_money_categories(&self.active_scope)
            .unwrap_or_default();
        self.transactions = repo
            .list_transactions(&self.active_scope, 100)
            .unwrap_or_default();
        self.report_transactions = repo
            .list_transactions(&self.active_scope, 50_000)
            .unwrap_or_default();
        self.recurring_rules = recurring_repo
            .list_recurring_rules(&self.active_scope)
            .unwrap_or_default();
        self.recurring_payments = recurring_repo
            .list_recurring_payments(&self.active_scope)
            .unwrap_or_default();
        self.loans = repo.list_loans(&self.active_scope).unwrap_or_default();
        self.future_plans = repo
            .list_future_plans(&self.active_scope)
            .unwrap_or_default();
        self.projects = project_repo
            .list_projects(&self.active_scope)
            .unwrap_or_default();

        if !self.user_id.is_nil() {
            let cached_notifs = fam_repo
                .list_notifications(self.user_id, 200)
                .unwrap_or_default();
            if !cached_notifs.is_empty() {
                for row in &cached_notifs {
                    self.shown_db_notification_ids.insert(row.id);
                }
                self.notifications = cached_notifs
                    .into_iter()
                    .map(|row| NotificationItem {
                        id: row.id,
                        event: row.event.clone(),
                        message: row.event.format_notification(self.locale),
                        timestamp: row.created_at,
                        is_read: row.is_read,
                    })
                    .collect();
                self.unread_notifications_count =
                    self.notifications.iter().filter(|n| !n.is_read).count();
            }
        }
    }

    /// Persists active authenticated session metadata into local SQLite `app_config`.
    #[cfg(target_arch = "wasm32")]
    pub fn save_session_to_db(&self, _db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_session_to_db(&self, db: &LocalDatabase) {
        if let Some(ref token) = self.auth_token {
            let _ = db.set_config(SESSION_KEY_TOKEN, token);
            let _ = db.set_config(SESSION_KEY_USER_ID, &self.user_id.to_string());
            let _ = db.set_config(SESSION_KEY_USER_NAME, &self.user_name);
            let _ = db.set_config(SESSION_KEY_USER_PHONE, &self.user_phone);
            let _ = db.set_config(
                SESSION_KEY_USER_GENDER,
                FamilyRelationship::normalize_gender(&self.user_gender),
            );
            let _ = db.set_config(
                SESSION_KEY_USER_AVATAR,
                self.user_avatar_url.as_deref().unwrap_or(""),
            );
            let _ = db.set_config(
                SESSION_KEY_USER_EMAIL,
                self.user_email.as_deref().unwrap_or(""),
            );
            let birth_str = self
                .user_birth_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let _ = db.set_config(SESSION_KEY_USER_BIRTH_DATE, &birth_str);
            let _ = db.set_config(SESSION_KEY_LOCALE, self.locale.as_str());
            let fam_val = self
                .active_family_id
                .map(|id| id.to_string())
                .unwrap_or_default();
            let _ = db.set_config(SESSION_KEY_FAMILY_ID, &fam_val);
            if !self.user_id.is_nil() && !self.families.is_empty() {
                let _ = FamilyCacheRepository::new(db)
                    .replace_families_for_user(self.user_id, &self.families);
            }
        }
    }

    /// Restores a previously saved session token & user profile from SQLite `app_config`.
    #[cfg(target_arch = "wasm32")]
    pub fn restore_session_from_db(&mut self, _db: &LocalDatabase) -> Option<String> {
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn restore_session_from_db(&mut self, db: &LocalDatabase) -> Option<String> {
        let token = db.get_config(SESSION_KEY_TOKEN).ok()??;
        if token.trim().is_empty() {
            return None;
        }
        let user_id_str = db.get_config(SESSION_KEY_USER_ID).ok()??;
        let user_id = Uuid::parse_str(&user_id_str).ok()?;
        let user_name = db
            .get_config(SESSION_KEY_USER_NAME)
            .ok()
            .flatten()
            .unwrap_or_default();
        let user_phone = db
            .get_config(SESSION_KEY_USER_PHONE)
            .ok()
            .flatten()
            .unwrap_or_default();
        let user_gender = db
            .get_config(SESSION_KEY_USER_GENDER)
            .ok()
            .flatten()
            .map(|s| FamilyRelationship::normalize_gender(&s).to_string())
            .unwrap_or_else(|| "OTHER".to_string());
        let user_avatar_url = db
            .get_config(SESSION_KEY_USER_AVATAR)
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let user_email = db
            .get_config(SESSION_KEY_USER_EMAIL)
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let user_birth_date = db
            .get_config(SESSION_KEY_USER_BIRTH_DATE)
            .ok()
            .flatten()
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
        if let Ok(Some(loc)) = db.get_config(SESSION_KEY_LOCALE) {
            self.locale = match loc.as_str() {
                "en" => Locale::En,
                _ => Locale::Rw,
            };
        }
        let saved_family_id = db
            .get_config(SESSION_KEY_FAMILY_ID)
            .ok()
            .flatten()
            .and_then(|s| Uuid::parse_str(&s).ok());

        self.user_id = user_id;
        self.user_name = user_name;
        self.user_phone = user_phone;
        self.user_gender = user_gender;
        self.user_avatar_url = user_avatar_url;
        self.user_email = user_email;
        self.user_birth_date = user_birth_date;
        self.restore_settings_from_db(db);
        self.auth_token = Some(token.clone());
        self.is_authenticated = true;
        self.active_family_id = saved_family_id;
        self.active_scope = match saved_family_id {
            Some(family_id) => LedgerScope::Family { family_id },
            None => LedgerScope::Personal { user_id },
        };
        self.current_screen = Screen::Dashboard;
        self.load_from_db(db);
        Some(token)
    }

    /// Clears persisted session keys from SQLite `app_config`.
    #[cfg(target_arch = "wasm32")]
    pub fn clear_session_in_db(_db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn clear_session_in_db(db: &LocalDatabase) {
        if let Ok(Some(uid_str)) = db.get_config(SESSION_KEY_USER_ID)
            && let Ok(uid) = Uuid::parse_str(&uid_str)
        {
            let _ = FamilyCacheRepository::new(db).clear_user_caches(uid);
        }
        for key in [
            SESSION_KEY_TOKEN,
            SESSION_KEY_USER_ID,
            SESSION_KEY_USER_NAME,
            SESSION_KEY_USER_PHONE,
            SESSION_KEY_USER_GENDER,
            SESSION_KEY_USER_AVATAR,
            SESSION_KEY_USER_EMAIL,
            SESSION_KEY_USER_BIRTH_DATE,
            SESSION_KEY_FAMILY_ID,
        ] {
            let _ = db.set_config(key, "");
        }
    }

    /// Resets all user-scoped state upon logout or expired session.
    pub fn reset_session(&mut self) {
        self.user_id = Uuid::nil();
        self.user_name.clear();
        self.user_phone.clear();
        self.user_email = None;
        self.user_birth_date = None;
        self.user_gender = "OTHER".to_string();
        self.user_avatar_url = None;
        self.settings_subpage = SettingsSubpage::Main;
        self.settings_return_screen = None;
        self.settings_profile_name_draft.clear();
        self.settings_profile_birth_day = None;
        self.settings_profile_birth_month = None;
        self.settings_profile_birth_year = None;
        self.settings_profile_phone_draft.clear();
        self.settings_profile_gender_draft = "MALE".to_string();
        self.settings_profile_google_link_pending = false;
        self.settings_family_id = None;
        self.settings_family_members.clear();
        self.settings_family_join_requests.clear();
        self.settings_family_name_draft.clear();
        self.settings_family_desc_draft.clear();
        self.settings_family_invite_phone.clear();
        self.settings_family_setup_open = false;
        self.settings_family_setup_tab = 0;
        self.user_devices.clear();
        self.auth_token = None;
        self.is_authenticated = false;
        self.active_scope = LedgerScope::Personal {
            user_id: Uuid::nil(),
        };
        self.active_family_id = None;
        self.active_family_name = None;
        self.active_family_invite_code = None;
        self.active_role = FamilyRole::Member;
        self.families.clear();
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
        self.pending_invites.clear();
        self.my_join_requests.clear();
        self.onboarding_invite_roles.clear();
        self.notifications.clear();
        self.unread_notifications_count = 0;
        self.shown_db_notification_ids.clear();
        self.notifications_return_screen = None;
        self.notifications_unread_only = false;
        self.show_quick_entry = false;
        self.active_modal = None;
        self.active_category_dialog = None;
        self.category_form_name.clear();
        self.user_menu_open = false;
        self.families_menu_open = false;
        self.show_command_palette = false;
        self.command_query.clear();
        self.dashboard_period = None;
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
        self.report_period = ReportPeriod::Month;
        self.report_anchor_date = chrono::Utc::now().date_naive();
        self.report_include_tx_appendix = false;
        self.report_period_menu_open = false;
        self.report_export_menu_open = false;
        self.report_share_dialog_open = false;
        self.report_last_export_path = None;
        self.is_busy = false;
        self.auth_password.clear();
        self.auth_confirm_password.clear();
        self.auth_mode_register = false;
        self.auth_view_mode = AuthViewMode::Welcome;
        self.auth_register_step = 1;
        self.auth_gender = "MALE".to_string();
        self.auth_terms_accepted = false;
        self.terms_return_screen = None;
        self.auth_prefs_open = false;
        self.google_oauth_pending = false;
        self.auth_birth_day = None;
        self.auth_birth_month = None;
        self.auth_birth_year = None;
        self.auth_google_signup_token = None;
        self.auth_google_email = None;
        self.auth_google_avatar_url = None;
        self.pending_auth_full_name_prefill = None;
        self.pending_auth_clear_passwords = true;
        self.pending_auth_focus = None;
        self.auth_step_transition_id = 0;
        self.auth_step_direction = 1;
        self.onboarding_step = OnboardingStep::Choose;
        self.onboarding_family_name.clear();
        self.onboarding_family_role = None;
        self.onboarding_phone_draft.clear();
        self.onboarding_member_phones.clear();
        self.onboarding_join_code.clear();
        self.pending_onboarding_inputs_clear = true;
        self.android_fcm_token = None;
        self.pending_notification_deep_link = None;
        self.current_screen = Screen::Auth;
    }

    /// Persists a custom money category to local SQLite (and optionally the offline sync queue)
    /// and updates the in-memory `categories` list in alphabetical order.
    pub fn save_money_category_local(
        &mut self,
        category: MoneyCategory,
        db: Option<&LocalDatabase>,
        enqueue_sync: bool,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            let repo = CacheRepository::new(database);
            let _ = repo.upsert_money_category(&category);

            if enqueue_sync {
                let queue = SyncQueueRepository::new(database);
                let _ = queue.enqueue(&SyncMutation::CreateCategory {
                    idempotency_key: category.id,
                    scope: self.active_scope.as_str().to_string(),
                    family_id: self.active_scope.family_id(),
                    kind: category.kind,
                    name: category.name.clone(),
                });
                let online = self.sync_status != SyncStatus::Offline;
                if let Ok(st) = queue.sync_status(online) {
                    self.sync_status = st;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (db, enqueue_sync);

        if let Some(existing) = self.categories.iter_mut().find(|c| c.id == category.id) {
            *existing = category;
        } else {
            self.categories.push(category);
        }
        self.categories.sort_by_key(|a| a.name.to_lowercase());
    }

    pub fn update_money_category_local(
        &mut self,
        category: MoneyCategory,
        previous_name: Option<&str>,
        db: Option<&LocalDatabase>,
        enqueue_sync: bool,
    ) {
        if let Some(old) = previous_name
            && !old.trim().eq_ignore_ascii_case(category.name.trim())
        {
            for tx in &mut self.transactions {
                if tx.category.trim().eq_ignore_ascii_case(old.trim()) {
                    tx.category = category.name.clone();
                }
            }
            for tx in &mut self.report_transactions {
                if tx.category.trim().eq_ignore_ascii_case(old.trim()) {
                    tx.category = category.name.clone();
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            let repo = CacheRepository::new(database);
            let _ = repo.upsert_money_category(&category);
            if let Some(old) = previous_name
                && !old.trim().eq_ignore_ascii_case(category.name.trim())
            {
                let _ =
                    repo.rename_category_in_transactions(&self.active_scope, old, &category.name);
            }
            if enqueue_sync {
                let queue = SyncQueueRepository::new(database);
                let _ = queue.enqueue(&SyncMutation::UpdateCategory {
                    category_id: category.id,
                    kind: category.kind,
                    name: category.name.clone(),
                    is_active: category.is_active,
                });
                let online = self.sync_status != SyncStatus::Offline;
                if let Ok(st) = queue.sync_status(online) {
                    self.sync_status = st;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (db, enqueue_sync);

        if let Some(existing) = self.categories.iter_mut().find(|c| c.id == category.id) {
            *existing = category;
        } else {
            self.categories.push(category);
        }
        self.categories.sort_by_key(|a| a.name.to_lowercase());
    }

    pub fn delete_money_category_local(
        &mut self,
        category_id: Uuid,
        db: Option<&LocalDatabase>,
        enqueue_sync: bool,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            let repo = CacheRepository::new(database);
            let _ = repo.delete_money_category(category_id);
            if enqueue_sync {
                let queue = SyncQueueRepository::new(database);
                let _ = queue.enqueue(&SyncMutation::DeleteCategory { category_id });
                let online = self.sync_status != SyncStatus::Offline;
                if let Ok(st) = queue.sync_status(online) {
                    self.sync_status = st;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (db, enqueue_sync);

        self.categories.retain(|c| c.id != category_id);
    }

    /// Logs a transaction offline: validates invariants via core-domain, applies balance updates,
    /// and persists to SQLite cache and sync queue for later cloud replay.
    pub fn log_transaction_offline(
        &mut self,
        tx: Transaction,
        actor_role: FamilyRole,
        db: Option<&LocalDatabase>,
    ) -> Result<(), DomainError> {
        LedgerValidator::validate_and_apply_transaction(&tx, actor_role, &mut self.wallets)?;

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(database) = db {
            let repo = CacheRepository::new(database);
            let queue = SyncQueueRepository::new(database);

            let _ = repo.save_transaction(&tx);
            for w in &self.wallets {
                let _ = repo.upsert_wallet(w);
            }

            let mutation = match tx.tx_type {
                TransactionType::Handover => SyncMutation::CreateHandover {
                    idempotency_key: tx.id,
                    family_id: self.active_scope.family_id().unwrap_or_default(),
                    source_wallet_id: tx.source_wallet_id,
                    destination_wallet_id: tx.destination_wallet_id.unwrap_or_default(),
                    amount: tx.amount,
                    notes: tx.description.clone(),
                },
                _ => SyncMutation::CreateTransaction {
                    idempotency_key: tx.id,
                    scope: self.active_scope.as_str().to_string(),
                    family_id: self.active_scope.family_id(),
                    source_wallet_id: tx.source_wallet_id,
                    destination_wallet_id: tx.destination_wallet_id,
                    tx_type: tx.tx_type,
                    amount: tx.amount,
                    category: tx.category.clone(),
                    description: tx.description.clone(),
                    paid_to: tx.paid_to.clone(),
                    receipt_url: None,
                    tx_date: Some(tx.tx_date),
                    authorized_by: Some(tx.authorized_by),
                },
            };

            let _ = queue.enqueue(&mutation);
            let online = self.sync_status != SyncStatus::Offline;
            if let Ok(st) = queue.sync_status(online) {
                self.sync_status = st;
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;

        self.report_transactions.insert(0, tx.clone());
        self.transactions.insert(0, tx);
        Ok(())
    }
}

impl AppState {
    #[cfg(target_arch = "wasm32")]
    pub fn ensure_device_fingerprint(&mut self, _db: Option<&LocalDatabase>) -> String {
        if self.device_fingerprint.is_empty() {
            self.device_fingerprint = Uuid::new_v4().to_string();
        }
        self.device_fingerprint.clone()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn ensure_device_fingerprint(&mut self, db: Option<&LocalDatabase>) -> String {
        if !self.device_fingerprint.trim().is_empty() {
            return self.device_fingerprint.clone();
        }
        if let Some(database) = db
            && let Ok(Some(saved)) = database.get_config(SETTINGS_KEY_DEVICE_FINGERPRINT)
            && !saved.trim().is_empty()
        {
            self.device_fingerprint = saved.trim().to_string();
            return self.device_fingerprint.clone();
        }
        let generated = Uuid::new_v4().to_string();
        self.device_fingerprint = generated.clone();
        if let Some(database) = db {
            let _ = database.set_config(SETTINGS_KEY_DEVICE_FINGERPRINT, &generated);
        }
        generated
    }

    #[cfg(target_arch = "wasm32")]
    pub fn save_settings_to_db(&self, _db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_settings_to_db(&self, db: &LocalDatabase) {
        let pref_str = match self.theme_preference {
            ThemePreferenceMode::System => "system",
            ThemePreferenceMode::Light => "light",
            ThemePreferenceMode::Dark => "dark",
        };
        let _ = db.set_config(SETTINGS_KEY_THEME_PREFERENCE, pref_str);
        let _ = db.set_config(SETTINGS_KEY_RADIUS_PRESET, self.radius_preset.slug());
        if let Ok(notif_json) = serde_json::to_string(&self.notification_prefs) {
            let _ = db.set_config(SETTINGS_KEY_NOTIFICATION_PREFS, &notif_json);
        }
        let _ = db.set_config(
            SETTINGS_KEY_ANDROID_PUSH_PROMPTED,
            if self.android_push_permission_prompted {
                "true"
            } else {
                "false"
            },
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub fn restore_settings_from_db(&mut self, _db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn restore_settings_from_db(&mut self, db: &LocalDatabase) {
        let _ = self.ensure_device_fingerprint(Some(db));
        if let Ok(Some(raw_radius)) = db.get_config(SETTINGS_KEY_RADIUS_PRESET) {
            self.radius_preset = CornerRadiusPreset::from_slug(&raw_radius);
        }
        if let Ok(Some(pref)) = db.get_config(SETTINGS_KEY_THEME_PREFERENCE) {
            self.theme_preference = match pref.trim().to_ascii_lowercase().as_str() {
                "light" => ThemePreferenceMode::Light,
                "dark" => ThemePreferenceMode::Dark,
                _ => ThemePreferenceMode::System,
            };
            match self.theme_preference {
                ThemePreferenceMode::Light => {
                    self.theme_mode = ThemeMode::Light;
                }
                ThemePreferenceMode::Dark => {
                    self.theme_mode = ThemeMode::Dark;
                }
                ThemePreferenceMode::System => {}
            }
        }
        self.theme = SemanticTheme::from_config_with_radius(
            &self.theme_config,
            self.theme_mode,
            self.radius_preset.base_px(),
        );
        if let Ok(Some(raw)) = db.get_config(SETTINGS_KEY_NOTIFICATION_PREFS)
            && let Ok(parsed) = serde_json::from_str::<NotificationPreferences>(&raw)
        {
            self.notification_prefs = parsed;
        }
        if let Ok(Some(prompted)) = db.get_config(SETTINGS_KEY_ANDROID_PUSH_PROMPTED) {
            self.android_push_permission_prompted = prompted.trim().eq_ignore_ascii_case("true");
        }
    }
}
