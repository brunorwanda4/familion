//! Settings hub navigation, profile management, family leadership administration,
//! system/light/dark appearance sync, notification preferences, and device sessions.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use chrono::{Datelike, Utc};
use gpui_kit::{Context, Window, WindowAppearance};
#[cfg(target_arch = "wasm32")]
use umuryango_core_domain::models::FamilyRole;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FamilyRole, UpdateProfileRequest};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::actions_auth_oauth::{can_use_browser_oauth_fallback, open_oauth_browser_url};
use crate::actions_auth_oauth::{
    normalize_registration_gender, normalize_rw_phone_input, validate_birth_date,
};
use crate::common::sanitize_phone_digits;
use crate::state::{CornerRadiusPreset, Screen, SettingsSubpage, ThemePreferenceMode};
use crate::theme::ThemeMode;

pub(crate) fn is_window_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Converts a stored phone number (e.g. `+250788123456`) into local digits for `PhoneInput`.
pub(crate) fn rw_phone_local_digits(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("+250") {
        return sanitize_phone_digits(rest);
    }
    let digits = sanitize_phone_digits(trimmed);
    if digits.len() == 12 && digits.starts_with("250") {
        return digits[3..].to_string();
    }
    digits
}

impl RootView {
    pub(crate) fn default_settings_family_id(&self) -> Option<Uuid> {
        if let Some(fid) = self.state.settings_family_id
            && self.state.families.iter().any(|f| f.id == fid)
        {
            return Some(fid);
        }
        if let Some(active_fid) = self.state.active_family_id
            && self.state.families.iter().any(|f| f.id == active_fid)
        {
            return Some(active_fid);
        }
        self.state
            .families
            .iter()
            .find(|f| f.role == FamilyRole::Head)
            .or_else(|| self.state.families.first())
            .map(|f| f.id)
    }

    pub(crate) fn sync_settings_drafts_and_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.settings_profile_name_draft = self.state.user_name.clone();
        self.state.settings_profile_phone_draft = rw_phone_local_digits(&self.state.user_phone);
        self.state.settings_profile_gender_draft =
            normalize_registration_gender(&self.state.user_gender);
        if let Some(dob) = self.state.user_birth_date {
            self.state.settings_profile_birth_day = Some(dob.day());
            self.state.settings_profile_birth_month = Some(dob.month());
            self.state.settings_profile_birth_year = Some(dob.year());
        } else {
            self.state.settings_profile_birth_day = None;
            self.state.settings_profile_birth_month = None;
            self.state.settings_profile_birth_year = None;
        }

        let target_fid = self.default_settings_family_id();
        self.state.settings_family_id = target_fid;
        if let Some(fam) = target_fid.and_then(|id| self.state.families.iter().find(|f| f.id == id))
        {
            self.state.settings_family_name_draft = fam.name.clone();
            self.state.settings_family_desc_draft = fam.description.clone().unwrap_or_default();
        } else {
            self.state.settings_family_name_draft.clear();
            self.state.settings_family_desc_draft.clear();
        }
        self.state.settings_family_invite_phone.clear();

        self.settings_inputs
            .sync_from_state(&self.state, window, cx);
    }

    pub fn open_family_settings(&mut self, cx: &mut Context<Self>) {
        self.select_screen(Screen::Settings, cx);
        self.state.settings_family_setup_open = true;
        self.open_settings_subpage(SettingsSubpage::Family, cx);
    }

    pub fn toggle_settings_family_setup(&mut self, cx: &mut Context<Self>) {
        self.state.settings_family_setup_open = !self.state.settings_family_setup_open;
        cx.notify();
    }

    pub fn set_settings_family_setup_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.state.settings_family_setup_open != open {
            self.state.settings_family_setup_open = open;
            cx.notify();
        }
    }

    pub fn set_settings_family_setup_tab(
        &mut self,
        tab: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        let clamped = tab.min(1);
        self.state.settings_family_setup_tab = clamped;
        if clamped == 1 {
            self.onboarding_inputs.focus_join_code(window, cx);
        }
        cx.notify();
    }

    pub fn open_settings_subpage(&mut self, subpage: SettingsSubpage, cx: &mut Context<Self>) {
        self.state.settings_subpage = subpage;
        self.state.settings_inputs_dirty = true;
        if subpage == SettingsSubpage::Family {
            self.state.settings_family_id = self.default_settings_family_id();
            self.refresh_settings_family_members(cx);
        } else if subpage == SettingsSubpage::Devices {
            self.register_current_device(cx);
            self.refresh_devices(cx);
        }
        cx.notify();
    }

    pub fn settings_go_back(&mut self, cx: &mut Context<Self>) {
        if self.state.settings_subpage != SettingsSubpage::Main {
            self.state.settings_subpage = SettingsSubpage::Main;
            self.state.settings_family_setup_open = false;
            self.state.settings_inputs_dirty = true;
            cx.notify();
            return;
        }
        let target = self
            .state
            .settings_return_screen
            .take()
            .filter(|s| *s != Screen::Settings)
            .unwrap_or(Screen::Dashboard);
        self.select_screen(target, cx);
    }

    pub fn sync_system_appearance(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.state.theme_preference != ThemePreferenceMode::System {
            return false;
        }
        let target_mode = if is_window_dark(window) {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        if self.state.theme_mode == target_mode {
            return false;
        }
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state.set_theme_mode(target_mode, db_lock.as_deref());
        self.state.theme.apply_to_kit(cx);
        true
    }

    pub fn set_theme_preference(
        &mut self,
        pref: ThemePreferenceMode,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.state.theme_preference = pref;
        let target_mode = match pref {
            ThemePreferenceMode::System => {
                if is_window_dark(window) {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            }
            ThemePreferenceMode::Light => ThemeMode::Light,
            ThemePreferenceMode::Dark => ThemeMode::Dark,
        };
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state.set_theme_mode(target_mode, db_lock.as_deref());
        if let Some(ref locked) = db_lock {
            self.state.save_settings_to_db(locked);
        }
        drop(db_lock);
        self.state.theme.apply_to_kit(cx);
        cx.notify();
    }

    pub fn set_radius_preset(&mut self, preset: CornerRadiusPreset, cx: &mut Context<Self>) {
        self.state.set_radius_preset(preset);
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        if let Some(ref locked) = db_lock {
            self.state.save_settings_to_db(locked);
        }
        drop(db_lock);
        self.state.theme.apply_to_kit(cx);
        cx.notify();
    }

    pub fn set_profile_gender(&mut self, gender: &str, cx: &mut Context<Self>) {
        self.state.settings_profile_gender_draft = normalize_registration_gender(gender);
        cx.notify();
    }

    pub fn save_profile_settings(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let full_name = self.state.settings_profile_name_draft.trim().to_string();
        if full_name.is_empty() {
            self.state
                .set_toast(umuryango_i18n::t(locale, "auth.full_name_required"), true);
            cx.notify();
            return;
        }

        let phone = match normalize_rw_phone_input(&self.state.settings_profile_phone_draft) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };

        let birth_date = match (
            self.state.settings_profile_birth_day,
            self.state.settings_profile_birth_month,
            self.state.settings_profile_birth_year,
        ) {
            (None, None, None) => self.state.user_birth_date,
            (d, m, y) => match validate_birth_date(d, m, y, Utc::now().date_naive()) {
                Ok(dob) => Some(dob),
                Err(key) => {
                    self.state.set_toast(umuryango_i18n::t(locale, key), true);
                    cx.notify();
                    return;
                }
            },
        };

        let gender = normalize_registration_gender(&self.state.settings_profile_gender_draft);

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let req = UpdateProfileRequest {
                full_name: Some(full_name),
                birth_date,
                phone: Some(phone),
                gender: Some(gender),
                avatar_url: None,
                regenerate_avatar: false,
            };
            let fut = self
                .api
                .run(async move { client.update_profile(&req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(user) => {
                            this.apply_updated_user_profile(user);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.profile_saved"),
                                false,
                            );
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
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
            let _ = (birth_date, gender, phone);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn regenerate_profile_avatar(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let req = UpdateProfileRequest {
                full_name: None,
                birth_date: None,
                phone: None,
                gender: None,
                avatar_url: None,
                regenerate_avatar: true,
            };
            let fut = self
                .api
                .run(async move { client.update_profile(&req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(user) => {
                            this.apply_updated_user_profile(user);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.avatar_updated"),
                                false,
                            );
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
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
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_updated_user_profile(&mut self, user: umuryango_core_domain::models::User) {
        let user_id = user.id;
        let birth_date = user.birth_date;
        self.state.user_name = user.full_name;
        self.state.user_phone = user.phone;
        self.state.user_email = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.state.user_birth_date = birth_date;
        self.state.user_gender =
            umuryango_core_domain::models::FamilyRelationship::normalize_gender(&user.gender)
                .to_string();
        self.state.user_avatar_url = user
            .avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        for member in self
            .state
            .family_members
            .iter_mut()
            .chain(self.state.settings_family_members.iter_mut())
            .filter(|m| m.user_id == user_id)
        {
            member.full_name = self.state.user_name.clone();
            member.phone = self.state.user_phone.clone();
            member.avatar_url = self.state.user_avatar_url.clone();
            member.birth_date = birth_date;
        }
        self.state.settings_inputs_dirty = true;
        if let Some(ref db_arc) = self.db
            && let Ok(locked) = db_arc.lock()
        {
            self.state.save_session_to_db(&locked);
            let fam_repo = crate::db_facade::FamilyCacheRepository::new(&locked);
            if let Some(fid) = self.state.active_family_id
                && !self.state.family_members.is_empty()
            {
                let _ = fam_repo.replace_family_members(fid, &self.state.family_members);
            }
            if let Some(fid) = self.state.settings_family_id
                && !self.state.settings_family_members.is_empty()
            {
                let _ = fam_repo.replace_family_members(fid, &self.state.settings_family_members);
            }
        }
        if let Some(ref db_arc) = self.db
            && let Some(ref avatar_url) = self.state.user_avatar_url
            && (avatar_url.starts_with("https://") || avatar_url.starts_with("http://"))
        {
            let db_prefetch = std::sync::Arc::clone(db_arc);
            let urls = vec![avatar_url.clone()];
            drop(self.api.run(async move {
                crate::image_prefetch::prefetch_urls_into_db(db_prefetch, urls).await;
            }));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_google_browser_link_poll(
        &mut self,
        state_token: String,
        locale: umuryango_i18n::Locale,
        cx: &mut Context<Self>,
    ) {
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            for _ in 0..150 {
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
                let still_pending = this
                    .update(cx, |this, _| {
                        this.state.settings_profile_google_link_pending
                    })
                    .unwrap_or(false);
                if !still_pending {
                    return;
                }
                let client = api.client.clone();
                let tok = state_token.clone();
                let poll_res = api
                    .run(async move { client.poll_google_auth(&tok).await })
                    .await;
                match poll_res {
                    Ok(poll) if poll.status == "linked" => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            if let Some(user) = poll.linked_user {
                                this.apply_updated_user_profile(user);
                            }
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.google_link_success"),
                                false,
                            );
                            cx.notify();
                        });
                        return;
                    }
                    Ok(poll) if poll.status == "failed" => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            this.state.set_toast(
                                poll.error.unwrap_or_else(|| {
                                    umuryango_i18n::t(locale, "auth.google_auth_failed")
                                }),
                                true,
                            );
                            cx.notify();
                        });
                        return;
                    }
                    Ok(_) => continue,
                    Err(err) => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        });
                        return;
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.state.settings_profile_google_link_pending = false;
                this.state.set_toast(
                    umuryango_i18n::t(locale, "auth.google_auth_cancelled"),
                    true,
                );
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_google_email_link(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy || self.state.settings_profile_google_link_pending {
            return;
        }
        let locale = self.state.locale;

        #[cfg(target_os = "android")]
        {
            self.start_google_email_link_android(locale, cx);
            return;
        }

        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        {
            self.state.settings_profile_google_link_pending = true;
            cx.notify();

            let api = self.api.clone();
            let api_base_url = api.base_url();
            let client = api.client.clone();
            let start_fut = api.run(async move {
                client.set_locale(locale).await;
                client.start_google_link(Some(locale)).await
            });

            cx.spawn(async move |this, cx| {
                let start_res = start_fut.await;
                let _ = this.update(cx, |this, cx| {
                    match start_res {
                        Ok(start)
                            if can_use_browser_oauth_fallback(&api_base_url, &start.auth_url) =>
                        {
                            if let Err(err) = open_oauth_browser_url(&start.auth_url, cx) {
                                this.state.settings_profile_google_link_pending = false;
                                this.state.set_toast(err, true);
                            } else {
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "settings.google_link_opening"),
                                    false,
                                );
                                this.spawn_google_browser_link_poll(start.state, locale, cx);
                            }
                        }
                        Ok(_) => {
                            this.state.settings_profile_google_link_pending = false;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "auth.google_auth_not_configured"),
                                true,
                            );
                        }
                        Err(err) => {
                            this.state.settings_profile_google_link_pending = false;
                            let msg = match &err {
                                umuryango_api_client::ApiClientError::ServerError {
                                    status: 409,
                                    ..
                                } => umuryango_i18n::t(locale, "auth.google_auth_not_configured"),
                                _ => err.user_message(locale),
                            };
                            this.state.set_toast(msg, true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(target_os = "android")]
    fn start_google_email_link_android(
        &mut self,
        locale: umuryango_i18n::Locale,
        cx: &mut Context<Self>,
    ) {
        use crate::actions_auth_oauth::should_fallback_android_google_to_browser;
        use crate::auth_android::{
            AndroidGoogleAuthOutcome, outcome_error_message_key, resolve_web_client_id,
            sign_in_with_google,
        };

        self.state.settings_profile_google_link_pending = true;
        self.state.set_toast(
            umuryango_i18n::t(locale, "auth.google_auth_signing_in"),
            false,
        );
        cx.notify();

        let api = self.api.clone();
        let api_base_url = api.base_url();
        let compile_time_client_id = resolve_web_client_id(None);

        cx.spawn(async move |this, cx| {
            let web_client_id = match compile_time_client_id {
                Some(id) => Some(id),
                None => {
                    let client = api.client.clone();
                    let cfg_res = api
                        .run(async move {
                            client.set_locale(locale).await;
                            client.get_google_mobile_config().await
                        })
                        .await;
                    match cfg_res {
                        Ok(cfg) if !cfg.web_client_id.trim().is_empty() => {
                            Some(cfg.web_client_id)
                        }
                        Ok(_) => None,
                        Err(umuryango_api_client::ApiClientError::ServerError {
                            status: 409,
                            ..
                        }) => {
                            let _ = this.update(cx, |this, cx| {
                                this.state.settings_profile_google_link_pending = false;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "auth.google_auth_not_configured"),
                                    true,
                                );
                                cx.notify();
                            });
                            return;
                        }
                        Err(err) => {
                            tracing::warn!(
                                error = %err.user_message(locale),
                                "Failed to fetch mobile Google config for linking; trying browser fallback"
                            );
                            None
                        }
                    }
                }
            };

            let fallback_key = if let Some(ref client_id) = web_client_id {
                let outcome = sign_in_with_google(client_id).await;
                match outcome {
                    AndroidGoogleAuthOutcome::Success { id_token } => {
                        let client = api.client.clone();
                        let link_res = api
                            .run(async move {
                                client.set_locale(locale).await;
                                client.google_mobile_link(&id_token, Some(locale)).await
                            })
                            .await;

                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            match link_res {
                                Ok(user) => {
                                    this.apply_updated_user_profile(user);
                                    this.state.set_toast(
                                        umuryango_i18n::t(locale, "settings.google_link_success"),
                                        false,
                                    );
                                }
                                Err(err) => {
                                    if err.is_unauthorized()
                                        && !matches!(
                                            err,
                                            umuryango_api_client::ApiClientError::ServerError { .. }
                                        )
                                    {
                                        this.handle_session_expired(cx);
                                        return;
                                    }
                                    let msg = match &err {
                                        umuryango_api_client::ApiClientError::ServerError {
                                            status: 401,
                                            message,
                                            ..
                                        } if message.trim().is_empty() => umuryango_i18n::t(
                                            locale,
                                            "auth.google_auth_invalid_token",
                                        ),
                                        _ => err.user_message(locale),
                                    };
                                    this.state.set_toast(msg, true);
                                }
                            }
                            cx.notify();
                        });
                        return;
                    }
                    AndroidGoogleAuthOutcome::Cancelled => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "auth.google_auth_cancelled_native"),
                                false,
                            );
                            cx.notify();
                        });
                        return;
                    }
                    other => {
                        if !should_fallback_android_google_to_browser(&other) {
                            let _ = this.update(cx, |this, cx| {
                                this.state.settings_profile_google_link_pending = false;
                                cx.notify();
                            });
                            return;
                        }
                        tracing::warn!(
                            outcome = ?other,
                            "Android Credential Manager Google link unavailable; trying browser OAuth fallback"
                        );
                        outcome_error_message_key(&other).unwrap_or("auth.google_auth_failed")
                    }
                }
            } else {
                "auth.google_auth_not_configured"
            };

            let client = api.client.clone();
            let start_res = api
                .run(async move {
                    client.set_locale(locale).await;
                    client.start_google_link(Some(locale)).await
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                match start_res {
                    Ok(start) if can_use_browser_oauth_fallback(&api_base_url, &start.auth_url) => {
                        if open_oauth_browser_url(&start.auth_url, cx).is_ok() {
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.google_link_opening"),
                                false,
                            );
                            this.spawn_google_browser_link_poll(start.state, locale, cx);
                        } else {
                            this.state.settings_profile_google_link_pending = false;
                            this.state
                                .set_toast(umuryango_i18n::t(locale, fallback_key), true);
                        }
                    }
                    Ok(_) => {
                        this.state.settings_profile_google_link_pending = false;
                        this.state
                            .set_toast(umuryango_i18n::t(locale, fallback_key), true);
                    }
                    Err(umuryango_api_client::ApiClientError::ServerError {
                        status: 409,
                        ..
                    }) => {
                        this.state.settings_profile_google_link_pending = false;
                        this.state.set_toast(
                            umuryango_i18n::t(
                                locale,
                                if web_client_id.is_some() {
                                    fallback_key
                                } else {
                                    "auth.google_auth_not_configured"
                                },
                            ),
                            true,
                        );
                    }
                    Err(err) => {
                        this.state.settings_profile_google_link_pending = false;
                        let msg = if web_client_id.is_some() {
                            umuryango_i18n::t(locale, fallback_key)
                        } else {
                            err.user_message(locale)
                        };
                        this.state.set_toast(msg, true);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state.toggle_theme(db_lock.as_deref());
        self.state.theme_preference = if self.state.theme_mode == ThemeMode::Dark {
            ThemePreferenceMode::Dark
        } else {
            ThemePreferenceMode::Light
        };
        if let Some(ref locked) = db_lock {
            self.state.save_settings_to_db(locked);
        }
        self.state.theme.apply_to_kit(cx);
        cx.notify();
    }

    pub fn set_theme_mode(&mut self, is_dark: bool, cx: &mut Context<Self>) {
        let target_mode = if is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        self.state.theme_preference = if is_dark {
            ThemePreferenceMode::Dark
        } else {
            ThemePreferenceMode::Light
        };
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        if self.state.theme_mode != target_mode {
            self.state.set_theme_mode(target_mode, db_lock.as_deref());
            self.state.theme.apply_to_kit(cx);
        }
        if let Some(ref locked) = db_lock {
            self.state.save_settings_to_db(locked);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::rw_phone_local_digits;
    use crate::actions_auth_oauth::{
        normalize_registration_gender, normalize_rw_phone_input, validate_birth_date,
    };

    #[test]
    fn profile_gender_and_dob_select_validation_enforce_binary_and_age_bounds() {
        assert_eq!(normalize_registration_gender("FEMALE"), "FEMALE");
        assert_eq!(normalize_registration_gender("OTHER"), "MALE");

        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        assert_eq!(
            validate_birth_date(None, Some(5), Some(2000), today),
            Err("auth.dob_required")
        );
        assert_eq!(
            validate_birth_date(Some(1), Some(1), Some(2020), today),
            Err("auth.dob_invalid")
        );
        assert_eq!(
            validate_birth_date(Some(20), Some(12), Some(1998), today),
            NaiveDate::from_ymd_opt(1998, 12, 20).ok_or("auth.dob_invalid")
        );
    }

    #[test]
    fn profile_phone_local_digits_roundtrips_with_rw_normalization() {
        assert_eq!(rw_phone_local_digits("+250788123456"), "788123456");
        assert_eq!(rw_phone_local_digits("250788123456"), "788123456");
        assert_eq!(rw_phone_local_digits("0788123456"), "0788123456");
        assert_eq!(
            normalize_rw_phone_input(&rw_phone_local_digits("+250788123456")),
            Ok("+250788123456".to_string())
        );
    }
}
