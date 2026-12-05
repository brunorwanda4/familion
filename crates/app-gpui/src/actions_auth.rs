//! Authentication, session lifecycle, onboarding, scope switching, and sync actions for `RootView`.

use gpui_kit::{Context, Window};
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
use umuryango_core_domain::models::{FamilyRelationship, FamilyRole};
use umuryango_core_domain::scope::LedgerScope;
use umuryango_i18n::Locale;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_i18n::{Translator, terms};
use uuid::Uuid;

use crate::RootView;
use crate::actions_auth_oauth::{
    normalize_registration_gender, normalize_rw_phone_input, validate_birth_date,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::api_bridge::ApiBridge;
#[cfg(not(target_arch = "wasm32"))]
use crate::state::AuthViewMode;
use crate::state::{OnboardingStep, Screen};

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{
    AuthResponse, CreateFamilyRequest, JoinFamilyRequest, LoginRequest, RegisterRequest,
};

#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn resolve_post_auth_gender(
    server_gender: Option<&str>,
    selected_auth_gender: &str,
    is_new_account: bool,
) -> String {
    let from_server = server_gender
        .map(FamilyRelationship::normalize_gender)
        .filter(|g| *g != "OTHER");
    if let Some(g) = from_server {
        return g.to_string();
    }
    if is_new_account {
        let from_form = FamilyRelationship::normalize_gender(selected_auth_gender);
        if from_form != "OTHER" {
            return from_form.to_string();
        }
    }
    "OTHER".to_string()
}

impl RootView {
    pub fn set_locale(&mut self, new_locale: Locale, cx: &mut Context<Self>) {
        if self.state.locale == new_locale {
            return;
        }
        self.state.switch_locale(new_locale);

        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(ref db) = self.db
                && let Ok(locked) = db.lock()
            {
                self.state.save_session_to_db(&locked);
                self.state.save_navigation_to_db(&locked);
            }
            let client = self.api.client.clone();
            let is_auth = self.state.is_authenticated;
            let fut = self.api.run(async move {
                client.set_locale(new_locale).await;
                if is_auth {
                    let _ = client.update_locale(new_locale).await;
                }
            });
            cx.spawn(async move |_, _| {
                fut.await;
            })
            .detach();
        }

        cx.notify();
    }

    pub fn toggle_locale(&mut self, cx: &mut Context<Self>) {
        let new_locale = match self.state.locale {
            Locale::Rw => Locale::En,
            Locale::En => Locale::Rw,
        };
        self.set_locale(new_locale, cx);
    }

    pub fn switch_to_family_scope(&mut self, cx: &mut Context<Self>) {
        self.state.families_menu_open = false;
        self.state.show_command_palette = false;
        if self.state.active_scope.is_family() {
            cx.notify();
            return;
        }
        let target = self
            .state
            .active_family_id
            .and_then(|fid| self.state.families.iter().find(|f| f.id == fid))
            .or_else(|| self.state.families.first())
            .cloned();

        if let Some(fam) = target {
            self.switch_to_family_by_id(fam.id, cx);
        } else {
            self.select_screen(Screen::Onboarding, cx);
        }
    }

    pub fn switch_to_family_by_id(&mut self, family_id: Uuid, cx: &mut Context<Self>) {
        self.state.families_menu_open = false;
        self.state.show_command_palette = false;
        if self.state.active_scope.family_id() == Some(family_id) {
            cx.notify();
            return;
        }
        let Some(fam) = self
            .state
            .families
            .iter()
            .find(|f| f.id == family_id)
            .cloned()
        else {
            cx.notify();
            return;
        };

        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state.switch_scope(
            LedgerScope::Family { family_id: fam.id },
            Some(fam.name),
            fam.invite_code,
            fam.role,
            db_lock.as_deref(),
        );
        drop(db_lock);
        self.sync_default_wallets();
        cx.notify();
        self.refresh_active_scope(cx);
        self.register_current_device(cx);
    }

    pub fn switch_to_personal_scope(&mut self, cx: &mut Context<Self>) {
        self.state.families_menu_open = false;
        self.state.show_command_palette = false;
        if !self.state.active_scope.is_family() {
            cx.notify();
            return;
        }
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        let scope = LedgerScope::Personal {
            user_id: self.state.user_id,
        };
        self.state
            .switch_scope(scope, None, None, FamilyRole::Member, db_lock.as_deref());
        drop(db_lock);
        self.sync_default_wallets();
        cx.notify();
        self.refresh_active_scope(cx);
    }

    pub fn sync_default_wallets(&mut self) {
        let wallets = self.state.active_wallets();
        self.quick_entry_form.source_wallet_id = wallets.first().map(|w| w.id);
        self.quick_entry_form.destination_wallet_id = wallets.get(1).map(|w| w.id);
    }

    pub fn handle_logout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        self.state.reset_session();

        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(ref db) = self.db
                && let Ok(locked) = db.lock()
            {
                crate::state::AppState::clear_session_in_db(&locked);
                self.state.save_navigation_to_db(&locked);
            }
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                client.set_token(None).await;
            });
            cx.spawn(async move |_, _| {
                fut.await;
            })
            .detach();
        }

        self.auth_inputs.clear_all(window, cx);
        self.onboarding_inputs.clear_all(window, cx);
        self.quick_entry_inputs.reset(window, cx);
        self.entity_modal_inputs.reset(window, cx);
        self.settings_inputs.clear_all(window, cx);
        self.state
            .set_toast(umuryango_i18n::t(locale, "auth.logged_out"), false);
        cx.notify();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn handle_session_expired(&mut self, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        self.state.reset_session();

        if let Some(ref db) = self.db
            && let Ok(locked) = db.lock()
        {
            crate::state::AppState::clear_session_in_db(&locked);
            self.state.save_navigation_to_db(&locked);
        }
        let client = self.api.client.clone();
        let fut = self.api.run(async move {
            client.set_token(None).await;
        });
        cx.spawn(async move |_, _| {
            fut.await;
        })
        .detach();

        self.state
            .set_toast(umuryango_i18n::t(locale, "auth.session_expired"), true);
        cx.notify();
    }

    /// Refreshes all data for the currently active scope directly from PostgreSQL via `api-server`.
    pub fn refresh_active_scope(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.state.is_authenticated {
                return;
            }
            let client = self.api.client.clone();
            let scope = self.state.active_scope;
            let db = self.db.clone();
            let locale = self.state.locale;

            let fut = self
                .api
                .run(async move { ApiBridge::fetch_scope_snapshot(client, scope, db).await });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(snap) => {
                            this.state.apply_scope_snapshot(snap);
                            this.sync_default_wallets();
                            if let Some(ref db_arc) = this.db
                                && let Ok(locked) = db_arc.lock()
                            {
                                this.state.save_session_to_db(&locked);
                            }
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            if err.is_network_error() {
                                this.state.sync_status = SyncStatus::Offline;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = cx;
        }
    }

    /// Restores a previously saved JWT token on startup and verifies it against PostgreSQL.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn verify_restored_session(&mut self, token: String, cx: &mut Context<Self>) {
        let client = self.api.client.clone();
        let locale = self.state.locale;
        let scope = self.state.active_scope;
        let db = self.db.clone();

        let fut = self.api.run(async move {
            client.set_token(Some(token)).await;
            client.set_locale(locale).await;
            ApiBridge::fetch_scope_snapshot(client, scope, db).await
        });

        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.startup_verify_pending = false;
                match res {
                    Ok(snap) => {
                        this.state.apply_scope_snapshot(snap);
                        this.sync_default_wallets();
                        if let Some(ref db_arc) = this.db
                            && let Ok(locked) = db_arc.lock()
                        {
                            this.state.save_session_to_db(&locked);
                        }
                        this.register_current_device(cx);
                    }
                    Err(err) => {
                        if err.is_unauthorized() {
                            this.handle_session_expired(cx);
                            if this.startup_min_elapsed {
                                this.finish_startup_loading(cx);
                            }
                            return;
                        }
                        if err.is_network_error() {
                            this.state.sync_status = SyncStatus::Offline;
                        }
                    }
                }
                if this.startup_min_elapsed {
                    this.finish_startup_loading(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn handle_login_submit(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let phone = match normalize_rw_phone_input(&self.state.auth_phone) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };
        let password = self.state.auth_password.clone();
        if password.is_empty() {
            self.state
                .set_toast(umuryango_i18n::t(locale, "auth.password_required"), true);
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let req = LoginRequest {
                phone: Some(phone.clone()),
                login: Some(phone.clone()),
                email: None,
                password,
            };
            let fut = self.api.run(async move {
                client.set_locale(locale).await;
                client.login(&req).await
            });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(auth) => {
                            this.apply_auth_response(auth, phone, false, cx);
                        }
                        Err(err) => {
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = phone;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_register_submit(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let full_name = self.state.auth_full_name.trim().to_string();
        let password = self.state.auth_password.clone();
        let confirm = self.state.auth_confirm_password.clone();
        let gender = normalize_registration_gender(&self.state.auth_gender);
        self.state.auth_gender = gender.clone();

        if full_name.is_empty() {
            self.state
                .set_toast(umuryango_i18n::t(locale, "auth.full_name_required"), true);
            cx.notify();
            return;
        }
        let phone = match normalize_rw_phone_input(&self.state.auth_phone) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };
        if !self.state.auth_terms_accepted {
            self.state
                .set_toast(umuryango_i18n::t(locale, "legal.consent_required"), true);
            cx.notify();
            return;
        }
        #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
        let birth_date = match validate_birth_date(
            self.state.auth_birth_day,
            self.state.auth_birth_month,
            self.state.auth_birth_year,
            chrono::Utc::now().date_naive(),
        ) {
            Ok(d) => d,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };
        if password.len() < 6 {
            self.state
                .set_toast(umuryango_i18n::t(locale, "auth.password_too_short"), true);
            cx.notify();
            return;
        }
        if password != confirm {
            self.state
                .set_toast(umuryango_i18n::t(locale, "auth.passwords_mismatch"), true);
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let req = RegisterRequest {
                full_name,
                phone: Some(phone.clone()),
                phone_number: Some(phone.clone()),
                gender: Some(gender),
                password,
                confirm_password: Some(confirm),
                email: self.state.auth_google_email.clone(),
                avatar_url: self.state.auth_google_avatar_url.clone(),
                preferred_locale: Some(locale),
                birth_date: Some(birth_date),
                google_signup_token: self.state.auth_google_signup_token.clone(),
            };
            let fut = self.api.run(async move {
                client.set_locale(locale).await;
                client.register(&req).await
            });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(auth) => {
                            this.apply_auth_response(auth, phone, true, cx);
                        }
                        Err(err) => {
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (phone, gender);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn apply_auth_response(
        &mut self,
        auth: AuthResponse,
        fallback_phone: String,
        is_new_account: bool,
        cx: &mut Context<Self>,
    ) {
        let user_id = auth
            .user
            .as_ref()
            .map(|u| u.id)
            .or(auth.user_id)
            .unwrap_or_else(Uuid::nil);
        let user_name = auth
            .user
            .as_ref()
            .map(|u| u.full_name.clone())
            .or(auth.full_name)
            .unwrap_or_default();
        let user_phone = auth
            .user
            .as_ref()
            .and_then(|u| u.phone_number.clone())
            .unwrap_or(fallback_phone);
        let user_gender = resolve_post_auth_gender(
            auth.user.as_ref().map(|u| u.gender.as_str()),
            &self.state.auth_gender,
            is_new_account,
        );
        let user_avatar_url = auth
            .user
            .as_ref()
            .and_then(|u| u.avatar_url.clone())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let user_email = auth
            .user
            .as_ref()
            .and_then(|u| u.email.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let user_birth_date = auth.user.as_ref().and_then(|u| u.birth_date);

        if let Some(loc) = auth
            .user
            .as_ref()
            .map(|u| u.preferred_locale)
            .or(auth.locale)
        {
            self.state.locale = loc;
        }

        self.state.user_id = user_id;
        self.state.user_name = user_name;
        self.state.user_phone = user_phone;
        self.state.user_gender = user_gender;
        self.state.user_avatar_url = user_avatar_url;
        self.state.user_email = user_email;
        self.state.user_birth_date = user_birth_date;
        self.state.settings_inputs_dirty = true;
        self.state.auth_token = Some(auth.token);
        self.state.is_authenticated = true;
        self.state.auth_mode_register = false;
        self.state.auth_view_mode = AuthViewMode::Welcome;
        self.state.auth_register_step = 1;
        self.state.auth_gender = "MALE".to_string();
        self.state.auth_terms_accepted = false;
        self.state.terms_return_screen = None;
        self.state.auth_prefs_open = false;
        self.state.google_oauth_pending = false;
        self.state.onboarding_step = OnboardingStep::Choose;
        self.state.onboarding_family_role = None;
        self.state.onboarding_family_name.clear();
        self.state.onboarding_join_code.clear();
        self.state.auth_password.clear();
        self.state.auth_confirm_password.clear();
        self.state.auth_birth_day = None;
        self.state.auth_birth_month = None;
        self.state.auth_birth_year = None;
        self.state.auth_google_signup_token = None;
        self.state.auth_google_email = None;
        self.state.auth_google_avatar_url = None;
        self.state.pending_auth_full_name_prefill = None;
        self.state.pending_auth_clear_passwords = true;
        self.state.pending_auth_focus = None;
        self.state.families = auth.families;
        self.state.pending_invites = auth.pending_invites;

        if !is_new_account && let Some(first_fam) = self.state.families.first().cloned() {
            self.state.active_scope = LedgerScope::Family {
                family_id: first_fam.id,
            };
            self.state.active_family_id = Some(first_fam.id);
            self.state.active_family_name = Some(first_fam.name);
            self.state.active_family_invite_code = first_fam.invite_code;
            self.state.active_role = first_fam.role;
            self.state.current_screen = Screen::Dashboard;
        } else {
            self.state.active_scope = LedgerScope::Personal { user_id };
            self.state.active_family_id = None;
            self.state.active_family_name = None;
            self.state.active_family_invite_code = None;
            self.state.active_role = FamilyRole::Member;
            self.state.current_screen = if is_new_account || !self.state.pending_invites.is_empty()
            {
                Screen::Onboarding
            } else {
                Screen::Dashboard
            };
        }

        if let Some(ref db) = self.db
            && let Ok(locked) = db.lock()
        {
            self.state.save_session_to_db(&locked);
            self.state.save_navigation_to_db(&locked);
        }

        let toast_key = if is_new_account {
            "auth.account_created"
        } else {
            "auth.login_success"
        };
        self.state
            .set_toast(umuryango_i18n::t(self.state.locale, toast_key), false);
        cx.notify();
        self.refresh_active_scope(cx);
    }

    pub fn add_onboarding_phone(&mut self, cx: &mut Context<Self>) -> bool {
        let locale = self.state.locale;
        let normalized = match normalize_rw_phone_input(&self.state.onboarding_phone_draft) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return false;
            }
        };
        if !self.state.onboarding_member_phones.contains(&normalized) {
            self.state.onboarding_member_phones.push(normalized);
        }
        self.state.onboarding_phone_draft.clear();
        cx.notify();
        true
    }

    pub fn add_onboarding_phone_with_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.add_onboarding_phone(cx) {
            self.onboarding_inputs.clear_member_phone(window, cx);
        }
    }

    pub fn remove_onboarding_phone(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.state.onboarding_member_phones.len() {
            self.state.onboarding_member_phones.remove(index);
            cx.notify();
        }
    }

    pub fn handle_create_family_submit(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let name = self.state.onboarding_family_name.trim().to_string();
        if name.is_empty() {
            self.state.set_toast(
                umuryango_i18n::t(locale, "onboarding.family_name_required"),
                true,
            );
            cx.notify();
            return;
        }
        let allowed_roles = FamilyRelationship::for_gender(&self.state.user_gender);
        let Some(selected_rel) = self
            .state
            .onboarding_family_role
            .filter(|rel| allowed_roles.contains(rel))
        else {
            self.state
                .set_toast(umuryango_i18n::t(locale, "onboarding.role_required"), true);
            cx.notify();
            return;
        };

        let mut phones = self.state.onboarding_member_phones.clone();
        let draft = self.state.onboarding_phone_draft.trim().to_string();
        if !draft.is_empty() {
            match normalize_rw_phone_input(&draft) {
                Ok(normalized) => {
                    if !phones.contains(&normalized) {
                        phones.push(normalized);
                    }
                }
                Err(key) => {
                    self.state.set_toast(umuryango_i18n::t(locale, key), true);
                    cx.notify();
                    return;
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let req = CreateFamilyRequest {
                name,
                description: None,
                currency: Some("RWF".to_string()),
                member_phones: phones,
                // Creator is always Family Head (admin) regardless of kinship role
                role: Some(FamilyRole::Head),
                relationship_role: Some(selected_rel.slug().to_string()),
            };
            let fut = self
                .api
                .run(async move { client.create_family_detailed(&req).await });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(created) => {
                            let fam = created.family;
                            let code = created.invite_code;
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.switch_scope(
                                LedgerScope::Family { family_id: fam.id },
                                Some(fam.name),
                                Some(code.clone()),
                                FamilyRole::Head,
                                db_lock.as_deref(),
                            );
                            drop(db_lock);
                            this.state.onboarding_step = OnboardingStep::FamilyCreated;
                            this.state.onboarding_family_name.clear();
                            this.state.onboarding_family_role = None;
                            this.state.onboarding_phone_draft.clear();
                            this.state.onboarding_member_phones.clear();
                            this.state.current_screen = Screen::Onboarding;
                            this.persist_navigation();
                            this.state.set_toast(
                                umuryango_i18n::t_args(
                                    locale,
                                    "onboarding.family_created_code",
                                    &[("code", &code)],
                                ),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (phones, selected_rel);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_join_family_submit(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let code = self.state.onboarding_join_code.trim().to_ascii_uppercase();
        if code.len() != 4 {
            self.state.set_toast(
                umuryango_i18n::t(locale, "errors.invalid_invite_code"),
                true,
            );
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.join_family_request_async(
                JoinFamilyRequest {
                    invite_code: Some(code),
                    invite_id: None,
                    display_name: None,
                    role: None,
                    relationship_role: None,
                },
                None,
                cx,
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_accept_invite(&mut self, invite_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.join_family_request_async(
                JoinFamilyRequest {
                    invite_code: None,
                    invite_id: Some(invite_id),
                    display_name: None,
                    role: None,
                    relationship_role: None,
                },
                Some(invite_id),
                cx,
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = invite_id;
            let locale = self.state.locale;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn join_family_request_async(
        &mut self,
        req: JoinFamilyRequest,
        accepted_invite_id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        self.state.is_busy = true;
        cx.notify();

        let client = self.api.client.clone();
        let fut = self
            .api
            .run(async move { client.join_family_detailed(&req).await });

        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.state.is_busy = false;
                match res {
                    Ok(joined) => {
                        if let Some(inv_id) = accepted_invite_id {
                            this.state.pending_invites.retain(|i| i.id != inv_id);
                        }
                        let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                        this.state.switch_scope(
                            LedgerScope::Family {
                                family_id: joined.family_id,
                            },
                            Some(joined.family_name),
                            joined.family.invite_code,
                            joined.role,
                            db_lock.as_deref(),
                        );
                        drop(db_lock);
                        this.state.onboarding_step = OnboardingStep::Choose;
                        this.state.onboarding_join_code.clear();
                        this.state.current_screen = Screen::Dashboard;
                        this.persist_navigation();
                        this.state.set_toast(
                            Translator::t(locale, terms::CONTINUE_TO_DASHBOARD, None),
                            false,
                        );
                        cx.notify();
                        this.refresh_active_scope(cx);
                    }
                    Err(err) => {
                        if err.is_unauthorized() {
                            this.handle_session_expired(cx);
                            return;
                        }
                        this.state.set_toast(err.user_message(locale), true);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn handle_continue_to_family(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding_inputs.clear_all(window, cx);
        self.state.onboarding_step = OnboardingStep::Choose;
        self.state.onboarding_family_role = None;
        self.state.onboarding_family_name.clear();
        self.state.onboarding_join_code.clear();
        self.state.current_screen = Screen::Dashboard;
        self.persist_navigation();
        cx.notify();
        self.refresh_active_scope(cx);
    }

    pub fn handle_skip_onboarding(&mut self, cx: &mut Context<Self>) {
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state.switch_scope(
            LedgerScope::Personal {
                user_id: self.state.user_id,
            },
            None,
            None,
            FamilyRole::Member,
            db_lock.as_deref(),
        );
        drop(db_lock);
        self.state.onboarding_step = OnboardingStep::Choose;
        self.state.onboarding_family_role = None;
        self.state.onboarding_family_name.clear();
        self.state.onboarding_join_code.clear();
        self.state.current_screen = Screen::Dashboard;
        self.persist_navigation();
        cx.notify();
        self.refresh_active_scope(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_post_auth_gender;

    #[test]
    fn post_auth_gender_preserves_chosen_male_when_server_returns_other_on_signup() {
        assert_eq!(
            resolve_post_auth_gender(Some("OTHER"), "MALE", true),
            "MALE"
        );
        assert_eq!(
            resolve_post_auth_gender(Some(" "), "female", true),
            "FEMALE"
        );
        assert_eq!(
            resolve_post_auth_gender(Some("MALE"), "FEMALE", true),
            "MALE"
        );
        assert_eq!(
            resolve_post_auth_gender(Some("OTHER"), "MALE", false),
            "OTHER"
        );
    }
}
