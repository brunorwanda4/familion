//! Welcome phone lookup, step-by-step registration navigation, and Google OAuth 2.0 actions for `RootView`.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use gpui_kit::Context;

use crate::RootView;
use crate::state::AuthViewMode;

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

impl RootView {
    pub fn set_auth_view_mode(&mut self, mode: AuthViewMode, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        self.state.google_oauth_pending = false;
        self.state.auth_prefs_open = false;
        self.state.auth_view_mode = mode;
        self.state.auth_mode_register = mode == AuthViewMode::Register;
        if mode == AuthViewMode::Register {
            self.state.auth_register_step = self.state.auth_register_step.clamp(1, 3);
        } else {
            self.state.auth_register_step = 1;
        }
        self.persist_navigation();
        cx.notify();
    }

    pub fn handle_auth_back(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        self.state.google_oauth_pending = false;
        match self.state.auth_view_mode {
            AuthViewMode::Register if self.state.auth_register_step > 1 => {
                self.state.auth_register_step -= 1;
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
                            let next_mode = if check.exists {
                                AuthViewMode::Login
                            } else {
                                AuthViewMode::Register
                            };
                            this.state.auth_register_step = 1;
                            this.set_auth_view_mode(next_mode, cx);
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
                        .set_toast(umuryango_i18n::t(locale, "auth.terms_required"), true);
                    cx.notify();
                    return;
                }
                self.state.auth_register_step = 2;
                cx.notify();
            }
            2 => {
                if self.state.auth_gender.trim().is_empty() {
                    self.state.auth_gender = "MALE".to_string();
                }
                self.state.auth_register_step = 3;
                cx.notify();
            }
            _ => {
                self.handle_register_submit(cx);
            }
        }
    }

    pub fn handle_google_auth(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy || self.state.google_oauth_pending {
            return;
        }
        let locale = self.state.locale;

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            self.state.google_oauth_pending = true;
            cx.notify();

            let api = self.api.clone();
            let client = api.client.clone();
            let start_fut = api.run(async move {
                client.set_locale(locale).await;
                client.start_google_auth(Some(locale)).await
            });

            cx.spawn(async move |this, cx| {
                let start_res = start_fut.await;
                let state_token = match start_res {
                    Ok(start) => {
                        let opened = this.update(cx, |this, cx| {
                            this.state.is_busy = false;
                            cx.open_url(&start.auth_url);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "auth.google_auth_opening"),
                                false,
                            );
                            cx.notify();
                        });
                        if opened.is_err() {
                            return;
                        }
                        start.state
                    }
                    Err(err) => {
                        let _ = this.update(cx, |this, cx| {
                            this.state.is_busy = false;
                            this.state.google_oauth_pending = false;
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
        #[cfg(target_arch = "wasm32")]
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
