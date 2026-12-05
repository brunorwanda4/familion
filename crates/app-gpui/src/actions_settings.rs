//! Settings hub navigation, profile management, family leadership administration,
//! system/light/dark appearance sync, notification preferences, and device sessions.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use chrono::{Datelike, NaiveDate, Utc};
use gpui_kit::{Context, Window, WindowAppearance};
#[cfg(target_arch = "wasm32")]
use umuryango_core_domain::models::FamilyRole;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FamilyRole, UpdateProfileRequest};
use uuid::Uuid;

use crate::RootView;
use crate::actions_auth_oauth::{days_in_month, normalize_rw_phone_input};
use crate::state::{Screen, SettingsSubpage, ThemePreferenceMode};
use crate::theme::ThemeMode;

pub(crate) fn compute_age_years(birth_date: NaiveDate, today: NaiveDate) -> i32 {
    let mut age = today.year() - birth_date.year();
    if (today.month(), today.day()) < (birth_date.month(), birth_date.day()) {
        age -= 1;
    }
    age
}

pub(crate) fn birth_date_for_age(
    age: i32,
    existing: Option<NaiveDate>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    if !(13..=120).contains(&age) {
        return None;
    }
    let (month, day) = existing.map(|d| (d.month(), d.day())).unwrap_or((1, 1));
    let mut year = today.year() - age;
    let clamped_day = day.min(days_in_month(year, month));
    let mut candidate = NaiveDate::from_ymd_opt(year, month, clamped_day)?;
    if compute_age_years(candidate, today) < age {
        year -= 1;
        let next_day = day.min(days_in_month(year, month));
        candidate = NaiveDate::from_ymd_opt(year, month, next_day)?;
    }
    if compute_age_years(candidate, today) == age {
        Some(candidate)
    } else {
        None
    }
}

pub(crate) fn is_window_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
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
        self.state.settings_profile_phone_draft = self.state.user_phone.clone();
        self.state.settings_profile_gender_draft =
            umuryango_core_domain::models::FamilyRelationship::normalize_gender(
                &self.state.user_gender,
            )
            .to_string();
        let today = Utc::now().date_naive();
        self.state.settings_profile_age_draft = self
            .state
            .user_birth_date
            .map(|dob| compute_age_years(dob, today).clamp(13, 120).to_string())
            .unwrap_or_default();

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

    pub fn adjust_profile_age(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let today = Utc::now().date_naive();
        let current = self
            .state
            .settings_profile_age_draft
            .trim()
            .parse::<i32>()
            .ok()
            .or_else(|| {
                self.state
                    .user_birth_date
                    .map(|dob| compute_age_years(dob, today))
            })
            .unwrap_or(25);
        let next = (current + delta).clamp(13, 120);
        let text = next.to_string();
        self.state.settings_profile_age_draft = text.clone();
        self.settings_inputs
            .profile_age
            .update(cx, |input, cx| input.set_value(text, window, cx));
        cx.notify();
    }

    pub fn set_profile_gender(&mut self, gender: &str, cx: &mut Context<Self>) {
        self.state.settings_profile_gender_draft =
            umuryango_core_domain::models::FamilyRelationship::normalize_gender(gender).to_string();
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

        let age_raw = self.state.settings_profile_age_draft.trim();
        let birth_date = if age_raw.is_empty() {
            self.state.user_birth_date
        } else {
            let Ok(age_num) = age_raw.parse::<i32>() else {
                self.state
                    .set_toast(umuryango_i18n::t(locale, "settings.invalid_age"), true);
                cx.notify();
                return;
            };
            match birth_date_for_age(age_num, self.state.user_birth_date, Utc::now().date_naive()) {
                Some(dob) => Some(dob),
                None => {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "settings.invalid_age"), true);
                    cx.notify();
                    return;
                }
            }
        };

        let gender = umuryango_core_domain::models::FamilyRelationship::normalize_gender(
            &self.state.settings_profile_gender_draft,
        )
        .to_string();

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
        self.state.user_name = user.full_name;
        self.state.user_phone = user.phone;
        self.state.user_email = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.state.user_birth_date = user.birth_date;
        self.state.user_gender =
            umuryango_core_domain::models::FamilyRelationship::normalize_gender(&user.gender)
                .to_string();
        self.state.user_avatar_url = user
            .avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        self.state.settings_inputs_dirty = true;
        if let Some(ref db_arc) = self.db
            && let Ok(locked) = db_arc.lock()
        {
            self.state.save_session_to_db(&locked);
        }
    }

    pub fn start_google_email_link(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy || self.state.settings_profile_google_link_pending {
            return;
        }
        let locale = self.state.locale;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.settings_profile_google_link_pending = true;
            cx.notify();

            let api = self.api.clone();
            let client = api.client.clone();
            let start_fut = api.run(async move {
                client.set_locale(locale).await;
                client.start_google_link(Some(locale)).await
            });

            cx.spawn(async move |this, cx| {
                let start_res = start_fut.await;
                let state_token = match start_res {
                    Ok(start) => {
                        let ok = this.update(cx, |this, cx| {
                            cx.open_url(&start.auth_url);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.google_link_opening"),
                                false,
                            );
                            cx.notify();
                        });
                        if ok.is_err() {
                            return;
                        }
                        start.state
                    }
                    Err(err) => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.settings_profile_google_link_pending = false;
                            let msg = match &err {
                                umuryango_api_client::ApiClientError::ServerError {
                                    status: 409,
                                    ..
                                } => umuryango_i18n::t(locale, "auth.google_auth_not_configured"),
                                _ => err.user_message(locale),
                            };
                            this.state.set_toast(msg, true);
                            cx.notify();
                        });
                        return;
                    }
                };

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
        #[cfg(target_arch = "wasm32")]
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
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

    pub fn reset_theme_palette(&mut self, cx: &mut Context<Self>) {
        let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
        self.state
            .set_theme_config(crate::theme::ThemeConfig::default(), db_lock.as_deref());
        self.state.theme.apply_to_kit(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Datelike, NaiveDate};

    use super::{birth_date_for_age, compute_age_years};

    #[test]
    fn birth_date_for_age_enforces_bounds_and_preserves_birthday() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        assert!(birth_date_for_age(12, None, today).is_none());
        assert!(birth_date_for_age(121, None, today).is_none());

        let existing = NaiveDate::from_ymd_opt(1998, 12, 20).unwrap();
        let updated = birth_date_for_age(30, Some(existing), today).unwrap();
        assert_eq!(compute_age_years(updated, today), 30);
        assert_eq!((updated.month(), updated.day()), (12, 20));
    }
}
