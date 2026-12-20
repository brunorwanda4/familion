//! Welcome phone lookup, step-by-step registration navigation, and Google OAuth 2.0 actions for `RootView`.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use chrono::{Datelike, NaiveDate, Utc};
use gpui_kit::Context;
use umuryango_core_domain::models::FamilyRelationship;

use crate::RootView;
use crate::state::{AuthFocusField, AuthViewMode};

pub(crate) fn normalize_registration_gender(raw: &str) -> String {
    match FamilyRelationship::normalize_gender(raw) {
        "FEMALE" => "FEMALE".to_string(),
        _ => "MALE".to_string(),
    }
}

/// Returns the number of calendar days in `(year, month)` accounting for leap years.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if is_leap { 29 } else { 28 }
        }
        _ => 31,
    }
}

/// Validates day/month/year dropdown selections against `today` (requiring age `13..=120`).
pub fn validate_birth_date(
    day: Option<u32>,
    month: Option<u32>,
    year: Option<i32>,
    today: NaiveDate,
) -> Result<NaiveDate, &'static str> {
    let (Some(d), Some(m), Some(y)) = (day, month, year) else {
        return Err("auth.dob_required");
    };
    let Some(dob) = NaiveDate::from_ymd_opt(y, m, d) else {
        return Err("auth.dob_invalid");
    };
    let mut age = today.year() - dob.year();
    if (today.month(), today.day()) < (dob.month(), dob.day()) {
        age -= 1;
    }
    if !(13..=120).contains(&age) {
        return Err("auth.dob_invalid");
    }
    Ok(dob)
}

/// Normalizes a Rwanda phone number (accepts `788123456`, `0788123456`, `+250788123456`,
/// `250788123456`, or valid international `+...` numbers) and returns an i18n error key on invalid input.
pub fn normalize_rw_phone_input(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("auth.phone_required");
    }

    let cleaned: String = trimmed
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();

    if cleaned.is_empty() {
        return Err("auth.phone_required");
    }

    let valid_chars = cleaned
        .chars()
        .enumerate()
        .all(|(idx, ch)| ch.is_ascii_digit() || (idx == 0 && ch == '+'));
    if !valid_chars {
        return Err("auth.phone_invalid");
    }

    let digits: String = cleaned.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Some(rest) = cleaned.strip_prefix("+250") {
        if rest.len() == 9 {
            return Ok(format!("+250{rest}"));
        }
        if let Some(after_zero) = rest.strip_prefix('0')
            && after_zero.len() == 9
        {
            return Ok(format!("+250{after_zero}"));
        }
        return Err("auth.phone_invalid");
    }

    if cleaned.starts_with('+') {
        if (9..=15).contains(&digits.len()) {
            return Ok(format!("+{digits}"));
        }
        return Err("auth.phone_invalid");
    }

    if digits.starts_with("250") && digits.len() == 12 {
        return Ok(format!("+{digits}"));
    }

    if let Some(after_zero) = digits.strip_prefix('0')
        && after_zero.len() == 9
    {
        return Ok(format!("+250{after_zero}"));
    }

    if digits.len() == 9 {
        return Ok(format!("+250{digits}"));
    }

    Err("auth.phone_invalid")
}

#[cfg(not(target_arch = "wasm32"))]
fn is_loopback_host(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host_port = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    let host = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or(host_port)
            .trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

#[cfg(not(target_arch = "wasm32"))]
fn percent_decode_component(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push((hi * 16 + lo) as u8);
            i += 3;
            continue;
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(not(target_arch = "wasm32"))]
fn extract_query_param(url: &str, target_key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    let query_no_frag = query.split('#').next().unwrap_or(query);
    for pair in query_no_frag.split('&') {
        let (key, val) = pair.split_once('=').unwrap_or((pair, ""));
        if key == target_key {
            return Some(percent_decode_component(val));
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn can_use_browser_oauth_fallback(api_base_url: &str, auth_url: &str) -> bool {
    if auth_url.trim().is_empty() {
        return false;
    }
    if let Some(redirect_uri) = extract_query_param(auth_url, "redirect_uri")
        && !is_loopback_host(api_base_url)
        && is_loopback_host(&redirect_uri)
    {
        return false;
    }
    true
}

#[cfg(all(not(target_arch = "wasm32"), any(target_os = "android", test)))]
pub(crate) fn should_fallback_android_google_to_browser(
    outcome: &crate::auth_android::AndroidGoogleAuthOutcome,
) -> bool {
    matches!(
        outcome,
        crate::auth_android::AndroidGoogleAuthOutcome::NoAccount(_)
            | crate::auth_android::AndroidGoogleAuthOutcome::Error(_)
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_oauth_browser_url(url: &str, cx: &mut Context<RootView>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let _ = cx;
        crate::updater::android::open_external_url(url)
    }
    #[cfg(not(target_os = "android"))]
    {
        cx.open_url(url);
        Ok(())
    }
}

impl RootView {
    pub fn set_auth_view_mode(&mut self, mode: AuthViewMode, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let prev_mode = self.state.auth_view_mode;
        self.state.google_oauth_pending = false;
        self.state.auth_prefs_open = false;
        self.state.auth_view_mode = mode;
        self.state.auth_mode_register = mode == AuthViewMode::Register;
        if mode == AuthViewMode::Register {
            self.state.auth_register_step = self.state.auth_register_step.clamp(1, 3);
        } else {
            let had_google = self.state.auth_google_signup_token.is_some();
            self.state.auth_register_step = 1;
            self.state.auth_google_signup_token = None;
            self.state.auth_google_email = None;
            self.state.auth_google_avatar_url = None;
            if had_google {
                self.state.auth_full_name.clear();
                self.state.pending_auth_full_name_prefill = Some(String::new());
            }
        }
        if prev_mode != mode {
            self.state.auth_step_direction = match (prev_mode, mode) {
                (_, AuthViewMode::Welcome) => -1,
                _ => 1,
            };
            self.state.auth_step_transition_id = self.state.auth_step_transition_id.wrapping_add(1);
        }
        self.persist_navigation();
        cx.notify();
    }

    pub fn go_to_register_step(&mut self, step: u8, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let target = step.clamp(1, 3);
        if target < self.state.auth_register_step {
            self.state.auth_register_step = target;
            self.state.auth_step_direction = -1;
            self.state.auth_step_transition_id = self.state.auth_step_transition_id.wrapping_add(1);
            cx.notify();
        }
    }

    pub fn handle_auth_back(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        self.state.google_oauth_pending = false;
        match self.state.auth_view_mode {
            AuthViewMode::Register if self.state.auth_register_step > 1 => {
                self.state.auth_register_step -= 1;
                self.state.auth_step_direction = -1;
                self.state.auth_step_transition_id =
                    self.state.auth_step_transition_id.wrapping_add(1);
                cx.notify();
            }
            AuthViewMode::Register | AuthViewMode::Login => {
                self.set_auth_view_mode(AuthViewMode::Welcome, cx);
            }
            AuthViewMode::Welcome => {}
        }
    }

    pub fn handle_welcome_continue(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let normalized_phone = match normalize_rw_phone_input(&self.state.auth_phone) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();

            let client = self.api.client.clone();
            let req_phone = normalized_phone.clone();
            let fut = self.api.run(async move {
                client.set_locale(locale).await;
                client.check_phone(&req_phone).await
            });

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(check) => {
                            this.state.auth_password.clear();
                            this.state.auth_confirm_password.clear();
                            this.state.pending_auth_clear_passwords = true;
                            this.state.auth_register_step = 1;
                            if check.exists {
                                this.state.pending_auth_focus = Some(AuthFocusField::Password);
                                this.set_auth_view_mode(AuthViewMode::Login, cx);
                            } else {
                                this.state.auth_google_signup_token = None;
                                this.state.auth_google_email = None;
                                this.state.auth_google_avatar_url = None;
                                this.state.auth_terms_accepted = false;
                                this.state.auth_birth_day = None;
                                this.state.auth_birth_month = None;
                                this.state.auth_birth_year = None;
                                this.state.auth_gender = "MALE".to_string();
                                this.state.auth_full_name.clear();
                                this.state.pending_auth_full_name_prefill = Some(String::new());
                                this.state.pending_auth_focus = Some(AuthFocusField::FullName);
                                this.set_auth_view_mode(AuthViewMode::Register, cx);
                            }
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
            let _ = normalized_phone;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn handle_register_next_step(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        match self.state.auth_register_step {
            1 => {
                if self.state.auth_full_name.trim().is_empty() {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "auth.full_name_required"), true);
                    cx.notify();
                    return;
                }
                if let Err(key) = normalize_rw_phone_input(&self.state.auth_phone) {
                    self.state.set_toast(umuryango_i18n::t(locale, key), true);
                    cx.notify();
                    return;
                }
                if !self.state.auth_terms_accepted {
                    self.state
                        .set_toast(umuryango_i18n::t(locale, "legal.consent_required"), true);
                    cx.notify();
                    return;
                }
                self.state.auth_register_step = 2;
                self.state.auth_step_direction = 1;
                self.state.auth_step_transition_id =
                    self.state.auth_step_transition_id.wrapping_add(1);
                cx.notify();
            }
            2 => {
                if let Err(key) = validate_birth_date(
                    self.state.auth_birth_day,
                    self.state.auth_birth_month,
                    self.state.auth_birth_year,
                    Utc::now().date_naive(),
                ) {
                    self.state.set_toast(umuryango_i18n::t(locale, key), true);
                    cx.notify();
                    return;
                }
                self.state.auth_gender = normalize_registration_gender(&self.state.auth_gender);
                self.state.auth_register_step = 3;
                self.state.auth_step_direction = 1;
                self.state.auth_step_transition_id =
                    self.state.auth_step_transition_id.wrapping_add(1);
                self.state.pending_auth_focus = Some(AuthFocusField::Password);
                cx.notify();
            }
            _ => {
                self.handle_register_submit(cx);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn spawn_google_browser_auth_poll(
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
                    .update(cx, |this, _| this.state.google_oauth_pending)
                    .unwrap_or(false);
                if !still_pending {
                    return;
                }

                let client = api.client.clone();
                let token_ref = state_token.clone();
                let poll_res = api
                    .run(async move { client.poll_google_auth(&token_ref).await })
                    .await;

                match poll_res {
                    Ok(poll) if poll.status == "completed" => {
                        if let Some(auth) = poll.auth {
                            let _ = this.update(cx, |this, cx| {
                                this.state.google_oauth_pending = false;
                                this.apply_auth_response(
                                    auth,
                                    String::new(),
                                    poll.is_new_account,
                                    cx,
                                );
                            });
                        } else {
                            let _ = this.update(cx, |this, cx| {
                                this.state.google_oauth_pending = false;
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "auth.google_auth_failed"),
                                    true,
                                );
                                cx.notify();
                            });
                        }
                        return;
                    }
                    Ok(poll) if poll.status == "needs_registration" || poll.needs_registration => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.google_oauth_pending = false;
                            if let Some(profile) = poll.google_profile {
                                let name = profile.full_name.trim().to_string();
                                let avatar = profile
                                    .avatar_url
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(ToOwned::to_owned);
                                this.state.auth_google_signup_token =
                                    Some(profile.google_signup_token);
                                this.state.auth_google_email = profile.email;
                                this.state.auth_google_avatar_url = avatar;
                                this.state.auth_full_name = name.clone();
                                this.state.pending_auth_full_name_prefill = Some(name.clone());
                                this.state.auth_terms_accepted = false;
                                this.state.auth_birth_day = None;
                                this.state.auth_birth_month = None;
                                this.state.auth_birth_year = None;
                                this.state.auth_gender = "MALE".to_string();
                                this.state.auth_password.clear();
                                this.state.auth_confirm_password.clear();
                                this.state.pending_auth_clear_passwords = true;
                                this.state.pending_auth_focus = Some(if name.is_empty() {
                                    AuthFocusField::FullName
                                } else {
                                    AuthFocusField::Phone
                                });
                                this.state.auth_register_step = 1;
                                this.set_auth_view_mode(AuthViewMode::Register, cx);
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "auth.google_complete_registration"),
                                    false,
                                );
                            } else {
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "auth.google_auth_failed"),
                                    true,
                                );
                            }
                            cx.notify();
                        });
                        return;
                    }
                    Ok(poll) if poll.status == "failed" => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.google_oauth_pending = false;
                            let msg = poll.error.unwrap_or_else(|| {
                                umuryango_i18n::t(locale, "auth.google_auth_failed")
                            });
                            this.state.set_toast(msg, true);
                            cx.notify();
                        });
                        return;
                    }
                    Ok(_) => continue,
                    Err(err) => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.google_oauth_pending = false;
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        });
                        return;
                    }
                }
            }

            let _ = this.update(cx, |this, cx| {
                if this.state.google_oauth_pending {
                    this.state.google_oauth_pending = false;
                    this.state.set_toast(
                        umuryango_i18n::t(locale, "auth.google_auth_cancelled"),
                        true,
                    );
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn handle_google_auth(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy || self.state.google_oauth_pending {
            return;
        }
        let locale = self.state.locale;

        #[cfg(target_os = "android")]
        {
            self.handle_google_auth_android(locale, cx);
            return;
        }

        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        {
            self.state.is_busy = true;
            self.state.google_oauth_pending = true;
            cx.notify();

            let api = self.api.clone();
            let api_base_url = api.base_url();
            let client = api.client.clone();
            let start_fut = api.run(async move {
                client.set_locale(locale).await;
                client.start_google_auth(Some(locale)).await
            });

            cx.spawn(async move |this, cx| {
                let start_res = start_fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match start_res {
                        Ok(start)
                            if can_use_browser_oauth_fallback(&api_base_url, &start.auth_url) =>
                        {
                            if let Err(err) = open_oauth_browser_url(&start.auth_url, cx) {
                                this.state.google_oauth_pending = false;
                                this.state.set_toast(err, true);
                            } else {
                                this.state.set_toast(
                                    umuryango_i18n::t(locale, "auth.google_auth_opening"),
                                    false,
                                );
                                this.spawn_google_browser_auth_poll(start.state, locale, cx);
                            }
                        }
                        Ok(_) => {
                            this.state.google_oauth_pending = false;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "auth.google_auth_not_configured"),
                                true,
                            );
                        }
                        Err(err) => {
                            this.state.google_oauth_pending = false;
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
    fn handle_google_auth_android(
        &mut self,
        locale: umuryango_i18n::Locale,
        cx: &mut Context<Self>,
    ) {
        use crate::auth_android::{
            AndroidGoogleAuthOutcome, outcome_error_message_key, resolve_web_client_id,
            sign_in_with_google,
        };

        self.state.is_busy = true;
        self.state.google_oauth_pending = true;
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
                                this.state.is_busy = false;
                                this.state.google_oauth_pending = false;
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
                                "Failed to fetch mobile Google config; trying browser OAuth fallback"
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
                        let auth_res = api
                            .run(async move {
                                client.set_locale(locale).await;
                                client.google_mobile_auth(&id_token, Some(locale)).await
                            })
                            .await;

                        let _ = this.update(cx, |this, cx| {
                            this.state.is_busy = false;
                            this.state.google_oauth_pending = false;
                            match auth_res {
                                Ok(auth) => {
                                    let is_new_account = auth.is_new_account;
                                    this.apply_auth_response(
                                        auth,
                                        String::new(),
                                        is_new_account,
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    let msg = match &err {
                                        umuryango_api_client::ApiClientError::ServerError {
                                            status: 409,
                                            ..
                                        } => umuryango_i18n::t(
                                            locale,
                                            "auth.google_auth_not_configured",
                                        ),
                                        umuryango_api_client::ApiClientError::ServerError {
                                            status: 401,
                                            ..
                                        } => umuryango_i18n::t(
                                            locale,
                                            "auth.google_auth_invalid_token",
                                        ),
                                        _ => err.user_message(locale),
                                    };
                                    this.state.set_toast(msg, true);
                                    cx.notify();
                                }
                            }
                        });
                        return;
                    }
                    AndroidGoogleAuthOutcome::Cancelled => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.is_busy = false;
                            this.state.google_oauth_pending = false;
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
                            return;
                        }
                        tracing::warn!(
                            outcome = ?other,
                            "Android Credential Manager unavailable; trying browser OAuth fallback"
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
                    client.start_google_auth(Some(locale)).await
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.state.is_busy = false;
                match start_res {
                    Ok(start) if can_use_browser_oauth_fallback(&api_base_url, &start.auth_url) => {
                        if open_oauth_browser_url(&start.auth_url, cx).is_ok() {
                            this.state.google_oauth_pending = true;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "auth.google_auth_opening"),
                                false,
                            );
                            this.spawn_google_browser_auth_poll(start.state, locale, cx);
                        } else {
                            this.state.google_oauth_pending = false;
                            this.state
                                .set_toast(umuryango_i18n::t(locale, fallback_key), true);
                        }
                    }
                    Ok(_) => {
                        this.state.google_oauth_pending = false;
                        this.state
                            .set_toast(umuryango_i18n::t(locale, fallback_key), true);
                    }
                    Err(umuryango_api_client::ApiClientError::ServerError {
                        status: 409,
                        ..
                    }) => {
                        this.state.google_oauth_pending = false;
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
                        this.state.google_oauth_pending = false;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_registration_gender_to_binary_male_or_female() {
        assert_eq!(normalize_registration_gender("MALE"), "MALE");
        assert_eq!(normalize_registration_gender(" m "), "MALE");
        assert_eq!(normalize_registration_gender("OTHER"), "MALE");
        assert_eq!(normalize_registration_gender(""), "MALE");
        assert_eq!(normalize_registration_gender("female"), "FEMALE");
        assert_eq!(normalize_registration_gender(" f "), "FEMALE");
    }

    #[test]
    fn normalizes_rwanda_phone_formats() {
        assert_eq!(
            normalize_rw_phone_input("788123456"),
            Ok("+250788123456".to_string())
        );
        assert_eq!(
            normalize_rw_phone_input("788 123 456"),
            Ok("+250788123456".to_string())
        );
        assert_eq!(
            normalize_rw_phone_input("0788123456"),
            Ok("+250788123456".to_string())
        );
        assert_eq!(
            normalize_rw_phone_input("+250 788 123 456"),
            Ok("+250788123456".to_string())
        );
        assert_eq!(
            normalize_rw_phone_input("250788123456"),
            Ok("+250788123456".to_string())
        );
    }

    #[test]
    fn rejects_empty_or_invalid_phone_inputs() {
        assert_eq!(normalize_rw_phone_input("   "), Err("auth.phone_required"));
        assert_eq!(normalize_rw_phone_input("12345"), Err("auth.phone_invalid"));
        assert_eq!(
            normalize_rw_phone_input("788-abc-456"),
            Err("auth.phone_invalid")
        );
    }

    #[test]
    fn days_in_month_handles_leap_years() {
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2025, 4), 30);
        assert_eq!(days_in_month(2025, 1), 31);
    }

    #[test]
    fn validate_birth_date_enforces_complete_valid_and_age_13_to_120() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        assert_eq!(
            validate_birth_date(None, Some(5), Some(2000), today),
            Err("auth.dob_required")
        );
        assert_eq!(
            validate_birth_date(Some(31), Some(2), Some(2000), today),
            Err("auth.dob_invalid")
        );
        assert_eq!(
            validate_birth_date(Some(16), Some(6), Some(2013), today),
            Err("auth.dob_invalid")
        );
        assert_eq!(
            validate_birth_date(Some(15), Some(6), Some(2013), today),
            Ok(NaiveDate::from_ymd_opt(2013, 6, 15).unwrap())
        );
        assert_eq!(
            validate_birth_date(Some(1), Some(1), Some(1900), today),
            Err("auth.dob_invalid")
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn browser_oauth_fallback_rejects_loopback_redirect_for_remote_api() {
        let remote_api = "https://familion-api.onrender.com";
        let local_redirect_auth = "https://accounts.google.com/o/oauth2/v2/auth?client_id=abc&redirect_uri=http%3A%2F%2Flocalhost%3A4433%2Fapi%2Fv1%2Fauth%2Fgoogle%2Fcallback&state=xyz";
        let remote_redirect_auth = "https://accounts.google.com/o/oauth2/v2/auth?client_id=abc&redirect_uri=https%3A%2F%2Ffamilion-api.onrender.com%2Fapi%2Fv1%2Fauth%2Fgoogle%2Fcallback&state=xyz";

        assert!(!can_use_browser_oauth_fallback(
            remote_api,
            local_redirect_auth
        ));
        assert!(can_use_browser_oauth_fallback(
            remote_api,
            remote_redirect_auth
        ));
        assert!(can_use_browser_oauth_fallback(
            "http://127.0.0.1:4433",
            local_redirect_auth
        ));
        assert!(!can_use_browser_oauth_fallback(remote_api, "   "));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn android_fallback_triggers_only_on_no_account_or_error() {
        use crate::auth_android::AndroidGoogleAuthOutcome;

        assert!(!should_fallback_android_google_to_browser(
            &AndroidGoogleAuthOutcome::Success {
                id_token: "tok".to_string()
            }
        ));
        assert!(!should_fallback_android_google_to_browser(
            &AndroidGoogleAuthOutcome::Cancelled
        ));
        assert!(should_fallback_android_google_to_browser(
            &AndroidGoogleAuthOutcome::NoAccount("no credentials".to_string())
        ));
        assert!(should_fallback_android_google_to_browser(
            &AndroidGoogleAuthOutcome::Error("provider unavailable".to_string())
        ));
    }
}
