use umuryango_core_domain::DomainError;
use umuryango_core_domain::ledger::LedgerValidator;
use umuryango_core_domain::models::{CategoryKind, FamilyRole, MoneyCategory, Transaction};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FamilyRelationship, TransactionType};
use umuryango_core_domain::scope::LedgerScope;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_i18n::Locale;
use uuid::Uuid;

use crate::db_facade::LocalDatabase;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{CacheRepository, RecurringRepository, SyncMutation, SyncQueueRepository};
use crate::state::{
    AppState, AuthViewMode, CommitSubTab, MoneyCashflowFilter, MoneyLoanFilter,
    MoneyRecurringFilter, MoneyTab, OnboardingStep, Screen,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::state::{
    SESSION_KEY_FAMILY_ID, SESSION_KEY_LOCALE, SESSION_KEY_TOKEN, SESSION_KEY_USER_AVATAR,
    SESSION_KEY_USER_GENDER, SESSION_KEY_USER_ID, SESSION_KEY_USER_NAME, SESSION_KEY_USER_PHONE,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::theme::{SemanticTheme, ThemeConfig, ThemeMode};

impl AppState {
    /// Reloads cached entities matching active scope from SQLite (never seeds fake records).
    #[cfg(target_arch = "wasm32")]
    pub fn load_from_db(&mut self, _db: &LocalDatabase) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_db(&mut self, db: &LocalDatabase) {
        let repo = CacheRepository::new(db);
        let recurring_repo = RecurringRepository::new(db);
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
            self.theme = SemanticTheme::from_config(&self.theme_config, self.theme_mode);
            crate::safe_area::platform::set_system_bars_contrast(
                self.theme_mode != ThemeMode::Dark,
            );
        }

        if let Ok(st) = queue.sync_status(true) {
            self.sync_status = st;
        }

        if !self.is_authenticated {
            return;
        }

        self.wallets = repo.list_wallets(&self.active_scope).unwrap_or_default();
        self.categories = repo
            .list_money_categories(&self.active_scope)
            .unwrap_or_default();
        self.transactions = repo
            .list_transactions(&self.active_scope, 100)
            .unwrap_or_default();
        self.recurring_rules = recurring_repo
            .list_recurring_rules(&self.active_scope)
            .unwrap_or_default();
        self.loans = repo.list_loans(&self.active_scope).unwrap_or_default();
        self.future_plans = repo
            .list_future_plans(&self.active_scope)
            .unwrap_or_default();
        self.projects = match self.active_scope {
            LedgerScope::Family { family_id } => repo.list_projects(family_id).unwrap_or_default(),
            LedgerScope::Personal { .. } => Vec::new(),
        };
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
            let _ = db.set_config(SESSION_KEY_LOCALE, self.locale.as_str());
            let fam_val = self
                .active_family_id
                .map(|id| id.to_string())
                .unwrap_or_default();
            let _ = db.set_config(SESSION_KEY_FAMILY_ID, &fam_val);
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
        for key in [
            SESSION_KEY_TOKEN,
            SESSION_KEY_USER_ID,
            SESSION_KEY_USER_NAME,
            SESSION_KEY_USER_PHONE,
            SESSION_KEY_USER_GENDER,
            SESSION_KEY_USER_AVATAR,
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
        self.user_gender = "OTHER".to_string();
        self.user_avatar_url = None;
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
        self.recurring_rules.clear();
        self.projects.clear();
        self.loans.clear();
        self.future_plans.clear();
        self.family_members.clear();
        self.pending_invites.clear();
        self.notifications.clear();
        self.unread_notifications_count = 0;
        self.show_notifications_drawer = false;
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
        self.commit_sub_tab = CommitSubTab::Loans;
        self.money_cashflow_filter = MoneyCashflowFilter::All;
        self.money_loan_filter = MoneyLoanFilter::All;
        self.money_recurring_filter = MoneyRecurringFilter::All;
        self.money_cashflow_search.clear();
        self.money_loans_search.clear();
        self.money_handovers_search.clear();
        self.money_recurring_search.clear();
        self.period_menu_open = false;
        self.money_filter_menu_open = false;
        self.show_categories_sheet = false;
        self.money_share_kind = CategoryKind::Expense;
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
                if let Ok(st) = queue.sync_status(false) {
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
                if let Ok(st) = queue.sync_status(false) {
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
                if let Ok(st) = queue.sync_status(false) {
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
                },
            };

            let _ = queue.enqueue(&mutation);
            if let Ok(st) = queue.sync_status(false) {
                self.sync_status = st;
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = db;

        self.transactions.insert(0, tx);
        Ok(())
    }
}
